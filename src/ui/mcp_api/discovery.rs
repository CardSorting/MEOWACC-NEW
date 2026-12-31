// [LAYER: UI]
//! Axum router, OAuth Protected Resource metadata, MCP discovery endpoints, session termination,
//! and JSON-RPC 2.0 Streamable HTTP entrypoint (`POST /mcp`).

use std::sync::atomic::Ordering;

use axum::{
    extract::State,
    http::{header, HeaderMap, HeaderName, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use chrono::Utc;
use serde_json::{json, Value};

use crate::core::StudioService;
use crate::domain::{
    classify_harness, global_ranking_harness_factory, HarnessClassificationSignals, StudioError,
};
use crate::plumbing::sha256_hex;
use crate::ui::mcp_api::protocol::{
    attach_mcp_cors, attach_mcp_tier_headers, extract_api_host_header, extract_capability_keys,
    extract_client_name_header, extract_explicit_harness_header, extract_extension_id_header,
    extract_header_token, extract_mcp_token, extract_origin_or_referer,
    extract_provider_header_hint, extract_title_header, is_valid_rfc5424_level, lookup_mcp_session,
    mcp_auth_error_response, mcp_sessions, mcp_stats, parse_jsonrpc_envelope, rpc_err, rpc_ok,
    save_mcp_session, McpSessionContext, ParsedJsonRpc, MCP_PROTOCOL_VERSION, MCP_SERVER_NAME,
    MCP_SERVER_VERSION,
};
use crate::ui::mcp_api::resources::handle_resource_read;
use crate::ui::mcp_api::tools_dispatch::handle_tool_call;
use crate::ui::mcp_api::tools_schema::mcp_tools_schema;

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
