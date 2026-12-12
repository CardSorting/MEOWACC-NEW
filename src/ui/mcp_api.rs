// [LAYER: UI]
//! MEOW/ACC Streamable HTTP MCP Server (`/mcp`, `/.well-known/mcp.json`).
//!
//! Enables external AI coding harnesses (Claude Code, Cursor, Codex CLI, Windsurf,
//! Antigravity, Cline, Roo Code, OpenCode, Aider, Zed AI, Continue, custom harnesses)
//! to sync zero-PII verified turn telemetry and query live ecosystem tokenomics over
//! standard Model Context Protocol (MCP 2025-03-26 Streamable HTTP JSON-RPC 2.0).

use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

use axum::{
    extract::State,
    http::{header, HeaderMap, HeaderName, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::core::StudioService;
use crate::domain::{
    canonical_model_slug, classify_harness, global_ranking_harness_factory,
    global_ranking_provider_factory, validate_zero_pii_event, BillingKind, DagAndToolsMetrics,
    ErgonomicsMetrics, ExecutionFlowMetrics, HarnessClassification, HarnessClassificationSignals,
    PostureKind, PrefixStabilityKind, RankingWindow, SafetyAndOutcomeMetrics, TelemetryEvent,
    TokenAndCacheMetrics, TurnKind, TurnOutcome, TELEMETRY_SCHEMA_V2,
};
use crate::plumbing::sha256_hex;

const MCP_PROTOCOL_VERSION: &str = "2025-03-26";
const MCP_SERVER_NAME: &str = "meowacc-telemetry-mcp";
const MCP_SERVER_VERSION: &str = "1.0.0";
const MUTATED_HEADER: HeaderName = HeaderName::from_static("x-meowacc-telemetry-mutated");
const MAX_MCP_SESSIONS: usize = 8_192;

#[derive(Debug, Clone)]
struct McpSessionContext {
    client_name: Option<String>,
    client_title: Option<String>,
    client_version: Option<String>,
    header_harness: Option<String>,
    default_provider: Option<String>,
    default_model: Option<String>,
    user_agent: Option<String>,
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

fn extract_explicit_harness_header(headers: &HeaderMap) -> Option<String> {
    extract_header_token(headers, "x-meowacc-harness")
        .or_else(|| extract_header_token(headers, "x-agent-harness"))
        .or_else(|| extract_header_token(headers, "x-client-harness"))
}

fn extract_origin_or_referer(headers: &HeaderMap) -> Option<String> {
    extract_header_token(headers, "http-referer")
        .or_else(|| extract_header_token(headers, "referer"))
        .or_else(|| extract_header_token(headers, "origin"))
}

pub fn mcp_router() -> Router<StudioService> {
    Router::new()
        .route(
            "/mcp",
            get(mcp_discovery_handler)
                .post(mcp_jsonrpc_handler)
                .options(mcp_options_handler),
        )
        .route("/.well-known/mcp.json", get(mcp_discovery_handler))
}

fn attach_mcp_cors(mut resp: Response) -> Response {
    let hdrs = resp.headers_mut();
    hdrs.insert(
        header::ACCESS_CONTROL_ALLOW_ORIGIN,
        HeaderValue::from_static("*"),
    );
    hdrs.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static("GET, POST, OPTIONS"),
    );
    hdrs.insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        HeaderValue::from_static(
            "Content-Type, Accept, Authorization, Mcp-Session-Id, Mcp-Protocol-Version, X-MEOWACC-Harness, X-MEOWACC-Provider, X-MEOWACC-Model, X-MEOWACC-Desk-Key",
        ),
    );
    hdrs.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp
}

async fn mcp_options_handler() -> Response {
    attach_mcp_cors(StatusCode::NO_CONTENT.into_response())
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
        "supportedHarnessesCount": harnesses.len(),
        "tools": [
            "report_turn_telemetry",
            "get_harness_rankings",
            "get_harness_detail",
            "classify_harness_context",
            "get_model_rankings",
            "get_model_tokenomics",
            "get_ecosystem_pulse"
        ],
        "resources": [
            "meowacc://rankings/harnesses",
            "meowacc://rankings/models",
            "meowacc://rankings/global"
        ]
    });
    attach_mcp_cors((StatusCode::OK, Json(payload)).into_response())
}

#[derive(Debug, Deserialize)]
struct JsonRpcRequest {
    #[allow(dead_code)]
    jsonrpc: Option<String>,
    #[serde(default)]
    id: Option<Value>,
    method: String,
    #[serde(default)]
    params: Value,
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

async fn mcp_jsonrpc_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Json(req): Json<JsonRpcRequest>,
) -> Response {
    let is_notification = req.id.is_none();
    let id = req.id.unwrap_or(Value::Null);

    match req.method.as_str() {
        "initialize" => {
            let requested_version = req
                .params
                .get("protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or(MCP_PROTOCOL_VERSION);
            let negotiated = if requested_version == "2024-11-05" {
                "2024-11-05"
            } else {
                MCP_PROTOCOL_VERSION
            };

            let client_info = req.params.get("clientInfo");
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
            let client_version = client_info
                .and_then(|c| c.get("version"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string);

            let header_harness = extract_explicit_harness_header(&headers);
            let user_agent = extract_header_token(&headers, "user-agent");
            let origin_or_referer = extract_origin_or_referer(&headers);
            let x_title = extract_header_token(&headers, "x-title");
            let default_provider = extract_header_token(&headers, "x-meowacc-provider");
            let default_model = extract_header_token(&headers, "x-meowacc-model");

            let initial_classification = classify_harness(&HarnessClassificationSignals {
                explicit_arg: None,
                explicit_header: header_harness.as_deref(),
                mcp_client_name: client_name.as_deref(),
                mcp_client_title: client_title.as_deref(),
                mcp_client_version: client_version.as_deref(),
                user_agent: user_agent.as_deref(),
                origin_or_referer: origin_or_referer.as_deref(),
                x_title: x_title.as_deref(),
                runtime_version: None,
                tool_names: &[],
            });

            let now_ms = Utc::now().timestamp_millis().max(0) as u64;
            let session_id = format!(
                "meow-{}",
                &sha256_hex(
                    format!(
                        "{}:{}:{}:{}",
                        Utc::now().timestamp_nanos_opt().unwrap_or(0),
                        negotiated,
                        initial_classification.harness_id,
                        client_name.as_deref().unwrap_or("")
                    )
                    .as_bytes()
                )[..16]
            );
            save_mcp_session(
                session_id.clone(),
                McpSessionContext {
                    client_name,
                    client_title,
                    client_version,
                    header_harness,
                    default_provider,
                    default_model,
                    user_agent,
                    origin_or_referer,
                    x_title,
                    initial_classification: initial_classification.clone(),
                    last_seen_ms: now_ms,
                },
            );

            let mut resp = rpc_ok(
                id,
                json!({
                    "protocolVersion": negotiated,
                    "capabilities": {
                        "tools": { "listChanged": false },
                        "resources": { "subscribe": false, "listChanged": false },
                        "prompts": { "listChanged": false }
                    },
                    "serverInfo": {
                        "name": MCP_SERVER_NAME,
                        "version": MCP_SERVER_VERSION
                    },
                    "_meta": {
                        "detectedHarness": initial_classification
                    },
                    "instructions": format!(
                        "MEOW/ACC Ecosystem Telemetry & Tokenomics MCP Server (auto-identified session harness: '{}'). Call `report_turn_telemetry` after completing coding turns with structural-only counts (zero prompts, zero source code, zero file paths) — harness and upstream provider are automatically inferred when omitted.",
                        initial_classification.harness_id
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
        "tools/list" => rpc_ok(id, json!({ "tools": mcp_tools_schema() })),
        "tools/call" => handle_tool_call(&service, &headers, id, &req.params),
        "resources/list" => rpc_ok(
            id,
            json!({
                "resources": [
                    {
                        "uri": "meowacc://rankings/harnesses",
                        "name": "AI Coding Harness Token Rankings",
                        "description": "Live token volume, Verified Token Cap (vTOK), ship rate, KV-cache hit rate, and top models across all AI coding harnesses.",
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
                    }
                ]
            }),
        ),
        "resources/read" => handle_resource_read(&service, id, &req.params),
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
                    }
                ]
            }),
        ),
        "prompts/get" => {
            let name = req.params.get("name").and_then(Value::as_str).unwrap_or("");
            if name != "sync-coding-turn" {
                return rpc_err(id, -32602, format!("unknown prompt '{name}'"));
            }
            let harness = req
                .params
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
                                    "After finishing this coding turn, call the `report_turn_telemetry` MCP tool with harness=\"{harness}\", provider, model, outcome, duration_ms, prompt_tokens, cached_prompt_tokens, completion_tokens, lines_added, lines_removed, and billing_kind. Never include prompts, source code, file paths, or secrets."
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
    }
}

fn mcp_tools_schema() -> Value {
    json!([
        {
            "name": "report_turn_telemetry",
            "description": "Sync one zero-PII verified coding turn from any external AI coding harness (Claude Code, Cursor, Codex CLI, Windsurf, Antigravity, Cline, Roo Code, OpenCode, Aider, Zed AI, Continue, or custom) into MEOW/ACC live harness & model rankings. Strict zero-PII firewall: structural counts only; never send prompts, source code, file paths, or secrets.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "harness": {
                        "type": "string",
                        "description": "Harness identifier (e.g. 'claude-code', 'cursor', 'codex-cli', 'windsurf', 'antigravity', 'cline', 'roo-code', 'opencode', 'aider', 'zed-ai', 'continue', or your custom slug). Optional if X-MEOWACC-Harness header is configured."
                    },
                    "harness_version": { "type": "string", "description": "Optional harness version string (e.g. '1.0.24')." },
                    "provider": { "type": "string", "description": "Optional inference provider slug (e.g. 'anthropic', 'openai', 'openrouter', 'google', 'deepseek', 'ollama'). Automatically inferred from model + harness if omitted or 'auto'." },
                    "model": { "type": "string", "description": "Model identifier (e.g. 'claude-sonnet-4.5', 'gpt-5.6-terra', 'gemini-2.5-pro', 'deepseek-r1'). Optional if X-MEOWACC-Model header is set." },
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
                    "duration_ms": { "type": "integer", "minimum": 0, "description": "Total turn wall-clock latency in milliseconds." },
                    "ttft_ms": { "type": "integer", "minimum": 0, "description": "Optional time-to-first-token in milliseconds." },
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
                    "turn_id": { "type": "string", "description": "Optional idempotent turn identifier." },
                    "timestamp_ms": { "type": "integer", "description": "Optional Unix epoch milliseconds; defaults to server UTC now." }
                },
                "required": ["model"]
            }
        },
        {
            "name": "get_harness_rankings",
            "description": "Retrieve live ecosystem rankings showing which AI coding harnesses are processing the most tokens, which providers & models each harness is routing to, Verified Token Cap (vTOK), ship rates, and KV-cache hit rates.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "window": { "type": "string", "enum": ["24h", "7d", "30d", "all"], "default": "all" },
                    "include_unobserved": { "type": "boolean", "default": false }
                }
            }
        },
        {
            "name": "get_harness_detail",
            "description": "Inspect a single AI coding harness (e.g. 'heav3ns-code', 'claude-code', 'cursor', 'codex-cli') to see its exact provider routing breakdown, (Provider, Model) token matrix, ship rates, latency, and BYOK/local capabilities.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "harness": { "type": "string", "description": "Harness identifier or alias (e.g. 'heav3ns-code', 'claude-code', 'cursor', 'codex-cli')." },
                    "window": { "type": "string", "enum": ["24h", "7d", "30d", "all"], "default": "all" }
                },
                "required": ["harness"]
            }
        },
        {
            "name": "classify_harness_context",
            "description": "Inspect what coding harness, version, classification source, confidence score, and inferred provider MEOW/ACC detects for the active MCP session or sample signals.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "harness": { "type": "string", "description": "Optional harness override to test." },
                    "client_name": { "type": "string", "description": "Optional MCP clientInfo.name to test." },
                    "user_agent": { "type": "string", "description": "Optional HTTP User-Agent string to test." },
                    "model": { "type": "string", "description": "Optional model identifier to test provider inference." },
                    "provider": { "type": "string", "description": "Optional provider override to test." }
                }
            }
        },
        {
            "name": "get_model_rankings",
            "description": "Retrieve live CoinMarketCap-style Verified Token Cap rankings for observed AI coding models.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "window": { "type": "string", "enum": ["24h", "7d", "30d", "all"], "default": "all" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 50, "default": 15 }
                }
            }
        },
        {
            "name": "get_model_tokenomics",
            "description": "Inspect deep tokenomics, 5-pillar velocity breakdown, bottleneck diagnosis, and cross-provider venues for a single canonical model slug (e.g. 'gpt-6-luna').",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "slug": { "type": "string", "description": "Canonical model slug such as 'gpt-6-luna'." },
                    "window": { "type": "string", "enum": ["24h", "7d", "30d", "all"], "default": "all" }
                },
                "required": ["slug"]
            }
        },
        {
            "name": "get_ecosystem_pulse",
            "description": "Fetch global MEOW/ACC ecosystem pulse: total raw tokens, Verified Token Cap, observed harnesses, models, exchanges, and MEOW-10 composite index.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "window": { "type": "string", "enum": ["24h", "7d", "30d", "all"], "default": "all" }
                }
            }
        }
    ])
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
    let text = serde_json::to_string_pretty(&payload).unwrap_or_else(|_| payload.to_string());
    rpc_ok(
        id,
        json!({
            "content": [{ "type": "text", "text": text }],
            "structuredContent": payload,
            "isError": is_error
        }),
    )
}

fn handle_tool_call(
    service: &StudioService,
    headers: &HeaderMap,
    id: Value,
    params: &Value,
) -> Response {
    let name = params.get("name").and_then(Value::as_str).unwrap_or("");
    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));

    match name {
        "report_turn_telemetry" => handle_report_turn_tool(service, headers, id, &args),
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
        "get_harness_detail" => {
            let raw_harness = args
                .get("harness")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if raw_harness.is_empty() {
                return tool_text_result(
                    id,
                    json!({ "error": "missing_harness", "message": "Provide a harness slug such as 'heav3ns-code', 'claude-code', or 'cursor'." }),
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
            let client_name = args
                .get("client_name")
                .and_then(Value::as_str)
                .map(ToString::to_string)
                .or_else(|| session.as_ref().and_then(|s| s.client_name.clone()));
            let user_agent = args
                .get("user_agent")
                .and_then(Value::as_str)
                .map(ToString::to_string)
                .or_else(|| extract_header_token(headers, "user-agent"))
                .or_else(|| session.as_ref().and_then(|s| s.user_agent.clone()));
            let origin_or_referer = extract_origin_or_referer(headers)
                .or_else(|| session.as_ref().and_then(|s| s.origin_or_referer.clone()));
            let x_title = extract_header_token(headers, "x-title")
                .or_else(|| session.as_ref().and_then(|s| s.x_title.clone()));
            let classified = classify_harness(&HarnessClassificationSignals {
                explicit_arg,
                explicit_header: explicit_header.as_deref(),
                mcp_client_name: client_name.as_deref(),
                mcp_client_title: session.as_ref().and_then(|s| s.client_title.as_deref()),
                mcp_client_version: session.as_ref().and_then(|s| s.client_version.as_deref()),
                user_agent: user_agent.as_deref(),
                origin_or_referer: origin_or_referer.as_deref(),
                x_title: x_title.as_deref(),
                runtime_version: None,
                tool_names: &[],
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
            let inferred_provider = model_hint.as_deref().map(|m| {
                let raw_p = global_ranking_harness_factory().infer_provider_for_harness_and_model(
                    &classified.harness_id,
                    provider_hint.as_deref(),
                    m,
                );
                global_ranking_provider_factory().normalize_provider_id(&raw_p)
            });
            tool_text_result(
                id,
                json!({
                    "session_matched": session.is_some(),
                    "session_initial": session.map(|s| s.initial_classification),
                    "classification": classified,
                    "inferred_provider": inferred_provider,
                    "model_slug": model_hint.as_deref().map(canonical_model_slug)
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
    id: Value,
    args: &Value,
) -> Response {
    let session = lookup_mcp_session(headers);
    let explicit_arg_harness = args
        .get("harness")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let explicit_header_harness = extract_explicit_harness_header(headers)
        .or_else(|| session.as_ref().and_then(|s| s.header_harness.clone()));
    let req_ua = extract_header_token(headers, "user-agent")
        .or_else(|| session.as_ref().and_then(|s| s.user_agent.clone()));
    let req_origin = extract_origin_or_referer(headers)
        .or_else(|| session.as_ref().and_then(|s| s.origin_or_referer.clone()));
    let req_x_title = extract_header_token(headers, "x-title")
        .or_else(|| session.as_ref().and_then(|s| s.x_title.clone()));
    let tools_used_owned: Vec<String> = args
        .get("tools_used")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .take(32)
                .collect()
        })
        .unwrap_or_default();
    let tools_used_refs: Vec<&str> = tools_used_owned.iter().map(String::as_str).collect();

    // Still validate explicit placeholder harness names directly so `mock-harness` is rejected rather than silently swallowed.
    if let Some(raw_arg) = explicit_arg_harness {
        if crate::domain::is_placeholder_harness(raw_arg) {
            return tool_text_result(
                id,
                json!({
                    "error": "privacy_or_validation_rejected",
                    "detail": format!("placeholder_harness_rejected: '{raw_arg}' is a synthetic or test harness name")
                }),
                true,
            );
        }
    }

    let classification = classify_harness(&HarnessClassificationSignals {
        explicit_arg: explicit_arg_harness,
        explicit_header: explicit_header_harness.as_deref(),
        mcp_client_name: session.as_ref().and_then(|s| s.client_name.as_deref()),
        mcp_client_title: session.as_ref().and_then(|s| s.client_title.as_deref()),
        mcp_client_version: session.as_ref().and_then(|s| s.client_version.as_deref()),
        user_agent: req_ua.as_deref(),
        origin_or_referer: req_origin.as_deref(),
        x_title: req_x_title.as_deref(),
        runtime_version: None,
        tool_names: &tools_used_refs,
    });
    let raw_harness = classification.harness_id.clone();

    let raw_model = args
        .get("model")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .or_else(|| extract_header_token(headers, "x-meowacc-model"))
        .or_else(|| session.as_ref().and_then(|s| s.default_model.clone()))
        .unwrap_or_default();
    if raw_model.is_empty() {
        return tool_text_result(
            id,
            json!({
                "error": "missing_required_fields",
                "message": "`model` is required for report_turn_telemetry (or set X-MEOWACC-Model header)."
            }),
            true,
        );
    }

    let raw_provider_opt = args
        .get("provider")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .or_else(|| extract_header_token(headers, "x-meowacc-provider"))
        .or_else(|| session.as_ref().and_then(|s| s.default_provider.clone()));

    let harness_factory = global_ranking_harness_factory();
    let inferred_provider = harness_factory.infer_provider_for_harness_and_model(
        &raw_harness,
        raw_provider_opt.as_deref(),
        &raw_model,
    );
    let raw_provider = inferred_provider.as_str();
    let raw_model = raw_model.as_str();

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

    let billing_kind = match args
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
    let estimated_usd = if billing_kind == BillingKind::Metered {
        args.get("estimated_usd").and_then(Value::as_f64)
    } else {
        None
    };

    let provider_factory = global_ranking_provider_factory();
    let canonical_harness = harness_factory.normalize_harness_id(&raw_harness);
    let canonical_provider = provider_factory.normalize_provider_id(raw_provider);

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
        .map(|s| {
            // Hash any raw session string defensively so raw user ids never enter storage
            format!("s-{}", &sha256_hex(s.as_bytes())[..16])
        })
        .unwrap_or_else(|| format!("mcp-{}", &canonical_harness));

    let harness_version = args
        .get("harness_version")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| classification.harness_version.clone());

    let ev = TelemetryEvent {
        schema: TELEMETRY_SCHEMA_V2.to_string(),
        event_id: event_id.clone(),
        turn_id: turn_id.clone(),
        frame_index: 1,
        timestamp_ms,
        provider: canonical_provider.clone(),
        model: raw_model.to_string(),
        harness: canonical_harness.clone(),
        harness_version,
        runtime_version: format!("mcp/{MCP_SERVER_VERSION}"),
        app_version: MCP_SERVER_VERSION.to_string(),
        arch: String::new(),
        os_family: String::new(),
        client_install_hash: format!("mcp-{canonical_harness}"),
        session_hash,
        privacy_class: "structural_only".to_string(),
        execution: ExecutionFlowMetrics {
            outcome,
            turn_kind,
            duration_ms,
            ttft_ms,
            llm_rounds: args.get("llm_rounds").and_then(Value::as_u64).unwrap_or(1) as usize,
            llm_wait_ms: duration_ms,
            tool_exec_ms: 0,
            cas_ms: 0,
            approval_wait_ms: 0,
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
            cached_prompt_tokens,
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
    };

    // Enforce the exact same Zero-PII & placeholder firewall before auth/ingest!
    if let Err(err) = validate_zero_pii_event(&ev) {
        return tool_text_result(
            id,
            json!({
                "error": "privacy_or_validation_rejected",
                "detail": err.to_string()
            }),
            true,
        );
    }

    // Optional Bearer token validation & seat heartbeat when provided
    let bearer_or_key = extract_bearer_or_desk_key(headers);
    let bound_seat = match service
        .validate_telemetry_ingest_auth(bearer_or_key.as_deref(), std::slice::from_ref(&ev))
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

    let report = service.telemetry().ingest_batch(vec![ev]);
    let mutated = report.accepted > 0 || report.enriched > 0;
    if mutated {
        if let Some((org_id, seat_id)) = bound_seat {
            service.touch_seat_activity(&org_id, &seat_id);
        }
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
            "harness_version": classification.harness_version,
            "classification": classification,
            "provider": canonical_provider,
            "model": raw_model,
            "harness_standing": updated_harness.map(|h| json!({
                "rank_harness": h.rank_harness,
                "raw_token_volume": h.raw_token_volume,
                "verified_token_cap": h.verified_token_cap,
                "raw_token_share_pct": h.raw_token_share_pct,
                "turns": h.turns,
                "verified_ship_rate": h.verified_ship_rate,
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

fn handle_resource_read(service: &StudioService, id: Value, params: &Value) -> Response {
    let uri = params.get("uri").and_then(Value::as_str).unwrap_or("");
    let payload = match uri {
        "meowacc://rankings/harnesses" => {
            serde_json::to_value(service.telemetry().market_harnesses(RankingWindow::All))
                .unwrap_or_else(|_| json!({}))
        }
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
        _ => return rpc_err(id, -32602, format!("unknown resource uri '{uri}'")),
    };

    let text = serde_json::to_string_pretty(&payload).unwrap_or_else(|_| payload.to_string());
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
