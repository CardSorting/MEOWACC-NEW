// [LAYER: UI]
//! MCP Streamable HTTP external harness synchronization and MCP OAuth 2.1 PKCE
//! dynamic registration, tier gating, and revocation acceptance tests.

mod common;

use std::sync::Arc;
use std::time::Duration;

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use serde_json::{json, Value};
use tempfile::tempdir;
use tower::ServiceExt;

use common::{body_json, telemetry_fixtures::sample_event};
use meowacc::{
    api::build_router,
    core::{StudioService, TelemetryKernelConfig},
    infrastructure::{D1Ledger, LocalRateLimitCoordinator, MockReleaseClient, R2ObjectStore},
};

#[tokio::test]
async fn mcp_streamable_http_syncs_external_harnesses_and_ranks_tokens() {
    let dir = tempfile::tempdir().unwrap();
    let service = StudioService::with_telemetry_config(
        Arc::new(D1Ledger::open(dir.path().join("d1")).unwrap()),
        Arc::new(R2ObjectStore::open(dir.path().join("r2")).unwrap()),
        Arc::new(MockReleaseClient::with_manifest(
            meowacc::core::studio_service::pinned_heav3ns_code_fallback(),
        )),
        Arc::new(LocalRateLimitCoordinator::new(
            Duration::from_secs(60),
            1000,
        )),
        TelemetryKernelConfig::default(),
    );
    let now_ms = chrono::Utc::now().timestamp_millis() as u64;

    // Seed native HEAV3NS-CODE event (50K prompt + 2K completion = 52K tokens)
    let mut native_ev = sample_event(
        "ev-native-1",
        now_ms - 60_000,
        "openai-codex",
        "gpt-6-luna",
        true,
    );
    native_ev.tokens.prompt_tokens = 50_000;
    native_ev.tokens.cached_prompt_tokens = 15_000;
    native_ev.tokens.completion_tokens = 2_000;
    service.telemetry().ingest_batch(vec![native_ev]);

    let studio_sess = service
        .auth_signup(meowacc::domain::SignupRequest {
            email: "mcp-studio@meowacc.test".to_string(),
            display_name: "MCP Studio Dev".to_string(),
            password: "StrongPassword!123".to_string(),
            workspace_name: Some("MCP Studio Lab".to_string()),
            tier: meowacc::domain::AccountTier::Studio,
            cost_center_code: None,
            monthly_budget_usd: None,
            defer_tier_activation: false,
        })
        .expect("studio signup");
    let studio_principal = service
        .authenticate_token(&studio_sess.bearer_token, false)
        .expect("studio principal");
    let mcp_token = service
        .auth_issue_scoped_token(
            &studio_principal,
            meowacc::domain::CreateScopedTokenRequest {
                label: "MCP Harness Sync".to_string(),
                scopes: Some(vec![
                    "mcp:connect".to_string(),
                    "mcp:read".to_string(),
                    "telemetry:ingest".to_string(),
                ]),
                expires_in_days: Some(30),
            },
        )
        .expect("issue mcp token")
        .bearer_token;
    let ops_only_token = service
        .auth_issue_scoped_token(
            &studio_principal,
            meowacc::domain::CreateScopedTokenRequest {
                label: "Ops Only Token".to_string(),
                scopes: Some(vec!["ops:read".to_string()]),
                expires_in_days: Some(30),
            },
        )
        .expect("issue ops-only token")
        .bearer_token;
    let unsub_sess = service
        .auth_signup(meowacc::domain::SignupRequest {
            email: "mcp-unsub@meowacc.test".to_string(),
            display_name: "Unsubscribed User".to_string(),
            password: "StrongPassword!123".to_string(),
            workspace_name: Some("No Tier Lab".to_string()),
            tier: meowacc::domain::AccountTier::Solo,
            cost_center_code: None,
            monthly_budget_usd: None,
            defer_tier_activation: true,
        })
        .expect("unsub signup");
    let solo_sess = service
        .auth_signup(meowacc::domain::SignupRequest {
            email: "mcp-solo@meowacc.test".to_string(),
            display_name: "Solo Dev".to_string(),
            password: "StrongPassword!123".to_string(),
            workspace_name: Some("Solo Lab".to_string()),
            tier: meowacc::domain::AccountTier::Solo,
            cost_center_code: None,
            monthly_budget_usd: None,
            defer_tier_activation: false,
        })
        .expect("solo signup");
    let mcp_auth_hdr = format!("Bearer {mcp_token}");

    let app = build_router(service);

    // 1. MCP Discovery & RFC 9728 Protected Resource Metadata
    let disc = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/.well-known/mcp.json")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(disc.status(), StatusCode::OK);
    let disc_json = body_json(disc).await;
    assert_eq!(disc_json["transport"], "streamable_http");
    assert_eq!(disc_json["authentication"]["required"], true);
    assert_eq!(disc_json["authentication"]["tierRequired"], false);
    assert!(disc_json["supportedHarnessesCount"].as_u64().unwrap() >= 45);
    assert!(disc_json["tools"].as_array().unwrap().len() >= 10);

    let prm = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/.well-known/oauth-protected-resource")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(prm.status(), StatusCode::OK);
    let prm_json = body_json(prm).await;
    assert_eq!(prm_json["resource"], "https://meowacc.com/mcp");
    assert_eq!(prm_json["tier_required"], false);

    // 1b. Fail-closed MCP auth & tier gates:
    //     (a) Unauthenticated POST /mcp -> 401 Unauthorized + RFC 9728 WWW-Authenticate
    let unauth = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "jsonrpc": "2.0", "id": 0, "method": "tools/list", "params": {} })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);
    assert!(unauth
        .headers()
        .get("www-authenticate")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .contains("oauth-protected-resource"));

    //     (b) Authenticated user (even signed up with defer_tier_activation) gets open-access MCP immediately
    let open_access_mcp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("content-type", "application/json")
                .header(
                    "authorization",
                    format!("Bearer {}", unsub_sess.bearer_token),
                )
                .body(Body::from(
                    json!({ "jsonrpc": "2.0", "id": 0, "method": "tools/list", "params": {} })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(open_access_mcp.status(), StatusCode::OK);

    //     (c) Scoped token missing MCP scope -> 403 Forbidden (insufficient_scope)
    let bad_scope = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("content-type", "application/json")
                .header("authorization", format!("Bearer {ops_only_token}"))
                .body(Body::from(
                    json!({ "jsonrpc": "2.0", "id": 0, "method": "tools/list", "params": {} })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_scope.status(), StatusCode::FORBIDDEN);
    let bad_scope_json = body_json(bad_scope).await;
    assert_eq!(
        bad_scope_json["error"]["data"]["error"],
        "insufficient_scope"
    );

    // 2. Authenticated Studio MCP initialize + get_mcp_account_tier
    let init_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("content-type", "application/json")
                .header("authorization", &mcp_auth_hdr)
                .body(Body::from(
                    json!({
                        "jsonrpc": "2.0",
                        "id": 1,
                        "method": "initialize",
                        "params": { "protocolVersion": "2025-03-26", "clientInfo": { "name": "claude-code" } }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(init_resp.status(), StatusCode::OK);
    assert!(init_resp.headers().get("mcp-session-id").is_some());
    assert_eq!(
        init_resp
            .headers()
            .get("x-meowacc-account-tier")
            .and_then(|v| v.to_str().ok()),
        Some("studio")
    );
    let init_json = body_json(init_resp).await;
    assert_eq!(
        init_json["result"]["serverInfo"]["name"],
        "meowacc-telemetry-mcp"
    );
    assert_eq!(init_json["result"]["_meta"]["auth"]["tier"], "studio");
    assert_eq!(
        init_json["result"]["_meta"]["auth"]["limits"]["max_batch_turns"],
        100
    );

    // 2b. Verify `get_mcp_account_tier` tool & open-access 100-turn batch cap for every user
    let tier_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("content-type", "application/json")
                .header(
                    "authorization",
                    format!("Bearer {}", solo_sess.bearer_token),
                )
                .body(Body::from(
                    json!({
                        "jsonrpc": "2.0",
                        "id": 11,
                        "method": "tools/call",
                        "params": { "name": "get_mcp_account_tier", "arguments": {} }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(tier_resp.status(), StatusCode::OK);
    assert_eq!(
        tier_resp
            .headers()
            .get("x-meowacc-account-tier")
            .and_then(|v| v.to_str().ok()),
        Some("solo")
    );
    let tier_json = body_json(tier_resp).await;
    assert_eq!(tier_json["result"]["structuredContent"]["tier"], "solo");
    assert_eq!(
        tier_json["result"]["structuredContent"]["limits"]["max_batch_turns"],
        100
    );

    let solo_big_batch: Vec<Value> = (0..101)
        .map(|i| json!({ "model": "claude-sonnet-4.5", "turn_id": format!("solo-b-{i}") }))
        .collect();
    let solo_batch_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("content-type", "application/json")
                .header(
                    "authorization",
                    format!("Bearer {}", solo_sess.bearer_token),
                )
                .body(Body::from(
                    json!({
                        "jsonrpc": "2.0",
                        "id": 12,
                        "method": "tools/call",
                        "params": {
                            "name": "report_turn_batch",
                            "arguments": { "turns": solo_big_batch }
                        }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(solo_batch_resp.status(), StatusCode::OK);
    let solo_batch_json = body_json(solo_batch_resp).await;
    assert_eq!(solo_batch_json["result"]["isError"], true);
    assert_eq!(
        solo_batch_json["result"]["structuredContent"]["max_batch_turns"],
        100
    );

    // 3. External harness (Claude Code) reports a 180K token turn via authenticated MCP
    let report_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("content-type", "application/json")
                .header("authorization", &mcp_auth_hdr)
                .header("x-meowacc-harness", "Claude Code")
                .body(Body::from(
                    json!({
                        "jsonrpc": "2.0",
                        "id": 2,
                        "method": "tools/call",
                        "params": {
                            "name": "report_turn_telemetry",
                            "arguments": {
                                "provider": "anthropic",
                                "model": "claude-sonnet-4.5",
                                "outcome": "completed",
                                "duration_ms": 14200,
                                "prompt_tokens": 170000,
                                "cached_prompt_tokens": 120000,
                                "completion_tokens": 10000,
                                "lines_added": 210,
                                "lines_removed": 40,
                                "billing_kind": "metered",
                                "estimated_usd": 0.42
                            }
                        }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(report_resp.status(), StatusCode::OK);
    assert_eq!(
        report_resp
            .headers()
            .get("x-meowacc-telemetry-mutated")
            .and_then(|v| v.to_str().ok()),
        Some("1")
    );
    let report_json = body_json(report_resp).await;
    let structured = &report_json["result"]["structuredContent"];
    assert_eq!(structured["accepted"], 1);
    assert_eq!(structured["harness"], "claude-code");
    assert_eq!(structured["harness_standing"]["rank_harness"], 1);

    // 4. Placeholder harness rejected by zero-PII & firewall
    let bad_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("content-type", "application/json")
                .header("authorization", &mcp_auth_hdr)
                .body(Body::from(
                    json!({
                        "jsonrpc": "2.0",
                        "id": 3,
                        "method": "tools/call",
                        "params": {
                            "name": "report_turn_telemetry",
                            "arguments": {
                                "harness": "mock-harness",
                                "provider": "anthropic",
                                "model": "claude-sonnet-4.5",
                                "prompt_tokens": 1000,
                                "completion_tokens": 100
                            }
                        }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_resp.status(), StatusCode::OK);
    let bad_json = body_json(bad_resp).await;
    assert_eq!(bad_json["result"]["isError"], true);

    // 5. /api/market/v1/harnesses ranks claude-code #1 (180K tok) ahead of heav3ns-code #2 (52K tok)
    let h_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/market/v1/harnesses")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(h_resp.status(), StatusCode::OK);
    let h_json = body_json(h_resp).await;
    assert_eq!(h_json["observed_harnesses"], 2);
    assert!(h_json["external_mcp_share_pct"].as_f64().unwrap() > 70.0);
    let rows = h_json["harnesses"].as_array().unwrap();
    assert_eq!(rows[0]["id"], "claude-code");
    assert_eq!(rows[0]["rank_harness"], 1);
    assert_eq!(rows[0]["raw_token_volume"], 180_000);
    assert_eq!(rows[0]["provider_breakdown"][0]["provider"], "anthropic");
    assert_eq!(rows[0]["provider_model_matrix"][0]["provider"], "anthropic");
    assert_eq!(
        rows[0]["provider_model_matrix"][0]["model_slug"],
        "claude-sonnet-4-5"
    );
    assert_eq!(rows[1]["id"], "meowacc");
    assert_eq!(rows[1]["display_name"], "MEOWACC");
    assert_eq!(rows[1]["rank_harness"], 2);

    // 6. Provider auto-inference via MCP (Cursor sends only `model: "gemini-2.5-pro"`, omitting `provider`)
    let infer_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("content-type", "application/json")
                .header("authorization", &mcp_auth_hdr)
                .header("x-meowacc-harness", "cursor")
                .body(Body::from(
                    json!({
                        "jsonrpc": "2.0",
                        "id": 4,
                        "method": "tools/call",
                        "params": {
                            "name": "report_turn_telemetry",
                            "arguments": {
                                "model": "gemini-2.5-pro",
                                "prompt_tokens": 90000,
                                "completion_tokens": 5000,
                                "duration_ms": 8400
                            }
                        }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(infer_resp.status(), StatusCode::OK);
    let infer_json = body_json(infer_resp).await;
    assert_eq!(
        infer_json["result"]["structuredContent"]["provider"],
        "gemini"
    );
    assert_eq!(
        infer_json["result"]["structuredContent"]["harness"],
        "cursor"
    );

    // 7. Dedicated /api/market/v1/harnesses/:id + MCP get_harness_detail
    let detail_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/market/v1/harnesses/cursor")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(detail_resp.status(), StatusCode::OK);
    let detail_json = body_json(detail_resp).await;
    assert_eq!(detail_json["harness"]["id"], "cursor");
    assert_eq!(
        detail_json["harness"]["provider_breakdown"][0]["provider"],
        "gemini"
    );
    assert_eq!(
        detail_json["harness"]["provider_model_matrix"][0]["model_slug"],
        "gemini-2-5-pro"
    );

    let mcp_detail_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("content-type", "application/json")
                .header("authorization", &mcp_auth_hdr)
                .body(Body::from(
                    json!({
                        "jsonrpc": "2.0",
                        "id": 5,
                        "method": "tools/call",
                        "params": {
                            "name": "get_harness_detail",
                            "arguments": { "harness": "heav3ns-code" }
                        }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(mcp_detail_resp.status(), StatusCode::OK);
    let mcp_detail_json = body_json(mcp_detail_resp).await;
    assert_eq!(
        mcp_detail_json["result"]["structuredContent"]["harness"]["provider_breakdown"][0]
            ["provider"],
        "openai-codex"
    );

    // 8. Zero-header auto-classification via stateful MCP `initialize` clientInfo -> `Mcp-Session-Id`
    let auto_init = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("content-type", "application/json")
                .header("authorization", &mcp_auth_hdr)
                .header("user-agent", "Zed/0.181.4")
                .body(Body::from(
                    json!({
                        "jsonrpc": "2.0",
                        "id": 6,
                        "method": "initialize",
                        "params": {
                            "protocolVersion": "2025-03-26",
                            "clientInfo": { "name": "rooveterinaryinc.roo-cline", "version": "3.15.2" }
                        }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(auto_init.status(), StatusCode::OK);
    let roo_sid = auto_init
        .headers()
        .get("mcp-session-id")
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let auto_init_json = body_json(auto_init).await;
    assert_eq!(
        auto_init_json["result"]["_meta"]["detectedHarness"]["harness_id"],
        "roo-code"
    );
    assert_eq!(
        auto_init_json["result"]["_meta"]["detectedHarness"]["harness_version"],
        "3.15.2"
    );

    // 8b. Anti-session-hijacking: Solo user cannot reuse Studio user's Mcp-Session-Id
    let hijack_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("content-type", "application/json")
                .header(
                    "authorization",
                    format!("Bearer {}", solo_sess.bearer_token),
                )
                .header("mcp-session-id", &roo_sid)
                .body(Body::from(
                    json!({ "jsonrpc": "2.0", "id": 70, "method": "ping", "params": {} })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(hijack_resp.status(), StatusCode::FORBIDDEN);

    // Report a turn using ONLY `Mcp-Session-Id` and `model` (ZERO `harness`, ZERO `provider`!)
    let auto_report = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("content-type", "application/json")
                .header("authorization", &mcp_auth_hdr)
                .header("mcp-session-id", &roo_sid)
                .body(Body::from(
                    json!({
                        "jsonrpc": "2.0",
                        "id": 7,
                        "method": "tools/call",
                        "params": {
                            "name": "report_turn_telemetry",
                            "arguments": {
                                "model": "deepseek-r1",
                                "prompt_tokens": 42000,
                                "completion_tokens": 3500,
                                "duration_ms": 6200
                            }
                        }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(auto_report.status(), StatusCode::OK);
    let auto_report_json = body_json(auto_report).await;
    let sc = &auto_report_json["result"]["structuredContent"];
    assert_eq!(sc["harness"], "roo-code");
    assert_eq!(sc["harness_version"], "3.15.2");
    assert_eq!(sc["provider"], "deepseek");
    assert_eq!(sc["classification"]["source"], "extension_id");

    // 9. Endpoint (`api_host`) disambiguation + `report_turn_batch` atomic multi-turn sync
    let batch_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("content-type", "application/json")
                .header("authorization", &mcp_auth_hdr)
                .header("mcp-session-id", &roo_sid)
                .body(Body::from(
                    json!({
                        "jsonrpc": "2.0",
                        "id": 8,
                        "method": "tools/call",
                        "params": {
                            "name": "report_turn_batch",
                            "arguments": {
                                "turns": [
                                    {
                                        "model": "claude-sonnet-4.5",
                                        "api_host": "https://sk-secret:leak@openrouter.ai/api/v1/chat/completions",
                                        "prompt_tokens": 30000,
                                        "completion_tokens": 2000,
                                        "duration_ms": 5100
                                    },
                                    {
                                        "model": "us.anthropic.claude-sonnet-4-20250514-v1:0",
                                        "prompt_tokens": 25000,
                                        "completion_tokens": 1800,
                                        "duration_ms": 4800
                                    }
                                ]
                            }
                        }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(batch_resp.status(), StatusCode::OK);
    assert_eq!(
        batch_resp
            .headers()
            .get("x-meowacc-telemetry-mutated")
            .and_then(|v| v.to_str().ok()),
        Some("1")
    );
    let batch_json = body_json(batch_resp).await;
    let bsc = &batch_json["result"]["structuredContent"];
    assert_eq!(bsc["accepted"], 2);
    assert_eq!(bsc["attributions"][0]["harness"], "roo-code");
    assert_eq!(bsc["attributions"][0]["provider"], "openrouter");
    assert_eq!(
        bsc["attributions"][0]["provider_source"],
        "api_host_endpoint"
    );
    assert_eq!(bsc["attributions"][1]["provider"], "amazon-bedrock");
    assert_eq!(
        bsc["attributions"][1]["provider_source"],
        "model_wire_format"
    );

    // 10. Direct `/api/telemetry/ingest` auto-classification parity (harness + provider)
    let ingest_now = chrono::Utc::now().timestamp_millis() as u64;
    let mut ingest_ev = sample_event(
        "ev-auto-ingest-1",
        ingest_now,
        "auto",
        "claude-sonnet-4.5",
        true,
    );
    ingest_ev.harness = String::new();
    ingest_ev.harness_version = String::new();
    ingest_ev.classification_source = String::new();
    ingest_ev.provider_inference_source = String::new();
    let ingest_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/telemetry/ingest")
                .header("content-type", "application/json")
                .header("user-agent", "factory-droid/0.9.1")
                .header("x-meowacc-api-host", "https://openrouter.ai/api/v1")
                .body(Body::from(serde_json::to_string(&ingest_ev).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ingest_resp.status(), StatusCode::OK);

    // 10b. Public stateless /api/market/v1/classify-preview works without MCP credentials
    let preview_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/market/v1/classify-preview")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "extension_id": "rooveterinaryinc.roo-cline",
                        "api_host": "https://openrouter.ai/api/v1",
                        "model": "claude-sonnet-4.5"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(preview_resp.status(), StatusCode::OK);
    let preview_json = body_json(preview_resp).await;
    assert_eq!(preview_json["classification"]["harness_id"], "roo-code");
    assert_eq!(
        preview_json["provider_classification"]["provider_id"],
        "openrouter"
    );

    let droid_detail = app
        .oneshot(
            Request::builder()
                .uri("/api/market/v1/harnesses/factory-droid")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(droid_detail.status(), StatusCode::OK);
    let droid_json = body_json(droid_detail).await;
    assert_eq!(droid_json["harness"]["id"], "factory-droid");
    assert_eq!(droid_json["harness"]["observed_live"], true);
    assert_eq!(
        droid_json["harness"]["provider_breakdown"][0]["provider"],
        "openrouter"
    );
    assert_eq!(droid_json["harness"]["observed_versions"][0], "0.9.1");
}

#[tokio::test]
async fn mcp_oauth21_pkce_dynamic_registration_tier_gate_and_revocation_work() {
    let dir = tempdir().unwrap();
    let ledger = Arc::new(D1Ledger::open(dir.path()).unwrap());
    let store = Arc::new(R2ObjectStore::open(dir.path().join("r2")).unwrap());
    let studio = StudioService::with_telemetry_config(
        ledger,
        store,
        Arc::new(meowacc::infrastructure::UpstreamReleaseClient::new(
            "https://releases.heav3ns.com/latest.json".to_string(),
        )),
        Arc::new(LocalRateLimitCoordinator::new(
            Duration::from_secs(60),
            1000,
        )),
        TelemetryKernelConfig::default(),
    );

    let unsub_sess = studio
        .auth_signup(meowacc::domain::SignupRequest {
            email: "oauth-unsub@meowacc.test".to_string(),
            display_name: "OAuth Unsub".to_string(),
            password: "StrongPassword!123".to_string(),
            workspace_name: Some("Pending Lab".to_string()),
            tier: meowacc::domain::AccountTier::Solo,
            cost_center_code: None,
            monthly_budget_usd: None,
            defer_tier_activation: true,
        })
        .expect("unsub signup");

    let studio_sess = studio
        .auth_signup(meowacc::domain::SignupRequest {
            email: "oauth-studio@meowacc.test".to_string(),
            display_name: "OAuth Studio".to_string(),
            password: "StrongPassword!123".to_string(),
            workspace_name: Some("OAuth Studio Lab".to_string()),
            tier: meowacc::domain::AccountTier::Studio,
            cost_center_code: None,
            monthly_budget_usd: None,
            defer_tier_activation: false,
        })
        .expect("studio signup");

    let app = build_router(studio);

    // 1. RFC 8414 Authorization Server Metadata & RFC 9728 Protected Resource Metadata
    let meta_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/.well-known/oauth-authorization-server")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(meta_resp.status(), StatusCode::OK);
    let meta = body_json(meta_resp).await;
    assert_eq!(meta["code_challenge_methods_supported"][0], "S256");
    assert!(meta["registration_endpoint"]
        .as_str()
        .unwrap()
        .ends_with("/oauth/register"));

    // 2. RFC 7591 Dynamic Client Registration rejects SSRF/XSS redirect URIs and accepts loopback
    let bad_reg = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/register")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "client_name": "Evil Client",
                        "redirect_uris": ["javascript:alert(1)"]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_reg.status(), StatusCode::BAD_REQUEST);

    let reg_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/register")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "client_name": "Claude Code CLI",
                        "redirect_uris": ["http://127.0.0.1:43210/callback"]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reg_resp.status(), StatusCode::CREATED);
    let reg = body_json(reg_resp).await;
    let client_id = reg["client_id"].as_str().unwrap().to_string();

    // 3. OAuth 2.1 /oauth/authorize enforces PKCE S256 (rejects plain)
    let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
    let challenge = meowacc::ui::mcp_oauth_api::pkce_s256(verifier);

    let plain_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!(
                    "/oauth/authorize?response_type=code&client_id={client_id}&redirect_uri=http%3A%2F%2F127.0.0.1%3A43210%2Fcallback&code_challenge={challenge}&code_challenge_method=plain"
                ))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(plain_resp.status(), StatusCode::BAD_REQUEST);

    // 3b. RFC 8707 Resource Indicator validation rejects mismatched target resource
    let bad_res_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!(
                    "/oauth/authorize?response_type=code&client_id={client_id}&redirect_uri=http%3A%2F%2F127.0.0.1%3A43210%2Fcallback&code_challenge={challenge}&code_challenge_method=S256&resource=https%3A%2F%2Fevil.example%2Fmcp"
                ))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_res_resp.status(), StatusCode::BAD_REQUEST);

    let authz_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!(
                    "/oauth/authorize?response_type=code&client_id={client_id}&redirect_uri=http%3A%2F%2F127.0.0.1%3A43210%2Fcallback&code_challenge={challenge}&code_challenge_method=S256&scope=mcp:connect%20telemetry:ingest&state=xyz999&resource=https%3A%2F%2Fmeowacc.com%2Fmcp"
                ))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(authz_resp.status(), StatusCode::TEMPORARY_REDIRECT);
    let loc = authz_resp
        .headers()
        .get("location")
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    assert!(loc.starts_with("/auth/mcp?req="));
    let req_id = loc.strip_prefix("/auth/mcp?req=").unwrap().to_string();

    // 4. Unauthenticated caller CANNOT approve OAuth (401), and request stays resumable
    let unauth_approve = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/oauth/approve")
                .header("content-type", "application/json")
                .body(Body::from(json!({ "request_id": req_id }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unauth_approve.status(), StatusCode::UNAUTHORIZED);
    let _ = &unsub_sess;

    // 5. Active Studio tier user approves -> receives single-use PKCE authorization code
    let ok_approve = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/oauth/approve")
                .header("content-type", "application/json")
                .header(
                    "authorization",
                    format!("Bearer {}", studio_sess.bearer_token),
                )
                .body(Body::from(json!({ "request_id": req_id }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ok_approve.status(), StatusCode::OK);
    let ok_approve_json = body_json(ok_approve).await;
    assert_eq!(ok_approve_json["approved"], true);
    assert_eq!(ok_approve_json["tier"], "studio");
    let redirect_url = ok_approve_json["redirect_url"].as_str().unwrap();
    assert!(redirect_url.starts_with("http://127.0.0.1:43210/callback?code=meow_code_"));
    assert!(redirect_url.contains("&state=xyz999"));
    let code = redirect_url
        .split("code=")
        .nth(1)
        .unwrap()
        .split('&')
        .next()
        .unwrap()
        .to_string();

    // 6. Exchange code + PKCE verifier at /oauth/token (form-urlencoded) -> real meow_tok_...
    let tok_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/token")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(format!(
                    "grant_type=authorization_code&code={code}&client_id={client_id}&redirect_uri=http%3A%2F%2F127.0.0.1%3A43210%2Fcallback&code_verifier={verifier}"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(tok_resp.status(), StatusCode::OK);
    let tok_json = body_json(tok_resp).await;
    let access_token = tok_json["access_token"].as_str().unwrap().to_string();
    let refresh_token = tok_json["refresh_token"].as_str().unwrap().to_string();
    assert!(access_token.starts_with("meow_tok_"));
    assert!(refresh_token.starts_with("meow_ref_v1."));
    assert_eq!(tok_json["tier"], "studio");

    // 6b. RFC 7662 /oauth/introspect reports active=true + attached tier
    let intro_ok = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/introspect")
                .header("content-type", "application/json")
                .body(Body::from(json!({ "token": access_token }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(intro_ok.status(), StatusCode::OK);
    let intro_ok_json = body_json(intro_ok).await;
    assert_eq!(intro_ok_json["active"], true);
    assert_eq!(intro_ok_json["tier"], "studio");

    // 6c. OAuth 2.1 refresh_token rotation mints a new token & blocks replay of rotated refresh token
    let rot_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/token")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(format!(
                    "grant_type=refresh_token&refresh_token={refresh_token}&client_id={client_id}"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rot_resp.status(), StatusCode::OK);
    let rot_json = body_json(rot_resp).await;
    assert!(rot_json["access_token"]
        .as_str()
        .unwrap()
        .starts_with("meow_tok_"));
    assert_ne!(rot_json["refresh_token"].as_str().unwrap(), refresh_token);

    let rot_replay = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/token")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "grant_type": "refresh_token",
                        "refresh_token": refresh_token,
                        "client_id": client_id
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rot_replay.status(), StatusCode::BAD_REQUEST);

    // 7. Replaying single-use code MUST fail (400 invalid_grant)
    let replay_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/token")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "grant_type": "authorization_code",
                        "code": code,
                        "client_id": client_id,
                        "redirect_uri": "http://127.0.0.1:43210/callback",
                        "code_verifier": verifier
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(replay_resp.status(), StatusCode::BAD_REQUEST);

    // 8. Use OAuth-issued Bearer token on POST /mcp -> 200 OK + Studio tier header
    let mcp_ok = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("content-type", "application/json")
                .header("authorization", format!("Bearer {access_token}"))
                .body(Body::from(
                    json!({
                        "jsonrpc": "2.0",
                        "id": 1,
                        "method": "tools/call",
                        "params": { "name": "get_mcp_account_tier", "arguments": {} }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(mcp_ok.status(), StatusCode::OK);
    assert_eq!(
        mcp_ok
            .headers()
            .get("x-meowacc-account-tier")
            .and_then(|v| v.to_str().ok()),
        Some("studio")
    );

    // 9. RFC 7009 /oauth/revoke immediately invalidates the token on POST /mcp (401)
    let rev_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/oauth/revoke")
                .header("content-type", "application/json")
                .body(Body::from(json!({ "token": access_token }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rev_resp.status(), StatusCode::OK);

    let after_rev = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("content-type", "application/json")
                .header("authorization", format!("Bearer {access_token}"))
                .body(Body::from(
                    json!({ "jsonrpc": "2.0", "id": 2, "method": "ping", "params": {} })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(after_rev.status(), StatusCode::UNAUTHORIZED);
}
