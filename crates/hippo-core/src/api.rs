//! Client for the public Hippocampus API (`/api/v1`). Every call goes out with
//! a fresh access token; an expiring token is refreshed first, a 401 once more.

use std::time::Duration;

use reqwest::{Method, RequestBuilder, Response, StatusCode};
use serde::Serialize;
use serde_json::Value;
use tokio::sync::Mutex;
use url::Url;

use crate::auth::{self, DeviceCode, Discovery};
use crate::config::{Settings, USER_AGENT};
use crate::error::{Error, Result};
use crate::mcp::{self, CallError};
use crate::store::{Backend, TokenStore, Tokens, now};

const MAX_ERROR_BODY: usize = 2048;
const MAX_RATE_LIMIT_WAIT: u64 = 30;

#[derive(Debug, Default, Clone, Serialize)]
pub struct SearchRequest {
    pub query: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document_ids: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag_mode: Option<String>,
}

/// How this process is signed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthSource {
    /// `HIPPO_TOKEN`: a bearer token handed in from outside.
    EnvToken,
    /// `HIPPO_CLIENT_ID` + `HIPPO_CLIENT_SECRET`: an API client.
    ApiClient,
    /// `hippo login`: stored in the keychain or a private file.
    Login,
}

#[derive(Default)]
struct State {
    discovery: Option<Discovery>,
    tokens: Option<Tokens>,
    mcp: Option<McpState>,
}

#[derive(Clone)]
struct McpState {
    token: String,
    expires_at: u64,
    session: Option<crate::mcp::Session>,
}

pub struct Client {
    http: reqwest::Client,
    settings: Settings,
    store: TokenStore,
    state: Mutex<State>,
}

impl Client {
    pub fn new(settings: Settings) -> Result<Self> {
        let http = reqwest::Client::builder()
            .user_agent(format!(
                "{USER_AGENT} ({}; {})",
                std::env::consts::OS,
                std::env::consts::ARCH
            ))
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(300))
            .https_only(!is_loopback(&settings.api_url))
            .build()
            .map_err(|e| Error::Network(e.to_string()))?;
        let store = TokenStore::new(settings.account_key());
        Ok(Self {
            http,
            settings,
            store,
            state: Mutex::new(State::default()),
        })
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn auth_source() -> AuthSource {
        if std::env::var("HIPPO_TOKEN").is_ok_and(|v| !v.is_empty()) {
            AuthSource::EnvToken
        } else if std::env::var("HIPPO_CLIENT_ID").is_ok()
            && std::env::var("HIPPO_CLIENT_SECRET").is_ok()
        {
            AuthSource::ApiClient
        } else {
            AuthSource::Login
        }
    }

    async fn discovery(&self) -> Result<Discovery> {
        let mut st = self.state.lock().await;
        if let Some(d) = &st.discovery {
            return Ok(d.clone());
        }
        let d = auth::discover(&self.http, &self.settings.api_url).await?;
        st.discovery = Some(d.clone());
        Ok(d)
    }

    // ---------- sign-in ----------

    /// Device sign-in: `on_code` shows the code and opens the browser; then waits for approval.
    pub async fn login_device(
        &self,
        on_code: impl FnOnce(&DeviceCode),
    ) -> Result<(Tokens, Backend)> {
        let d = self.discovery().await?;
        let mut client_id = auth::client_id(&self.http, &d).await?;
        // Ask for the MCP server too (browsing); fall back to the API alone if refused.
        let extra: Vec<String> = match auth::protected_resource(&self.http, &self.mcp_url()?).await
        {
            Ok(r) => vec![r],
            Err(_) => vec![],
        };
        let first = match auth::start_device(&self.http, &d, &client_id, &extra).await {
            Err(Error::Auth(_)) if !extra.is_empty() => {
                auth::start_device(&self.http, &d, &client_id, &[]).await
            }
            other => other,
        };
        let code = match first {
            Ok(c) => c,
            Err(Error::Auth(_)) => {
                // The server may have dropped an old registration: register again once.
                auth::forget_client(&d.server.issuer)?;
                client_id = auth::client_id(&self.http, &d).await?;
                auth::start_device(&self.http, &d, &client_id, &[]).await?
            }
            Err(e) => return Err(e),
        };
        on_code(&code);
        let tokens = auth::poll_device(&self.http, &d, &client_id, &code).await?;
        let backend = self.store.save(&tokens).await?;
        self.state.lock().await.tokens = Some(tokens.clone());
        Ok((tokens, backend))
    }

    /// Revokes the stored sign-in on the server (best effort) and deletes it here.
    /// Returns false when nobody was signed in.
    pub async fn logout(&self) -> Result<bool> {
        let Some(tokens) = self.store.load().await? else {
            return Ok(false);
        };
        if let Ok(d) = self.discovery().await {
            let _ = auth::revoke(&self.http, &d.server, &tokens).await;
        }
        self.store.delete().await?;
        self.state.lock().await.tokens = None;
        Ok(true)
    }

    /// The stored sign-in, without contacting the server.
    pub async fn stored_session(&self) -> Result<Option<Tokens>> {
        self.store.load().await
    }

    async fn access_token(&self, force_refresh: bool) -> Result<String> {
        match Self::auth_source() {
            AuthSource::EnvToken => {
                if force_refresh {
                    return Err(Error::SessionExpired);
                }
                return Ok(std::env::var("HIPPO_TOKEN").unwrap_or_default());
            }
            AuthSource::ApiClient => return self.machine_token(force_refresh).await,
            AuthSource::Login => {}
        }
        let cached = self.state.lock().await.tokens.clone();
        let tokens = match cached {
            Some(t) => t,
            None => self.store.load().await?.ok_or(Error::NotSignedIn)?,
        };
        if !force_refresh && !tokens.expires_soon() {
            let token = tokens.access_token.clone();
            self.state.lock().await.tokens = Some(tokens);
            return Ok(token);
        }
        let d = self.discovery().await?;
        let fresh = match auth::refresh(&self.http, &d.server, &tokens).await {
            Ok(t) => t,
            Err(e) => {
                if matches!(e, Error::SessionExpired) {
                    let _ = self.store.delete().await;
                }
                return Err(e);
            }
        };
        self.store.save(&fresh).await?;
        let token = fresh.access_token.clone();
        self.state.lock().await.tokens = Some(fresh);
        Ok(token)
    }

    async fn machine_token(&self, force: bool) -> Result<String> {
        if !force {
            if let Some(t) = self
                .state
                .lock()
                .await
                .tokens
                .as_ref()
                .filter(|t| !t.expires_soon())
            {
                return Ok(t.access_token.clone());
            }
        }
        let d = self.discovery().await?;
        let id = std::env::var("HIPPO_CLIENT_ID").unwrap_or_default();
        let secret = std::env::var("HIPPO_CLIENT_SECRET").unwrap_or_default();
        let t = auth::client_credentials(&self.http, &d, &id, &secret).await?;
        let token = t.access_token.clone();
        self.state.lock().await.tokens = Some(t);
        Ok(token)
    }

    // ---------- MCP server (browsing) ----------

    fn mcp_url(&self) -> Result<Url> {
        let mut u = self.settings.api_url.clone();
        u.set_path("/mcp");
        u.set_query(None);
        Ok(u)
    }

    /// An access token for the MCP server: the same sign-in, issued for the MCP resource.
    async fn mcp_token(&self, force: bool) -> Result<String> {
        if !force {
            if let Some(m) = self.state.lock().await.mcp.as_ref() {
                if m.expires_at > now() + 60 {
                    return Ok(m.token.clone());
                }
            }
        }
        if Self::auth_source() == AuthSource::EnvToken {
            return Ok(std::env::var("HIPPO_TOKEN").unwrap_or_default());
        }
        let mcp_url = self.mcp_url()?;
        let resource = auth::protected_resource(&self.http, &mcp_url).await?;
        let d = self.discovery().await?;
        let fresh = match Self::auth_source() {
            AuthSource::EnvToken => {
                return Ok(std::env::var("HIPPO_TOKEN").unwrap_or_default());
            }
            AuthSource::ApiClient => {
                let id = std::env::var("HIPPO_CLIENT_ID").unwrap_or_default();
                let secret = std::env::var("HIPPO_CLIENT_SECRET").unwrap_or_default();
                let md = Discovery {
                    resource: resource.clone(),
                    server: d.server.clone(),
                };
                auth::client_credentials(&self.http, &md, &id, &secret).await?
            }
            AuthSource::Login => {
                // Make sure the stored sign-in is current, then exchange it for the MCP resource.
                self.access_token(false).await?;
                let stored = self
                    .state
                    .lock()
                    .await
                    .tokens
                    .clone()
                    .ok_or(Error::NotSignedIn)?;
                let t = auth::refresh_to(&self.http, &d.server, &stored, &resource).await?;
                // Refresh tokens rotate: keep the new one with the stored sign-in.
                if t.refresh_token.is_some() && t.refresh_token != stored.refresh_token {
                    let mut updated = stored.clone();
                    updated.refresh_token = t.refresh_token.clone();
                    self.store.save(&updated).await?;
                    self.state.lock().await.tokens = Some(updated);
                }
                t
            }
        };
        let token = fresh.access_token.clone();
        let mut st = self.state.lock().await;
        let session = st.mcp.as_ref().and_then(|m| m.session.clone());
        st.mcp = Some(McpState {
            token: token.clone(),
            expires_at: fresh.expires_at,
            session,
        });
        Ok(token)
    }

    /// Calls a free reading tool on the MCP server (`open`, `read`, `find`) and returns its text.
    pub async fn mcp_call(&self, tool: &str, args: Value) -> Result<String> {
        let url = self.mcp_url()?;
        let mut force = false;
        for _ in 0..3 {
            let token = self.mcp_token(force).await?;
            let session = self
                .state
                .lock()
                .await
                .mcp
                .as_ref()
                .and_then(|m| m.session.clone());
            let session = match session {
                Some(s) => s,
                None => match mcp::initialize(&self.http, &url, &token).await {
                    Ok(s) => {
                        if let Some(m) = self.state.lock().await.mcp.as_mut() {
                            m.session = Some(s.clone());
                        }
                        s
                    }
                    Err(CallError::Unauthorized) => {
                        force = true;
                        continue;
                    }
                    Err(CallError::SessionGone) => continue,
                    Err(CallError::Other(e)) => return Err(e),
                },
            };
            match mcp::call(&self.http, &url, &token, &session, tool, args.clone()).await {
                Ok(text) => return Ok(text),
                Err(CallError::Unauthorized) => {
                    force = true;
                    if let Some(m) = self.state.lock().await.mcp.as_mut() {
                        m.session = None;
                    }
                }
                Err(CallError::SessionGone) => {
                    if let Some(m) = self.state.lock().await.mcp.as_mut() {
                        m.session = None;
                    }
                }
                Err(CallError::Other(e)) => return Err(e),
            }
        }
        Err(Error::Auth(
            "the MCP server did not accept this sign-in; run `hippo login` again".into(),
        ))
    }

    // ---------- requests ----------

    fn url(&self, path: &str) -> Result<Url> {
        let rel = path.trim_start_matches('/');
        if rel.split('/').any(|seg| seg == ".." || seg == ".") {
            return Err(Error::InvalidInput(
                "The path may not contain . or .. segments.".into(),
            ));
        }
        let url = self
            .settings
            .api_url
            .join(rel)
            .map_err(|_| Error::InvalidInput(format!("Not a valid API path: {path}")))?;
        if !url.as_str().starts_with(self.settings.api_url.as_str()) {
            return Err(Error::InvalidInput(
                "The path must stay inside the API.".into(),
            ));
        }
        Ok(url)
    }

    async fn send(&self, build: impl Fn(&reqwest::Client) -> RequestBuilder) -> Result<Response> {
        let mut refreshed = false;
        let mut rate_waits = 0;
        loop {
            let token = self.access_token(false).await?;
            let res = build(&self.http).bearer_auth(&token).send().await?;
            match res.status() {
                StatusCode::UNAUTHORIZED if !refreshed => {
                    refreshed = true;
                    self.access_token(true).await?;
                }
                StatusCode::UNAUTHORIZED => return Err(Error::SessionExpired),
                StatusCode::TOO_MANY_REQUESTS => {
                    let wait = retry_after(&res).min(MAX_RATE_LIMIT_WAIT);
                    if rate_waits >= 2 {
                        return Err(Error::RateLimited(wait));
                    }
                    rate_waits += 1;
                    tokio::time::sleep(Duration::from_secs(wait)).await;
                }
                s if s.is_success() => return Ok(res),
                _ => return Err(error_from(res).await),
            }
        }
    }

    /// Any API call, for `hippo api`. Answers JSON (or `{"bytes": n}` for binary bodies).
    pub async fn raw(&self, method: Method, path: &str, body: Option<Value>) -> Result<Value> {
        let url = self.url(path)?;
        let res = self
            .send(|h| {
                let rb = h.request(method.clone(), url.clone());
                match &body {
                    Some(b) => rb.json(b),
                    None => rb,
                }
            })
            .await?;
        let is_json = res
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.contains("json"));
        if is_json {
            Ok(res.json().await?)
        } else {
            let bytes = res.bytes().await?;
            Ok(serde_json::json!({ "bytes": bytes.len() }))
        }
    }

    async fn get_json(&self, path: &str, query: &[(&str, &str)]) -> Result<Value> {
        let url = self.url(path)?;
        let res = self.send(|h| h.get(url.clone()).query(query)).await?;
        Ok(res.json().await?)
    }

    pub async fn search(&self, req: &SearchRequest) -> Result<Value> {
        if req.query.trim().is_empty() {
            return Err(Error::InvalidInput("Type what you are looking for.".into()));
        }
        let url = self.url("search")?;
        let res = self.send(|h| h.post(url.clone()).json(req)).await?;
        Ok(res.json().await?)
    }

    pub async fn folders(&self) -> Result<Value> {
        self.get_json("folders", &[]).await
    }

    pub async fn folder_summary(&self, folder: &str) -> Result<Value> {
        self.get_json("folders/summary", &[("folder_name", folder)])
            .await
    }

    pub async fn document_metadata(&self, id: &str) -> Result<Value> {
        check_uuid(id)?;
        self.get_json(&format!("documents/{id}/metadata"), &[])
            .await
    }

    pub async fn document_pdf(&self, id: &str) -> Result<Vec<u8>> {
        check_uuid(id)?;
        let url = self.url(&format!("documents/{id}.pdf"))?;
        let res = self.send(|h| h.get(url.clone())).await?;
        Ok(res.bytes().await?.to_vec())
    }

    pub async fn entitlement(&self) -> Result<Value> {
        self.get_json("entitlement", &[]).await
    }

    /// Uploads one file; answers the job (with `job_id`).
    pub async fn ingest(&self, folder: &str, filename: &str, bytes: Vec<u8>) -> Result<Value> {
        if folder.trim().is_empty() {
            return Err(Error::InvalidInput(
                "Name the folder to import into (--folder).".into(),
            ));
        }
        let url = self.url("ingest")?;
        let res = self
            .send(|h| {
                h.post(url.clone())
                    .query(&[("folder_name", folder), ("filename", filename)])
                    .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
                    .body(bytes.clone())
            })
            .await?;
        Ok(res.json().await?)
    }

    pub async fn job(&self, job_id: &str) -> Result<Value> {
        if job_id.is_empty()
            || job_id.len() > 128
            || !job_id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err(Error::InvalidInput(format!("Not a job id: {job_id}")));
        }
        self.get_json(&format!("jobs/{job_id}"), &[]).await
    }
}

fn is_loopback(url: &Url) -> bool {
    matches!(
        url.host_str(),
        Some("127.0.0.1") | Some("localhost") | Some("[::1]")
    )
}

pub fn check_uuid(id: &str) -> Result<()> {
    let ok = id.len() == 36
        && id.char_indices().all(|(i, c)| {
            if [8, 13, 18, 23].contains(&i) {
                c == '-'
            } else {
                c.is_ascii_hexdigit()
            }
        });
    if ok {
        Ok(())
    } else {
        Err(Error::InvalidInput(format!("Not a document id: {id}")))
    }
}

fn retry_after(res: &Response) -> u64 {
    res.headers()
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or(5)
}

async fn error_from(res: Response) -> Error {
    let status = res.status();
    let text = res.text().await.unwrap_or_default();
    let text: String = text.chars().take(MAX_ERROR_BODY).collect();
    let message = message_from(&text)
        .unwrap_or_else(|| status.canonical_reason().unwrap_or("error").to_string());
    match status.as_u16() {
        400 | 413 | 415 | 422 => Error::InvalidInput(message),
        402 => Error::OutOfCredits(message),
        403 => Error::Forbidden(message),
        404 => Error::NotFound(message),
        s => Error::Api { status: s, message },
    }
}

fn message_from(body: &str) -> Option<String> {
    let v: Value = serde_json::from_str(body).ok()?;
    for key in ["error_description", "message", "detail", "error"] {
        match v.get(key) {
            Some(Value::String(s)) if !s.is_empty() => return Some(s.clone()),
            Some(Value::Object(o)) => {
                if let Some(Value::String(s)) = o.get("message") {
                    return Some(s.clone());
                }
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuid_check() {
        assert!(check_uuid("8f2c41aa-1234-4cde-9abc-0123456789ab").is_ok());
        assert!(check_uuid("../../etc").is_err());
        assert!(check_uuid("8f2c41aa-1234-4cde-9abc-0123456789a/").is_err());
    }

    #[test]
    fn error_message_from_body() {
        assert_eq!(
            message_from(r#"{"error":"x","error_description":"y"}"#).as_deref(),
            Some("y")
        );
        assert_eq!(
            message_from(r#"{"detail":"no credits"}"#).as_deref(),
            Some("no credits")
        );
        assert_eq!(
            message_from(r#"{"error":{"message":"m"}}"#).as_deref(),
            Some("m")
        );
        assert_eq!(message_from("not json"), None);
    }

    #[test]
    fn paths_stay_inside_api() {
        let s = Settings {
            api_url: crate::config::parse_api_url("https://h.example/api/v1").unwrap(),
            profile: "default".into(),
        };
        let c = Client::new(s).unwrap();
        assert!(c.url("/folders").is_ok());
        assert!(c.url("../admin").is_err());
        assert!(c.url("https://evil.example/x").is_err());
    }
}
