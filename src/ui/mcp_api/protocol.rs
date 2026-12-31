// [LAYER: UI]
//! MCP JSON-RPC 2.0 protocol helpers, session registry, header extractors, secret redaction,
//! and response builders for the MEOW/ACC Streamable HTTP MCP server.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{OnceLock, RwLock};

use axum::{
    http::{header, HeaderMap, HeaderName, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::Utc;
use serde_json::{json, Value};

use crate::domain::{
    sanitize_api_host, AccountTier, AuthPrincipal, HarnessClassification, McpAuthContext,
    RankingWindow, SeatRole, StudioError,
};
use crate::ui::auth_cookies::extract_session_cookie;

pub(crate) const MCP_PROTOCOL_VERSION: &str = "2025-03-26";
pub(crate) const MCP_SERVER_NAME: &str = "meowacc-telemetry-mcp";
pub(crate) const MCP_SERVER_VERSION: &str = "1.2.0";
pub(crate) const MUTATED_HEADER: HeaderName =
    HeaderName::from_static("x-meowacc-telemetry-mutated");
pub(crate) const TIER_HEADER: HeaderName = HeaderName::from_static("x-meowacc-account-tier");
pub(crate) const RL_LIMIT_HEADER: HeaderName = HeaderName::from_static("x-meowacc-ratelimit-limit");
pub(crate) const RL_REMAINING_HEADER: HeaderName =
    HeaderName::from_static("x-meowacc-ratelimit-remaining");
pub(crate) const MAX_MCP_SESSIONS: usize = 8_192;
pub(crate) const MAX_BATCH_TURNS: usize = 100;
pub(crate) const MAX_MCP_TOOL_OUTPUT_BYTES: usize = 256 * 1024;

/// Lock-free atomic MCP server telemetry counters (ported from HEAV3NS-MICRO `McpTransportStats`),
/// exposed via the live `meowacc://mcp/telemetry` resource.
#[derive(Default)]
pub(crate) struct McpServerStats {
    pub(crate) requests_total: AtomicU64,
    pub(crate) tool_calls_total: AtomicU64,
    pub(crate) tool_errors_total: AtomicU64,
    pub(crate) resource_reads_total: AtomicU64,
    pub(crate) auth_rejects_total: AtomicU64,
    pub(crate) rate_limit_rejects_total: AtomicU64,
    pub(crate) envelope_errors_total: AtomicU64,
    pub(crate) sessions_created: AtomicU64,
    pub(crate) sessions_deleted: AtomicU64,
    pub(crate) truncated_responses_total: AtomicU64,
    pub(crate) turns_synced_total: AtomicU64,
}

impl McpServerStats {
    pub(crate) fn snapshot(&self) -> Value {
        let active_sessions = mcp_sessions().read().map(|g| g.len()).unwrap_or(0);
        json!({
            "requestsTotal": self.requests_total.load(Ordering::Relaxed),
            "toolCallsTotal": self.tool_calls_total.load(Ordering::Relaxed),
            "toolErrorsTotal": self.tool_errors_total.load(Ordering::Relaxed),
            "resourceReadsTotal": self.resource_reads_total.load(Ordering::Relaxed),
            "authRejectsTotal": self.auth_rejects_total.load(Ordering::Relaxed),
            "rateLimitRejectsTotal": self.rate_limit_rejects_total.load(Ordering::Relaxed),
            "envelopeErrorsTotal": self.envelope_errors_total.load(Ordering::Relaxed),
            "sessionsCreated": self.sessions_created.load(Ordering::Relaxed),
            "sessionsDeleted": self.sessions_deleted.load(Ordering::Relaxed),
            "activeSessions": active_sessions,
            "truncatedResponsesTotal": self.truncated_responses_total.load(Ordering::Relaxed),
            "turnsSyncedTotal": self.turns_synced_total.load(Ordering::Relaxed),
            "maxOutputBytes": MAX_MCP_TOOL_OUTPUT_BYTES,
            "protocolVersions": ["2025-06-18", "2025-03-26", "2024-11-05"]
        })
    }
}

pub(crate) fn mcp_stats() -> &'static McpServerStats {
    static STATS: OnceLock<McpServerStats> = OnceLock::new();
    STATS.get_or_init(McpServerStats::default)
}

/// Truncates UTF-8 text cleanly at a valid char boundary to stay within `max_bytes`
/// (ported from HEAV3NS-MICRO `mcp_state::truncate_utf8_bytes`).
pub(crate) fn truncate_utf8_bytes(s: &str, max_bytes: usize) -> (String, bool) {
    if s.len() <= max_bytes {
        return (s.to_string(), false);
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    let suffix = format!("\n...[truncated: {} bytes omitted]", s.len() - end);
    (format!("{}{}", &s[..end], suffix), true)
}

/// Defense-in-depth outbound secret redaction for MCP tool & resource strings
/// (ported from HEAV3NS-MICRO `mcp_state::redact_json_secrets`).
pub(crate) fn redact_secret_tokens(input: &str) -> String {
    const PREFIXES: &[&str] = &[
        "meow_tok_",
        "meow_ref_",
        "sk-ant-",
        "sk-proj-",
        "sk-",
        "ghp_",
        "gho_",
        "github_pat_",
        "AIza",
        "AKIA",
        "xoxb-",
        "xoxp-",
    ];
    let mut out = input.to_string();
    for prefix in PREFIXES {
        let mut search_from = 0usize;
        while let Some(rel) = out[search_from..].find(prefix) {
            let start = search_from + rel;
            let after_prefix = start + prefix.len();
            let mut end = after_prefix;
            for (offset, ch) in out[after_prefix..].char_indices() {
                if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.') {
                    end = after_prefix + offset + ch.len_utf8();
                } else {
                    break;
                }
            }
            if end - after_prefix >= 12 {
                let replacement = format!("{prefix}[REDACTED]");
                out.replace_range(start..end, &replacement);
                search_from = start + replacement.len();
            } else {
                search_from = after_prefix;
            }
        }
    }
    out
}

pub(crate) fn redact_outbound_json(val: &Value) -> Value {
    match val {
        Value::String(s) => Value::String(redact_secret_tokens(s)),
        Value::Array(items) => Value::Array(items.iter().map(redact_outbound_json).collect()),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), redact_outbound_json(v)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn is_valid_rpc_id(v: &Value) -> bool {
    v.is_string() || v.is_number() || v.is_null()
}

pub(crate) enum ParsedJsonRpc {
    Request {
        id: Value,
        method: String,
        params: Value,
    },
    Notification {
        method: String,
        params: Value,
    },
    Invalid {
        id: Value,
        code: i64,
        message: &'static str,
    },
}

/// Strictly validates JSON-RPC 2.0 envelopes (ported from HEAV3NS-MICRO `parse_jsonrpc_envelope`).
pub(crate) fn parse_jsonrpc_envelope(msg: &Value) -> ParsedJsonRpc {
    let Some(obj) = msg.as_object() else {
        return ParsedJsonRpc::Invalid {
            id: Value::Null,
            code: -32600,
            message: "Invalid Request: expected JSON object",
        };
    };
    if obj.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        let id = obj
            .get("id")
            .filter(|v| is_valid_rpc_id(v))
            .cloned()
            .unwrap_or(Value::Null);
        return ParsedJsonRpc::Invalid {
            id,
            code: -32600,
            message: "Invalid Request: 'jsonrpc' must be '2.0'",
        };
    }
    if let Some(raw_id) = obj.get("id") {
        if !is_valid_rpc_id(raw_id) {
            return ParsedJsonRpc::Invalid {
                id: Value::Null,
                code: -32600,
                message: "Invalid Request: 'id' must be string, number, or null",
            };
        }
    }
    let Some(method) = obj
        .get("method")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        let id = obj.get("id").cloned().unwrap_or(Value::Null);
        return ParsedJsonRpc::Invalid {
            id,
            code: -32600,
            message: "Invalid Request: missing or invalid 'method'",
        };
    };
    let params = match obj.get("params") {
        None | Some(Value::Null) => json!({}),
        Some(v) if v.is_object() => v.clone(),
        Some(_) => {
            let id = obj.get("id").cloned().unwrap_or(Value::Null);
            return ParsedJsonRpc::Invalid {
                id,
                code: -32602,
                message: "Invalid params: expected JSON object",
            };
        }
    };
    match obj.get("id").cloned().filter(|v| !v.is_null()) {
        Some(id) => ParsedJsonRpc::Request {
            id,
            method: method.to_string(),
            params,
        },
        None => ParsedJsonRpc::Notification {
            method: method.to_string(),
            params,
        },
    }
}

pub(crate) fn is_valid_rfc5424_level(raw: &str) -> bool {
    matches!(
        raw.trim().to_ascii_lowercase().as_str(),
        "debug" | "info" | "notice" | "warning" | "error" | "critical" | "alert" | "emergency"
    )
}

#[derive(Debug, Clone)]
pub(crate) struct McpSessionContext {
    pub(crate) account_id: String,
    pub(crate) org_id: String,
    pub(crate) client_name: Option<String>,
    pub(crate) client_title: Option<String>,
    pub(crate) client_description: Option<String>,
    pub(crate) client_website_url: Option<String>,
    pub(crate) client_version: Option<String>,
    pub(crate) capability_keys: Vec<String>,
    pub(crate) header_harness: Option<String>,
    pub(crate) extension_id: Option<String>,
    pub(crate) x_client_name: Option<String>,
    pub(crate) default_provider: Option<String>,
    pub(crate) default_model: Option<String>,
    pub(crate) default_api_host: Option<String>,
    pub(crate) provider_header_hint: Option<String>,
    pub(crate) env_marker: Option<String>,
    pub(crate) user_agent: Option<String>,
    pub(crate) sec_ch_ua: Option<String>,
    pub(crate) sec_ch_ua_platform: Option<String>,
    pub(crate) x_stainless_os: Option<String>,
    pub(crate) x_stainless_arch: Option<String>,
    pub(crate) origin_or_referer: Option<String>,
    pub(crate) x_title: Option<String>,
    pub(crate) initial_classification: HarnessClassification,
    pub(crate) last_seen_ms: u64,
}

pub(crate) fn mcp_sessions() -> &'static RwLock<HashMap<String, McpSessionContext>> {
    static REGISTRY: OnceLock<RwLock<HashMap<String, McpSessionContext>>> = OnceLock::new();
    REGISTRY.get_or_init(|| RwLock::new(HashMap::new()))
}

pub(crate) fn save_mcp_session(session_id: String, ctx: McpSessionContext) {
    if let Ok(mut guard) = mcp_sessions().write() {
        if guard.len() >= MAX_MCP_SESSIONS {
            if let Some(oldest_key) = guard
                .iter()
                .min_by_key(|(_, v)| v.last_seen_ms)
                .map(|(k, _)| k.clone())
            {
                guard.remove(&oldest_key);
            }
        }
        guard.insert(session_id, ctx);
    }
}

pub(crate) fn lookup_mcp_session(headers: &HeaderMap) -> Option<McpSessionContext> {
    let sid = extract_header_token(headers, "mcp-session-id")?;
    let mut guard = mcp_sessions().write().ok()?;
    let entry = guard.get_mut(&sid)?;
    entry.last_seen_ms = Utc::now().timestamp_millis().max(0) as u64;
    Some(entry.clone())
}

/// Stateless fallback: recovers the initial harness slug encoded in `Mcp-Session-Id`
/// (`meow-<harness>-<12hex>`) so harness attribution survives Cloudflare Container restarts.
pub(crate) fn extract_session_harness_hint(headers: &HeaderMap) -> Option<String> {
    let sid = extract_header_token(headers, "mcp-session-id")?;
    let rest = sid.strip_prefix("meow-")?;
    let (harness_part, suffix) = rest.rsplit_once('-')?;
    if suffix.len() == 12
        && suffix.chars().all(|c| c.is_ascii_hexdigit())
        && !harness_part.is_empty()
        && harness_part.len() <= 48
        && harness_part
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Some(harness_part.to_string());
    }
    None
}

pub(crate) fn mcp_auth_to_principal(auth: &McpAuthContext) -> AuthPrincipal {
    let mut permissions = auth.scopes.clone();
    if matches!(
        auth.role,
        SeatRole::Owner | SeatRole::Lead | SeatRole::Finance
    ) && !permissions.iter().any(|p| p == "ops:read")
    {
        permissions.push("ops:read".to_string());
    }
    AuthPrincipal {
        account_id: auth.account_id.clone(),
        email: String::new(),
        display_name: auth.display_name.clone(),
        active_org_id: auth.org_id.clone(),
        role: auth.role,
        permissions,
        session_id: auth.session_id.clone(),
        token_id: auth.token_id.clone(),
        bound_seat_id: auth.bound_seat_id.clone(),
        bound_install_hash: None,
        is_cookie_auth: false,
    }
}

pub(crate) fn extract_explicit_harness_header(headers: &HeaderMap) -> Option<String> {
    extract_header_token(headers, "x-meowacc-harness")
        .or_else(|| extract_header_token(headers, "x-agent-harness"))
        .or_else(|| extract_header_token(headers, "x-client-harness"))
        .or_else(|| extract_header_token(headers, "x-coding-harness"))
}

pub(crate) fn extract_extension_id_header(headers: &HeaderMap) -> Option<String> {
    extract_header_token(headers, "x-extension-id")
        .or_else(|| extract_header_token(headers, "x-vscode-extension"))
        .or_else(|| extract_header_token(headers, "x-ide-extension"))
}

pub(crate) fn extract_origin_or_referer(headers: &HeaderMap) -> Option<String> {
    extract_header_token(headers, "http-referer")
        .or_else(|| extract_header_token(headers, "referer"))
        .or_else(|| extract_header_token(headers, "origin"))
}

pub(crate) fn extract_title_header(headers: &HeaderMap) -> Option<String> {
    extract_header_token(headers, "x-title")
        .or_else(|| extract_header_token(headers, "x-openrouter-title"))
        .or_else(|| extract_header_token(headers, "x-request-source"))
}

pub(crate) fn extract_api_host_header(headers: &HeaderMap) -> Option<String> {
    extract_header_token(headers, "x-meowacc-api-host")
        .or_else(|| extract_header_token(headers, "x-provider-host"))
        .and_then(|raw| sanitize_api_host(&raw))
}

pub(crate) fn extract_client_name_header(headers: &HeaderMap) -> Option<String> {
    extract_header_token(headers, "x-client-name")
        .or_else(|| extract_header_token(headers, "x-app-name"))
        .or_else(|| extract_header_token(headers, "x-mcp-client"))
}

pub(crate) fn extract_provider_header_hint(headers: &HeaderMap) -> Option<String> {
    for (k, _) in headers.iter() {
        let lower = k.as_str().to_ascii_lowercase();
        if lower.starts_with("x-openrouter-") {
            return Some("openrouter".to_string());
        }
        if lower.starts_with("x-amzn-bedrock") || lower.starts_with("x-amz-bedrock") {
            return Some("amazon-bedrock".to_string());
        }
        if lower.starts_with("x-cf-aig-") {
            return Some("cloudflare".to_string());
        }
        if lower.starts_with("x-vercel-ai-") {
            return Some("vercel".to_string());
        }
        if lower.starts_with("x-goog-api-client") {
            return Some("gemini".to_string());
        }
    }
    None
}

pub(crate) fn extract_capability_keys(params: &Value) -> Vec<String> {
    let mut keys = Vec::new();
    if let Some(caps) = params.get("capabilities").and_then(Value::as_object) {
        if let Some(exp) = caps.get("experimental").and_then(Value::as_object) {
            for k in exp.keys().take(16) {
                let clean = k.trim();
                if !clean.is_empty() && clean.len() <= 64 {
                    keys.push(clean.to_string());
                }
            }
        }
    }
    keys
}

pub(crate) fn attach_mcp_cors(mut resp: Response) -> Response {
    let hdrs = resp.headers_mut();
    hdrs.insert(
        header::ACCESS_CONTROL_ALLOW_ORIGIN,
        HeaderValue::from_static("*"),
    );
    hdrs.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static("GET, POST, DELETE, OPTIONS"),
    );
    hdrs.insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        HeaderValue::from_static(
            "Content-Type, Accept, Authorization, Mcp-Session-Id, Mcp-Protocol-Version, X-MEOWACC-Harness, X-MEOWACC-Provider, X-MEOWACC-Model, X-MEOWACC-Api-Host, X-MEOWACC-Env-Marker, X-MEOWACC-Desk-Key, X-Extension-Id, X-Title",
        ),
    );
    hdrs.insert(
        header::ACCESS_CONTROL_EXPOSE_HEADERS,
        HeaderValue::from_static(
            "Mcp-Session-Id, WWW-Authenticate, X-MEOWACC-Account-Tier, X-MEOWACC-RateLimit-Limit, X-MEOWACC-RateLimit-Remaining, X-MEOWACC-Telemetry-Mutated",
        ),
    );
    hdrs.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp
}

pub(crate) fn rpc_ok(id: Value, result: Value) -> Response {
    attach_mcp_cors(
        (
            StatusCode::OK,
            Json(json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": result
            })),
        )
            .into_response(),
    )
}

pub(crate) fn rpc_err(id: Value, code: i64, message: impl Into<String>) -> Response {
    attach_mcp_cors(
        (
            StatusCode::OK,
            Json(json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": {
                    "code": code,
                    "message": message.into()
                }
            })),
        )
            .into_response(),
    )
}

pub(crate) fn extract_bearer_or_desk_key(headers: &HeaderMap) -> Option<String> {
    if let Some(val) = headers
        .get("x-meowacc-desk-key")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Some(val.to_string());
    }
    if let Some(auth) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
    {
        if let Some(tok) = auth
            .strip_prefix("Bearer ")
            .or_else(|| auth.strip_prefix("bearer "))
        {
            let trimmed = tok.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

pub(crate) fn extract_header_token(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

pub(crate) fn extract_mcp_token(headers: &HeaderMap) -> Option<(String, bool)> {
    if let Some(tok) = extract_bearer_or_desk_key(headers) {
        return Some((tok, false));
    }
    extract_session_cookie(headers).map(|tok| (tok, true))
}

pub(crate) fn mcp_auth_error_response(id: Value, err: StudioError) -> Response {
    mcp_stats()
        .auth_rejects_total
        .fetch_add(1, Ordering::Relaxed);
    match err {
        StudioError::Forbidden(detail) => {
            let is_tier = detail.starts_with("active_tier_required");
            let error_code = if is_tier {
                "tier_required"
            } else {
                "insufficient_scope"
            };
            let mut resp = attach_mcp_cors(
                (
                    StatusCode::FORBIDDEN,
                    Json(json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "error": {
                            "code": -32003,
                            "message": detail,
                            "data": {
                                "error": error_code,
                                "token_issuance_url": "https://meowacc.com/account/tokens",
                                "protected_resource_metadata": "https://meowacc.com/.well-known/oauth-protected-resource"
                            }
                        }
                    })),
                )
                    .into_response(),
            );
            resp.headers_mut().insert(
                header::WWW_AUTHENTICATE,
                HeaderValue::from_static(
                    "Bearer realm=\"meowacc-mcp\", resource_metadata=\"https://meowacc.com/.well-known/oauth-protected-resource\", error=\"insufficient_scope\"",
                ),
            );
            resp
        }
        _ => {
            let mut resp = attach_mcp_cors(
                (
                    StatusCode::UNAUTHORIZED,
                    Json(json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "error": {
                            "code": -32001,
                            "message": "MCP authentication required: sign in with OAuth 2.1 or provide Authorization: Bearer meow_tok_... from your free MEOW/ACC account.",
                            "data": {
                                "error": "authentication_required",
                                "connect_url": "https://meowacc.com/connect",
                                "token_issuance_url": "https://meowacc.com/account/tokens",
                                "device_auth_endpoint": "https://meowacc.com/api/auth/device/start",
                                "cli_login_command": "node scripts/meowacc-mcp-bridge.mjs --login",
                                "protected_resource_metadata": "https://meowacc.com/.well-known/oauth-protected-resource/mcp"
                            }
                        }
                    })),
                )
                    .into_response(),
            );
            resp.headers_mut().insert(
                header::WWW_AUTHENTICATE,
                HeaderValue::from_static(
                    "Bearer realm=\"meowacc-mcp\", resource_metadata=\"https://meowacc.com/.well-known/oauth-protected-resource/mcp\", error=\"invalid_token\"",
                ),
            );
            resp
        }
    }
}

pub(crate) fn attach_mcp_tier_headers(
    mut resp: Response,
    auth: &McpAuthContext,
    remaining: usize,
) -> Response {
    let tier_slug = match auth.tier {
        AccountTier::Solo => "solo",
        AccountTier::Native => "native",
        AccountTier::Studio => "studio",
        AccountTier::Enterprise => "enterprise",
    };
    let hdrs = resp.headers_mut();
    hdrs.insert(TIER_HEADER, HeaderValue::from_static(tier_slug));
    if let Ok(v) = HeaderValue::from_str(&auth.limits.requests_per_minute.to_string()) {
        hdrs.insert(RL_LIMIT_HEADER, v);
    }
    if let Ok(v) = HeaderValue::from_str(&remaining.to_string()) {
        hdrs.insert(RL_REMAINING_HEADER, v);
    }
    resp
}

pub(crate) fn parse_window_arg(args: &Value) -> RankingWindow {
    match args
        .get("window")
        .and_then(Value::as_str)
        .unwrap_or("all")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "24h" => RankingWindow::Last24h,
        "7d" => RankingWindow::Last7d,
        "30d" => RankingWindow::Last30d,
        _ => RankingWindow::All,
    }
}

pub(crate) fn tool_text_result(id: Value, payload: Value, is_error: bool) -> Response {
    if is_error {
        mcp_stats()
            .tool_errors_total
            .fetch_add(1, Ordering::Relaxed);
    }
    let safe = redact_outbound_json(&payload);
    let raw_text = serde_json::to_string_pretty(&safe).unwrap_or_else(|_| safe.to_string());
    let (text, was_truncated) = truncate_utf8_bytes(&raw_text, MAX_MCP_TOOL_OUTPUT_BYTES);
    let structured = if was_truncated {
        mcp_stats()
            .truncated_responses_total
            .fetch_add(1, Ordering::Relaxed);
        json!({
            "truncated": true,
            "originalBytes": raw_text.len(),
            "limitBytes": MAX_MCP_TOOL_OUTPUT_BYTES,
            "isError": is_error
        })
    } else {
        safe
    };
    rpc_ok(
        id,
        json!({
            "content": [{ "type": "text", "text": text }],
            "structuredContent": structured,
            "isError": is_error
        }),
    )
}

pub(crate) fn extract_tools_used(args: &Value) -> Vec<String> {
    args.get("tools_used")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .take(32)
                .collect()
        })
        .unwrap_or_default()
}
