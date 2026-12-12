//! Minimal client for the Hippocampus MCP server (streamable HTTP, JSON-RPC):
//! the free reading tools behind browsing (`open`, `read`, `find`).
//! Answers are the server's text, as a person would read it.

use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::error::Error;

const PROTOCOL: &str = "2025-06-18";

#[derive(Debug, Clone, Default)]
pub struct Session {
    pub id: Option<String>,
    pub protocol: String,
}

pub enum CallError {
    /// The token was refused: get a new one and try again.
    Unauthorized,
    /// The session is unknown to the server: start a new one.
    SessionGone,
    Other(Error),
}

impl From<reqwest::Error> for CallError {
    fn from(e: reqwest::Error) -> Self {
        CallError::Other(e.into())
    }
}

fn request(
    http: &reqwest::Client,
    url: &url::Url,
    token: &str,
    session: Option<&Session>,
) -> reqwest::RequestBuilder {
    let mut rb = http.post(url.clone()).bearer_auth(token).header(
        reqwest::header::ACCEPT,
        "application/json, text/event-stream",
    );
    if let Some(s) = session {
        rb = rb.header("MCP-Protocol-Version", &s.protocol);
        if let Some(id) = &s.id {
            rb = rb.header("Mcp-Session-Id", id);
        }
    }
    rb
}

/// Reads one JSON-RPC answer with `id` from a JSON or event-stream body.
async fn answer(res: reqwest::Response, id: u64) -> std::result::Result<Value, CallError> {
    let is_sse = res
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.contains("event-stream"));
    let body = res.text().await?;
    let candidates: Vec<Value> = if is_sse {
        body.lines()
            .filter_map(|l| l.strip_prefix("data:"))
            .filter_map(|d| serde_json::from_str(d.trim()).ok())
            .collect()
    } else {
        serde_json::from_str(&body)
            .map(|v| vec![v])
            .unwrap_or_default()
    };
    let msg = candidates
        .into_iter()
        .find(|m| m.get("id").and_then(Value::as_u64) == Some(id))
        .ok_or_else(|| CallError::Other(Error::Decode("no answer from the MCP server".into())))?;
    if let Some(err) = msg.get("error") {
        let text = err
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("error")
            .to_string();
        return Err(CallError::Other(Error::Api {
            status: 200,
            message: text,
        }));
    }
    Ok(msg.get("result").cloned().unwrap_or(Value::Null))
}

fn check_status(res: &reqwest::Response, has_session: bool) -> Option<CallError> {
    match res.status() {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Some(CallError::Unauthorized),
        StatusCode::NOT_FOUND if has_session => Some(CallError::SessionGone),
        StatusCode::TOO_MANY_REQUESTS => Some(CallError::Other(Error::RateLimited(10))),
        s if !s.is_success() => Some(CallError::Other(Error::Api {
            status: s.as_u16(),
            message: "the MCP server refused the call".into(),
        })),
        _ => None,
    }
}

pub async fn initialize(
    http: &reqwest::Client,
    url: &url::Url,
    token: &str,
) -> std::result::Result<Session, CallError> {
    let body = json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {
            "protocolVersion": PROTOCOL,
            "capabilities": {},
            "clientInfo": {"name": "hippo-cli", "version": env!("CARGO_PKG_VERSION")}
        }
    });
    let res = request(http, url, token, None).json(&body).send().await?;
    if let Some(e) = check_status(&res, false) {
        return Err(e);
    }
    let id = res
        .headers()
        .get("mcp-session-id")
        .and_then(|v| v.to_str().ok())
        .map(String::from);
    let result = answer(res, 1).await?;
    let protocol = result
        .get("protocolVersion")
        .and_then(Value::as_str)
        .unwrap_or(PROTOCOL)
        .to_string();
    let session = Session { id, protocol };
    let note = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
    let _ = request(http, url, token, Some(&session))
        .json(&note)
        .send()
        .await;
    Ok(session)
}

/// Calls one tool and returns its text.
pub async fn call(
    http: &reqwest::Client,
    url: &url::Url,
    token: &str,
    session: &Session,
    tool: &str,
    args: Value,
) -> std::result::Result<String, CallError> {
    let body = json!({
        "jsonrpc": "2.0", "id": 2, "method": "tools/call",
        "params": {"name": tool, "arguments": args}
    });
    let res = request(http, url, token, Some(session))
        .json(&body)
        .send()
        .await?;
    if let Some(e) = check_status(&res, session.id.is_some()) {
        return Err(e);
    }
    let result = answer(res, 2).await?;
    let text: Vec<&str> = result
        .get("content")
        .and_then(Value::as_array)
        .map(|c| {
            c.iter()
                .filter(|b| b.get("type").and_then(Value::as_str) == Some("text"))
                .filter_map(|b| b.get("text").and_then(Value::as_str))
                .collect()
        })
        .unwrap_or_default();
    let text = text.join("\n");
    if result.get("isError").and_then(Value::as_bool) == Some(true) {
        return Err(CallError::Other(Error::NotFound(text)));
    }
    Ok(text)
}
