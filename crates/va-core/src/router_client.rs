//! Vibe Router assignment client with optional auth and offline fallback.
//!
//! # Endpoint note
//!
//! The original wave brief named `GET /v1/assignment`; a 2026-10-08 probe
//! showed only the admin-guarded `/api/assignment` existed. The current
//! Vibe Router (verified 2026-11-18) serves the same payload publicly at
//! `GET /v1/assignment` while `/api/*` requires an admin key, so the
//! zero-config default is `/v1/assignment` with a fallback ladder:
//! configured path → public `/v1/assignment` → legacy `/api/assignment`
//! (on 404) → `/v1/models` auto-combo. Because the payload shape is not
//! fixed by a published contract, the parser accepts several plausible
//! field names and degrades to offline rather than guessing wrong.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::modes::ReasoningEffort;

pub const DEFAULT_HOST: &str = "127.0.0.1";
pub const DEFAULT_PORT: u16 = 20128;
/// Public assignment endpoint on the current Vibe Router. The `/api` alias
/// is admin-key guarded, so the zero-config default must be the public path.
pub const DEFAULT_PATH: &str = "/v1/assignment";
/// Admin-guarded alias kept as a fallback for older/gateway-only setups.
pub const LEGACY_ASSIGNMENT_PATH: &str = "/api/assignment";
pub const DEFAULT_TIMEOUT_MS: u64 = 400;
/// OpenAI-compatible chat endpoint used by live planners.
pub const DEFAULT_CHAT_PATH: &str = "/v1/chat/completions";
/// Chat completions are slow on free tiers; the assignment probe stays short.
pub const DEFAULT_CHAT_TIMEOUT_MS: u64 = 180_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RouterStatus {
    /// The gateway answered and we understood it.
    Live,
    /// The gateway is unreachable, unauthorized, or said to fall back.
    Offline,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RouterRole {
    pub mode: String,
    pub model: String,
    pub class: Option<String>,
    /// Recommended ticket size, e.g. "S" or "M".
    pub recommended_ticket_size: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RouterTelemetry {
    pub cost_micros: Option<u64>,
    pub latency_ms: Option<u64>,
    pub cache_hit: Option<bool>,
    /// Measured decode throughput reported by a Vibe Local node.
    pub tok_per_sec: Option<f32>,
    /// Inference backend reported by a Vibe Local node (`vulkan|cuda|cpu`).
    pub backend: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RouterAssignment {
    pub status: RouterStatus,
    pub source: String,
    pub roles: Vec<RouterRole>,
    pub recommended_ticket_sizes: BTreeMap<String, String>,
    /// Set when offline: why we gave up, for the doctor command.
    pub detail: Option<String>,
    #[serde(default)]
    pub telemetry: RouterTelemetry,
}

impl RouterAssignment {
    pub fn offline(detail: impl Into<String>) -> Self {
        Self {
            status: RouterStatus::Offline,
            source: "offline".to_string(),
            roles: Vec::new(),
            recommended_ticket_sizes: BTreeMap::new(),
            detail: Some(detail.into()),
            telemetry: RouterTelemetry::default(),
        }
    }

    pub fn is_live(&self) -> bool {
        self.status == RouterStatus::Live
    }

    pub fn model_names(&self) -> Vec<String> {
        self.roles.iter().map(|r| r.model.clone()).collect()
    }
}

/// Wire protocol a direct provider endpoint speaks. Custom providers in
/// the desktop carry one of these; it selects the request path, the auth
/// header shape, the payload shape and the response parser together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WireFormat {
    /// OpenAI chat-completions shape: `POST {base}/chat/completions`,
    /// `Authorization: Bearer <key>`.
    #[default]
    OpenAi,
    /// Anthropic Messages shape: `POST {base}/messages`, `x-api-key`
    /// header plus `anthropic-version`, native messages payload, and
    /// text extracted from the response content blocks.
    Anthropic,
}

/// The `anthropic-version` header value sent with every Messages request.
pub const ANTHROPIC_VERSION: &str = "2023-06-01";

/// The two headers an Anthropic Messages request carries beyond the base
/// set: the provider key as `x-api-key` (never as a Bearer token) and the
/// pinned API version.
pub fn anthropic_headers(api_key: &str) -> Vec<(String, String)> {
    vec![
        ("x-api-key".to_string(), api_key.to_string()),
        (
            "anthropic-version".to_string(),
            ANTHROPIC_VERSION.to_string(),
        ),
    ]
}

/// Outbound context-aware headers attached to Vibe-Link requests.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RequestContext {
    pub role: Option<String>,
    pub node_id: Option<u64>,
    pub profile: Option<String>,
    pub is_retry: bool,
    /// Requested reasoning effort; resolved per model before emission.
    pub reasoning_effort: ReasoningEffort,
}

impl RequestContext {
    pub fn headers(&self) -> Vec<(String, String)> {
        let mut h = Vec::new();
        if let Some(r) = &self.role {
            h.push(("X-Vibe-Role".to_string(), r.clone()));
        }
        if let Some(id) = self.node_id {
            h.push(("X-Vibe-Node-Id".to_string(), id.to_string()));
        }
        if let Some(p) = &self.profile {
            h.push(("X-Vibe-Profile".to_string(), p.clone()));
        }
        if self.is_retry {
            h.push(("X-Vibe-Retry".to_string(), "1".to_string()));
            h.push(("Cache-Control".to_string(), "no-cache".to_string()));
        }
        h
    }
}

/// Optional authorization for the gateway.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RouterAuth {
    /// Sent as `Authorization: Bearer <token>`.
    pub bearer: Option<String>,
    /// Sent as `X-API-Key: <key>`.
    pub api_key: Option<String>,
}

impl RouterAuth {
    /// Read credentials from the environment.
    ///
    /// `VIBE_ROUTER_TOKEN` and `VIBE_ROUTER_API_KEY` are checked first, then
    /// the common aliases, so no configuration is required when the gateway
    /// is unauthenticated on localhost.
    pub fn from_env() -> Self {
        Self::from_env_values(|key| std::env::var(key).ok())
    }

    fn from_env_values(get: impl Fn(&str) -> Option<String>) -> Self {
        let pick = |keys: &[&str]| -> Option<String> {
            keys.iter()
                .find_map(|key| get(key))
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
        };
        Self {
            bearer: pick(&[
                "VIBE_ROUTER_TOKEN",
                "VIBE_ROUTER_BEARER",
                "NINEROUTER_API_KEY",
            ]),
            api_key: pick(&["VIBE_ROUTER_API_KEY", "VIBE_ROUTER_KEY"]),
        }
    }

    /// Auto-handshake: check environment first, then optional legacy token files.
    pub fn discover(workspace_root: Option<&Path>) -> Self {
        Self::discover_with_env(workspace_root, |key| std::env::var(key).ok())
    }

    fn discover_with_env(
        workspace_root: Option<&Path>,
        get: impl Fn(&str) -> Option<String>,
    ) -> Self {
        let from_env = Self::from_env_values(get);
        if !from_env.is_empty() {
            return from_env;
        }

        let from_legacy = legacy_token_path(workspace_root)
            .and_then(|path| std::fs::read_to_string(path).ok())
            .map(|token| token.trim().to_string())
            .filter(|token| !token.is_empty())
            .map(|token| Self {
                bearer: Some(token),
                api_key: None,
            });
        from_legacy.unwrap_or(from_env)
    }

    pub fn is_empty(&self) -> bool {
        self.bearer.is_none() && self.api_key.is_none()
    }

    fn headers(&self) -> Vec<(String, String)> {
        let mut h = vec![
            ("Accept".to_string(), "application/json".to_string()),
            (
                "User-Agent".to_string(),
                "vibe-assembly/2.0 (va-core router client)".to_string(),
            ),
        ];
        if let Some(t) = &self.bearer {
            h.push(("Authorization".to_string(), format!("Bearer {t}")));
        }
        if let Some(k) = &self.api_key {
            h.push(("X-API-Key".to_string(), k.clone()));
        }
        h
    }
}

fn legacy_token_path(workspace_root: Option<&Path>) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(root) = workspace_root {
        candidates.push(root.join(".vibe_router_token"));
        candidates.push(root.join(".ai").join(".vibe_router_token"));
        candidates.push(root.join("portable_data").join(".vibe_router_token"));
    }
    if let Ok(userprofile) = std::env::var("USERPROFILE") {
        candidates.push(PathBuf::from(userprofile).join(".vibe_router_token"));
    }
    if let Ok(home) = std::env::var("HOME") {
        candidates.push(PathBuf::from(&home).join(".vibe_router_token"));
        candidates.push(
            PathBuf::from(&home)
                .join(".config")
                .join("vibe_router")
                .join("token"),
        );
    }
    candidates
        .into_iter()
        .filter(|path| path.is_file())
        .find(|path| {
            std::fs::read_to_string(path)
                .map(|token| !token.trim().is_empty())
                .unwrap_or(false)
        })
}

/// A single OpenAI-compatible chat message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

impl ChatMessage {
    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: "system".to_string(),
            content: content.into(),
        }
    }

    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: "user".to_string(),
            content: content.into(),
        }
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Self {
            role: "assistant".to_string(),
            content: content.into(),
        }
    }
}

/// Parsed result of a real chat completion.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChatCompletion {
    /// The assistant message content, verbatim.
    pub content: String,
    /// Model id echoed by the gateway, when present.
    pub model: Option<String>,
    /// `finish_reason` from the first choice, when present.
    pub finish_reason: Option<String>,
    /// Cost / latency / cache telemetry scraped from response headers.
    pub telemetry: RouterTelemetry,
    /// Raw decoded JSON body, kept for diagnostics and tolerant re-parsing.
    pub raw: serde_json::Value,
}

impl ChatCompletion {
    /// Extract `<think>...</think>` reasoning text, if the model emitted any.
    pub fn reasoning(&self) -> Option<String> {
        let lower = self.content.to_lowercase();
        let start = lower.find("<think>")? + "<think>".len();
        let end = lower[start..].find("</think>")? + start;
        Some(self.content[start..end].trim().to_string())
    }

    /// Content with any `<think>...</think>` blocks removed.
    pub fn content_without_reasoning(&self) -> String {
        strip_think_blocks(&self.content)
    }
}

/// Remove every `<think>...</think>` block from `text` (case-insensitive).
pub fn strip_think_blocks(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    loop {
        let lower = rest.to_lowercase();
        let Some(start) = lower.find("<think>") else {
            out.push_str(rest);
            break;
        };
        out.push_str(&rest[..start]);
        let after_open = start + "<think>".len();
        let Some(rel_end) = lower[after_open..].find("</think>") else {
            // Unclosed trace: drop the remainder rather than leak it.
            break;
        };
        rest = &rest[after_open + rel_end + "</think>".len()..];
    }
    out.trim().to_string()
}

/// Discover active host proxies or local VPN tunnel ports.
pub fn discover_host_proxies() -> Vec<String> {
    let mut proxies = Vec::new();

    for var in &[
        "HTTPS_PROXY",
        "HTTP_PROXY",
        "ALL_PROXY",
        "https_proxy",
        "http_proxy",
        "all_proxy",
    ] {
        if let Ok(val) = std::env::var(var) {
            let trimmed = val.trim();
            if !trimmed.is_empty() && !proxies.contains(&trimmed.to_string()) {
                proxies.push(trimmed.to_string());
            }
        }
    }

    for port in [10808, 10809, 7890, 2080] {
        let addr_str = format!("127.0.0.1:{port}");
        if let Ok(mut addrs) = addr_str.to_socket_addrs() {
            if let Some(addr) = addrs.next() {
                if TcpStream::connect_timeout(&addr, Duration::from_millis(40)).is_ok() {
                    proxies.push(format!("http://127.0.0.1:{port}"));
                }
            }
        }
    }

    proxies
}

/// Perform an HTTP/1.1 request and return `(status, headers, body)`.
///
/// Routing is intentionally dependency-free: the gateway is a local
/// OpenAI-compatible HTTP endpoint, so a raw `TcpStream` keeps the workspace
/// offline-buildable and avoids pulling a full HTTP client. Direct
/// `https://` provider endpoints are the one exception — they go through
/// the OS WinHTTP stack (see `http_request_ex` and `winhttp`).
#[allow(clippy::too_many_arguments)]
fn http_request(
    method: &str,
    host: &str,
    port: u16,
    path: &str,
    auth: &RouterAuth,
    ctx: &RequestContext,
    body: Option<&str>,
    timeout: Duration,
) -> Result<(u16, BTreeMap<String, String>, String), String> {
    http_request_ex(
        method,
        host,
        port,
        path,
        auth,
        ctx,
        &[],
        false,
        body,
        timeout,
    )
}

/// [`http_request`] plus the two extensions direct provider endpoints
/// need: `extra_headers` appended after the auth and context headers (the
/// Anthropic auth pair rides here), and `tls`, which routes the exchange
/// through the WinHTTP HTTPS transport (see `winhttp`) instead of the raw
/// TCP one. TLS failures surface as `Err` — fail closed, never a silent
/// downgrade to plain HTTP.
#[allow(clippy::too_many_arguments)]
fn http_request_ex(
    method: &str,
    host: &str,
    port: u16,
    path: &str,
    auth: &RouterAuth,
    ctx: &RequestContext,
    extra_headers: &[(String, String)],
    tls: bool,
    body: Option<&str>,
    timeout: Duration,
) -> Result<(u16, BTreeMap<String, String>, String), String> {
    let mut headers: Vec<(String, String)> = auth.headers();
    headers.extend(ctx.headers());
    headers.extend(extra_headers.iter().cloned());
    if tls {
        // The TCP path adds Content-Type while framing the request head;
        // the WinHTTP header block needs it spelled out.
        let mut tls_headers = headers;
        if body.is_some() {
            tls_headers.push(("Content-Type".to_string(), "application/json".to_string()));
        }
        let response = crate::winhttp::request(
            method,
            host,
            port,
            path,
            &tls_headers,
            body.unwrap_or(""),
            timeout.as_millis() as u64,
        )?;
        return Ok((response.status, response.headers, response.body));
    }
    let addr = format!("{host}:{port}")
        .to_socket_addrs()
        .map_err(|e| format!("resolve {host}:{port}: {e}"))?
        .next()
        .ok_or_else(|| format!("no address for {host}:{port}"))?;

    let mut stream =
        TcpStream::connect_timeout(&addr, timeout).map_err(|e| format!("connect: {e}"))?;
    stream
        .set_read_timeout(Some(timeout))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(timeout))
        .map_err(|e| e.to_string())?;

    let mut req = format!("{method} {path} HTTP/1.1\r\nHost: {host}:{port}\r\n");
    for (k, v) in &headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    if let Some(payload) = body {
        req.push_str("Content-Type: application/json\r\n");
        req.push_str(&format!("Content-Length: {}\r\n", payload.len()));
    }
    req.push_str("Connection: close\r\n\r\n");
    if let Some(payload) = body {
        req.push_str(payload);
    }
    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("write: {e}"))?;

    let mut buf = Vec::new();
    stream
        .read_to_end(&mut buf)
        .map_err(|e| format!("read: {e}"))?;
    let text = String::from_utf8_lossy(&buf).to_string();

    let (head, raw_body) = text
        .split_once("\r\n\r\n")
        .ok_or_else(|| "malformed HTTP response".to_string())?;
    let status = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|c| c.parse::<u16>().ok())
        .ok_or_else(|| "no status code".to_string())?;

    let mut headers = BTreeMap::new();
    for line in head.lines().skip(1) {
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_lowercase(), v.trim().to_string());
        }
    }

    let body_is_chunked = headers
        .get("transfer-encoding")
        .is_some_and(|v| v.to_ascii_lowercase().contains("chunked"));
    let decoded = if body_is_chunked {
        decode_chunked(raw_body)
    } else {
        raw_body.to_string()
    };

    Ok((status, headers, decoded))
}

#[allow(clippy::too_many_arguments)]
fn http_get(
    host: &str,
    port: u16,
    path: &str,
    auth: &RouterAuth,
    ctx: &RequestContext,
    timeout: Duration,
) -> Result<(u16, BTreeMap<String, String>, String), String> {
    http_request("GET", host, port, path, auth, ctx, None, timeout)
}

/// POST an OpenAI-compatible chat completion and parse content plus telemetry.
///
/// The request carries the full Vibe-Link header set (`X-Vibe-Role`,
/// `X-Vibe-Node-Id`, `X-Vibe-Profile`, `X-Vibe-Retry`), optional
/// `Authorization: Bearer` / `X-API-Key`, and a JSON body in the standard
/// `{"model", "messages", "temperature"}` shape used by OpenAI-compatible
/// routers (Vibe Router, 9router, LiteLLM, Ollama, OpenRouter proxies).
#[allow(clippy::too_many_arguments)]
pub fn chat_completion(
    host: &str,
    port: u16,
    path: &str,
    auth: &RouterAuth,
    ctx: &RequestContext,
    model: &str,
    messages: &[ChatMessage],
    temperature: f32,
    max_tokens: Option<u32>,
    timeout_ms: u64,
) -> Result<ChatCompletion, String> {
    chat_completion_impl(
        host,
        port,
        path,
        auth,
        ctx,
        model,
        messages,
        temperature,
        max_tokens,
        timeout_ms,
        false,
    )
}

/// [`chat_completion`] over HTTPS (WinHTTP) — the direct-endpoint path
/// for `https://` provider base URLs. TLS or certificate failures return
/// `Err`; there is no plain-HTTP fallback.
#[allow(clippy::too_many_arguments)]
pub fn chat_completion_tls(
    host: &str,
    port: u16,
    path: &str,
    auth: &RouterAuth,
    ctx: &RequestContext,
    model: &str,
    messages: &[ChatMessage],
    temperature: f32,
    max_tokens: Option<u32>,
    timeout_ms: u64,
) -> Result<ChatCompletion, String> {
    chat_completion_impl(
        host,
        port,
        path,
        auth,
        ctx,
        model,
        messages,
        temperature,
        max_tokens,
        timeout_ms,
        true,
    )
}

#[allow(clippy::too_many_arguments)]
fn chat_completion_impl(
    host: &str,
    port: u16,
    path: &str,
    auth: &RouterAuth,
    ctx: &RequestContext,
    model: &str,
    messages: &[ChatMessage],
    temperature: f32,
    max_tokens: Option<u32>,
    timeout_ms: u64,
    tls: bool,
) -> Result<ChatCompletion, String> {
    let mut payload = serde_json::json!({
        "model": model,
        "messages": messages,
        "temperature": temperature,
        "max_tokens": max_tokens,
        "stream": false,
    });
    // This client never sends tools, so `has_tools` is false; unsupported
    // models still coerce or omit the field rather than risk a 400.
    if let (Some(level), _) = ctx.reasoning_effort.resolve_for_model(model, false) {
        payload["reasoning_effort"] = serde_json::Value::String(level.to_string());
    }
    let body = serde_json::to_string(&payload).map_err(|e| format!("encode request: {e}"))?;

    let (status, headers, response_body) = http_request_ex(
        "POST",
        host,
        port,
        path,
        auth,
        ctx,
        &[],
        tls,
        Some(&body),
        Duration::from_millis(timeout_ms),
    )?;

    if status == 401 || status == 403 {
        return Err(if tls {
            format!("provider returned {status} - check the API key saved for this provider")
        } else {
            format!(
                "gateway returned {status} - set VIBE_ROUTER_TOKEN, VIBE_ROUTER_API_KEY, or place .vibe_router_token in the workspace"
            )
        });
    }
    if !(200..300).contains(&status) {
        return Err(format!(
            "chat completion failed with HTTP {status}: {}",
            response_body.trim()
        ));
    }

    parse_chat_completion(&response_body, &headers)
}

/// Build the Anthropic Messages payload. System-role messages move into
/// the top-level `system` field (the Messages API rejects a system entry
/// inside `messages`); the rest keep their roles verbatim. `max_tokens`
/// is required by the API, so an unset value defaults to 4096. There is
/// deliberately no `reasoning_effort`: the declared ladder is an
/// OpenAI-shape concept and Anthropic rejects unknown fields.
pub fn anthropic_payload(
    model: &str,
    messages: &[ChatMessage],
    temperature: f32,
    max_tokens: Option<u32>,
) -> serde_json::Value {
    let mut system_parts: Vec<&str> = Vec::new();
    let mut turns: Vec<serde_json::Value> = Vec::new();
    for message in messages {
        if message.role == "system" {
            if !message.content.is_empty() {
                system_parts.push(message.content.as_str());
            }
        } else {
            turns.push(serde_json::json!({
                "role": message.role,
                "content": message.content,
            }));
        }
    }
    let mut payload = serde_json::json!({
        "model": model,
        "messages": turns,
        "max_tokens": max_tokens.unwrap_or(4096),
        "temperature": temperature,
    });
    if !system_parts.is_empty() {
        payload["system"] = serde_json::Value::String(system_parts.join("\n\n"));
    }
    payload
}

/// Parse an Anthropic Messages response: the assistant text is the
/// concatenation of every `type == "text"` content block (other block
/// kinds, e.g. tool use, carry no user-visible text here), and
/// `stop_reason` maps onto `finish_reason`.
pub fn parse_anthropic_completion(
    body: &str,
    headers: &BTreeMap<String, String>,
) -> Result<ChatCompletion, String> {
    let value: serde_json::Value =
        serde_json::from_str(body).map_err(|e| format!("parse response: {e}"))?;
    let mut content = String::new();
    if let Some(blocks) = value.get("content").and_then(|c| c.as_array()) {
        for block in blocks {
            if block.get("type").and_then(|t| t.as_str()) == Some("text") {
                if let Some(text) = block.get("text").and_then(|t| t.as_str()) {
                    content.push_str(text);
                }
            }
        }
    }
    Ok(ChatCompletion {
        content,
        model: value
            .get("model")
            .and_then(|m| m.as_str())
            .map(str::to_string),
        finish_reason: value
            .get("stop_reason")
            .and_then(|s| s.as_str())
            .map(str::to_string),
        telemetry: extract_telemetry(headers),
        raw: value,
    })
}

/// POST an Anthropic Messages completion to a direct provider endpoint
/// (`{base}/messages`). Auth is the `x-api-key` + `anthropic-version`
/// header pair — no Bearer token is sent. `tls` selects the WinHTTP
/// HTTPS transport exactly as in [`chat_completion_tls`].
#[allow(clippy::too_many_arguments)]
pub fn anthropic_chat_completion(
    host: &str,
    port: u16,
    path: &str,
    tls: bool,
    api_key: &str,
    ctx: &RequestContext,
    model: &str,
    messages: &[ChatMessage],
    temperature: f32,
    max_tokens: Option<u32>,
    timeout_ms: u64,
) -> Result<ChatCompletion, String> {
    let payload = anthropic_payload(model, messages, temperature, max_tokens);
    let body = serde_json::to_string(&payload).map_err(|e| format!("encode request: {e}"))?;
    // An empty auth keeps RouterAuth from adding a Bearer or X-API-Key
    // header of its own; the Anthropic pair rides as extra headers.
    let auth = RouterAuth::default();
    let (status, headers, response_body) = http_request_ex(
        "POST",
        host,
        port,
        path,
        &auth,
        ctx,
        &anthropic_headers(api_key),
        tls,
        Some(&body),
        Duration::from_millis(timeout_ms),
    )?;

    if status == 401 || status == 403 {
        return Err(format!(
            "provider returned {status} - check the API key saved for this provider"
        ));
    }
    if !(200..300).contains(&status) {
        return Err(format!(
            "anthropic completion failed with HTTP {status}: {}",
            response_body.trim()
        ));
    }

    parse_anthropic_completion(&response_body, &headers)
}

/// Parse an OpenAI-compatible chat completion body plus telemetry headers.
pub fn parse_chat_completion(
    body: &str,
    headers: &BTreeMap<String, String>,
) -> Result<ChatCompletion, String> {
    let json: serde_json::Value =
        serde_json::from_str(body.trim()).map_err(|e| format!("invalid JSON: {e}"))?;

    let choice = json
        .get("choices")
        .and_then(|v| v.as_array())
        .and_then(|v| v.first());

    // Tolerate both the OpenAI chat shape and the legacy completions shape.
    let content = choice
        .and_then(|c| {
            c.get("message")
                .and_then(|m| m.get("content"))
                .or_else(|| c.get("text"))
        })
        .or_else(|| json.get("content"))
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .ok_or_else(|| "chat completion contained no assistant content".to_string())?;

    let finish_reason = choice
        .and_then(|c| c.get("finish_reason"))
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let model = json
        .get("model")
        .and_then(|v| v.as_str())
        .map(str::to_string);

    Ok(ChatCompletion {
        content,
        model,
        finish_reason,
        telemetry: extract_telemetry(headers),
        raw: json,
    })
}

/// Decode chunked transfer encoding, which the Next.js gateway uses.
fn decode_chunked(body: &str) -> String {
    let mut out = String::new();
    let mut rest = body;
    while let Some((size_line, tail)) = rest.split_once("\r\n") {
        let size = usize::from_str_radix(size_line.trim().split(';').next().unwrap_or("0"), 16)
            .unwrap_or(0);
        if size == 0 || tail.len() < size {
            break;
        }
        out.push_str(&tail[..size]);
        rest = tail[size..].trim_start_matches("\r\n");
    }
    out
}

/// Pull a string field, tolerating several plausible spellings.
fn pick<'a>(v: &'a serde_json::Value, keys: &[&str]) -> Option<&'a str> {
    for k in keys {
        if let Some(s) = v.get(*k).and_then(|x| x.as_str()) {
            return Some(s);
        }
    }
    None
}

/// Canonical planner-mode name. The docs mode was renamed from `hermes`
/// to `agent`; gateway payloads that still use the old name are
/// normalized to the new one on ingest.
fn canonical_mode(mode: &str) -> String {
    let m = mode.to_lowercase();
    if m == "hermes" {
        "agent".to_string()
    } else {
        m
    }
}

/// Interpret the assignment payload. Accepts `roles`, `assignments`, or a
/// top-level map of mode → model.
pub fn parse_assignment(body: &str) -> Result<RouterAssignment, String> {
    let raw = body.trim();
    if raw.is_empty() {
        return Err("empty body".to_string());
    }
    // Tolerate a JSONL or stray-wrapped response by taking the outermost
    // object we can find.
    let json: serde_json::Value =
        serde_json::from_str(raw).map_err(|e| format!("invalid JSON: {e}"))?;

    if let Some(flag) = json
        .get("offline_fallback_recommended")
        .and_then(|v| v.as_bool())
    {
        if flag {
            return Err("router advised offline fallback".to_string());
        }
    }

    let container = json
        .get("roles")
        .or_else(|| json.get("assignments"))
        .unwrap_or(&json);

    let map = container
        .as_object()
        .ok_or_else(|| "no role map in assignment payload".to_string())?;

    let mut sizes: BTreeMap<String, String> = BTreeMap::new();
    if let Some(obj) = json
        .get("recommended_ticket_sizes")
        .or_else(|| json.get("ticket_sizes"))
        .and_then(|v| v.as_object())
    {
        for (k, v) in obj {
            if let Some(s) = v.as_str() {
                sizes.insert(canonical_mode(k), s.to_string());
            }
        }
    } else if let Some(one) = pick(&json, &["ticket_size", "recommended_ticket_size"]) {
        for m in ["boss", "code", "debug", "judge", "agent", "chat"] {
            sizes.insert(m.to_string(), one.to_string());
        }
    }

    let mut roles = Vec::new();
    for (mode, value) in map {
        // A container node, not a role entry.
        if mode.eq_ignore_ascii_case("version")
            || mode.eq_ignore_ascii_case("offline_fallback_recommended")
            || mode.eq_ignore_ascii_case("recommended_ticket_sizes")
        {
            continue;
        }
        let norm_mode = canonical_mode(mode);
        if !["boss", "code", "debug", "judge", "agent", "chat"].contains(&norm_mode.as_str()) {
            continue;
        }

        let (model, class) = match value {
            serde_json::Value::String(s) => (s.clone(), None),
            serde_json::Value::Object(o) => {
                let m = o
                    .get("model")
                    .or_else(|| o.get("name"))
                    .or_else(|| o.get("id"))
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| format!("role {norm_mode} has no model"))?
                    .to_string();
                let c = o.get("class").and_then(|v| v.as_str()).map(String::from);
                (m, c)
            }
            _ => continue,
        };
        let size = sizes.get(&norm_mode).cloned();
        roles.push(RouterRole {
            mode: norm_mode,
            model,
            class,
            recommended_ticket_size: size,
        });
    }

    if roles.is_empty() {
        return Err("assignment payload contained no roles".to_string());
    }
    roles.sort_by(|a, b| a.mode.cmp(&b.mode));

    Ok(RouterAssignment {
        status: RouterStatus::Live,
        source: "Vibe Router".to_string(),
        roles,
        recommended_ticket_sizes: sizes,
        detail: None,
        telemetry: RouterTelemetry::default(),
    })
}

fn extract_telemetry(headers: &BTreeMap<String, String>) -> RouterTelemetry {
    let pick_u64 = |keys: &[&str]| -> Option<u64> {
        keys.iter()
            .find_map(|k| headers.get(*k).and_then(|v| v.parse::<u64>().ok()))
    };
    let cost_micros = pick_u64(&[
        "x-vibe-router-cost-micros",
        "x-vr-cost-micros",
        "x-vibe-cost-micros",
    ]);
    let latency_ms = pick_u64(&[
        "x-vibe-router-latency-ms",
        "x-vr-latency-ms",
        "x-vibe-latency-ms",
    ]);
    let cache_hit = headers
        .get("x-vr-cache")
        .or_else(|| headers.get("x-vibe-cache"))
        .map(|v| v.eq_ignore_ascii_case("hit"));
    let tok_per_sec = headers
        .get("x-vibe-local-tok-per-sec")
        .and_then(|v| v.parse::<f32>().ok())
        .filter(|v| v.is_finite() && *v >= 0.0);
    let backend = headers
        .get("x-vibe-local-backend")
        .and_then(|v| crate::local_node::normalize_backend(v));
    RouterTelemetry {
        cost_micros,
        latency_ms,
        cache_hit,
        tok_per_sec,
        backend,
    }
}

/// One model entry from the gateway's /v1/models, with the Router's
/// optional capability annotations preserved. `effort_levels` is `None`
/// when the Router omits the key (capability unknown) and `Some` with no
/// entries when the Router states the model takes NO explicit effort;
/// `members` carries a combo's member model ids when the Router lists them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GatewayModel {
    pub id: String,
    pub effort_levels: Option<Vec<String>>,
    pub members: Option<Vec<String>>,
}

fn gateway_model(item: &serde_json::Value, id: String) -> GatewayModel {
    // A present-but-non-array annotation is malformed; treat it as omitted
    // (unknown) rather than as an empty capability statement.
    let strings = |key: &str| {
        item.get(key).and_then(|v| v.as_array()).map(|entries| {
            entries
                .iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect::<Vec<_>>()
        })
    };
    GatewayModel {
        id,
        effort_levels: strings("effort_levels"),
        members: strings("models"),
    }
}

/// Parse OpenAI-compatible /v1/models response body, keeping the Router's
/// per-model capability annotations (`effort_levels`, combo `models`).
pub fn parse_v1_models_detailed(body: &str) -> Result<Vec<GatewayModel>, String> {
    let raw = body.trim();
    if raw.is_empty() {
        return Err("empty body in /v1/models".to_string());
    }
    let json: serde_json::Value =
        serde_json::from_str(raw).map_err(|e| format!("invalid JSON in /v1/models: {e}"))?;
    let mut models = Vec::new();

    if let Some(data) = json.get("data").and_then(|v| v.as_array()) {
        for item in data {
            if let Some(id) = item.get("id").and_then(|v| v.as_str()) {
                models.push(gateway_model(item, id.to_string()));
            }
        }
    } else if let Some(entries) = json.get("models").and_then(|v| v.as_array()) {
        for item in entries {
            if let Some(id) = item.as_str() {
                models.push(GatewayModel {
                    id: id.to_string(),
                    effort_levels: None,
                    members: None,
                });
            } else if let Some(name) = item.get("name").and_then(|v| v.as_str()) {
                models.push(gateway_model(item, name.to_string()));
            }
        }
    }

    if models.is_empty() {
        return Err("no models found in /v1/models response".to_string());
    }

    Ok(models)
}

/// Parse OpenAI-compatible /v1/models response body into bare model ids.
pub fn parse_v1_models(body: &str) -> Result<Vec<String>, String> {
    Ok(parse_v1_models_detailed(body)?
        .into_iter()
        .map(|model| model.id)
        .collect())
}

/// Construct a live RouterAssignment covering all 6 roles from a model list using knowledge auto-combo.
pub fn assignment_from_models(models: &[String], source: &str) -> RouterAssignment {
    let assignments = crate::knowledge::auto_combo(models, 0.5);
    let mut roles = Vec::new();
    let mut sizes = BTreeMap::new();

    for a in assignments {
        let mode = a.role.as_str().to_string();
        roles.push(RouterRole {
            mode: mode.clone(),
            model: a.model,
            class: Some(a.role.as_str().to_string()),
            recommended_ticket_size: Some("M".to_string()),
        });
        sizes.insert(mode, "M".to_string());
    }

    roles.sort_by(|a, b| a.mode.cmp(&b.mode));

    RouterAssignment {
        status: RouterStatus::Live,
        source: source.to_string(),
        roles,
        recommended_ticket_sizes: sizes,
        detail: None,
        telemetry: RouterTelemetry::default(),
    }
}

/// Query the gateway with contextual Vibe-Link headers, falling back to /v1/models on 404.
pub fn fetch_assignment_with_context(
    host: &str,
    port: u16,
    path: &str,
    auth: &RouterAuth,
    ctx: &RequestContext,
    timeout_ms: u64,
) -> RouterAssignment {
    let timeout = Duration::from_millis(timeout_ms);
    let (status, headers, body) = match http_get(host, port, path, auth, ctx, timeout) {
        Ok(v) => v,
        Err(e) => {
            let proxies = discover_host_proxies();
            let proxy_note = if !proxies.is_empty() {
                format!(" (detected active host proxy: {})", proxies[0])
            } else {
                String::new()
            };
            return RouterAssignment::offline(format!("gateway unreachable: {e}{proxy_note}"));
        }
    };

    let telemetry = extract_telemetry(&headers);

    // The current gateway guards `/api/*` with an admin key but serves the
    // same assignment publicly at `/v1/assignment`. Fall back to the public
    // path before declaring offline, and to the legacy alias on 404.
    let try_alternate = |alt_path: &str| -> Option<RouterAssignment> {
        if alt_path == path {
            return None;
        }
        let (s, h, b) = http_get(host, port, alt_path, auth, ctx, timeout).ok()?;
        if !(200..300).contains(&s) {
            return None;
        }
        let mut a = parse_assignment(&b).ok()?;
        a.telemetry = extract_telemetry(&h);
        Some(a)
    };

    if status == 401 || status == 403 {
        if let Some(a) = try_alternate(DEFAULT_PATH) {
            return a;
        }
        return RouterAssignment::offline(format!(
            "gateway returned {status} - set VIBE_ROUTER_TOKEN, VIBE_ROUTER_API_KEY, or place .vibe_router_token in workspace"
        ));
    }

    // 404 Fallback: public assignment, legacy alias, then universal
    // OpenAI-compatible gateway (9router, LiteLLM, Ollama, OpenRouter).
    if status == 404 {
        if let Some(a) =
            try_alternate(DEFAULT_PATH).or_else(|| try_alternate(LEGACY_ASSIGNMENT_PATH))
        {
            return a;
        }
        if let Ok((m_status, m_headers, m_body)) =
            http_get(host, port, "/v1/models", auth, ctx, timeout)
        {
            if (200..300).contains(&m_status) {
                if let Ok(models) = parse_v1_models(&m_body) {
                    let mut assignment =
                        assignment_from_models(&models, "Universal Gateway (/v1/models fallback)");
                    assignment.telemetry = extract_telemetry(&m_headers);
                    return assignment;
                }
            }
        }
        return RouterAssignment::offline(format!(
            "gateway returned HTTP 404 for {path} and /v1/models fallback failed"
        ));
    }

    if !(200..300).contains(&status) {
        return RouterAssignment::offline(format!("gateway returned HTTP {status}"));
    }

    match parse_assignment(&body) {
        Ok(mut a) => {
            a.telemetry = telemetry;
            a
        }
        Err(e) => RouterAssignment::offline(format!("unusable assignment payload: {e}")),
    }
}

/// Query the gateway, falling back to offline on any failure.
pub fn fetch_assignment(
    host: &str,
    port: u16,
    path: &str,
    auth: &RouterAuth,
    timeout_ms: u64,
) -> RouterAssignment {
    fetch_assignment_with_context(
        host,
        port,
        path,
        auth,
        &RequestContext::default(),
        timeout_ms,
    )
}

/// Query using the defaults, reading credentials via auto-handshake.
pub fn fetch_default() -> RouterAssignment {
    let host = std::env::var("VIBE_ROUTER_HOST").unwrap_or_else(|_| DEFAULT_HOST.to_string());
    let port = std::env::var("VIBE_ROUTER_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(DEFAULT_PORT);
    let path = std::env::var("VIBE_ROUTER_PATH").unwrap_or_else(|_| DEFAULT_PATH.to_string());
    fetch_assignment(
        &host,
        port,
        &path,
        &RouterAuth::discover(None),
        DEFAULT_TIMEOUT_MS,
    )
}

/// Resolve router connection settings from the environment.
pub fn router_endpoint() -> (String, u16, String) {
    let host = std::env::var("VIBE_ROUTER_HOST").unwrap_or_else(|_| DEFAULT_HOST.to_string());
    let port = std::env::var("VIBE_ROUTER_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(DEFAULT_PORT);
    let path =
        std::env::var("VIBE_ROUTER_CHAT_PATH").unwrap_or_else(|_| DEFAULT_CHAT_PATH.to_string());
    (host, port, path)
}

fn fetch_v1_models_body(timeout_ms: u64) -> Result<String, String> {
    let (host, port, _) = router_endpoint();
    let timeout = Duration::from_millis(timeout_ms);
    let (status, _headers, body) = http_get(
        &host,
        port,
        "/v1/models",
        &RouterAuth::discover(None),
        &RequestContext::default(),
        timeout,
    )?;
    if !(200..300).contains(&status) {
        return Err(format!("/v1/models returned HTTP {status}"));
    }
    Ok(body)
}

/// Fetch the model catalogue from the configured gateway (`GET /v1/models`).
///
/// Router combos are exposed by the gateway with a `va_` name prefix; the
/// caller decides how to present them. A short timeout keeps a cold launch
/// responsive when no gateway is running.
pub fn fetch_v1_models_default(timeout_ms: u64) -> Result<Vec<String>, String> {
    parse_v1_models(&fetch_v1_models_body(timeout_ms)?)
}

/// Fetch the model catalogue with the Router's capability annotations
/// (`effort_levels`, combo `models`) preserved; see `GatewayModel`.
pub fn fetch_v1_models_detailed_default(timeout_ms: u64) -> Result<Vec<GatewayModel>, String> {
    parse_v1_models_detailed(&fetch_v1_models_body(timeout_ms)?)
}

/// Parse an OpenAI-style provider base URL into (host, port, path prefix,
/// tls) — the same contract the desktop's direct chat path uses: http
/// defaults to port 80 over the raw transport, https to 443 over WinHTTP,
/// the path prefix (e.g. `/v1`) is preserved for the caller to append a
/// route to, and anything malformed fails closed to `None`.
pub fn parse_provider_base_url(base_url: &str) -> Option<(String, u16, String, bool)> {
    let trimmed = base_url.trim();
    let (rest, tls) = if let Some(rest) = trimmed.strip_prefix("https://") {
        (rest, true)
    } else {
        (trimmed.strip_prefix("http://")?, false)
    };
    let rest = rest.trim_end_matches('/');
    let (authority, prefix) = match rest.split_once('/') {
        Some((authority, path)) => (authority, format!("/{path}")),
        None => (rest, String::new()),
    };
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) => (host, port.parse::<u16>().ok()?),
        None => (authority, if tls { 443 } else { 80 }),
    };
    if host.is_empty() || port == 0 {
        return None;
    }
    Some((host.to_string(), port, prefix, tls))
}

/// Fetch the model catalogue of an arbitrary OpenAI-compatible provider
/// (`GET {base}/models`) — the discovery call behind the desktop's Add
/// Provider form, used for local servers (LM Studio, Ollama, Unsloth
/// Studio, a Vibe Local node) and keyed cloud endpoints alike. The
/// provider's key travels as `Authorization: Bearer` via `auth`; the
/// Router's capability annotations are preserved when the endpoint
/// returns them. Any failure (unreachable, non-2xx, unparsable body,
/// https on a build without the WinHTTP transport) is an `Err` — the
/// caller degrades to the manually typed model id.
pub fn fetch_provider_models(
    base_url: &str,
    auth: &RouterAuth,
    timeout_ms: u64,
) -> Result<Vec<GatewayModel>, String> {
    let (host, port, prefix, tls) = parse_provider_base_url(base_url)
        .ok_or_else(|| format!("malformed provider base URL: {base_url}"))?;
    let path = format!("{prefix}/models");
    let body = if tls {
        let response =
            crate::winhttp::request("GET", &host, port, &path, &auth.headers(), "", timeout_ms)?;
        if !(200..300).contains(&response.status) {
            return Err(format!("/models returned HTTP {}", response.status));
        }
        response.body
    } else {
        let (status, _headers, body) = http_get(
            &host,
            port,
            &path,
            auth,
            &RequestContext::default(),
            Duration::from_millis(timeout_ms),
        )?;
        if !(200..300).contains(&status) {
            return Err(format!("/models returned HTTP {status}"));
        }
        body
    };
    parse_v1_models_detailed(&body)
}

/// Chat completion against the configured default gateway.
pub fn chat_completion_default(
    ctx: &RequestContext,
    model: &str,
    messages: &[ChatMessage],
    temperature: f32,
    max_tokens: Option<u32>,
) -> Result<ChatCompletion, String> {
    let (host, port, path) = router_endpoint();
    chat_completion(
        &host,
        port,
        &path,
        &RouterAuth::discover(None),
        ctx,
        model,
        messages,
        temperature,
        max_tokens,
        DEFAULT_CHAT_TIMEOUT_MS,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anthropic_headers_carry_the_key_and_pinned_version() {
        let headers = anthropic_headers("sk-ant-test");
        assert_eq!(
            headers,
            vec![
                ("x-api-key".to_string(), "sk-ant-test".to_string()),
                ("anthropic-version".to_string(), "2023-06-01".to_string()),
            ]
        );
        // The Anthropic key never rides as a Bearer token.
        assert!(headers
            .iter()
            .all(|(name, _)| name != "Authorization" && name != "X-API-Key"));
    }

    #[test]
    fn anthropic_payload_moves_system_turns_out_of_messages() {
        let messages = vec![
            ChatMessage::system("Be terse."),
            ChatMessage::user("Hello"),
            ChatMessage::system("Also be kind."),
            ChatMessage::assistant("Hi there."),
        ];
        let payload = anthropic_payload("claude-sonnet-4-5", &messages, 0.7, None);
        assert_eq!(payload["model"], "claude-sonnet-4-5");
        // max_tokens is required by the Messages API: default fills in.
        assert_eq!(payload["max_tokens"], 4096);
        assert_eq!(payload["system"], "Be terse.\n\nAlso be kind.");
        let turns = payload["messages"].as_array().unwrap();
        assert_eq!(turns.len(), 2);
        assert_eq!(turns[0]["role"], "user");
        assert_eq!(turns[0]["content"], "Hello");
        assert_eq!(turns[1]["role"], "assistant");
        // The OpenAI-shape effort field is never sent to Anthropic.
        assert!(payload.get("reasoning_effort").is_none());

        let explicit = anthropic_payload("claude-sonnet-4-5", &messages, 0.7, Some(512));
        assert_eq!(explicit["max_tokens"], 512);

        let no_system = anthropic_payload("m", &[ChatMessage::user("hi")], 0.0, None);
        assert!(no_system.get("system").is_none());
    }

    #[test]
    fn anthropic_response_text_comes_from_text_blocks() {
        let body = r#"{
            "id": "msg_123",
            "type": "message",
            "role": "assistant",
            "model": "claude-sonnet-4-5",
            "content": [
                {"type": "text", "text": "Hello "},
                {"type": "tool_use", "id": "t1", "name": "noop", "input": {}},
                {"type": "text", "text": "world"}
            ],
            "stop_reason": "end_turn"
        }"#;
        let parsed = parse_anthropic_completion(body, &BTreeMap::new()).unwrap();
        assert_eq!(parsed.content, "Hello world");
        assert_eq!(parsed.model.as_deref(), Some("claude-sonnet-4-5"));
        assert_eq!(parsed.finish_reason.as_deref(), Some("end_turn"));

        let empty = parse_anthropic_completion(
            r#"{"content": [], "stop_reason": "max_tokens"}"#,
            &BTreeMap::new(),
        )
        .unwrap();
        assert_eq!(empty.content, "");
        assert_eq!(empty.finish_reason.as_deref(), Some("max_tokens"));
        assert!(parse_anthropic_completion("not json", &BTreeMap::new()).is_err());
    }

    #[test]
    fn parses_object_form_roles() {
        let body = r#"{"offline_fallback_recommended":false,
            "roles":{"boss":{"model":"claude-opus","class":"flagship"},
                     "code":{"model":"qwen3-coder","class":"coder"}},
            "recommended_ticket_sizes":{"boss":"S","code":"M"}}"#;
        let a = parse_assignment(body).unwrap();
        assert!(a.is_live());
        assert_eq!(a.roles.len(), 2);
        let boss = a.roles.iter().find(|r| r.mode == "boss").unwrap();
        assert_eq!(boss.model, "claude-opus");
        assert_eq!(boss.recommended_ticket_size.as_deref(), Some("S"));
        let code = a.roles.iter().find(|r| r.mode == "code").unwrap();
        assert_eq!(code.recommended_ticket_size.as_deref(), Some("M"));
    }

    #[test]
    fn legacy_hermes_mode_normalizes_to_agent() {
        // The docs mode was renamed Hermes → Agent; gateways that still
        // answer with the old name must land on the canonical one.
        let body = r#"{"roles":{"hermes":{"model":"gemini-2.0-flash","class":"workhorse"}},
            "recommended_ticket_sizes":{"hermes":"S"}}"#;
        let a = parse_assignment(body).unwrap();
        assert_eq!(a.roles.len(), 1);
        assert_eq!(a.roles[0].mode, "agent");
        assert_eq!(
            a.roles[0].recommended_ticket_size.as_deref(),
            Some("S"),
            "ticket size keyed by the legacy name must follow the rename"
        );
    }

    #[test]
    fn parses_string_form_roles() {
        let body = r#"{"assignments":{"boss":"claude-opus","code":"qwen3-coder"}}"#;
        let a = parse_assignment(body).unwrap();
        assert_eq!(a.roles.len(), 2);
        assert!(a.roles.iter().all(|r| !r.model.is_empty()));
    }

    #[test]
    fn accepts_a_uniform_ticket_size() {
        let body = r#"{"roles":{"code":"m"},"ticket_size":"M"}"#;
        let a = parse_assignment(body).unwrap();
        assert_eq!(
            a.recommended_ticket_sizes.get("code").map(String::as_str),
            Some("M")
        );
    }

    #[test]
    fn honors_router_advised_offline_fallback() {
        let body = r#"{"offline_fallback_recommended":true,"roles":{}}"#;
        let err = parse_assignment(body).unwrap_err();
        assert!(err.contains("offline"), "got: {err}");
    }

    #[test]
    fn rejects_payloads_with_no_usable_roles() {
        assert!(parse_assignment("{}").is_err());
        assert!(parse_assignment("not json").is_err());
        assert!(parse_assignment("").is_err());
        // Roles present but none we recognise as a mode.
        assert!(parse_assignment(r#"{"roles":{"zzz":{"model":"x"}}}"#).is_err());
    }

    #[test]
    fn ignores_control_keys_when_counting_roles() {
        let body = r#"{"version":2,"offline_fallback_recommended":false,
            "recommended_ticket_sizes":{"code":"S"},"roles":{"code":"m"}}"#;
        let a = parse_assignment(body).unwrap();
        assert_eq!(a.roles.len(), 1);
    }

    #[test]
    fn unauthorized_reports_how_to_authenticate() {
        let a = fetch_assignment("127.0.0.1", 1, DEFAULT_PATH, &RouterAuth::default(), 150);
        assert!(!a.is_live());
        let detail = a.detail.unwrap_or_default();
        assert!(
            detail.contains("VIBE_ROUTER_TOKEN") || detail.contains("unreachable"),
            "must explain either the missing token or the failure: {detail}"
        );
    }

    #[test]
    fn chunked_decoding_reassembles_the_body() {
        let raw = "{\"roles\":{\"code\":\"m\"}}";
        let enc = format!("{:x}\r\n{}\r\n0\r\n\r\n", raw.len(), raw);
        assert_eq!(decode_chunked(&enc), raw);
    }

    #[test]
    fn parses_v1_models_and_populates_all_roles() {
        let body = r#"{
            "data": [
                {"id": "claude-3-5-sonnet-20241022"},
                {"id": "deepseek-coder-v2"},
                {"id": "gpt-4o-mini"},
                {"id": "gemini-1.5-pro"}
            ]
        }"#;
        let models = parse_v1_models(body).unwrap();
        assert_eq!(models.len(), 4);
        let a = assignment_from_models(&models, "test gateway");
        assert!(a.is_live());
        assert_eq!(a.roles.len(), 6, "all 6 roles must be assigned");
        let roles: Vec<&str> = a.roles.iter().map(|r| r.mode.as_str()).collect();
        assert!(roles.contains(&"boss"));
        assert!(roles.contains(&"code"));
        assert!(roles.contains(&"debug"));
        assert!(roles.contains(&"judge"));
        assert!(roles.contains(&"chat"));
        assert!(roles.contains(&"agent"));
    }

    #[test]
    fn detailed_models_parse_keeps_router_capability_annotations() {
        let body = r#"{
            "data": [
                {"id": "gpt-5.5", "effort_levels": ["minimal", "low", "medium", "high", "xhigh"]},
                {"id": "claude-haiku-4.5", "effort_levels": []},
                {"id": "mystery-model"},
                {"id": "va_auto-combo", "models": ["gpt-5.5", "claude-haiku-4.5"]}
            ]
        }"#;
        let models = parse_v1_models_detailed(body).unwrap();
        assert_eq!(models.len(), 4);
        assert_eq!(
            models[0].effort_levels,
            Some(vec![
                "minimal".to_string(),
                "low".to_string(),
                "medium".to_string(),
                "high".to_string(),
                "xhigh".to_string()
            ])
        );
        // An empty array is a statement (no explicit effort), not unknown.
        assert_eq!(models[1].effort_levels, Some(Vec::new()));
        // An omitted key stays unknown.
        assert_eq!(models[2].effort_levels, None);
        assert_eq!(models[2].members, None);
        assert_eq!(
            models[3].members,
            Some(vec!["gpt-5.5".to_string(), "claude-haiku-4.5".to_string()])
        );
        // The flat API still returns the same ids in the same order.
        assert_eq!(
            parse_v1_models(body).unwrap(),
            vec![
                "gpt-5.5",
                "claude-haiku-4.5",
                "mystery-model",
                "va_auto-combo"
            ]
        );
    }

    #[test]
    fn detailed_models_parse_tolerates_legacy_shapes() {
        // The bare-string fallback shape carries no annotations.
        let models =
            parse_v1_models_detailed(r#"{"models": ["a-model", {"name": "b-model"}]}"#).unwrap();
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].effort_levels, None);
        assert_eq!(models[1].id, "b-model");
        // A malformed (non-array) annotation reads as unknown, not empty.
        let models = parse_v1_models_detailed(
            r#"{"data": [{"id": "x", "effort_levels": "high", "models": "y"}]}"#,
        )
        .unwrap();
        assert_eq!(models[0].effort_levels, None);
        assert_eq!(models[0].members, None);
        // Non-string entries inside an annotation array are dropped.
        let models = parse_v1_models_detailed(
            r#"{"data": [{"id": "x", "effort_levels": ["low", 3, "high"]}]}"#,
        )
        .unwrap();
        assert_eq!(
            models[0].effort_levels,
            Some(vec!["low".to_string(), "high".to_string()])
        );
        assert!(parse_v1_models_detailed("").is_err());
        assert!(parse_v1_models_detailed(r#"{"data": []}"#).is_err());
    }

    #[test]
    fn provider_base_url_parsing_fails_closed() {
        assert_eq!(
            parse_provider_base_url("http://localhost:1234/v1"),
            Some(("localhost".to_string(), 1234, "/v1".to_string(), false))
        );
        assert_eq!(
            parse_provider_base_url("http://127.0.0.1:20129/v1"),
            Some(("127.0.0.1".to_string(), 20129, "/v1".to_string(), false))
        );
        assert_eq!(
            parse_provider_base_url("http://example.com"),
            Some(("example.com".to_string(), 80, String::new(), false))
        );
        assert_eq!(
            parse_provider_base_url("http://localhost:11434/v1/"),
            Some(("localhost".to_string(), 11434, "/v1".to_string(), false))
        );
        assert_eq!(
            parse_provider_base_url("https://api.openai.com/v1"),
            Some(("api.openai.com".to_string(), 443, "/v1".to_string(), true))
        );
        assert_eq!(
            parse_provider_base_url("https://api.anthropic.com:8443/v1/"),
            Some((
                "api.anthropic.com".to_string(),
                8443,
                "/v1".to_string(),
                true
            ))
        );
        assert_eq!(parse_provider_base_url("http://host:0/v1"), None);
        assert_eq!(parse_provider_base_url("https://host:0/v1"), None);
        assert_eq!(parse_provider_base_url("http://:1234/v1"), None);
        assert_eq!(parse_provider_base_url("ftp://example.com/v1"), None);
        assert_eq!(parse_provider_base_url("garbage"), None);
        assert_eq!(parse_provider_base_url(""), None);
    }

    #[test]
    fn provider_models_fetch_of_a_closed_port_errors() {
        // Port 1 (tcpmux) never serves a catalogue; discovery must surface
        // an Err the desktop can degrade on, never a panic or empty list.
        let fetched = fetch_provider_models("http://127.0.0.1:1/v1", &RouterAuth::default(), 300);
        assert!(fetched.is_err());
        assert!(fetch_provider_models("not a url", &RouterAuth::default(), 300).is_err());
    }

    #[test]
    fn context_headers_emission() {
        let ctx = RequestContext {
            role: Some("code".into()),
            node_id: Some(42),
            profile: Some("portable".into()),
            is_retry: true,
            reasoning_effort: ReasoningEffort::Auto,
        };
        let headers = ctx.headers();
        assert!(headers.contains(&("X-Vibe-Role".into(), "code".into())));
        assert!(headers.contains(&("X-Vibe-Node-Id".into(), "42".into())));
        assert!(headers.contains(&("X-Vibe-Profile".into(), "portable".into())));
        assert!(headers.contains(&("X-Vibe-Retry".into(), "1".into())));
        assert!(headers.contains(&("Cache-Control".into(), "no-cache".into())));
    }

    #[test]
    fn telemetry_header_extraction() {
        let mut headers = BTreeMap::new();
        headers.insert("x-vr-cost-micros".into(), "250".into());
        headers.insert("x-vr-latency-ms".into(), "180".into());
        headers.insert("x-vr-cache".into(), "hit".into());

        let t = extract_telemetry(&headers);
        assert_eq!(t.cost_micros, Some(250));
        assert_eq!(t.latency_ms, Some(180));
        assert_eq!(t.cache_hit, Some(true));
    }

    #[test]
    fn vibe_local_telemetry_headers_are_ingested() {
        let mut headers = BTreeMap::new();
        headers.insert("x-vibe-router-cost-micros".into(), "0".into());
        headers.insert("x-vibe-local-tok-per-sec".into(), "42.5".into());
        headers.insert("x-vibe-local-backend".into(), "Vulkan".into());

        let t = extract_telemetry(&headers);
        assert_eq!(t.cost_micros, Some(0));
        assert_eq!(t.tok_per_sec, Some(42.5));
        assert_eq!(t.backend.as_deref(), Some("vulkan"));

        let mut bad = BTreeMap::new();
        bad.insert("x-vibe-local-tok-per-sec".into(), "fast".into());
        bad.insert("x-vibe-local-backend".into(), "metal".into());
        let t = extract_telemetry(&bad);
        assert_eq!(t.tok_per_sec, None);
        assert_eq!(t.backend, None);
    }

    #[test]
    fn legacy_token_file_discovery_is_a_fallback_only() {
        let temp = std::env::temp_dir().join(format!(
            "va_test_token_discovery_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&temp).unwrap();
        std::fs::write(temp.join(".vibe_router_token"), "legacy-token\n").unwrap();

        let auth = RouterAuth::discover_with_env(Some(&temp), |key| match key {
            "VIBE_ROUTER_TOKEN" => Some("environment-token".to_string()),
            "VIBE_ROUTER_API_KEY" => Some("environment-key".to_string()),
            _ => None,
        });
        assert_eq!(auth.bearer.as_deref(), Some("environment-token"));
        assert_eq!(auth.api_key.as_deref(), Some("environment-key"));

        let auth = RouterAuth::discover_with_env(Some(&temp), |_| None);
        assert_eq!(auth.bearer.as_deref(), Some("legacy-token"));
        assert_eq!(auth.api_key, None);

        let _ = std::fs::remove_dir_all(&temp);
    }

    #[test]
    fn legacy_empty_file_does_not_mask_a_later_candidate() {
        let temp = std::env::temp_dir().join(format!(
            "va_test_token_fallback_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(temp.join(".ai")).unwrap();
        std::fs::write(temp.join(".vibe_router_token"), "  \n").unwrap();
        std::fs::write(temp.join(".ai/.vibe_router_token"), "later-token\n").unwrap();

        let auth = RouterAuth::discover_with_env(Some(&temp), |_| None);
        assert_eq!(auth.bearer.as_deref(), Some("later-token"));

        let _ = std::fs::remove_dir_all(&temp);
    }

    #[test]
    fn auth_headers_are_emitted_only_when_present() {
        let empty = RouterAuth::default();
        assert!(empty.is_empty());
        assert!(!empty.headers().iter().any(|(k, _)| k == "Authorization"));

        let with = RouterAuth {
            bearer: Some("t".into()),
            api_key: Some("k".into()),
        };
        assert!(!with.is_empty());
        let h = with.headers();
        assert!(h
            .iter()
            .any(|(k, v)| k == "Authorization" && v == "Bearer t"));
        assert!(h.iter().any(|(k, v)| k == "X-API-Key" && v == "k"));
    }
}
