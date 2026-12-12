//! Sign-in against the Hippocampus authorization server (OAuth 2.1):
//! discovery (RFC 9728 + RFC 8414), dynamic client registration (RFC 7591),
//! device authorization (RFC 8628), refresh, client credentials and revocation (RFC 7009).

use std::time::Duration;

use serde::Deserialize;
use url::Url;

use crate::config::{CLIENT_NAME, ConfigFile, SCOPES};
use crate::error::{Error, Result};
use crate::store::{Tokens, now};

#[derive(Debug, Clone, Deserialize)]
pub struct ServerMetadata {
    pub issuer: String,
    pub token_endpoint: String,
    #[serde(default)]
    pub device_authorization_endpoint: Option<String>,
    #[serde(default)]
    pub registration_endpoint: Option<String>,
    #[serde(default)]
    pub revocation_endpoint: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Discovery {
    pub resource: String,
    pub server: ServerMetadata,
}

#[derive(Deserialize)]
struct ResourceMetadata {
    resource: String,
    authorization_servers: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DeviceCode {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    #[serde(default)]
    pub verification_uri_complete: Option<String>,
    pub expires_in: u64,
    #[serde(default = "default_interval")]
    pub interval: u64,
}

fn default_interval() -> u64 {
    5
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    expires_in: Option<u64>,
    #[serde(default)]
    scope: Option<String>,
}

#[derive(Deserialize)]
struct OAuthError {
    error: String,
    #[serde(default)]
    error_description: Option<String>,
}

fn https_only(raw: &str) -> Result<Url> {
    let url =
        Url::parse(raw).map_err(|_| Error::Auth(format!("bad address from server: {raw}")))?;
    let loopback = matches!(url.host_str(), Some("127.0.0.1") | Some("localhost"));
    if url.scheme() == "https" || (url.scheme() == "http" && loopback) {
        Ok(url)
    } else {
        Err(Error::Auth(
            "the authorization server must use https".into(),
        ))
    }
}

/// Finds the authorization server for an API base address.
pub async fn discover(http: &reqwest::Client, api_url: &Url) -> Result<Discovery> {
    let path = api_url.path().trim_end_matches('/');
    let mut prm = api_url.clone();
    prm.set_path(&format!("/.well-known/oauth-protected-resource{path}"));
    let rm: ResourceMetadata = get_json(http, prm).await?;
    let issuer = rm
        .authorization_servers
        .first()
        .ok_or_else(|| Error::Auth("the API names no authorization server".into()))?;
    let mut asm = https_only(issuer)?;
    let issuer_path = asm.path().trim_end_matches('/').to_string();
    asm.set_path(&format!(
        "/.well-known/oauth-authorization-server{issuer_path}"
    ));
    let server: ServerMetadata = get_json(http, asm).await?;
    https_only(&server.token_endpoint)?;
    Ok(Discovery {
        resource: rm.resource,
        server,
    })
}

/// The resource name a Hippocampus service announces (RFC 9728), e.g. for `/mcp`.
pub async fn protected_resource(http: &reqwest::Client, service_url: &Url) -> Result<String> {
    let path = service_url.path().trim_end_matches('/');
    let mut prm = service_url.clone();
    prm.set_path(&format!("/.well-known/oauth-protected-resource{path}"));
    let rm: ResourceMetadata = get_json(http, prm).await?;
    Ok(rm.resource)
}

async fn get_json<T: for<'de> Deserialize<'de>>(http: &reqwest::Client, url: Url) -> Result<T> {
    let res = http.get(url).send().await?;
    if !res.status().is_success() {
        return Err(Error::Auth(format!(
            "discovery answered {}",
            res.status().as_u16()
        )));
    }
    Ok(res.json().await?)
}

/// Returns this machine's public client id for the server, registering one the first time.
pub async fn client_id(http: &reqwest::Client, d: &Discovery) -> Result<String> {
    let mut cfg = ConfigFile::load()?;
    if let Some(id) = cfg.clients.get(&d.server.issuer) {
        return Ok(id.clone());
    }
    let endpoint = d
        .server
        .registration_endpoint
        .as_deref()
        .ok_or_else(|| Error::Auth("the server does not accept new clients".into()))?;
    let body = serde_json::json!({
        "client_name": CLIENT_NAME,
        "redirect_uris": ["http://127.0.0.1/callback"],
        "grant_types": ["authorization_code", "refresh_token", "urn:ietf:params:oauth:grant-type:device_code"],
        "response_types": ["code"],
        "token_endpoint_auth_method": "none",
        "scope": SCOPES,
        "software_id": "hippo-cli",
        "software_version": env!("CARGO_PKG_VERSION"),
    });
    let res = http.post(https_only(endpoint)?).json(&body).send().await?;
    if !res.status().is_success() {
        return Err(oauth_error(res).await);
    }
    #[derive(Deserialize)]
    struct Registered {
        client_id: String,
    }
    let reg: Registered = res.json().await?;
    cfg.clients
        .insert(d.server.issuer.clone(), reg.client_id.clone());
    cfg.save()?;
    Ok(reg.client_id)
}

/// Forgets a client id the server no longer knows, so the next login registers again.
pub fn forget_client(issuer: &str) -> Result<()> {
    let mut cfg = ConfigFile::load()?;
    if cfg.clients.remove(issuer).is_some() {
        cfg.save()?;
    }
    Ok(())
}

pub async fn start_device(
    http: &reqwest::Client,
    d: &Discovery,
    client_id: &str,
    extra_resources: &[String],
) -> Result<DeviceCode> {
    let endpoint = d
        .server
        .device_authorization_endpoint
        .as_deref()
        .ok_or_else(|| Error::Auth("the server does not offer device sign-in".into()))?;
    let res = http
        .post(https_only(endpoint)?)
        .form(&{
            // RFC 8707: one sign-in for the API and the other Hippocampus services named.
            let mut form = vec![
                ("client_id", client_id),
                ("scope", SCOPES),
                ("resource", d.resource.as_str()),
            ];
            form.extend(extra_resources.iter().map(|r| ("resource", r.as_str())));
            form
        })
        .send()
        .await?;
    if !res.status().is_success() {
        return Err(oauth_error(res).await);
    }
    Ok(res.json().await?)
}

/// Polls until the person approves, declines or the code expires.
pub async fn poll_device(
    http: &reqwest::Client,
    d: &Discovery,
    client_id: &str,
    code: &DeviceCode,
) -> Result<Tokens> {
    let deadline = now() + code.expires_in;
    let mut interval = code.interval.max(1);
    loop {
        tokio::time::sleep(Duration::from_secs(interval)).await;
        if now() > deadline {
            return Err(Error::Auth(
                "the code expired before it was approved; run `hippo login` again".into(),
            ));
        }
        let res = http
            .post(https_only(&d.server.token_endpoint)?)
            .form(&[
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("device_code", code.device_code.as_str()),
                ("client_id", client_id),
                ("resource", d.resource.as_str()),
            ])
            .send()
            .await?;
        if res.status().is_success() {
            let t: TokenResponse = res.json().await?;
            return Ok(into_tokens(t, client_id, d, None));
        }
        let err: OAuthError = res.json().await.map_err(|e| Error::Auth(e.to_string()))?;
        match err.error.as_str() {
            "authorization_pending" => {}
            "slow_down" => interval += 5,
            "access_denied" => return Err(Error::Auth("the request was declined".into())),
            "expired_token" => {
                return Err(Error::Auth(
                    "the code expired; run `hippo login` again".into(),
                ));
            }
            other => {
                return Err(Error::Auth(
                    err.error_description.unwrap_or_else(|| other.to_string()),
                ));
            }
        }
    }
}

pub async fn refresh(
    http: &reqwest::Client,
    server: &ServerMetadata,
    old: &Tokens,
) -> Result<Tokens> {
    refresh_to(http, server, old, &old.resource.clone()).await
}

/// Refresh for a given resource (RFC 8707): the same sign-in, a token for another
/// Hippocampus service such as the MCP server.
pub async fn refresh_to(
    http: &reqwest::Client,
    server: &ServerMetadata,
    old: &Tokens,
    resource: &str,
) -> Result<Tokens> {
    let Some(rt) = old.refresh_token.as_deref() else {
        return Err(Error::SessionExpired);
    };
    let res = http
        .post(https_only(&server.token_endpoint)?)
        .form(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", rt),
            ("client_id", old.client_id.as_str()),
            ("resource", resource),
        ])
        .send()
        .await?;
    if res.status().is_success() {
        let t: TokenResponse = res.json().await?;
        let d = Discovery {
            resource: resource.to_string(),
            server: server.clone(),
        };
        // Refresh tokens rotate; keep the old one only if the server sent none.
        return Ok(into_tokens(
            t,
            &old.client_id,
            &d,
            old.refresh_token.clone(),
        ));
    }
    if resource != old.resource {
        // Another resource refused: say why, and leave the stored sign-in alone.
        return Err(oauth_error(res).await);
    }
    if res.status().as_u16() == 400 || res.status().as_u16() == 401 {
        return Err(Error::SessionExpired);
    }
    Err(oauth_error(res).await)
}

/// Machine sign-in with an API client from Settings → API clients (for CI jobs).
pub async fn client_credentials(
    http: &reqwest::Client,
    d: &Discovery,
    id: &str,
    secret: &str,
) -> Result<Tokens> {
    let res = http
        .post(https_only(&d.server.token_endpoint)?)
        .basic_auth(id, Some(secret))
        .form(&[
            ("grant_type", "client_credentials"),
            ("scope", SCOPES),
            ("resource", d.resource.as_str()),
        ])
        .send()
        .await?;
    if !res.status().is_success() {
        return Err(oauth_error(res).await);
    }
    let t: TokenResponse = res.json().await?;
    Ok(into_tokens(t, id, d, None))
}

pub async fn revoke(
    http: &reqwest::Client,
    server: &ServerMetadata,
    tokens: &Tokens,
) -> Result<()> {
    let Some(endpoint) = server.revocation_endpoint.as_deref() else {
        return Ok(());
    };
    let (token, hint) = match tokens.refresh_token.as_deref() {
        Some(rt) => (rt, "refresh_token"),
        None => (tokens.access_token.as_str(), "access_token"),
    };
    let res = http
        .post(https_only(endpoint)?)
        .form(&[
            ("token", token),
            ("token_type_hint", hint),
            ("client_id", tokens.client_id.as_str()),
        ])
        .send()
        .await?;
    if res.status().is_success() {
        Ok(())
    } else {
        Err(oauth_error(res).await)
    }
}

fn into_tokens(
    t: TokenResponse,
    client_id: &str,
    d: &Discovery,
    keep_refresh: Option<String>,
) -> Tokens {
    Tokens {
        access_token: t.access_token,
        refresh_token: t.refresh_token.or(keep_refresh),
        expires_at: now() + t.expires_in.unwrap_or(3600),
        scope: t.scope,
        client_id: client_id.to_string(),
        issuer: d.server.issuer.clone(),
        resource: d.resource.clone(),
    }
}

async fn oauth_error(res: reqwest::Response) -> Error {
    let status = res.status().as_u16();
    match res.json::<OAuthError>().await {
        Ok(e) => Error::Auth(e.error_description.unwrap_or(e.error)),
        Err(_) => Error::Auth(format!("the server answered {status}")),
    }
}
