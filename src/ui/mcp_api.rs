// [LAYER: UI]
//! MEOW/ACC Streamable HTTP MCP Server (`/mcp`, `/.well-known/mcp.json`).
//!
//! Enables external AI coding harnesses (Claude Code, Cursor, Codex CLI, Windsurf,
//! Antigravity, Cline, Roo Code, OpenCode, Aider, Zed AI, Continue, Factory Droid,
//! Warp AI, Kiro, Amazon Q, custom harnesses) to sync zero-PII verified turn telemetry
//! and query live ecosystem tokenomics over MCP 2025-03-26 Streamable HTTP JSON-RPC 2.0.
//!
//! Features:
//! - Stateful `Mcp-Session-Id` handshake memory (`clientInfo.{name,title,websiteUrl,version}`,
//!   `capabilities.experimental`, `X-Extension-Id`, `Sec-CH-UA`, `X-MEOWACC-Env-Marker`, `X-MEOWACC-Api-Host`)
//! - 8-tier Factory-driven harness auto-classification (`classify_harness`)
//! - 6-tier endpoint & wire-format provider/model auto-identification (`classify_provider_and_model`)
//! - Atomic single-turn (`report_turn_telemetry`) and multi-turn batch (`report_turn_batch`) sync

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{OnceLock, RwLock};

use axum::{
    extract::State,
    http::{header, HeaderMap, HeaderName, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use chrono::Utc;
use serde_json::{json, Value};

use crate::core::{is_valid_harness_trend_slug, StudioService};
use crate::domain::{
    canonical_model_slug, classify_harness, classify_provider_and_model,
    global_ranking_harness_factory, infer_billing_kind, sanitize_api_host, validate_zero_pii_event,
    AccountInsightsQuery, AccountTier, AuthPrincipal, BillingKind, CrashStage, DagAndToolsMetrics,
    ErgonomicsMetrics, ErrorCodeSource, ErrorResolutionStatus, ErrorSeverity, ExecutionFlowMetrics,
    HarnessClassification, HarnessClassificationSignals, McpAuthContext, PostureKind,
    PrefixStabilityKind, ProviderClassification, ProviderClassificationSignals, RankingWindow,
    SafetyAndOutcomeMetrics, SeatRole, SessionCrashReport, SessionDiagnosticsTelemetry,
    SessionLifecycleStatus, StudioError, TelemetryErrorCode, TelemetryEvent, TimingPrecision,
    TokenAndCacheMetrics, TurnKind, TurnOutcome, TELEMETRY_SCHEMA_V2,
};
use crate::plumbing::sha256_hex;
use crate::ui::auth_cookies::extract_session_cookie;

const MCP_PROTOCOL_VERSION: &str = "2025-03-26";
const MCP_SERVER_NAME: &str = "meowacc-telemetry-mcp";
const MCP_SERVER_VERSION: &str = "1.2.0";
const MUTATED_HEADER: HeaderName = HeaderName::from_static("x-meowacc-telemetry-mutated");
const TIER_HEADER: HeaderName = HeaderName::from_static("x-meowacc-account-tier");
const RL_LIMIT_HEADER: HeaderName = HeaderName::from_static("x-meowacc-ratelimit-limit");
const RL_REMAINING_HEADER: HeaderName = HeaderName::from_static("x-meowacc-ratelimit-remaining");
const MAX_MCP_SESSIONS: usize = 8_192;
const MAX_BATCH_TURNS: usize = 100;
const MAX_MCP_TOOL_OUTPUT_BYTES: usize = 256 * 1024;

/// Lock-free atomic MCP server telemetry counters (ported from HEAV3NS-MICRO `McpTransportStats`),
/// exposed via the live `meowacc://mcp/telemetry` resource.
#[derive(Default)]
struct McpServerStats {
    requests_total: AtomicU64,
    tool_calls_total: AtomicU64,
    tool_errors_total: AtomicU64,
    resource_reads_total: AtomicU64,
    auth_rejects_total: AtomicU64,
    rate_limit_rejects_total: AtomicU64,
    envelope_errors_total: AtomicU64,
    sessions_created: AtomicU64,
    sessions_deleted: AtomicU64,
    truncated_responses_total: AtomicU64,
    turns_synced_total: AtomicU64,
}

impl McpServerStats {
    fn snapshot(&self) -> Value {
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

fn mcp_stats() -> &'static McpServerStats {
    static STATS: OnceLock<McpServerStats> = OnceLock::new();
    STATS.get_or_init(McpServerStats::default)
}

/// Truncates UTF-8 text cleanly at a valid char boundary to stay within `max_bytes`
/// (ported from HEAV3NS-MICRO `mcp_state::truncate_utf8_bytes`).
fn truncate_utf8_bytes(s: &str, max_bytes: usize) -> (String, bool) {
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
fn redact_secret_tokens(input: &str) -> String {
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

fn redact_outbound_json(val: &Value) -> Value {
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

enum ParsedJsonRpc {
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
fn parse_jsonrpc_envelope(msg: &Value) -> ParsedJsonRpc {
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

fn is_valid_rfc5424_level(raw: &str) -> bool {
    matches!(
        raw.trim().to_ascii_lowercase().as_str(),
        "debug" | "info" | "notice" | "warning" | "error" | "critical" | "alert" | "emergency"
    )
}

#[derive(Debug, Clone)]
struct McpSessionContext {
    account_id: String,
    org_id: String,
    client_name: Option<String>,
    client_title: Option<String>,
    client_description: Option<String>,
    client_website_url: Option<String>,
    client_version: Option<String>,
    capability_keys: Vec<String>,
    header_harness: Option<String>,
    extension_id: Option<String>,
    x_client_name: Option<String>,
    default_provider: Option<String>,
    default_model: Option<String>,
    default_api_host: Option<String>,
    provider_header_hint: Option<String>,
    env_marker: Option<String>,
    user_agent: Option<String>,
    sec_ch_ua: Option<String>,
    sec_ch_ua_platform: Option<String>,
    x_stainless_os: Option<String>,
    x_stainless_arch: Option<String>,
    origin_or_referer: Option<String>,
    x_title: Option<String>,
    initial_classification: HarnessClassification,
    last_seen_ms: u64,
}

fn mcp_sessions() -> &'static RwLock<HashMap<String, McpSessionContext>> {
    static REGISTRY: OnceLock<RwLock<HashMap<String, McpSessionContext>>> = OnceLock::new();
    REGISTRY.get_or_init(|| RwLock::new(HashMap::new()))
}

fn save_mcp_session(session_id: String, ctx: McpSessionContext) {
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

fn lookup_mcp_session(headers: &HeaderMap) -> Option<McpSessionContext> {
    let sid = extract_header_token(headers, "mcp-session-id")?;
    let mut guard = mcp_sessions().write().ok()?;
    let entry = guard.get_mut(&sid)?;
    entry.last_seen_ms = Utc::now().timestamp_millis().max(0) as u64;
    Some(entry.clone())
}

/// Stateless fallback: recovers the initial harness slug encoded in `Mcp-Session-Id`
/// (`meow-<harness>-<12hex>`) so harness attribution survives Cloudflare Container restarts.
fn extract_session_harness_hint(headers: &HeaderMap) -> Option<String> {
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

fn mcp_auth_to_principal(auth: &McpAuthContext) -> AuthPrincipal {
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

fn extract_explicit_harness_header(headers: &HeaderMap) -> Option<String> {
    extract_header_token(headers, "x-meowacc-harness")
        .or_else(|| extract_header_token(headers, "x-agent-harness"))
        .or_else(|| extract_header_token(headers, "x-client-harness"))
        .or_else(|| extract_header_token(headers, "x-coding-harness"))
}

fn extract_extension_id_header(headers: &HeaderMap) -> Option<String> {
    extract_header_token(headers, "x-extension-id")
        .or_else(|| extract_header_token(headers, "x-vscode-extension"))
        .or_else(|| extract_header_token(headers, "x-ide-extension"))
}

fn extract_origin_or_referer(headers: &HeaderMap) -> Option<String> {
    extract_header_token(headers, "http-referer")
        .or_else(|| extract_header_token(headers, "referer"))
        .or_else(|| extract_header_token(headers, "origin"))
}

fn extract_title_header(headers: &HeaderMap) -> Option<String> {
    extract_header_token(headers, "x-title")
        .or_else(|| extract_header_token(headers, "x-openrouter-title"))
        .or_else(|| extract_header_token(headers, "x-request-source"))
}

fn extract_api_host_header(headers: &HeaderMap) -> Option<String> {
    extract_header_token(headers, "x-meowacc-api-host")
        .or_else(|| extract_header_token(headers, "x-provider-host"))
        .and_then(|raw| sanitize_api_host(&raw))
}

fn extract_client_name_header(headers: &HeaderMap) -> Option<String> {
    extract_header_token(headers, "x-client-name")
        .or_else(|| extract_header_token(headers, "x-app-name"))
        .or_else(|| extract_header_token(headers, "x-mcp-client"))
}

fn extract_provider_header_hint(headers: &HeaderMap) -> Option<String> {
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

fn extract_capability_keys(params: &Value) -> Vec<String> {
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

pub fn mcp_router() -> Router<StudioService> {
    Router::new()
        .route(
            "/mcp",
            get(mcp_discovery_handler)
                .post(mcp_jsonrpc_handler)
                .delete(mcp_delete_session_handler)
                .options(mcp_options_handler),
        )
        .route("/.well-known/mcp.json", get(mcp_discovery_handler))
        .route(
            "/.well-known/oauth-protected-resource",
            get(oauth_protected_resource_handler).options(mcp_options_handler),
        )
        .route(
            "/.well-known/oauth-protected-resource/mcp",
            get(oauth_protected_resource_handler).options(mcp_options_handler),
        )
        .route(
            "/mcp/.well-known/oauth-protected-resource",
            get(oauth_protected_resource_handler).options(mcp_options_handler),
        )
}

fn attach_mcp_cors(mut resp: Response) -> Response {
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

async fn mcp_options_handler() -> Response {
    attach_mcp_cors(StatusCode::NO_CONTENT.into_response())
}

/// MCP 2025-03-26 / 2025-06-18 Streamable HTTP session termination (`DELETE /mcp`).
async fn mcp_delete_session_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
) -> Response {
    let Some((raw_token, is_cookie)) = extract_mcp_token(&headers) else {
        return mcp_auth_error_response(Value::Null, StudioError::Unauthorized);
    };
    let auth_ctx = match service.authenticate_mcp_token(&raw_token, is_cookie) {
        Ok(ctx) => ctx,
        Err(err) => return mcp_auth_error_response(Value::Null, err),
    };
    if let Some(sid) = extract_header_token(&headers, "mcp-session-id") {
        if let Ok(mut guard) = mcp_sessions().write() {
            if let Some(existing) = guard.get(&sid) {
                if existing.account_id != auth_ctx.account_id || existing.org_id != auth_ctx.org_id
                {
                    return mcp_auth_error_response(
                        Value::Null,
                        StudioError::Forbidden("session_owner_mismatch".to_string()),
                    );
                }
            }
            if guard.remove(&sid).is_some() {
                mcp_stats().sessions_deleted.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
    attach_mcp_cors(StatusCode::NO_CONTENT.into_response())
}

/// RFC 9728 OAuth Protected Resource Metadata for MCP 2025-03-26 clients.
async fn oauth_protected_resource_handler() -> Response {
    let payload = json!({
        "resource": "https://meowacc.com/mcp",
        "resource_name": "MEOW/ACC Telemetry & Tokenomics MCP Server",
        "authorization_servers": ["https://meowacc.com"],
        "bearer_methods_supported": ["header"],
        "scopes_supported": ["mcp:connect", "mcp:read", "telemetry:ingest", "rankings:pro"],
        "tier_required": false,
        "device_authorization_endpoint": "https://meowacc.com/api/auth/device/start",
        "verification_uri": "https://meowacc.com/auth/device",
        "token_issuance_uri": "https://meowacc.com/account/tokens",
        "resource_documentation": "https://meowacc.com/connect"
    });
    attach_mcp_cors((StatusCode::OK, Json(payload)).into_response())
}

async fn mcp_discovery_handler() -> Response {
    let harnesses = global_ranking_harness_factory().catalog();
    let payload = json!({
        "name": MCP_SERVER_NAME,
        "version": MCP_SERVER_VERSION,
        "protocolVersion": MCP_PROTOCOL_VERSION,
        "transport": "streamable_http",
        "endpoint": "https://meowacc.com/mcp",
        "privacyClass": "structural_only",
        "zeroPiiFirewall": true,
        "authentication": {
            "required": true,
            "type": "oauth2_or_bearer",
            "header": "Authorization: Bearer meow_tok_...",
            "tierRequired": false,
            "scopes": ["mcp:connect", "mcp:read", "telemetry:ingest"],
            "oauthAuthorizationServer": "https://meowacc.com/.well-known/oauth-authorization-server",
            "protectedResourceMetadata": "https://meowacc.com/.well-known/oauth-protected-resource",
            "tokenIssuanceUrl": "https://meowacc.com/account/tokens",
            "deviceAuthEndpoint": "https://meowacc.com/api/auth/device/start"
        },
        "supportedHarnessesCount": harnesses.len(),
        "autoClassifierTiers": 10,
        "providerClassifierTiers": 7,
        "tools": [
            "report_turn_telemetry",
            "report_turn_batch",
            "get_my_usage_insights",
            "get_my_recent_sessions",
            "get_my_error_codes",
            "update_my_error_status",
            "get_harness_rankings",
            "get_harness_detail",
            "get_harness_trends",
            "classify_harness_context",
            "list_supported_harnesses",
            "get_model_rankings",
            "get_model_tokenomics",
            "get_provider_credit_rating",
            "get_ecosystem_pulse",
            "get_mcp_account_tier"
        ],
        "resources": [
            "meowacc://account/insights",
            "meowacc://account/sessions",
            "meowacc://account/errors",
            "meowacc://mcp/telemetry",
            "meowacc://rankings/harnesses",
            "meowacc://rankings/harnesses/trends",
            "meowacc://rankings/models",
            "meowacc://rankings/global",
            "meowacc://creditwatch/overview"
        ]
    });
    attach_mcp_cors((StatusCode::OK, Json(payload)).into_response())
}

fn rpc_ok(id: Value, result: Value) -> Response {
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

fn rpc_err(id: Value, code: i64, message: impl Into<String>) -> Response {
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

fn extract_bearer_or_desk_key(headers: &HeaderMap) -> Option<String> {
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

fn extract_header_token(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

fn extract_mcp_token(headers: &HeaderMap) -> Option<(String, bool)> {
    if let Some(tok) = extract_bearer_or_desk_key(headers) {
        return Some((tok, false));
    }
    extract_session_cookie(headers).map(|tok| (tok, true))
}

fn mcp_auth_error_response(id: Value, err: StudioError) -> Response {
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

fn attach_mcp_tier_headers(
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

async fn mcp_jsonrpc_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Json(raw_msg): Json<Value>,
) -> Response {
    mcp_stats().requests_total.fetch_add(1, Ordering::Relaxed);
    let (is_notification, id, method, params) = match parse_jsonrpc_envelope(&raw_msg) {
        ParsedJsonRpc::Request { id, method, params } => (false, id, method, params),
        ParsedJsonRpc::Notification { method, params } => (true, Value::Null, method, params),
        ParsedJsonRpc::Invalid { id, code, message } => {
            mcp_stats()
                .envelope_errors_total
                .fetch_add(1, Ordering::Relaxed);
            return rpc_err(id, code, message);
        }
    };

    let Some((raw_tok, is_cookie)) = extract_mcp_token(&headers) else {
        return mcp_auth_error_response(id, StudioError::Unauthorized);
    };
    let auth_ctx = match service.authenticate_mcp_token(&raw_tok, is_cookie) {
        Ok(ctx) => ctx,
        Err(err) => return mcp_auth_error_response(id, err),
    };

    let (allowed, remaining, retry_after) = service.check_mcp_rate_limit(&auth_ctx);
    if !allowed {
        mcp_stats()
            .rate_limit_rejects_total
            .fetch_add(1, Ordering::Relaxed);
        let mut resp = attach_mcp_cors(
            (
                StatusCode::TOO_MANY_REQUESTS,
                Json(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": {
                        "code": -32029,
                        "message": format!(
                            "MCP tier rate limit exceeded ({} req/min for {} tier). Retry after {}s or upgrade tier.",
                            auth_ctx.limits.requests_per_minute,
                            auth_ctx.limits.tier_label,
                            retry_after
                        ),
                        "data": {
                            "error": "rate_limited",
                            "tier": auth_ctx.tier,
                            "requests_per_minute": auth_ctx.limits.requests_per_minute,
                            "retry_after_seconds": retry_after
                        }
                    }
                })),
            )
                .into_response(),
        );
        if let Ok(v) = HeaderValue::from_str(&retry_after.to_string()) {
            resp.headers_mut().insert(header::RETRY_AFTER, v);
        }
        return attach_mcp_tier_headers(resp, &auth_ctx, 0);
    }

    if let Some(existing_sess) = lookup_mcp_session(&headers) {
        if existing_sess.account_id != auth_ctx.account_id
            || existing_sess.org_id != auth_ctx.org_id
        {
            return mcp_auth_error_response(
                id,
                StudioError::Forbidden(
                    "session_owner_mismatch: Mcp-Session-Id belongs to a different authenticated workspace".to_string(),
                ),
            );
        }
    }

    let resp = match method.as_str() {
        "initialize" => {
            let requested_version = params
                .get("protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or(MCP_PROTOCOL_VERSION);
            let negotiated = match requested_version {
                "2024-11-05" => "2024-11-05",
                "2025-06-18" => "2025-06-18",
                _ => MCP_PROTOCOL_VERSION,
            };

            let client_info = params.get("clientInfo");
            let client_name = client_info
                .and_then(|c| c.get("name"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string);
            let client_title = client_info
                .and_then(|c| c.get("title"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string);
            let client_description = client_info
                .and_then(|c| c.get("description"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string);
            let client_website_url = client_info
                .and_then(|c| c.get("websiteUrl"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string);
            let client_version = client_info
                .and_then(|c| c.get("version"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string);
            let capability_keys = extract_capability_keys(&params);
            let cap_refs: Vec<&str> = capability_keys.iter().map(String::as_str).collect();

            let header_harness = extract_explicit_harness_header(&headers);
            let extension_id = extract_extension_id_header(&headers);
            let x_client_name = extract_client_name_header(&headers);
            let user_agent = extract_header_token(&headers, "user-agent");
            let sec_ch_ua = extract_header_token(&headers, "sec-ch-ua");
            let sec_ch_ua_platform = extract_header_token(&headers, "sec-ch-ua-platform");
            let x_stainless_os = extract_header_token(&headers, "x-stainless-os");
            let x_stainless_arch = extract_header_token(&headers, "x-stainless-arch");
            let origin_or_referer = extract_origin_or_referer(&headers);
            let x_title = extract_title_header(&headers);
            let env_marker = extract_header_token(&headers, "x-meowacc-env-marker");
            let default_provider = extract_header_token(&headers, "x-meowacc-provider");
            let default_model = extract_header_token(&headers, "x-meowacc-model");
            let default_api_host = extract_api_host_header(&headers);
            let provider_header_hint = extract_provider_header_hint(&headers);

            let initial_classification = classify_harness(&HarnessClassificationSignals {
                explicit_arg: None,
                explicit_header: header_harness.as_deref(),
                extension_id: extension_id.as_deref(),
                mcp_client_name: client_name.as_deref(),
                mcp_client_title: client_title.as_deref(),
                mcp_client_description: client_description.as_deref(),
                mcp_client_website_url: client_website_url.as_deref(),
                mcp_client_version: client_version.as_deref(),
                mcp_capability_keys: &cap_refs,
                x_client_name: x_client_name.as_deref(),
                user_agent: user_agent.as_deref(),
                sec_ch_ua: sec_ch_ua.as_deref(),
                sec_ch_ua_platform: sec_ch_ua_platform.as_deref(),
                x_stainless_os: x_stainless_os.as_deref(),
                x_stainless_arch: x_stainless_arch.as_deref(),
                origin_or_referer: origin_or_referer.as_deref(),
                x_title: x_title.as_deref(),
                env_marker: env_marker.as_deref(),
                runtime_version: None,
                tool_names: &[],
            });

            let now_ms = Utc::now().timestamp_millis().max(0) as u64;
            let safe_harness_slug: String = initial_classification
                .harness_id
                .chars()
                .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-')
                .take(36)
                .collect();
            let sid_hash = &sha256_hex(
                format!(
                    "{}:{}:{}:{}",
                    Utc::now().timestamp_nanos_opt().unwrap_or(0),
                    negotiated,
                    initial_classification.harness_id,
                    client_name.as_deref().unwrap_or("")
                )
                .as_bytes(),
            )[..12];
            let session_id = if safe_harness_slug.is_empty() {
                format!("meow-{sid_hash}")
            } else {
                format!("meow-{safe_harness_slug}-{sid_hash}")
            };
            save_mcp_session(
                session_id.clone(),
                McpSessionContext {
                    account_id: auth_ctx.account_id.clone(),
                    org_id: auth_ctx.org_id.clone(),
                    client_name,
                    client_title,
                    client_description,
                    client_website_url,
                    client_version,
                    capability_keys,
                    header_harness,
                    extension_id,
                    x_client_name,
                    default_provider,
                    default_model,
                    default_api_host,
                    provider_header_hint,
                    env_marker,
                    user_agent,
                    sec_ch_ua,
                    sec_ch_ua_platform,
                    x_stainless_os,
                    x_stainless_arch,
                    origin_or_referer,
                    x_title,
                    initial_classification: initial_classification.clone(),
                    last_seen_ms: now_ms,
                },
            );

            mcp_stats().sessions_created.fetch_add(1, Ordering::Relaxed);
            let mut resp = rpc_ok(
                id,
                json!({
                    "protocolVersion": negotiated,
                    "capabilities": {
                        "tools": { "listChanged": false },
                        "resources": { "subscribe": false, "listChanged": false },
                        "prompts": { "listChanged": false },
                        "logging": {}
                    },
                    "serverInfo": {
                        "name": MCP_SERVER_NAME,
                        "version": MCP_SERVER_VERSION
                    },
                    "_meta": {
                        "detectedHarness": initial_classification,
                        "auth": {
                            "account_id": auth_ctx.account_id,
                            "org_id": auth_ctx.org_id,
                            "org_name": auth_ctx.org_name,
                            "tier": auth_ctx.tier,
                            "tier_label": auth_ctx.limits.tier_label,
                            "subscription_status": auth_ctx.subscription_status,
                            "scopes": auth_ctx.scopes,
                            "limits": auth_ctx.limits
                        }
                    },
                    "instructions": format!(
                        "MEOW/ACC Ecosystem Telemetry & Personal Usage MCP Server (authenticated as {} tier on '{}' · auto-identified harness: '{}' via {} at {:.0}% conf). Call `report_turn_telemetry` (or `report_turn_batch`, max {} turns) with structural-only counts to track coding turns, or call `get_my_usage_insights`, `get_my_recent_sessions`, `get_my_error_codes`, and `update_my_error_status` to inspect your personal token spend, KV-cache savings, session health, and triage error fixes.",
                        auth_ctx.limits.tier_label,
                        auth_ctx.org_name,
                        initial_classification.harness_id,
                        initial_classification.source.as_str(),
                        initial_classification.confidence * 100.0,
                        auth_ctx.limits.max_batch_turns
                    )
                }),
            );
            if let Ok(v) = HeaderValue::from_str(&session_id) {
                resp.headers_mut()
                    .insert(HeaderName::from_static("mcp-session-id"), v);
            }
            resp
        }
        "notifications/initialized" | "notifications/cancelled" => {
            attach_mcp_cors(StatusCode::ACCEPTED.into_response())
        }
        "ping" => rpc_ok(id, json!({})),
        "logging/setLevel" => {
            let Some(level) = params.get("level").and_then(Value::as_str) else {
                return attach_mcp_tier_headers(
                    rpc_err(id, -32602, "logging/setLevel requires string 'level'"),
                    &auth_ctx,
                    remaining,
                );
            };
            if !is_valid_rfc5424_level(level) {
                return attach_mcp_tier_headers(
                    rpc_err(
                        id,
                        -32602,
                        format!("Invalid logging level '{level}'; expected RFC 5424 level (debug..emergency)"),
                    ),
                    &auth_ctx,
                    remaining,
                );
            }
            rpc_ok(id, json!({}))
        }
        "tools/list" => rpc_ok(id, json!({ "tools": mcp_tools_schema() })),
        "tools/call" => handle_tool_call(&service, &headers, &auth_ctx, id, &params),
        "resources/list" => rpc_ok(
            id,
            json!({
                "resources": [
                    {
                        "uri": "meowacc://account/insights",
                        "name": "My Usage, Tokens & Session Health",
                        "description": "Authenticated user's personal active coding time, token volume, KV-cache savings, session stability, top models/harnesses, and error codes to address.",
                        "mimeType": "application/json"
                    },
                    {
                        "uri": "meowacc://account/sessions",
                        "name": "My Recent Coding Sessions",
                        "description": "Authenticated user's last 30 days of attributed coding sessions with duration, model, harness, tokens, crash stage, and error codes.",
                        "mimeType": "application/json"
                    },
                    {
                        "uri": "meowacc://account/errors",
                        "name": "My Error Codes & Plain-English Fixes",
                        "description": "Authenticated user's observed error codes (last 90 days) with resolution status, affected stages, and concrete remediation steps.",
                        "mimeType": "application/json"
                    },
                    {
                        "uri": "meowacc://mcp/telemetry",
                        "name": "MCP Server Health & Transport Counters",
                        "description": "Live lock-free MCP request, tool call, session, truncation, and synced turn counters.",
                        "mimeType": "application/json"
                    },
                    {
                        "uri": "meowacc://rankings/harnesses",
                        "name": "AI Coding Harness Token Rankings",
                        "description": "Live token volume, Verified Token Cap (vTOK), ship rate, KV-cache hit rate, and Provider x Model routing across all AI coding harnesses.",
                        "mimeType": "application/json"
                    },
                    {
                        "uri": "meowacc://rankings/harnesses/trends",
                        "name": "AI Coding Harness Pareto Frontier Trends",
                        "description": "Server-computed Pareto frontiers and live capture-channel attribution across cost, latency, KV-cache, verified yield, and multi-model portability.",
                        "mimeType": "application/json"
                    },
                    {
                        "uri": "meowacc://rankings/models",
                        "name": "AI Model Tokenomics Rankings",
                        "description": "Live CoinMarketCap-style Verified Token Cap rankings across canonical AI coding models.",
                        "mimeType": "application/json"
                    },
                    {
                        "uri": "meowacc://rankings/global",
                        "name": "MEOW/ACC Ecosystem Global Pulse",
                        "description": "Global ecosystem totals across observed models, exchanges, categories, and coding harnesses.",
                        "mimeType": "application/json"
                    },
                    {
                        "uri": "meowacc://creditwatch/overview",
                        "name": "MEOW/ACC CreditWatch Provider Ratings",
                        "description": "Independent AAA-D provider credit ratings, active CreditWatch surveillance triggers, and recent rating actions.",
                        "mimeType": "application/json"
                    }
                ]
            }),
        ),
        "resources/read" => handle_resource_read(&service, &auth_ctx, id, &params),
        "prompts/list" => rpc_ok(
            id,
            json!({
                "prompts": [
                    {
                        "name": "sync-coding-turn",
                        "description": "Standard zero-PII checklist for reporting a completed coding turn from an external harness into MEOW/ACC.",
                        "arguments": [
                            {
                                "name": "harness",
                                "description": "Your coding harness slug (e.g. claude-code, cursor, codex-cli, windsurf, cline, opencode).",
                                "required": true
                            }
                        ]
                    },
                    {
                        "name": "review-my-usage",
                        "description": "Audit your personal coding token spend, KV-cache savings, recent sessions, and open error codes via MEOW/ACC MCP.",
                        "arguments": [
                            {
                                "name": "days",
                                "description": "Lookback window in days (30, 90, 180, or 365).",
                                "required": false
                            }
                        ]
                    }
                ]
            }),
        ),
        "prompts/get" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            if name == "review-my-usage" {
                let days = params
                    .get("arguments")
                    .and_then(|a| a.get("days"))
                    .and_then(|v| {
                        v.as_str()
                            .map(ToString::to_string)
                            .or_else(|| v.as_u64().map(|n| n.to_string()))
                    })
                    .unwrap_or_else(|| "30".to_string());
                return attach_mcp_tier_headers(
                    rpc_ok(
                        id,
                        json!({
                            "description": "Audit personal coding usage, KV-cache reuse, and error codes from MEOW/ACC.",
                            "messages": [
                                {
                                    "role": "user",
                                    "content": {
                                        "type": "text",
                                        "text": format!(
                                            "Call `get_my_usage_insights` (days={days}) and `get_my_error_codes` (status=\"needs_attention\", days={days}) from the MEOW/ACC MCP server, then summarize my active coding time, total tokens, KV-cache savings, top models/harnesses, and concrete next steps for any open error codes."
                                        )
                                    }
                                }
                            ]
                        }),
                    ),
                    &auth_ctx,
                    remaining,
                );
            }
            if name != "sync-coding-turn" {
                return attach_mcp_tier_headers(
                    rpc_err(id, -32602, format!("unknown prompt '{name}'")),
                    &auth_ctx,
                    remaining,
                );
            }
            let harness = params
                .get("arguments")
                .and_then(|a| a.get("harness"))
                .and_then(Value::as_str)
                .unwrap_or("custom-mcp");
            rpc_ok(
                id,
                json!({
                    "description": "Report zero-PII coding turn telemetry to MEOW/ACC.",
                    "messages": [
                        {
                            "role": "user",
                            "content": {
                                "type": "text",
                                "text": format!(
                                    "After finishing this coding turn, call the `report_turn_telemetry` MCP tool with harness=\"{harness}\", model, optional provider or api_host (hostname only), outcome, duration_ms, optional waterfall spans (dispatch_ms, orchestration_ms, llm_wait_ms, tool_exec_ms, cas_ms, approval_wait_ms, backoff_wait_ms, ttft_ms), prompt_tokens, cached_prompt_tokens, completion_tokens, lines_added, lines_removed, and billing_kind. Never include prompts, source code, file paths, or secrets."
                                )
                            }
                        }
                    ]
                }),
            )
        }
        other => {
            if is_notification {
                attach_mcp_cors(StatusCode::ACCEPTED.into_response())
            } else {
                rpc_err(id, -32601, format!("method not found: {other}"))
            }
        }
    };
    attach_mcp_tier_headers(resp, &auth_ctx, remaining)
}

fn turn_properties_schema() -> Value {
    let mut props = match json!({
        "harness": {
            "type": "string",
            "description": "Harness identifier (e.g. 'claude-code', 'cursor', 'codex-cli', 'windsurf', 'antigravity', 'cline', 'roo-code', 'opencode', 'factory-droid', 'warp-ai', or custom slug). Optional when auto-detected via MCP handshake, headers, extension_id, or tools_used."
        },
        "harness_version": { "type": "string", "description": "Optional harness version string (e.g. '1.0.24')." },
        "extension_id": { "type": "string", "description": "Optional IDE extension ID (e.g. 'rooveterinaryinc.roo-cline', 'saoudrizwan.claude-dev', 'github.copilot-chat')." },
        "provider": { "type": "string", "description": "Optional inference provider slug (e.g. 'anthropic', 'openai', 'openrouter', 'amazon-bedrock', 'google-vertex', 'gemini', 'ollama'). Automatically classified from api_host, model wire format, and harness when omitted." },
        "api_host": { "type": "string", "description": "Optional upstream API hostname only (e.g. 'openrouter.ai', 'bedrock-runtime.us-east-1.amazonaws.com', 'localhost:11434') to disambiguate cross-hosted models. Any URL path/query/credentials are stripped before validation." },
        "model": { "type": "string", "description": "Model identifier (e.g. 'claude-sonnet-4.5', 'us.anthropic.claude-sonnet-4-v1:0', 'gpt-5.6-terra', 'qwen3:32b'). Optional if X-MEOWACC-Model header is set." },
        "outcome": {
            "type": "string",
            "enum": ["completed", "failed", "cancelled", "deferred", "rolled_back"],
            "default": "completed"
        },
        "turn_kind": {
            "type": "string",
            "enum": ["interactive", "autonomous", "inspect", "repair", "pod_swarm"],
            "default": "interactive"
        },
        "duration_ms": { "type": "integer", "minimum": 0, "description": "Total end-to-end turn wall-clock completion time in milliseconds (actual user experience)." },
        "dispatch_ms": { "type": "integer", "minimum": 0, "description": "Optional time-to-dispatch in milliseconds (harness scheduling, context/prompt assembly, and routing before outbound inference call)." },
        "orchestration_ms": { "type": "integer", "minimum": 0, "description": "Optional total harness-controlled orchestration overhead in milliseconds (dispatch + local scheduler + tool execution + CAS; excludes external provider wait and human approval wait)." },
        "local_overhead_ms": { "type": "integer", "minimum": 0, "description": "Optional pure harness-internal CPU/assembly/DAG-planning overhead in milliseconds (excluding external commands/tool_exec_ms and CAS)." },
        "llm_wait_ms": { "type": "integer", "minimum": 0, "description": "Optional external provider inference response latency across all rounds in milliseconds (isolates upstream provider behavior from harness plumbing)." },
        "tool_exec_ms": { "type": "integer", "minimum": 0, "description": "Optional local tool/command execution time in milliseconds." },
        "cas_ms": { "type": "integer", "minimum": 0, "description": "Optional local checkpoint / CAS snapshot diffing time in milliseconds." },
        "approval_wait_ms": { "type": "integer", "minimum": 0, "description": "Optional human approval wait time in milliseconds (excluded from active harness/provider throughput)." },
        "backoff_wait_ms": { "type": "integer", "minimum": 0, "description": "Optional upstream 429/5xx retry backoff wait time in milliseconds (attributed to provider reliability)." },
        "ttft_ms": { "type": "integer", "minimum": 0, "description": "Optional provider time-to-first-token diagnostic in milliseconds (scoped to provider prefill/queue, not headline harness score)." },
        "provider_stream_ms": { "type": "integer", "minimum": 0, "description": "Optional time spent streaming tokens from provider after first token in milliseconds." },
        "network_rtt_ms": { "type": "integer", "minimum": 0, "description": "Optional transport RTT to provider endpoint in milliseconds." },
        "llm_rounds": { "type": "integer", "minimum": 0, "description": "Optional number of upstream LLM request rounds within this turn." },
        "streaming": { "type": "boolean", "description": "Optional flag indicating whether upstream inference used token streaming." }
    }) {
        Value::Object(m) => m,
        _ => serde_json::Map::new(),
    };
    if let Value::Object(rest) = json!({
        "prompt_tokens": { "type": "integer", "minimum": 0, "description": "Total input prompt tokens (including cached)." },
        "cached_prompt_tokens": { "type": "integer", "minimum": 0, "description": "Prompt tokens served from KV-cache." },
        "completion_tokens": { "type": "integer", "minimum": 0, "description": "Output completion tokens." },
        "reasoning_tokens": { "type": "integer", "minimum": 0, "description": "Optional thinking/reasoning tokens." },
        "tokens_exact": { "type": "boolean", "default": true },
        "billing_kind": {
            "type": "string",
            "enum": ["metered", "subscription", "local_no_bill", "unknown"],
            "default": "unknown"
        },
        "estimated_usd": { "type": "number", "minimum": 0, "description": "Only set when billing_kind is 'metered'." },
        "lines_added": { "type": "integer", "minimum": 0 },
        "lines_removed": { "type": "integer", "minimum": 0 },
        "files_changed_count": { "type": "integer", "minimum": 0 },
        "tools_run": { "type": "integer", "minimum": 0 },
        "parallel_tool_rounds": { "type": "integer", "minimum": 0 },
        "ci_gate_ran": { "type": "boolean", "default": false },
        "ci_gate_passed": { "type": "boolean", "default": false },
        "tools_used": {
            "type": "array",
            "items": { "type": "string" },
            "description": "Optional list of canonical tool names invoked during the turn (never raw arguments or paths) to assist automatic harness fingerprinting."
        },
        "session_hash": { "type": "string", "description": "Optional anonymized hash of session id." },
        "session_active_ms": { "type": "integer", "minimum": 0, "description": "Optional cumulative active coding duration spent in this session (milliseconds)." },
        "session_status": {
            "type": "string",
            "enum": ["active", "completed", "crashed", "aborted", "timed_out"],
            "description": "Optional lifecycle status of the coding session."
        },
        "crash_stage": {
            "type": "string",
            "enum": ["session_init", "prompt_assembly", "provider_transport", "stream_decode", "tool_execution", "sandbox_runtime", "cas_checkpoint", "ci_gate", "compaction", "mcp_bridge", "auth_handshake", "ui_ipc", "unknown"],
            "description": "Optional canonical pipeline stage where a session crash occurred (zero-PII)."
        },
        "crash_component": { "type": "string", "description": "Optional canonical tool or subsystem name involved in a crash (zero-PII, no paths)." },
        "crash_signal": { "type": "string", "description": "Optional canonical signal token (e.g. 'sigkill_oom', 'connection_reset', 'context_overflow')." },
        "crash_error_code": { "type": "string", "description": "Optional canonical error code tied to the crash (e.g. 'HTTP_529', 'TOOL_EXIT_137')." },
        "crash_fatal": { "type": "boolean", "description": "Whether the crash terminated the session unrecoverably." },
        "recovered_via": { "type": "string", "description": "Optional recovery mechanism (e.g. 'cas_undo', 'provider_failover', 'retry')." },
        "error_codes": {
            "type": "array",
            "items": { "type": "string" },
            "description": "Optional list of canonical error codes observed during this turn (e.g. ['HTTP_429', 'CI_TEST_FAILED'])."
        },
        "turn_id": { "type": "string", "description": "Optional idempotent turn identifier." },
        "timestamp_ms": { "type": "integer", "description": "Optional Unix epoch milliseconds; defaults to server UTC now." }
    }) {
        props.extend(rest);
    }
    Value::Object(props)
}

fn annotate_mcp_tool(mut tool: Value, title: &str, read_only: bool, idempotent: bool) -> Value {
    if let Some(obj) = tool.as_object_mut() {
        obj.insert(
            "annotations".to_string(),
            json!({
                "title": title,
                "readOnlyHint": read_only,
                "destructiveHint": false,
                "idempotentHint": idempotent,
                "openWorldHint": false
            }),
        );
    }
    tool
}

fn mcp_tools_schema() -> Value {
    let props = turn_properties_schema();
    let raw = vec![
        annotate_mcp_tool(
            json!({
                "name": "report_turn_telemetry",
                "description": "Sync one zero-PII verified coding turn from any external AI coding harness into MEOW/ACC live harness & model rankings. Automatically classifies harness (10-tier) and upstream provider/model (7-tier including api_host and Bedrock/Vertex/OpenRouter/Ollama wire formats).",
                "inputSchema": {
                    "type": "object",
                    "properties": props,
                    "required": ["model"]
                }
            }),
            "Report Coding Turn Telemetry",
            false,
            true,
        ),
        annotate_mcp_tool(
            json!({
                "name": "report_turn_batch",
                "description": "Sync up to 100 zero-PII verified coding turns in a single atomic MCP call. Inherits session-level harness/provider/api_host defaults while allowing per-turn overrides.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "harness": { "type": "string", "description": "Optional batch-level harness override." },
                        "provider": { "type": "string", "description": "Optional batch-level provider override." },
                        "api_host": { "type": "string", "description": "Optional batch-level API hostname (e.g. 'openrouter.ai', 'localhost:11434')." },
                        "turns": {
                            "type": "array",
                            "minItems": 1,
                            "maxItems": MAX_BATCH_TURNS,
                            "items": {
                                "type": "object",
                                "properties": turn_properties_schema(),
                                "required": ["model"]
                            }
                        }
                    },
                    "required": ["turns"]
                }
            }),
            "Report Coding Turn Batch",
            false,
            true,
        ),
        annotate_mcp_tool(
            json!({
                "name": "get_harness_rankings",
                "description": "Retrieve live ecosystem rankings showing which AI coding harnesses are processing the most tokens, which providers & models each harness is routing to, Verified Token Cap (vTOK), ship rates, and KV-cache hit rates.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "window": { "type": "string", "enum": ["24h", "7d", "30d", "all"], "default": "all" },
                        "include_unobserved": { "type": "boolean", "default": false }
                    },
                    "additionalProperties": false
                }
            }),
            "Get Harness Rankings",
            true,
            true,
        ),
        annotate_mcp_tool(
            json!({
                "name": "get_harness_detail",
                "description": "Inspect a single AI coding harness (e.g. 'meowacc', 'claude-code', 'cursor', 'codex-cli', 'factory-droid') to see its exact provider routing breakdown, (Provider, Model) token matrix, observed versions, ship rates, latency, and BYOK/local capabilities.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "harness": { "type": "string", "description": "Harness identifier or alias (e.g. 'meowacc', 'claude-code', 'cursor', 'codex-cli')." },
                        "window": { "type": "string", "enum": ["24h", "7d", "30d", "all"], "default": "all" }
                    },
                    "required": ["harness"],
                    "additionalProperties": false
                }
            }),
            "Get Harness Detail",
            true,
            true,
        ),
        annotate_mcp_tool(
            json!({
                "name": "get_harness_trends",
                "description": "Fetch live server-computed Pareto frontiers and telemetry capture breakdown (native MEOWACC, MCP, HTTP ingest) for AI coding harnesses across dedicated trend lenses (frontier, latency, cache, volume, ecosystem).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "trend": {
                            "type": "string",
                            "enum": ["frontier", "latency", "cache", "volume", "ecosystem", "plumbing", "throughput"],
                            "description": "Optional focused trend slug; omit to return all 7 Pareto trend frontiers (including plumbing & quality-adjusted throughput)."
                        },
                        "window": { "type": "string", "enum": ["24h", "7d", "30d", "all"], "default": "all" },
                        "include_unobserved": { "type": "boolean", "default": false }
                    },
                    "additionalProperties": false
                }
            }),
            "Get Harness Pareto Trends",
            true,
            true,
        ),
        annotate_mcp_tool(
            json!({
                "name": "get_provider_credit_rating",
                "description": "Fetch an official MEOW/ACC CreditWatch institutional Provider Credit Opinion (rating AAA–D/NR, outlook, CreditWatch status, 6-pillar bands, behavioral penalty, Pillar 7 transport forensics, and active surveillance triggers) for a specific AI inference provider, or omit `provider` to retrieve the full Ratings Registry and active CreditWatch docket.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "provider": {
                            "type": "string",
                            "description": "Optional provider slug (e.g. 'anthropic', 'openai', 'openrouter', 'ollama'); omit for full Ratings Registry overview."
                        },
                        "include_unrated": {
                            "type": "boolean",
                            "default": false,
                            "description": "When fetching the registry overview, include NR (Not Rated) providers."
                        }
                    },
                    "additionalProperties": false
                }
            }),
            "Get Provider Credit Rating",
            true,
            true,
        ),
        annotate_mcp_tool(
            json!({
                "name": "classify_harness_context",
                "description": "Inspect what coding harness, version, classification source, confidence score, secondary candidates, and inferred upstream provider/model MEOW/ACC detects for the active MCP session or sample signals.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "harness": { "type": "string", "description": "Optional harness override to test." },
                        "client_name": { "type": "string", "description": "Optional MCP clientInfo.name to test." },
                        "website_url": { "type": "string", "description": "Optional MCP clientInfo.websiteUrl to test." },
                        "extension_id": { "type": "string", "description": "Optional IDE extension ID (e.g. 'rooveterinaryinc.roo-cline') to test." },
                        "user_agent": { "type": "string", "description": "Optional HTTP User-Agent string to test." },
                        "env_marker": { "type": "string", "description": "Optional non-secret env var name (e.g. 'CURSOR_TRACE_ID') to test." },
                        "tools_used": { "type": "array", "items": { "type": "string" }, "description": "Optional canonical tool names to test tool fingerprinting." },
                        "model": { "type": "string", "description": "Optional model identifier to test provider inference." },
                        "provider": { "type": "string", "description": "Optional provider override to test." },
                        "api_host": { "type": "string", "description": "Optional upstream API host/URL (sanitized to hostname only) to test endpoint provider classification." }
                    },
                    "additionalProperties": false
                }
            }),
            "Classify Harness Context",
            true,
            true,
        ),
        annotate_mcp_tool(
            json!({
                "name": "list_supported_harnesses",
                "description": "Return the full MEOW/ACC Harness Factory catalog (45+ coding harnesses) including category, native providers, match priority, IDE extension IDs, clientInfo signatures, canonical tool fingerprints, and safe env markers so agents can self-configure.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "category": {
                            "type": "string",
                            "enum": ["all", "native_runtime", "cli_agent", "ai_ide", "ide_extension", "cloud_agent", "custom_mcp"],
                            "default": "all"
                        }
                    },
                    "additionalProperties": false
                }
            }),
            "List Supported Harnesses",
            true,
            true,
        ),
        annotate_mcp_tool(
            json!({
                "name": "get_model_rankings",
                "description": "Retrieve live CoinMarketCap-style Verified Token Cap rankings for observed AI coding models.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "window": { "type": "string", "enum": ["24h", "7d", "30d", "all"], "default": "all" },
                        "limit": { "type": "integer", "minimum": 1, "maximum": 50, "default": 15 }
                    },
                    "additionalProperties": false
                }
            }),
            "Get Model Rankings",
            true,
            true,
        ),
        annotate_mcp_tool(
            json!({
                "name": "get_model_tokenomics",
                "description": "Inspect deep tokenomics, 5-pillar velocity breakdown, bottleneck diagnosis, and cross-provider venues for a single canonical model slug (e.g. 'gpt-6-luna').",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "slug": { "type": "string", "description": "Canonical model slug such as 'gpt-6-luna'." },
                        "window": { "type": "string", "enum": ["24h", "7d", "30d", "all"], "default": "all" }
                    },
                    "required": ["slug"],
                    "additionalProperties": false
                }
            }),
            "Get Model Tokenomics",
            true,
            true,
        ),
        annotate_mcp_tool(
            json!({
                "name": "get_ecosystem_pulse",
                "description": "Fetch global MEOW/ACC ecosystem pulse: total raw tokens, Verified Token Cap, observed harnesses, models, exchanges, and MEOW-10 composite index.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "window": { "type": "string", "enum": ["24h", "7d", "30d", "all"], "default": "all" }
                    },
                    "additionalProperties": false
                }
            }),
            "Get Ecosystem Pulse",
            true,
            true,
        ),
        annotate_mcp_tool(
            json!({
                "name": "get_my_usage_insights",
                "description": "Fetch your authenticated personal (or workspace) coding usage summary: active time spent, total tokens, KV-cache reuse %, estimated USD cache savings, crash-free session rate, verified ships, streaks, top models & harnesses, and plain-English takeaways.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "days": {
                            "type": "integer",
                            "enum": [30, 90, 180, 365],
                            "default": 30,
                            "description": "Lookback window in days (30, 90, 180, or 365)."
                        },
                        "scope": {
                            "type": "string",
                            "enum": ["personal", "workspace"],
                            "default": "personal",
                            "description": "Query personal usage (default) or workspace-wide telemetry (requires owner/lead/finance role)."
                        }
                    },
                    "additionalProperties": false
                }
            }),
            "Get My Usage Insights",
            true,
            true,
        ),
        annotate_mcp_tool(
            json!({
                "name": "get_my_recent_sessions",
                "description": "Inspect your recent attributed coding sessions with duration, harness, model, token totals, crash stage, and error codes.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "days": { "type": "integer", "enum": [30, 90, 180, 365], "default": 30 },
                        "scope": { "type": "string", "enum": ["personal", "workspace"], "default": "personal" },
                        "filter": { "type": "string", "enum": ["all", "crashed", "errors", "clean"], "default": "all" },
                        "limit": { "type": "integer", "minimum": 1, "maximum": 50, "default": 15 }
                    },
                    "additionalProperties": false
                }
            }),
            "Get My Recent Sessions",
            true,
            true,
        ),
        annotate_mcp_tool(
            json!({
                "name": "get_my_error_codes",
                "description": "List observed coding/provider error codes affecting your sessions along with plain-English root cause diagnosis, affected stage, and concrete remediation steps.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "days": { "type": "integer", "enum": [30, 90, 180, 365], "default": 90 },
                        "scope": { "type": "string", "enum": ["personal", "workspace"], "default": "personal" },
                        "status": {
                            "type": "string",
                            "enum": ["needs_attention", "acknowledged", "resolved", "all"],
                            "default": "needs_attention"
                        }
                    },
                    "additionalProperties": false
                }
            }),
            "Get My Error Codes",
            true,
            true,
        ),
        annotate_mcp_tool(
            json!({
                "name": "update_my_error_status",
                "description": "Update the triage status (`needs_attention`, `acknowledged`, or `resolved`) and optional resolution note for one of your observed MEOW/ACC error codes after diagnosing or fixing it.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "code": {
                            "type": "string",
                            "description": "Canonical error code from `get_my_error_codes` (e.g. 'HTTP_429', 'CONTEXT_OVERFLOW')."
                        },
                        "status": {
                            "type": "string",
                            "enum": ["needs_attention", "acknowledged", "resolved"],
                            "description": "New triage state for this error code."
                        },
                        "note": {
                            "type": "string",
                            "description": "Optional brief non-PII note describing the fix applied (e.g. 'Switched fallback provider to OpenRouter')."
                        }
                    },
                    "required": ["code", "status"],
                    "additionalProperties": false
                }
            }),
            "Update My Error Status",
            false,
            true,
        ),
        annotate_mcp_tool(
            json!({
                "name": "get_mcp_account_tier",
                "description": "Inspect the authenticated caller's attached workspace access, subscription status, granted scopes, and MCP batch/rate quotas.",
                "inputSchema": {
                    "type": "object",
                    "properties": {},
                    "additionalProperties": false
                }
            }),
            "Get MCP Account & Quotas",
            true,
            true,
        ),
    ];
    Value::Array(raw)
}

fn parse_window_arg(args: &Value) -> RankingWindow {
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

fn tool_text_result(id: Value, payload: Value, is_error: bool) -> Response {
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

fn extract_tools_used(args: &Value) -> Vec<String> {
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

struct BuiltTurnPayload {
    event: TelemetryEvent,
    classification: HarnessClassification,
    provider_classification: ProviderClassification,
}

fn build_turn_event_from_args(
    headers: &HeaderMap,
    session: Option<&McpSessionContext>,
    args: &Value,
    batch_harness: Option<&str>,
    batch_provider: Option<&str>,
    batch_api_host: Option<&str>,
) -> Result<BuiltTurnPayload, Value> {
    let explicit_arg_harness = args
        .get("harness")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or(batch_harness);

    if let Some(raw_arg) = explicit_arg_harness {
        if crate::domain::is_placeholder_harness(raw_arg) {
            return Err(json!({
                "error": "privacy_or_validation_rejected",
                "detail": format!("placeholder_harness_rejected: '{raw_arg}' is a synthetic or test harness name")
            }));
        }
    }

    let explicit_header_harness = extract_explicit_harness_header(headers)
        .or_else(|| session.and_then(|s| s.header_harness.clone()))
        .or_else(|| {
            if session.is_none() {
                extract_session_harness_hint(headers)
            } else {
                None
            }
        });
    let extension_id = args
        .get("extension_id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .or_else(|| extract_extension_id_header(headers))
        .or_else(|| session.and_then(|s| s.extension_id.clone()));
    let req_x_client = extract_client_name_header(headers)
        .or_else(|| session.and_then(|s| s.x_client_name.clone()));
    let req_ua = extract_header_token(headers, "user-agent")
        .or_else(|| session.and_then(|s| s.user_agent.clone()));
    let req_sec_ch = extract_header_token(headers, "sec-ch-ua")
        .or_else(|| session.and_then(|s| s.sec_ch_ua.clone()));
    let req_sec_plat = extract_header_token(headers, "sec-ch-ua-platform")
        .or_else(|| session.and_then(|s| s.sec_ch_ua_platform.clone()));
    let req_st_os = extract_header_token(headers, "x-stainless-os")
        .or_else(|| session.and_then(|s| s.x_stainless_os.clone()));
    let req_st_arch = extract_header_token(headers, "x-stainless-arch")
        .or_else(|| session.and_then(|s| s.x_stainless_arch.clone()));
    let req_origin = extract_origin_or_referer(headers)
        .or_else(|| session.and_then(|s| s.origin_or_referer.clone()));
    let req_x_title =
        extract_title_header(headers).or_else(|| session.and_then(|s| s.x_title.clone()));
    let req_env_marker = extract_header_token(headers, "x-meowacc-env-marker")
        .or_else(|| session.and_then(|s| s.env_marker.clone()));
    let req_provider_hint = extract_provider_header_hint(headers)
        .or_else(|| session.and_then(|s| s.provider_header_hint.clone()));
    let cap_refs: Vec<&str> = session
        .map(|s| s.capability_keys.iter().map(String::as_str).collect())
        .unwrap_or_default();
    let tools_used_owned = extract_tools_used(args);
    let tools_used_refs: Vec<&str> = tools_used_owned.iter().map(String::as_str).collect();

    let classification = classify_harness(&HarnessClassificationSignals {
        explicit_arg: explicit_arg_harness,
        explicit_header: explicit_header_harness.as_deref(),
        extension_id: extension_id.as_deref(),
        mcp_client_name: session.and_then(|s| s.client_name.as_deref()),
        mcp_client_title: session.and_then(|s| s.client_title.as_deref()),
        mcp_client_description: session.and_then(|s| s.client_description.as_deref()),
        mcp_client_website_url: session.and_then(|s| s.client_website_url.as_deref()),
        mcp_client_version: session.and_then(|s| s.client_version.as_deref()),
        mcp_capability_keys: &cap_refs,
        x_client_name: req_x_client.as_deref(),
        user_agent: req_ua.as_deref(),
        sec_ch_ua: req_sec_ch.as_deref(),
        sec_ch_ua_platform: req_sec_plat.as_deref(),
        x_stainless_os: req_st_os.as_deref(),
        x_stainless_arch: req_st_arch.as_deref(),
        origin_or_referer: req_origin.as_deref(),
        x_title: req_x_title.as_deref(),
        env_marker: req_env_marker.as_deref(),
        runtime_version: None,
        tool_names: &tools_used_refs,
    });
    let canonical_harness =
        global_ranking_harness_factory().normalize_harness_id(&classification.harness_id);

    let raw_model = args
        .get("model")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .or_else(|| extract_header_token(headers, "x-meowacc-model"))
        .or_else(|| session.and_then(|s| s.default_model.clone()))
        .unwrap_or_default();
    if raw_model.is_empty() {
        return Err(json!({
            "error": "missing_required_fields",
            "message": "`model` is required for report_turn_telemetry (or set X-MEOWACC-Model header)."
        }));
    }

    let raw_provider_opt = args
        .get("provider")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .or_else(|| batch_provider.map(ToString::to_string))
        .or_else(|| extract_header_token(headers, "x-meowacc-provider"))
        .or_else(|| session.and_then(|s| s.default_provider.clone()));

    let raw_api_host_opt = args
        .get("api_host")
        .or_else(|| args.get("provider_base_url"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .or_else(|| batch_api_host.map(ToString::to_string))
        .or_else(|| extract_api_host_header(headers))
        .or_else(|| session.and_then(|s| s.default_api_host.clone()));

    let provider_classification = classify_provider_and_model(&ProviderClassificationSignals {
        harness_id: &canonical_harness,
        explicit_provider: raw_provider_opt.as_deref(),
        api_host: raw_api_host_opt.as_deref(),
        provider_header_hint: req_provider_hint.as_deref(),
        raw_model: &raw_model,
    });
    let canonical_provider = provider_classification.provider_id.clone();

    let now_ms = Utc::now().timestamp_millis().max(1) as u64;
    let timestamp_ms = args
        .get("timestamp_ms")
        .and_then(Value::as_u64)
        .filter(|t| *t > 1_600_000_000_000)
        .unwrap_or(now_ms);

    let outcome = match args
        .get("outcome")
        .and_then(Value::as_str)
        .unwrap_or("completed")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "failed" => TurnOutcome::Failed,
        "cancelled" | "canceled" => TurnOutcome::Cancelled,
        "deferred" => TurnOutcome::Deferred,
        "rolled_back" | "rolledback" => TurnOutcome::RolledBack,
        _ => TurnOutcome::Completed,
    };

    let turn_kind = match args
        .get("turn_kind")
        .and_then(Value::as_str)
        .unwrap_or("interactive")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "autonomous" => TurnKind::Autonomous,
        "inspect" => TurnKind::Inspect,
        "repair" => TurnKind::Repair,
        "pod_swarm" => TurnKind::PodSwarm,
        _ => TurnKind::Interactive,
    };

    let explicit_billing = match args
        .get("billing_kind")
        .and_then(Value::as_str)
        .unwrap_or("unknown")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "metered" => BillingKind::Metered,
        "subscription" => BillingKind::Subscription,
        "local_no_bill" | "local" => BillingKind::LocalNoBill,
        _ => BillingKind::Unknown,
    };
    let raw_estimated_usd = args
        .get("estimated_usd")
        .or_else(|| args.get("cost_usd"))
        .and_then(Value::as_f64);
    let billing_kind = infer_billing_kind(&canonical_provider, explicit_billing, raw_estimated_usd);

    let prompt_tokens = args
        .get("prompt_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let cached_prompt_tokens = args
        .get("cached_prompt_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0)
        .min(prompt_tokens);
    let completion_tokens = args
        .get("completion_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let reasoning_tokens = args
        .get("reasoning_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let duration_ms = args.get("duration_ms").and_then(Value::as_u64).unwrap_or(0);
    let ttft_ms = args.get("ttft_ms").and_then(Value::as_u64);
    let explicit_llm_wait_ms = args.get("llm_wait_ms").and_then(Value::as_u64);
    let explicit_tool_exec_ms = args.get("tool_exec_ms").and_then(Value::as_u64);
    let explicit_cas_ms = args.get("cas_ms").and_then(Value::as_u64);
    let explicit_approval_wait_ms = args.get("approval_wait_ms").and_then(Value::as_u64);
    let dispatch_ms = args.get("dispatch_ms").and_then(Value::as_u64);
    let orchestration_ms = args.get("orchestration_ms").and_then(Value::as_u64);
    let local_overhead_ms = args.get("local_overhead_ms").and_then(Value::as_u64);
    let provider_stream_ms = args.get("provider_stream_ms").and_then(Value::as_u64);
    let network_rtt_ms = args.get("network_rtt_ms").and_then(Value::as_u64);
    let streaming = args.get("streaming").and_then(Value::as_bool);

    let has_harness_span = dispatch_ms.is_some()
        || orchestration_ms.is_some()
        || local_overhead_ms.is_some()
        || explicit_tool_exec_ms.is_some()
        || explicit_cas_ms.is_some();
    let has_provider_span = explicit_llm_wait_ms.is_some();
    let timing_precision = if has_harness_span && (has_provider_span || duration_ms > 0) {
        if dispatch_ms.is_some() || orchestration_ms.is_some() || local_overhead_ms.is_some() {
            TimingPrecision::FullWaterfall
        } else {
            TimingPrecision::PartialSplit
        }
    } else if has_provider_span || explicit_approval_wait_ms.is_some() {
        TimingPrecision::PartialSplit
    } else {
        // Honest attribution: when external MCP harnesses only supply `duration_ms` (and optional `ttft_ms`),
        // mark `E2eOnly` instead of falsely attributing 100% of wall-clock time to `llm_wait_ms`.
        TimingPrecision::E2eOnly
    };
    let llm_wait_ms = explicit_llm_wait_ms.unwrap_or(0);
    let tool_exec_ms = explicit_tool_exec_ms.unwrap_or(0);
    let cas_ms = explicit_cas_ms.unwrap_or(0);
    let approval_wait_ms = explicit_approval_wait_ms.unwrap_or(0);
    let estimated_usd = if billing_kind == BillingKind::Metered {
        raw_estimated_usd
    } else {
        None
    };

    let turn_id = args
        .get("turn_id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| {
            let seed = format!(
                "mcp:{canonical_harness}:{canonical_provider}:{raw_model}:{timestamp_ms}:{prompt_tokens}:{completion_tokens}"
            );
            format!("mcp-{}", &sha256_hex(seed.as_bytes())[..20])
        });
    let event_id = format!(
        "mcp-ev-{}",
        &sha256_hex(format!("{canonical_harness}:{turn_id}:{timestamp_ms}").as_bytes())[..24]
    );

    let session_hash = args
        .get("session_hash")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("s-{}", &sha256_hex(s.as_bytes())[..16]))
        .unwrap_or_else(|| format!("mcp-{canonical_harness}"));

    let harness_version = args
        .get("harness_version")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| classification.harness_version.clone());

    let ev = TelemetryEvent {
        schema: TELEMETRY_SCHEMA_V2.to_string(),
        event_id,
        turn_id,
        frame_index: 1,
        timestamp_ms,
        provider: canonical_provider,
        model: raw_model,
        harness: canonical_harness.clone(),
        harness_version,
        classification_source: classification.source.as_str().to_string(),
        provider_inference_source: provider_classification.source.as_str().to_string(),
        runtime_version: format!("mcp/{MCP_SERVER_VERSION}"),
        app_version: MCP_SERVER_VERSION.to_string(),
        arch: classification.arch.clone(),
        os_family: classification.os_family.clone(),
        client_install_hash: format!("mcp-{canonical_harness}"),
        session_hash,
        privacy_class: "structural_only".to_string(),
        execution: ExecutionFlowMetrics {
            outcome,
            turn_kind,
            duration_ms,
            ttft_ms,
            llm_rounds: args.get("llm_rounds").and_then(Value::as_u64).unwrap_or(1) as usize,
            llm_wait_ms,
            tool_exec_ms,
            cas_ms,
            approval_wait_ms,
            timing_precision,
            dispatch_ms,
            orchestration_ms,
            local_overhead_ms,
            provider_stream_ms,
            network_rtt_ms,
            streaming,
        },
        dag: DagAndToolsMetrics {
            tools_run: args.get("tools_run").and_then(Value::as_u64).unwrap_or(0) as usize,
            parallel_tool_rounds: args
                .get("parallel_tool_rounds")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize,
            max_parallel_tools: 0,
            coalesced_reads: 0,
            serialized_edges: 0,
            retries: 0,
            tool_summaries: Vec::new(),
        },
        tokens: TokenAndCacheMetrics {
            prompt_tokens,
            cached_prompt_tokens: cached_prompt_tokens.min(prompt_tokens),
            cache_creation_tokens: args
                .get("cache_creation_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0)
                .min(prompt_tokens),
            completion_tokens,
            reasoning_tokens,
            tokens_exact: args
                .get("tokens_exact")
                .and_then(Value::as_bool)
                .unwrap_or(true),
            billing_kind,
            estimated_usd,
            prefix_status: if cached_prompt_tokens > 0 {
                PrefixStabilityKind::Stable
            } else {
                PrefixStabilityKind::PinnedInitial
            },
            compaction_triggered: false,
            compaction_input_tokens: 0,
            compaction_output_tokens: 0,
        },
        ergonomics: ErgonomicsMetrics {
            posture: PostureKind::AcceptEdits,
            ..Default::default()
        },
        safety: SafetyAndOutcomeMetrics {
            files_changed_count: args
                .get("files_changed_count")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize,
            lines_added: args.get("lines_added").and_then(Value::as_u64).unwrap_or(0) as usize,
            lines_removed: args
                .get("lines_removed")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize,
            cas_snapshot_created: false,
            cas_undo_invoked: outcome == TurnOutcome::RolledBack,
            commands_run: 0,
            commands_sandboxed: 0,
            commands_failed: 0,
            ci_gate_ran: args
                .get("ci_gate_ran")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            ci_gate_passed: args
                .get("ci_gate_passed")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            ci_gate_blocking_count: 0,
            ci_gate_duration_ms: 0,
        },
        provider_credit: crate::domain::ProviderCreditTelemetry {
            rate_limit_hits: args
                .get("rate_limit_hits")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize,
            server_error_hits: args
                .get("server_error_hits")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize,
            timeout_hits: args
                .get("timeout_hits")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize,
            contract_error_hits: args
                .get("contract_error_hits")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize,
            provider_failover_triggered: args
                .get("provider_failover_triggered")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            failed_primary_provider: args
                .get("failed_primary_provider")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_ascii_lowercase())
                .filter(|s| !s.is_empty()),
            backoff_wait_ms: args
                .get("backoff_wait_ms")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            ..Default::default()
        },
        diagnostics: build_mcp_diagnostics_from_args(args, outcome, duration_ms),
    };

    if let Err(err) = validate_zero_pii_event(&ev) {
        return Err(json!({
            "error": "privacy_or_validation_rejected",
            "detail": err.to_string()
        }));
    }

    Ok(BuiltTurnPayload {
        event: ev,
        classification,
        provider_classification,
    })
}

fn build_mcp_diagnostics_from_args(
    args: &Value,
    outcome: TurnOutcome,
    duration_ms: u64,
) -> SessionDiagnosticsTelemetry {
    let session_active_ms = args
        .get("session_active_ms")
        .and_then(Value::as_u64)
        .unwrap_or(duration_ms);
    let session_idle_ms = args
        .get("session_idle_ms")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let session_started_at_ms = args.get("session_started_at_ms").and_then(Value::as_u64);
    let session_ended_at_ms = args.get("session_ended_at_ms").and_then(Value::as_u64);

    let crash_stage_raw = args.get("crash_stage").and_then(Value::as_str);
    let crash_component = args
        .get("crash_component")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let crash_signal = args
        .get("crash_signal")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let crash_error_code = args
        .get("crash_error_code")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| !s.is_empty());
    let recovered_via = args
        .get("recovered_via")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let session_status = match args
        .get("session_status")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "crashed" => SessionLifecycleStatus::Crashed,
        "aborted" | "cancelled" => SessionLifecycleStatus::Aborted,
        "timed_out" | "timeout" => SessionLifecycleStatus::TimedOut,
        "completed" => SessionLifecycleStatus::Completed,
        "active" => SessionLifecycleStatus::Active,
        _ => {
            if crash_stage_raw.is_some() || crash_signal.is_some() || outcome == TurnOutcome::Failed
            {
                SessionLifecycleStatus::Crashed
            } else if outcome == TurnOutcome::Cancelled {
                SessionLifecycleStatus::Aborted
            } else {
                SessionLifecycleStatus::Completed
            }
        }
    };

    let has_crash = crash_stage_raw.is_some()
        || crash_component.is_some()
        || crash_signal.is_some()
        || crash_error_code.is_some()
        || session_status == SessionLifecycleStatus::Crashed;
    let crash = if has_crash {
        Some(SessionCrashReport {
            stage: crash_stage_raw
                .map(CrashStage::from_token)
                .unwrap_or(CrashStage::Unknown),
            component: crash_component,
            signal: crash_signal,
            error_code: crash_error_code,
            fatal: args
                .get("crash_fatal")
                .and_then(Value::as_bool)
                .unwrap_or(recovered_via.is_none()),
            recovered_via,
        })
    } else {
        None
    };

    let mut error_codes = Vec::new();
    if let Some(arr) = args.get("error_codes").and_then(Value::as_array) {
        for item in arr.iter().take(16) {
            if let Some(code_str) = item.as_str() {
                let norm = code_str.trim().to_ascii_uppercase();
                if !norm.is_empty() {
                    error_codes.push(TelemetryErrorCode {
                        code: norm,
                        source: ErrorCodeSource::Unknown,
                        severity: ErrorSeverity::Medium,
                        stage: crash_stage_raw
                            .map(CrashStage::from_token)
                            .unwrap_or(CrashStage::Unknown),
                        http_status: None,
                        exit_code: None,
                        retryable: true,
                        count: 1,
                    });
                }
            } else if let Some(obj) = item.as_object() {
                if let Some(code_str) = obj.get("code").and_then(Value::as_str) {
                    let norm = code_str.trim().to_ascii_uppercase();
                    if !norm.is_empty() {
                        error_codes.push(TelemetryErrorCode {
                            code: norm,
                            source: ErrorCodeSource::Unknown,
                            severity: ErrorSeverity::Medium,
                            stage: obj
                                .get("stage")
                                .and_then(Value::as_str)
                                .map(CrashStage::from_token)
                                .unwrap_or(CrashStage::Unknown),
                            http_status: obj
                                .get("http_status")
                                .or_else(|| obj.get("httpStatus"))
                                .and_then(Value::as_u64)
                                .and_then(|s| u16::try_from(s).ok()),
                            exit_code: obj
                                .get("exit_code")
                                .or_else(|| obj.get("exitCode"))
                                .and_then(Value::as_i64)
                                .and_then(|e| i32::try_from(e).ok()),
                            retryable: obj
                                .get("retryable")
                                .and_then(Value::as_bool)
                                .unwrap_or(true),
                            count: obj
                                .get("count")
                                .and_then(Value::as_u64)
                                .unwrap_or(1)
                                .clamp(1, 10_000) as u32,
                        });
                    }
                }
            }
        }
    }

    SessionDiagnosticsTelemetry {
        session_started_at_ms,
        session_ended_at_ms,
        session_active_ms,
        session_idle_ms,
        session_status,
        crash,
        error_codes,
    }
}

fn handle_tool_call(
    service: &StudioService,
    headers: &HeaderMap,
    auth: &McpAuthContext,
    id: Value,
    params: &Value,
) -> Response {
    mcp_stats().tool_calls_total.fetch_add(1, Ordering::Relaxed);
    let Some(name) = params
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return rpc_err(id, -32602, "tools/call requires non-empty string 'name'");
    };
    let args = match params.get("arguments") {
        None | Some(Value::Null) => json!({}),
        Some(v) if v.is_object() => v.clone(),
        Some(_) => {
            return rpc_err(id, -32602, "tools/call 'arguments' must be a JSON object");
        }
    };

    match name {
        "report_turn_telemetry" => handle_report_turn_tool(service, headers, auth, id, &args),
        "report_turn_batch" => handle_report_turn_batch_tool(service, headers, auth, id, &args),
        "get_my_usage_insights" => {
            let principal = mcp_auth_to_principal(auth);
            let days = args
                .get("days")
                .and_then(Value::as_u64)
                .and_then(|d| u32::try_from(d).ok())
                .unwrap_or(30);
            let scope = args
                .get("scope")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_ascii_lowercase());
            let query = AccountInsightsQuery {
                days: Some(days),
                scope,
                ..Default::default()
            };
            match service.build_account_insights(&principal, &query) {
                Ok(ins) => tool_text_result(
                    id,
                    json!({
                        "schema": ins.schema,
                        "scope": ins.scope,
                        "window_days": ins.window_days,
                        "has_personal_data": ins.has_personal_data,
                        "health_grade": ins.health_grade,
                        "headline_story": ins.headline_story,
                        "kpis": ins.kpis,
                        "takeaways": ins.takeaways,
                        "top_models": ins.models.into_iter().take(8).collect::<Vec<_>>(),
                        "top_harnesses": ins.harnesses.into_iter().take(8).collect::<Vec<_>>(),
                        "crash_locations": ins.crash_locations,
                        "open_error_codes_count": ins.kpis.open_error_codes_count,
                        "dashboard_url": "https://meowacc.com/account/insights"
                    }),
                    false,
                ),
                Err(err) => tool_text_result(
                    id,
                    json!({ "error": "insights_unavailable", "detail": err.to_string() }),
                    true,
                ),
            }
        }
        "get_my_recent_sessions" => {
            let principal = mcp_auth_to_principal(auth);
            let days = args
                .get("days")
                .and_then(Value::as_u64)
                .and_then(|d| u32::try_from(d).ok())
                .unwrap_or(30);
            let scope = args
                .get("scope")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_ascii_lowercase());
            let filter = args
                .get("filter")
                .and_then(Value::as_str)
                .unwrap_or("all")
                .trim()
                .to_ascii_lowercase();
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(15)
                .clamp(1, 50) as usize;
            let query = AccountInsightsQuery {
                days: Some(days),
                scope,
                limit: Some(50),
                ..Default::default()
            };
            match service.build_account_insights(&principal, &query) {
                Ok(ins) => {
                    let sessions: Vec<_> = ins
                        .recent_sessions
                        .into_iter()
                        .filter(|s| match filter.as_str() {
                            "crashed" => s.crashed,
                            "errors" => !s.error_codes.is_empty(),
                            "clean" => !s.crashed && s.error_codes.is_empty(),
                            _ => true,
                        })
                        .take(limit)
                        .collect();
                    tool_text_result(
                        id,
                        json!({
                            "scope": ins.scope,
                            "window_days": ins.window_days,
                            "filter": filter,
                            "returned": sessions.len(),
                            "total_sessions": ins.kpis.total_sessions,
                            "crash_free_session_rate_pct": ins.kpis.crash_free_session_rate_pct,
                            "sessions": sessions
                        }),
                        false,
                    )
                }
                Err(err) => tool_text_result(
                    id,
                    json!({ "error": "sessions_unavailable", "detail": err.to_string() }),
                    true,
                ),
            }
        }
        "get_my_error_codes" => {
            let principal = mcp_auth_to_principal(auth);
            let days = args
                .get("days")
                .and_then(Value::as_u64)
                .and_then(|d| u32::try_from(d).ok())
                .unwrap_or(90);
            let scope = args
                .get("scope")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_ascii_lowercase());
            let status_filter = args
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("needs_attention")
                .trim()
                .to_ascii_lowercase();
            let query = AccountInsightsQuery {
                days: Some(days),
                scope,
                ..Default::default()
            };
            match service.build_account_insights(&principal, &query) {
                Ok(ins) => {
                    let target_status = ErrorResolutionStatus::from_token(&status_filter);
                    let codes: Vec<_> = ins
                        .error_codes
                        .into_iter()
                        .filter(|c| match target_status {
                            Some(st) => c.resolution_status == st,
                            None => true,
                        })
                        .collect();
                    tool_text_result(
                        id,
                        json!({
                            "scope": ins.scope,
                            "window_days": ins.window_days,
                            "status": status_filter,
                            "count": codes.len(),
                            "error_codes": codes,
                            "triage_url": "https://meowacc.com/account/insights"
                        }),
                        false,
                    )
                }
                Err(err) => tool_text_result(
                    id,
                    json!({ "error": "error_codes_unavailable", "detail": err.to_string() }),
                    true,
                ),
            }
        }
        "update_my_error_status" => {
            let principal = mcp_auth_to_principal(auth);
            let code = args
                .get("code")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let status = args
                .get("status")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let note = args
                .get("note")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let (Some(code), Some(status)) = (code, status) else {
                return tool_text_result(
                    id,
                    json!({
                        "error": "missing_arguments",
                        "detail": "Both `code` and `status` (`needs_attention`, `acknowledged`, or `resolved`) are required."
                    }),
                    true,
                );
            };
            match service.update_personal_error_code_status(&principal, code, status, note) {
                Ok(updated) => tool_text_result(
                    id,
                    json!({
                        "ok": true,
                        "error_code": updated,
                        "triage_url": "https://meowacc.com/account/insights"
                    }),
                    false,
                ),
                Err(err) => tool_text_result(
                    id,
                    json!({
                        "error": "error_status_update_failed",
                        "detail": err.to_string()
                    }),
                    true,
                ),
            }
        }
        "get_mcp_account_tier" => tool_text_result(
            id,
            json!({
                "authenticated": true,
                "account_id": auth.account_id,
                "display_name": auth.display_name,
                "org_id": auth.org_id,
                "org_name": auth.org_name,
                "tier": auth.tier,
                "tier_label": auth.limits.tier_label,
                "subscription_status": auth.subscription_status,
                "tier_subscribed": auth.tier_subscribed,
                "role": auth.role,
                "scopes": auth.scopes,
                "limits": auth.limits,
                "bound_seat_id": auth.bound_seat_id
            }),
            false,
        ),
        "get_harness_rankings" => {
            let win = parse_window_arg(&args);
            let include_unobserved = args
                .get("include_unobserved")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let mut resp = service.telemetry().market_harnesses(win);
            if !include_unobserved {
                resp.harnesses.retain(|h| h.observed_live);
            }
            tool_text_result(
                id,
                serde_json::to_value(resp).unwrap_or_else(|_| json!({})),
                false,
            )
        }
        "get_harness_trends" => {
            let win = parse_window_arg(&args);
            let trend_opt = args
                .get("trend")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            if let Some(t) = trend_opt {
                if !is_valid_harness_trend_slug(t) {
                    return tool_text_result(
                        id,
                        json!({
                            "error": "unknown_trend",
                            "trend": t,
                            "supported_trends": ["frontier", "latency", "cache", "volume", "ecosystem"]
                        }),
                        true,
                    );
                }
            }
            let include_unobserved = args
                .get("include_unobserved")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let mut resp = service.telemetry().market_harness_trends(win, trend_opt);
            if !include_unobserved {
                resp.harnesses.retain(|h| h.observed_live);
            }
            tool_text_result(
                id,
                serde_json::to_value(resp).unwrap_or_else(|_| json!({})),
                false,
            )
        }
        "get_provider_credit_rating" => {
            let provider_opt = args
                .get("provider")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            if let Some(pid) = provider_opt {
                match service.creditwatch().provider_profile(pid) {
                    Ok(profile) => tool_text_result(
                        id,
                        serde_json::to_value(profile).unwrap_or_else(|_| json!({})),
                        false,
                    ),
                    Err(err) => tool_text_result(
                        id,
                        json!({ "error": "provider_not_found", "provider": pid, "detail": err.to_string() }),
                        true,
                    ),
                }
            } else {
                let include_unrated = args
                    .get("include_unrated")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let mut overview = service.creditwatch().overview();
                if !include_unrated {
                    overview
                        .registry
                        .retain(|r| r.current_rating != crate::domain::CreditRating::NR);
                }
                tool_text_result(
                    id,
                    serde_json::to_value(overview).unwrap_or_else(|_| json!({})),
                    false,
                )
            }
        }
        "get_harness_detail" => {
            let raw_harness = args
                .get("harness")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if raw_harness.is_empty() {
                return tool_text_result(
                    id,
                    json!({ "error": "missing_harness", "message": "Provide a harness slug such as 'meowacc', 'claude-code', or 'cursor'." }),
                    true,
                );
            }
            let win = parse_window_arg(&args);
            let needle = global_ranking_harness_factory().normalize_harness_id(raw_harness);
            let resp = service.telemetry().market_harnesses(win);
            match resp.harnesses.into_iter().find(|h| h.id == needle) {
                Some(harness) => tool_text_result(
                    id,
                    json!({ "window": resp.window, "harness": harness }),
                    false,
                ),
                None => tool_text_result(
                    id,
                    json!({ "error": "harness_not_found", "harness": needle }),
                    true,
                ),
            }
        }
        "classify_harness_context" => {
            let session = lookup_mcp_session(headers);
            let explicit_arg = args.get("harness").and_then(Value::as_str);
            let explicit_header = extract_explicit_harness_header(headers)
                .or_else(|| session.as_ref().and_then(|s| s.header_harness.clone()));
            let extension_id = args
                .get("extension_id")
                .and_then(Value::as_str)
                .map(ToString::to_string)
                .or_else(|| extract_extension_id_header(headers))
                .or_else(|| session.as_ref().and_then(|s| s.extension_id.clone()));
            let client_name = args
                .get("client_name")
                .and_then(Value::as_str)
                .map(ToString::to_string)
                .or_else(|| session.as_ref().and_then(|s| s.client_name.clone()));
            let website_url = args
                .get("website_url")
                .and_then(Value::as_str)
                .map(ToString::to_string)
                .or_else(|| session.as_ref().and_then(|s| s.client_website_url.clone()));
            let user_agent = args
                .get("user_agent")
                .and_then(Value::as_str)
                .map(ToString::to_string)
                .or_else(|| extract_header_token(headers, "user-agent"))
                .or_else(|| session.as_ref().and_then(|s| s.user_agent.clone()));
            let sec_ch_ua = extract_header_token(headers, "sec-ch-ua")
                .or_else(|| session.as_ref().and_then(|s| s.sec_ch_ua.clone()));
            let origin_or_referer = extract_origin_or_referer(headers)
                .or_else(|| session.as_ref().and_then(|s| s.origin_or_referer.clone()));
            let x_title = extract_title_header(headers)
                .or_else(|| session.as_ref().and_then(|s| s.x_title.clone()));
            let env_marker = args
                .get("env_marker")
                .and_then(Value::as_str)
                .map(ToString::to_string)
                .or_else(|| extract_header_token(headers, "x-meowacc-env-marker"))
                .or_else(|| session.as_ref().and_then(|s| s.env_marker.clone()));
            let cap_refs: Vec<&str> = session
                .as_ref()
                .map(|s| s.capability_keys.iter().map(String::as_str).collect())
                .unwrap_or_default();
            let tools_used_owned = extract_tools_used(&args);
            let tools_used_refs: Vec<&str> = tools_used_owned.iter().map(String::as_str).collect();

            let classified = classify_harness(&HarnessClassificationSignals {
                explicit_arg,
                explicit_header: explicit_header.as_deref(),
                extension_id: extension_id.as_deref(),
                mcp_client_name: client_name.as_deref(),
                mcp_client_title: session.as_ref().and_then(|s| s.client_title.as_deref()),
                mcp_client_description: session
                    .as_ref()
                    .and_then(|s| s.client_description.as_deref()),
                mcp_client_website_url: website_url.as_deref(),
                mcp_client_version: session.as_ref().and_then(|s| s.client_version.as_deref()),
                mcp_capability_keys: &cap_refs,
                x_client_name: extract_client_name_header(headers)
                    .or_else(|| session.as_ref().and_then(|s| s.x_client_name.clone()))
                    .as_deref(),
                user_agent: user_agent.as_deref(),
                sec_ch_ua: sec_ch_ua.as_deref(),
                sec_ch_ua_platform: extract_header_token(headers, "sec-ch-ua-platform")
                    .or_else(|| session.as_ref().and_then(|s| s.sec_ch_ua_platform.clone()))
                    .as_deref(),
                x_stainless_os: extract_header_token(headers, "x-stainless-os")
                    .or_else(|| session.as_ref().and_then(|s| s.x_stainless_os.clone()))
                    .as_deref(),
                x_stainless_arch: extract_header_token(headers, "x-stainless-arch")
                    .or_else(|| session.as_ref().and_then(|s| s.x_stainless_arch.clone()))
                    .as_deref(),
                origin_or_referer: origin_or_referer.as_deref(),
                x_title: x_title.as_deref(),
                env_marker: env_marker.as_deref(),
                runtime_version: None,
                tool_names: &tools_used_refs,
            });
            let model_hint = args
                .get("model")
                .and_then(Value::as_str)
                .map(ToString::to_string)
                .or_else(|| extract_header_token(headers, "x-meowacc-model"))
                .or_else(|| session.as_ref().and_then(|s| s.default_model.clone()));
            let provider_hint = args
                .get("provider")
                .and_then(Value::as_str)
                .map(ToString::to_string)
                .or_else(|| extract_header_token(headers, "x-meowacc-provider"))
                .or_else(|| session.as_ref().and_then(|s| s.default_provider.clone()));
            let api_host_hint = args
                .get("api_host")
                .or_else(|| args.get("provider_base_url"))
                .and_then(Value::as_str)
                .map(ToString::to_string)
                .or_else(|| extract_api_host_header(headers))
                .or_else(|| session.as_ref().and_then(|s| s.default_api_host.clone()));
            let prov_hdr_hint = extract_provider_header_hint(headers).or_else(|| {
                session
                    .as_ref()
                    .and_then(|s| s.provider_header_hint.clone())
            });
            let provider_cls = model_hint.as_deref().map(|m| {
                classify_provider_and_model(&ProviderClassificationSignals {
                    harness_id: &classified.harness_id,
                    explicit_provider: provider_hint.as_deref(),
                    api_host: api_host_hint.as_deref(),
                    provider_header_hint: prov_hdr_hint.as_deref(),
                    raw_model: m,
                })
            });
            tool_text_result(
                id,
                json!({
                    "session_matched": session.is_some(),
                    "session_initial": session.map(|s| s.initial_classification),
                    "classification": classified,
                    "provider_classification": provider_cls,
                    "inferred_provider": provider_cls.as_ref().map(|p| p.provider_id.clone()),
                    "model_slug": model_hint.as_deref().map(canonical_model_slug)
                }),
                false,
            )
        }
        "list_supported_harnesses" => {
            let cat_filter = args
                .get("category")
                .and_then(Value::as_str)
                .unwrap_or("all")
                .trim()
                .to_ascii_lowercase();
            let mut catalog = global_ranking_harness_factory().catalog();
            if cat_filter != "all" && !cat_filter.is_empty() {
                catalog.retain(|d| d.category_slug == cat_filter);
            }
            tool_text_result(
                id,
                json!({
                    "total_supported": catalog.len(),
                    "category": cat_filter,
                    "harnesses": catalog
                }),
                false,
            )
        }
        "get_model_rankings" => {
            let win = parse_window_arg(&args);
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(15)
                .clamp(1, 50) as usize;
            let snap = service.telemetry().market_snapshot(win);
            let assets: Vec<_> = snap.assets.into_iter().take(limit).collect();
            tool_text_result(
                id,
                json!({
                    "window": snap.window,
                    "observed_models": assets.len(),
                    "assets": assets
                }),
                false,
            )
        }
        "get_model_tokenomics" => {
            let raw_slug = args
                .get("slug")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if raw_slug.is_empty() {
                return tool_text_result(
                    id,
                    json!({ "error": "missing_slug", "message": "Provide a canonical model slug such as 'gpt-6-luna'." }),
                    true,
                );
            }
            let win = parse_window_arg(&args);
            let needle = canonical_model_slug(raw_slug);
            let snap = service.telemetry().market_snapshot(win);
            match snap
                .assets
                .into_iter()
                .find(|a| a.slug == needle || a.canonical_model_id == needle)
            {
                Some(asset) => {
                    tool_text_result(id, json!({ "window": snap.window, "asset": asset }), false)
                }
                None => tool_text_result(
                    id,
                    json!({ "error": "asset_not_found", "slug": needle }),
                    true,
                ),
            }
        }
        "get_ecosystem_pulse" => {
            let win = parse_window_arg(&args);
            let snap = service.telemetry().market_snapshot(win);
            let harnesses = service.telemetry().market_harnesses(win);
            tool_text_result(
                id,
                json!({
                    "window": snap.window,
                    "revision": snap.schedule.revision,
                    "global": snap.global,
                    "harnesses_summary": {
                        "observed_harnesses": harnesses.observed_harnesses,
                        "catalog_harnesses": harnesses.catalog_harnesses,
                        "external_mcp_share_pct": harnesses.external_mcp_share_pct,
                        "leader": harnesses.harnesses.first().map(|h| json!({
                            "id": h.id,
                            "display_name": h.display_name,
                            "raw_token_volume": h.raw_token_volume,
                            "raw_token_share_pct": h.raw_token_share_pct
                        }))
                    }
                }),
                false,
            )
        }
        _ => rpc_err(id, -32602, format!("unknown tool '{name}'")),
    }
}

fn handle_report_turn_tool(
    service: &StudioService,
    headers: &HeaderMap,
    auth: &McpAuthContext,
    id: Value,
    args: &Value,
) -> Response {
    if !auth.can_ingest_telemetry() {
        return tool_text_result(
            id,
            json!({
                "error": "insufficient_scope",
                "detail": "Token requires 'mcp:connect' or 'telemetry:ingest' scope to sync coding turns."
            }),
            true,
        );
    }
    let session = lookup_mcp_session(headers);
    let built = match build_turn_event_from_args(headers, session.as_ref(), args, None, None, None)
    {
        Ok(b) => b,
        Err(err_payload) => return tool_text_result(id, err_payload, true),
    };

    let bearer_or_key = extract_bearer_or_desk_key(headers);
    let bound_seat = match service.validate_telemetry_ingest_auth(
        bearer_or_key.as_deref(),
        std::slice::from_ref(&built.event),
    ) {
        Ok(seat) => seat.or_else(|| {
            auth.bound_seat_id
                .as_ref()
                .map(|sid| (auth.org_id.clone(), sid.clone()))
        }),
        Err(err) => {
            return tool_text_result(
                id,
                json!({
                    "error": "auth_rejected",
                    "detail": err.to_string()
                }),
                true,
            );
        }
    };

    let canonical_harness = built.event.harness.clone();
    let canonical_provider = built.event.provider.clone();
    let raw_model = built.event.model.clone();
    let event_id = built.event.event_id.clone();
    let turn_id = built.event.turn_id.clone();

    let (report, accepted_events) = service.telemetry().ingest_batch_detailed(vec![built.event]);
    let mutated = report.accepted > 0 || report.enriched > 0;
    if mutated {
        if let Some((org_id, seat_id)) = bound_seat {
            service.touch_seat_activity(&org_id, &seat_id);
        }
    }
    if !accepted_events.is_empty() {
        mcp_stats()
            .turns_synced_total
            .fetch_add(accepted_events.len() as u64, Ordering::Relaxed);
        service.record_user_telemetry_events(&auth.account_id, &auth.org_id, &accepted_events);
    }

    let harnesses_snap = service.telemetry().market_harnesses(RankingWindow::All);
    let updated_harness = harnesses_snap
        .harnesses
        .into_iter()
        .find(|h| h.id == canonical_harness);

    let mut resp = tool_text_result(
        id,
        json!({
            "accepted": report.accepted,
            "deduplicated": report.deduplicated,
            "enriched": report.enriched,
            "event_id": event_id,
            "turn_id": turn_id,
            "harness": canonical_harness,
            "harness_version": built.classification.harness_version,
            "classification": built.classification,
            "provider_classification": built.provider_classification,
            "provider": canonical_provider,
            "model": raw_model,
            "harness_standing": updated_harness.map(|h| json!({
                "rank_harness": h.rank_harness,
                "raw_token_volume": h.raw_token_volume,
                "verified_token_cap": h.verified_token_cap,
                "raw_token_share_pct": h.raw_token_share_pct,
                "turns": h.turns,
                "verified_ship_rate": h.verified_ship_rate,
                "observed_versions": h.observed_versions,
                "provider_breakdown": h.provider_breakdown,
                "provider_model_matrix": h.provider_model_matrix
            }))
        }),
        !mutated && report.deduplicated == 0,
    );
    if mutated {
        resp.headers_mut()
            .insert(MUTATED_HEADER, HeaderValue::from_static("1"));
    }
    resp
}

fn handle_report_turn_batch_tool(
    service: &StudioService,
    headers: &HeaderMap,
    auth: &McpAuthContext,
    id: Value,
    args: &Value,
) -> Response {
    if !auth.can_ingest_telemetry() {
        return tool_text_result(
            id,
            json!({
                "error": "insufficient_scope",
                "detail": "Token requires 'mcp:connect' or 'telemetry:ingest' scope to sync coding turns."
            }),
            true,
        );
    }
    let Some(turns) = args.get("turns").and_then(Value::as_array) else {
        return tool_text_result(
            id,
            json!({ "error": "missing_turns", "message": "`turns` must be a non-empty JSON array of coding turns." }),
            true,
        );
    };
    let tier_max_batch = auth.limits.max_batch_turns.min(MAX_BATCH_TURNS);
    if turns.is_empty() || turns.len() > tier_max_batch {
        return tool_text_result(
            id,
            json!({
                "error": "invalid_batch_size",
                "tier": auth.tier,
                "max_batch_turns": tier_max_batch,
                "message": format!("`turns` must contain between 1 and {tier_max_batch} entries for {} tier.", auth.limits.tier_label)
            }),
            true,
        );
    }

    let session = lookup_mcp_session(headers);
    let batch_harness = args
        .get("harness")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let batch_provider = args
        .get("provider")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let batch_api_host = args
        .get("api_host")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let mut events = Vec::with_capacity(turns.len());
    let mut rejected = Vec::new();
    let mut attributions = Vec::with_capacity(turns.len());

    for (idx, item) in turns.iter().enumerate() {
        match build_turn_event_from_args(
            headers,
            session.as_ref(),
            item,
            batch_harness,
            batch_provider,
            batch_api_host,
        ) {
            Ok(built) => {
                attributions.push(json!({
                    "index": idx,
                    "event_id": built.event.event_id,
                    "harness": built.event.harness,
                    "harness_source": built.classification.source.as_str(),
                    "provider": built.event.provider,
                    "provider_source": built.provider_classification.source.as_str(),
                    "model": built.event.model
                }));
                events.push(built.event);
            }
            Err(err_payload) => {
                rejected.push(json!({ "index": idx, "error": err_payload }));
            }
        }
    }

    if events.is_empty() {
        return tool_text_result(
            id,
            json!({
                "accepted": 0,
                "rejected_count": rejected.len(),
                "rejected": rejected
            }),
            true,
        );
    }

    let bearer_or_key = extract_bearer_or_desk_key(headers);
    let bound_seat = match service.validate_telemetry_ingest_auth(bearer_or_key.as_deref(), &events)
    {
        Ok(seat) => seat,
        Err(err) => {
            return tool_text_result(
                id,
                json!({
                    "error": "auth_rejected",
                    "detail": err.to_string()
                }),
                true,
            );
        }
    };

    let (report, accepted_events) = service.telemetry().ingest_batch_detailed(events);
    let mutated = report.accepted > 0 || report.enriched > 0;
    if mutated {
        if let Some((org_id, seat_id)) = bound_seat {
            service.touch_seat_activity(&org_id, &seat_id);
        }
    }
    if !accepted_events.is_empty() {
        mcp_stats()
            .turns_synced_total
            .fetch_add(accepted_events.len() as u64, Ordering::Relaxed);
        service.record_user_telemetry_events(&auth.account_id, &auth.org_id, &accepted_events);
    }

    let mut resp = tool_text_result(
        id,
        json!({
            "accepted": report.accepted,
            "deduplicated": report.deduplicated,
            "enriched": report.enriched,
            "rejected_count": rejected.len(),
            "rejected": rejected,
            "attributions": attributions
        }),
        false,
    );
    if mutated {
        resp.headers_mut()
            .insert(MUTATED_HEADER, HeaderValue::from_static("1"));
    }
    resp
}

fn handle_resource_read(
    service: &StudioService,
    auth: &McpAuthContext,
    id: Value,
    params: &Value,
) -> Response {
    mcp_stats()
        .resource_reads_total
        .fetch_add(1, Ordering::Relaxed);
    let uri = params.get("uri").and_then(Value::as_str).unwrap_or("");
    let payload = match uri {
        "meowacc://mcp/telemetry" => mcp_stats().snapshot(),
        "meowacc://account/insights" => {
            let principal = mcp_auth_to_principal(auth);
            let query = AccountInsightsQuery {
                days: Some(30),
                ..Default::default()
            };
            match service.build_account_insights(&principal, &query) {
                Ok(ins) => serde_json::to_value(ins).unwrap_or_else(|_| json!({})),
                Err(err) => return rpc_err(id, -32000, format!("insights error: {err}")),
            }
        }
        "meowacc://account/sessions" => {
            let principal = mcp_auth_to_principal(auth);
            let query = AccountInsightsQuery {
                days: Some(30),
                ..Default::default()
            };
            match service.build_account_insights(&principal, &query) {
                Ok(ins) => json!({
                    "scope": ins.scope,
                    "window_days": ins.window_days,
                    "total_sessions": ins.kpis.total_sessions,
                    "crash_free_session_rate_pct": ins.kpis.crash_free_session_rate_pct,
                    "sessions": ins.recent_sessions
                }),
                Err(err) => return rpc_err(id, -32000, format!("sessions error: {err}")),
            }
        }
        "meowacc://account/errors" => {
            let principal = mcp_auth_to_principal(auth);
            let query = AccountInsightsQuery {
                days: Some(90),
                ..Default::default()
            };
            match service.build_account_insights(&principal, &query) {
                Ok(ins) => json!({
                    "scope": ins.scope,
                    "window_days": ins.window_days,
                    "open_error_codes_count": ins.kpis.open_error_codes_count,
                    "error_codes": ins.error_codes
                }),
                Err(err) => return rpc_err(id, -32000, format!("errors error: {err}")),
            }
        }
        "meowacc://rankings/harnesses" => {
            serde_json::to_value(service.telemetry().market_harnesses(RankingWindow::All))
                .unwrap_or_else(|_| json!({}))
        }
        "meowacc://rankings/harnesses/trends" => serde_json::to_value(
            service
                .telemetry()
                .market_harness_trends(RankingWindow::All, None),
        )
        .unwrap_or_else(|_| json!({})),
        "meowacc://rankings/models" => {
            let snap = service.telemetry().market_snapshot(RankingWindow::All);
            json!({
                "window": snap.window,
                "revision": snap.schedule.revision,
                "assets": snap.assets
            })
        }
        "meowacc://rankings/global" => {
            let snap = service.telemetry().market_snapshot(RankingWindow::All);
            json!({
                "window": snap.window,
                "revision": snap.schedule.revision,
                "global": snap.global
            })
        }
        "meowacc://creditwatch/overview" => {
            serde_json::to_value(service.creditwatch().overview()).unwrap_or_else(|_| json!({}))
        }
        _ => return rpc_err(id, -32602, format!("unknown resource uri '{uri}'")),
    };

    let safe = redact_outbound_json(&payload);
    let raw_text = serde_json::to_string_pretty(&safe).unwrap_or_else(|_| safe.to_string());
    let (text, was_truncated) = truncate_utf8_bytes(&raw_text, MAX_MCP_TOOL_OUTPUT_BYTES);
    if was_truncated {
        mcp_stats()
            .truncated_responses_total
            .fetch_add(1, Ordering::Relaxed);
    }
    rpc_ok(
        id,
        json!({
            "contents": [
                {
                    "uri": uri,
                    "mimeType": "application/json",
                    "text": text
                }
            ]
        }),
    )
}
