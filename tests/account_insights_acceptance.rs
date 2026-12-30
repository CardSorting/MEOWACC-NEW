// [LAYER: UI]
//! End-to-end acceptance tests for Pillar 8 session duration tracking, crash forensics,
//! actionable error-code triage, zero-PII firewall bounds, MCP/HTTP attribution, WAL restart
//! durability, and the personalized `/api/account/insights` (`meowacc.account.insights/v1`) API.

use std::sync::Arc;

use axum::{
    body::{to_bytes, Body},
    http::{Request, StatusCode},
};
use chrono::Utc;
use serde_json::{json, Value};
use tempfile::tempdir;
use tower::ServiceExt;

use meowacc::api::build_router;
use meowacc::core::{StudioService, TelemetryKernelConfig};
use meowacc::infrastructure::{
    D1Ledger, LocalRateLimitCoordinator, R2ObjectStore, UpstreamReleaseClient,
};

fn build_durable_studio(dir: &std::path::Path) -> StudioService {
    let ledger = Arc::new(D1Ledger::open(dir.join("d1")).unwrap());
    let r2 =
        Arc::new(R2ObjectStore::open_with_cache_limit(dir.join("r2"), 4 * 1024 * 1024).unwrap());
    let upstream = Arc::new(UpstreamReleaseClient::new(
        "http://127.0.0.1:9/unused".to_string(),
    ));
    let rl = Arc::new(LocalRateLimitCoordinator::new(
        std::time::Duration::from_secs(60),
        10_000,
    ));
    StudioService::with_telemetry_config(
        ledger,
        r2,
        upstream,
        rl,
        TelemetryKernelConfig {
            auto_restore_from_r2: false,
            ..TelemetryKernelConfig::default()
        },
    )
}

async fn read_json(resp: axum::response::Response) -> Value {
    let bytes = to_bytes(resp.into_body(), 4 * 1024 * 1024).await.unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn personal_insights_lifecycle_crashes_error_triage_and_wal_durability() {
    let dir = tempdir().unwrap();
    let studio = build_durable_studio(dir.path());
    let app = build_router(studio.clone());

    // 1. Unauthenticated caller is rejected fail-closed (401)
    let unauth = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/account/insights")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

    // 2. Sign up a fresh account
    let signup_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/signup")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "email": "insights-dev@meowacc.test",
                        "display_name": "Ada Builder",
                        "password": "StrongPassword!2026",
                        "workspace_name": "Ada Lab",
                        "tier": "solo"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(signup_resp.status(), StatusCode::CREATED);
    let signup_json = read_json(signup_resp).await;
    let bearer = signup_json["bearer_token"].as_str().unwrap().to_string();

    // 3. Initial insights payload returns getting_started + full 365-day calendar + zero fabricated data
    let empty_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/account/insights?days=365")
                .header("authorization", format!("Bearer {bearer}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(empty_resp.status(), StatusCode::OK);
    assert_eq!(
        empty_resp
            .headers()
            .get("x-meowacc-schema")
            .and_then(|v| v.to_str().ok()),
        Some("meowacc.account.insights/v1")
    );
    let empty_json = read_json(empty_resp).await;
    assert_eq!(empty_json["has_personal_data"], false);
    assert_eq!(empty_json["health_grade"], "getting_started");
    assert_eq!(
        empty_json["calendar"]["days"].as_array().unwrap().len(),
        365
    );

    // 4. Privacy firewall rejects file paths inside crash component or error codes
    let pii_reject = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/account/insights/sessions/ingest")
                .header("authorization", format!("Bearer {bearer}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "sessionId": "sess-bad-pii",
                        "harness": "meowacc",
                        "provider": "anthropic",
                        "model": "claude-sonnet-4-5",
                        "activeDurationMs": 12000,
                        "crash": {
                            "stage": "tool_execution",
                            "component": "/Users/ada/secret/app.rs",
                            "fatal": true
                        }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pii_reject.status(), StatusCode::FORBIDDEN);

    // 5. Ingest a healthy multi-turn session via `/api/telemetry/ingest` (verifying automatic user attribution!)
    let now_ms = Utc::now().timestamp_millis() as u64;
    let turn1_ts = now_ms.saturating_sub(180_000);
    let turn2_ts = now_ms.saturating_sub(60_000);
    let ingest_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/telemetry/ingest")
                .header("authorization", format!("Bearer {bearer}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "events": [
                            {
                                "schema": "heav3ns.telemetry/v2",
                                "eventId": "ev-user-turn-1",
                                "turnId": "t-1",
                                "frameIndex": 1,
                                "timestampMs": turn1_ts,
                                "provider": "anthropic",
                                "model": "claude-sonnet-4-5",
                                "harness": "meowacc",
                                "sessionHash": "sess-feature-auth",
                                "privacyClass": "structural_only",
                                "execution": {
                                    "outcome": "completed",
                                    "turnKind": "interactive",
                                    "durationMs": 45000,
                                    "llmRounds": 2,
                                    "llmWaitMs": 30000,
                                    "toolExecMs": 12000,
                                    "casMs": 500,
                                    "approvalWaitMs": 2500
                                },
                                "tokens": {
                                    "promptTokens": 40000,
                                    "cachedPromptTokens": 30000,
                                    "completionTokens": 2400,
                                    "tokensExact": true,
                                    "billingKind": "metered",
                                    "estimatedUsd": 0.085,
                                    "prefixStatus": "stable"
                                },
                                "safety": {
                                    "filesChangedCount": 2,
                                    "linesAdded": 84,
                                    "linesRemoved": 12,
                                    "ciGateRan": true,
                                    "ciGatePassed": true
                                }
                            },
                            {
                                "schema": "heav3ns.telemetry/v2",
                                "eventId": "ev-user-turn-2",
                                "turnId": "t-2",
                                "frameIndex": 2,
                                "timestampMs": turn2_ts,
                                "provider": "anthropic",
                                "model": "claude-sonnet-4-5",
                                "harness": "meowacc",
                                "sessionHash": "sess-feature-auth",
                                "privacyClass": "structural_only",
                                "execution": {
                                    "outcome": "completed",
                                    "turnKind": "interactive",
                                    "durationMs": 32000,
                                    "llmRounds": 1,
                                    "llmWaitMs": 22000,
                                    "toolExecMs": 9000,
                                    "casMs": 400,
                                    "approvalWaitMs": 600
                                },
                                "tokens": {
                                    "promptTokens": 42000,
                                    "cachedPromptTokens": 36000,
                                    "completionTokens": 1800,
                                    "tokensExact": true,
                                    "billingKind": "metered",
                                    "estimatedUsd": 0.055,
                                    "prefixStatus": "stable"
                                },
                                "providerCredit": {
                                    "rateLimitHits": 1,
                                    "lastHttpStatus": 429,
                                    "lastErrorCategory": "rate_limit"
                                },
                                "safety": {
                                    "filesChangedCount": 1,
                                    "linesAdded": 28,
                                    "linesRemoved": 6,
                                    "ciGateRan": true,
                                    "ciGatePassed": true
                                }
                            }
                        ]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ingest_resp.status(), StatusCode::OK);

    // 6. Ingest a crashed session directly via `/api/account/insights/sessions/ingest`
    let crash_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/account/insights/sessions/ingest")
                .header("authorization", format!("Bearer {bearer}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "sessionId": "sess-oom-build",
                        "harness": "claude-code",
                        "provider": "openai",
                        "model": "gpt-5.4",
                        "timestampMs": now_ms.saturating_sub(20_000),
                        "activeDurationMs": 420000,
                        "llmWaitMs": 140000,
                        "toolExecMs": 260000,
                        "promptTokens": 85000,
                        "cachedPromptTokens": 20000,
                        "completionTokens": 3200,
                        "estimatedUsd": 0.32,
                        "sessionStatus": "crashed",
                        "crash": {
                            "stage": "sandbox_runtime",
                            "component": "cargo_test_runner",
                            "signal": "sigkill_oom",
                            "errorCode": "TOOL_EXIT_137",
                            "fatal": true
                        },
                        "errorCodes": [
                            {
                                "code": "TOOL_EXIT_137",
                                "source": "sandbox",
                                "severity": "critical",
                                "stage": "sandbox_runtime",
                                "exitCode": 137,
                                "retryable": false,
                                "count": 1
                            }
                        ]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(crash_resp.status(), StatusCode::CREATED);

    // 7. Fetch personalized insights and verify KPIs, squares, crash locations, and error codes
    let insights_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/account/insights?days=90")
                .header("authorization", format!("Bearer {bearer}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(insights_resp.status(), StatusCode::OK);
    let insights = read_json(insights_resp).await;
    assert_eq!(insights["has_personal_data"], true);
    assert_eq!(insights["kpis"]["total_sessions"], 2);
    assert_eq!(insights["kpis"]["crashed_sessions"], 1);
    assert_eq!(insights["kpis"]["crash_free_session_rate_pct"], 50.0);
    assert!(insights["kpis"]["active_time_ms"].as_u64().unwrap() >= 540_000);
    assert_eq!(insights["kpis"]["open_error_codes_count"], 2); // TOOL_EXIT_137 + HTTP_429
    assert_eq!(insights["crash_locations"][0]["stage"], "sandbox_runtime");
    assert_eq!(
        insights["crash_locations"][0]["top_component"],
        "cargo_test_runner"
    );
    assert_eq!(
        insights["crash_locations"][0]["top_error_code"],
        "TOOL_EXIT_137"
    );

    // 8. Mark TOOL_EXIT_137 as resolved via PATCH and verify count drops to 1
    let patch_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri("/api/account/insights/errors/TOOL_EXIT_137")
                .header("authorization", format!("Bearer {bearer}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "status": "resolved",
                        "resolution_note": "Switched to targeted cargo test -p runs"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(patch_resp.status(), StatusCode::OK);
    let patch_json = read_json(patch_resp).await;
    assert_eq!(patch_json["error_code"]["resolution_status"], "resolved");

    // 9. Simulate full server restart from disk WAL and verify all sessions, squares, crashes & triage persisted!
    drop(app);
    drop(studio);
    let reloaded = build_durable_studio(dir.path());
    let app2 = build_router(reloaded);
    let after_restart = app2
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/account/insights?days=90")
                .header("authorization", format!("Bearer {bearer}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(after_restart.status(), StatusCode::OK);
    let after_json = read_json(after_restart).await;
    assert_eq!(after_json["kpis"]["total_sessions"], 2);
    assert_eq!(after_json["kpis"]["crashed_sessions"], 1);
    assert_eq!(after_json["kpis"]["open_error_codes_count"], 1);
    let resolved_err = after_json["error_codes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["code"] == "TOOL_EXIT_137")
        .unwrap();
    assert_eq!(resolved_err["resolution_status"], "resolved");
    assert_eq!(
        resolved_err["resolution_note"],
        "Switched to targeted cargo test -p runs"
    );
}

#[tokio::test]
async fn mcp_attribution_idle_gap_cap_regression_reopen_and_fleet_diagnostics() {
    let dir = tempdir().unwrap();
    let studio = build_durable_studio(dir.path());
    let app = build_router(studio.clone());

    // 1. Create account and mint a scoped token with mcp:connect + telemetry:ingest
    let signup_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/signup")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "email": "mcp-builder@meowacc.test",
                        "display_name": "Grace Hopper",
                        "password": "StrongPassword!2026",
                        "workspace_name": "Compiler Lab",
                        "tier": "solo"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(signup_resp.status(), StatusCode::CREATED);
    let signup_json = read_json(signup_resp).await;
    let bearer = signup_json["bearer_token"].as_str().unwrap().to_string();

    // 2. Report a crashed turn via MCP `report_turn_telemetry` with Pillar 8 diagnostics
    let now_ms = Utc::now().timestamp_millis() as u64;
    let four_hours_ago = now_ms.saturating_sub(4 * 3_600_000);

    let mcp_turn_1 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("authorization", format!("Bearer {bearer}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "jsonrpc": "2.0",
                        "id": 1,
                        "method": "tools/call",
                        "params": {
                            "name": "report_turn_telemetry",
                            "arguments": {
                                "harness": "cursor",
                                "provider": "anthropic",
                                "model": "claude-sonnet-4-5",
                                "session_hash": "sess-long-break",
                                "timestamp_ms": four_hours_ago,
                                "duration_ms": 25_000,
                                "prompt_tokens": 20_000,
                                "cached_prompt_tokens": 12_000,
                                "completion_tokens": 900,
                                "outcome": "failed",
                                "crash_stage": "provider_transport",
                                "crash_component": "anthropic_sse",
                                "crash_signal": "connection_reset",
                                "crash_error_code": "HTTP_529",
                                "crash_fatal": false,
                                "recovered_via": "provider_failover",
                                "error_codes": ["HTTP_529"]
                            }
                        }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(mcp_turn_1.status(), StatusCode::OK);

    // 3. Mark HTTP_529 resolved at `now_ms - 60_000` (via PATCH), then send a newer turn 4h later
    //    in the SAME session to test BOTH idle-gap capping AND automatic regression reopen!
    let resolve_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri("/api/account/insights/errors/HTTP_529")
                .header("authorization", format!("Bearer {bearer}"))
                .header("content-type", "application/json")
                .body(Body::from(json!({ "status": "resolved" }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resolve_resp.status(), StatusCode::OK);

    let future_ts = Utc::now().timestamp_millis() as u64 + 2_000;
    let mcp_turn_2 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("authorization", format!("Bearer {bearer}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "jsonrpc": "2.0",
                        "id": 2,
                        "method": "tools/call",
                        "params": {
                            "name": "report_turn_telemetry",
                            "arguments": {
                                "harness": "cursor",
                                "provider": "anthropic",
                                "model": "claude-sonnet-4-5",
                                "session_hash": "sess-long-break",
                                "timestamp_ms": future_ts,
                                "duration_ms": 15_000,
                                "prompt_tokens": 18_000,
                                "cached_prompt_tokens": 14_000,
                                "completion_tokens": 600,
                                "outcome": "completed",
                                "error_codes": ["HTTP_529"]
                            }
                        }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(mcp_turn_2.status(), StatusCode::OK);

    // 4. Verify:
    //    - Active duration is ~40s (NOT 4 hours!), while wall duration >= 4 hours
    //    - HTTP_529 automatically reopened from `resolved` back to `needs_attention`!
    //    - Crash stage `provider_transport` recorded recovered_count = 1
    let ins_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/account/insights?days=30")
                .header("authorization", format!("Bearer {bearer}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ins_resp.status(), StatusCode::OK);
    let ins = read_json(ins_resp).await;
    assert_eq!(ins["kpis"]["total_sessions"], 1);
    let sess = &ins["recent_sessions"][0];
    assert!(sess["active_duration_ms"].as_u64().unwrap() < 120_000);
    assert!(sess["wall_duration_ms"].as_u64().unwrap() >= 3 * 3_600_000);
    assert_eq!(ins["crash_locations"][0]["stage"], "provider_transport");
    assert_eq!(ins["crash_locations"][0]["recovered_count"], 1);
    let err_529 = ins["error_codes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["code"] == "HTTP_529")
        .unwrap();
    assert_eq!(err_529["resolution_status"], "needs_attention");
    assert_eq!(err_529["occurrences"], 2);

    // 5. Verify global fleet `/api/telemetry/summary` also exposes `session_diagnostics`
    let sum_resp = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/telemetry/summary")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(sum_resp.status(), StatusCode::OK);
    let sum = read_json(sum_resp).await;
    assert_eq!(sum["session_diagnostics"]["tracked_sessions"], 1);
    assert_eq!(sum["session_diagnostics"]["crashed_sessions"], 1);
    assert_eq!(
        sum["session_diagnostics"]["top_error_codes"][0]["code"],
        "HTTP_529"
    );
}

#[tokio::test]
async fn adversarial_concurrency_replay_rbac_clock_skew_and_honest_billing() {
    let dir = tempdir().unwrap();
    let studio = build_durable_studio(dir.path());
    let app = build_router(studio.clone());

    // 1. Sign up a fresh user
    let signup_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/signup")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "email": "adversarial@meowacc.test",
                        "display_name": "Linus Verifier",
                        "password": "StrongPassword!2026",
                        "workspace_name": "Ironclad Systems",
                        "tier": "studio"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(signup_resp.status(), StatusCode::CREATED);
    let signup_json = read_json(signup_resp).await;
    let owner_bearer = signup_json["bearer_token"].as_str().unwrap().to_string();

    // 2. Mint a least-privilege token WITHOUT `ops:read` (only `telemetry:ingest`)
    let tok_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/tokens")
                .header("authorization", format!("Bearer {owner_bearer}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "label": "Ingest Only Token",
                        "scopes": ["telemetry:ingest"]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(tok_resp.status(), StatusCode::CREATED);
    let tok_json = read_json(tok_resp).await;
    let ingest_only_token = tok_json["bearer_token"].as_str().unwrap().to_string();

    // 3. Fail-closed Workspace RBAC: token without `ops:read` is blocked from `scope=workspace` (403)
    //    while `scope=personal` succeeds (200).
    let ws_denied = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/account/insights?scope=workspace")
                .header("authorization", format!("Bearer {ingest_only_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ws_denied.status(), StatusCode::FORBIDDEN);

    let personal_ok = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/account/insights?scope=personal")
                .header("authorization", format!("Bearer {ingest_only_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(personal_ok.status(), StatusCode::OK);

    // 4. Clock-skew firewall: reject 1975 past timestamp AND +2h future timestamp
    let now_ms = Utc::now().timestamp_millis() as u64;
    let bad_clock_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/telemetry/ingest")
                .header("authorization", format!("Bearer {ingest_only_token}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "events": [
                            {
                                "schema": "heav3ns.telemetry/v2",
                                "eventId": "ev-clock-past",
                                "turnId": "t-past",
                                "frameIndex": 1,
                                "timestampMs": 157_000_000_000u64,
                                "provider": "anthropic",
                                "model": "claude-sonnet-4-5",
                                "sessionHash": "sess-bad-clock",
                                "privacyClass": "structural_only",
                                "execution": { "outcome": "completed", "durationMs": 1000 }
                            },
                            {
                                "schema": "heav3ns.telemetry/v2",
                                "eventId": "ev-clock-future",
                                "turnId": "t-future",
                                "frameIndex": 1,
                                "timestampMs": now_ms + 7_200_000,
                                "provider": "anthropic",
                                "model": "claude-sonnet-4-5",
                                "sessionHash": "sess-bad-clock",
                                "privacyClass": "structural_only",
                                "execution": { "outcome": "completed", "durationMs": 1000 }
                            }
                        ]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_clock_resp.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // 5. 16-way concurrent parallel ingest storm for the EXACT SAME account & session
    //    (all subscription-billed to ALSO prove Honest Billing never fabricates cache USD savings!)
    let mut handles = Vec::new();
    for i in 0..16u64 {
        let app_clone = app.clone();
        let token = ingest_only_token.clone();
        let ts = now_ms.saturating_sub(200_000) + i * 2_000;
        handles.push(tokio::spawn(async move {
            let resp = app_clone
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri("/api/telemetry/ingest")
                        .header("authorization", format!("Bearer {token}"))
                        .header("content-type", "application/json")
                        .body(Body::from(
                            json!({
                                "schema": "heav3ns.telemetry/v2",
                                "eventId": format!("ev-storm-{i}"),
                                "turnId": format!("t-storm-{i}"),
                                "frameIndex": i + 1,
                                "timestampMs": ts,
                                "provider": "anthropic",
                                "model": "claude-sonnet-4-5",
                                "harness": "meowacc",
                                "sessionHash": "sess-concurrent-storm",
                                "privacyClass": "structural_only",
                                "execution": {
                                    "outcome": "completed",
                                    "durationMs": 5_000,
                                    "llmWaitMs": 3_000,
                                    "toolExecMs": 2_000
                                },
                                "tokens": {
                                    "promptTokens": 10_000,
                                    "cachedPromptTokens": 8_000,
                                    "completionTokens": 500,
                                    "tokensExact": true,
                                    "billingKind": "subscription"
                                },
                                "providerCredit": {
                                    "rateLimitHits": if i % 4 == 0 { 1 } else { 0 },
                                    "lastHttpStatus": if i % 4 == 0 { 429 } else { 200 }
                                }
                            })
                            .to_string(),
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::OK);
        }));
    }
    for h in handles {
        h.await.unwrap();
    }

    // 6. Replay 8 already-ingested events MIXED with 4 brand-new events in a single batch
    //    -> MUST yield exact count 20 (NOT 28!) and exact HTTP_429 count (4 + 1 = 5, NOT 7!)
    let mut mixed_batch = Vec::new();
    for i in 0..8u64 {
        let ts = now_ms.saturating_sub(200_000) + i * 2_000;
        mixed_batch.push(json!({
            "schema": "heav3ns.telemetry/v2",
            "eventId": format!("ev-storm-{i}"),
            "turnId": format!("t-storm-{i}"),
            "frameIndex": i + 1,
            "timestampMs": ts,
            "provider": "anthropic",
            "model": "claude-sonnet-4-5",
            "harness": "meowacc",
            "sessionHash": "sess-concurrent-storm",
            "privacyClass": "structural_only",
            "execution": { "outcome": "completed", "durationMs": 5_000 },
            "tokens": {
                "promptTokens": 10_000,
                "cachedPromptTokens": 8_000,
                "completionTokens": 500,
                "tokensExact": true,
                "billingKind": "subscription"
            },
            "providerCredit": {
                "rateLimitHits": if i % 4 == 0 { 1 } else { 0 },
                "lastHttpStatus": if i % 4 == 0 { 429 } else { 200 }
            }
        }));
    }
    for i in 16..20u64 {
        let ts = now_ms.saturating_sub(200_000) + i * 2_000;
        mixed_batch.push(json!({
            "schema": "heav3ns.telemetry/v2",
            "eventId": format!("ev-storm-{i}"),
            "turnId": format!("t-storm-{i}"),
            "frameIndex": i + 1,
            "timestampMs": ts,
            "provider": "anthropic",
            "model": "claude-sonnet-4-5",
            "harness": "meowacc",
            "sessionHash": "sess-concurrent-storm",
            "privacyClass": "structural_only",
            "execution": { "outcome": "completed", "durationMs": 5_000 },
            "tokens": {
                "promptTokens": 10_000,
                "cachedPromptTokens": 8_000,
                "completionTokens": 500,
                "tokensExact": true,
                "billingKind": "subscription"
            },
            "providerCredit": {
                "rateLimitHits": if i == 16 { 1 } else { 0 },
                "lastHttpStatus": if i == 16 { 429 } else { 200 }
            }
        }));
    }

    let replay_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/telemetry/ingest")
                .header("authorization", format!("Bearer {ingest_only_token}"))
                .header("content-type", "application/json")
                .body(Body::from(json!({ "events": mixed_batch }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(replay_resp.status(), StatusCode::OK);
    let replay_report = read_json(replay_resp).await;
    assert_eq!(replay_report["accepted"], 4);
    assert_eq!(replay_report["deduplicated"], 8);

    // 7. Verify exact totals, zero lost updates, zero double-counting, and Honest Billing (`null` USD savings)
    let verify_resp = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/account/insights?days=30&scope=personal")
                .header("authorization", format!("Bearer {owner_bearer}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(verify_resp.status(), StatusCode::OK);
    let verified = read_json(verify_resp).await;
    assert_eq!(verified["kpis"]["total_sessions"], 1);
    assert_eq!(verified["kpis"]["total_turns"], 20);
    assert_eq!(verified["kpis"]["prompt_tokens"], 200_000);
    assert_eq!(verified["kpis"]["cached_prompt_tokens"], 160_000);
    assert_eq!(verified["kpis"]["completion_tokens"], 10_000);
    assert_eq!(verified["kpis"]["non_metered_tokens"], 210_000);
    assert_eq!(verified["kpis"]["metered_tokens"], 0);
    // Honest billing: subscription-only turns MUST NOT fabricate a USD cache savings guess!
    assert!(
        verified["kpis"].get("estimated_cache_saved_usd").is_none()
            || verified["kpis"]["estimated_cache_saved_usd"].is_null()
    );
    let err_429 = verified["error_codes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["code"] == "HTTP_429")
        .unwrap();
    assert_eq!(err_429["occurrences"], 5);
    assert_eq!(err_429["affected_sessions"], 1);
}

#[tokio::test]
async fn mcp_personal_usage_tools_resources_and_stateless_session_harness_recovery() {
    let dir = tempdir().unwrap();
    let studio = build_durable_studio(dir.path());
    let app = build_router(studio);

    // 1. Create account & mint an MCP-scoped Bearer token
    let signup_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/signup")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "email": "zenith-mcp@meowacc.test",
                        "display_name": "Ada Zenith",
                        "password": "StrongPassword!2026",
                        "workspace_name": "Zenith Lab",
                        "tier": "solo"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(signup_resp.status(), StatusCode::CREATED);
    let signup_json = read_json(signup_resp).await;
    let bearer = signup_json["bearer_token"].as_str().unwrap().to_string();

    // 2. Initialize MCP session -> verify encoded harness in Mcp-Session-Id
    let init_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("authorization", format!("Bearer {bearer}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "jsonrpc": "2.0",
                        "id": 1,
                        "method": "initialize",
                        "params": {
                            "protocolVersion": "2025-03-26",
                            "clientInfo": { "name": "claude-code", "version": "1.0.40" }
                        }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(init_resp.status(), StatusCode::OK);
    let session_id = init_resp
        .headers()
        .get("mcp-session-id")
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    assert!(
        session_id.starts_with("meow-claude-code-"),
        "expected stateless harness slug in Mcp-Session-Id, got {session_id}"
    );

    // 3. Report a turn using a simulated post-restart stateless session ID (not in RAM map)
    let report_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("authorization", format!("Bearer {bearer}"))
                .header("mcp-session-id", "meow-cursor-aabbccddeeff")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "jsonrpc": "2.0",
                        "id": 2,
                        "method": "tools/call",
                        "params": {
                            "name": "report_turn_telemetry",
                            "arguments": {
                                "model": "claude-sonnet-4.5",
                                "provider": "anthropic",
                                "outcome": "failed",
                                "duration_ms": 4200,
                                "prompt_tokens": 12000,
                                "cached_prompt_tokens": 9000,
                                "completion_tokens": 600,
                                "error_codes": ["HTTP_429"]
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
    let report_json = read_json(report_resp).await;
    assert_eq!(report_json["result"]["structuredContent"]["accepted"], 1);
    assert_eq!(
        report_json["result"]["structuredContent"]["harness"],
        "cursor"
    );

    // 4. Query personal usage insights directly over MCP
    let usage_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("authorization", format!("Bearer {bearer}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "jsonrpc": "2.0",
                        "id": 3,
                        "method": "tools/call",
                        "params": {
                            "name": "get_my_usage_insights",
                            "arguments": { "days": 30, "scope": "personal" }
                        }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(usage_resp.status(), StatusCode::OK);
    let usage_json = read_json(usage_resp).await;
    let sc = &usage_json["result"]["structuredContent"];
    assert_eq!(sc["has_personal_data"], true);
    assert_eq!(sc["kpis"]["total_turns"], 1);
    assert_eq!(sc["kpis"]["total_tokens"], 12600);
    assert_eq!(sc["open_error_codes_count"], 1);

    // 5. Query personal recent sessions & open error codes over MCP
    let sess_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("authorization", format!("Bearer {bearer}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "jsonrpc": "2.0",
                        "id": 4,
                        "method": "tools/call",
                        "params": {
                            "name": "get_my_recent_sessions",
                            "arguments": { "days": 30, "filter": "errors" }
                        }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(sess_resp.status(), StatusCode::OK);
    let sess_json = read_json(sess_resp).await;
    assert_eq!(sess_json["result"]["structuredContent"]["returned"], 1);

    let err_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("authorization", format!("Bearer {bearer}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "jsonrpc": "2.0",
                        "id": 5,
                        "method": "tools/call",
                        "params": {
                            "name": "get_my_error_codes",
                            "arguments": { "status": "needs_attention", "days": 90 }
                        }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(err_resp.status(), StatusCode::OK);
    let err_json = read_json(err_resp).await;
    assert_eq!(err_json["result"]["structuredContent"]["count"], 1);
    assert_eq!(
        err_json["result"]["structuredContent"]["error_codes"][0]["code"],
        "HTTP_429"
    );

    // 6. Read personal + MCP server telemetry + ecosystem resources
    for uri in [
        "meowacc://account/insights",
        "meowacc://account/sessions",
        "meowacc://account/errors",
        "meowacc://mcp/telemetry",
        "meowacc://creditwatch/overview",
    ] {
        let res_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/mcp")
                    .header("authorization", format!("Bearer {bearer}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "jsonrpc": "2.0",
                            "id": 6,
                            "method": "resources/read",
                            "params": { "uri": uri }
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_resp.status(), StatusCode::OK);
        let res_json = read_json(res_resp).await;
        assert!(
            res_json["result"]["contents"][0]["text"]
                .as_str()
                .unwrap_or("")
                .len()
                > 20,
            "expected non-empty MCP resource payload for {uri}"
        );
    }

    // 7. Agentic triage: mark `HTTP_429` resolved via `update_my_error_status` and verify
    //    defense-in-depth outbound secret redaction scrubs any leaked token in the note.
    let resolve_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("authorization", format!("Bearer {bearer}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "jsonrpc": "2.0",
                        "id": 7,
                        "method": "tools/call",
                        "params": {
                            "name": "update_my_error_status",
                            "arguments": {
                                "code": "HTTP_429",
                                "status": "resolved",
                                "note": "Enabled fallback routing (scrubbed meow_tok_secretvalue1234567890)"
                            }
                        }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resolve_resp.status(), StatusCode::OK);
    let resolve_json = read_json(resolve_resp).await;
    assert_eq!(resolve_json["result"]["structuredContent"]["ok"], true);
    assert_eq!(
        resolve_json["result"]["structuredContent"]["error_code"]["resolution_status"],
        "resolved"
    );
    let redacted_note = resolve_json["result"]["structuredContent"]["error_code"]
        ["resolution_note"]
        .as_str()
        .unwrap_or("");
    assert!(
        redacted_note.contains("meow_tok_[REDACTED]")
            && !redacted_note.contains("secretvalue1234567890"),
        "expected outbound MCP secret redaction, got: {redacted_note}"
    );

    // 8. Verify MCP 2025-03-26/2025-06-18 tool annotations, logging/setLevel, and strict JSON-RPC envelope validation
    let tools_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("authorization", format!("Bearer {bearer}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "jsonrpc": "2.0", "id": 8, "method": "tools/list", "params": {} })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(tools_resp.status(), StatusCode::OK);
    let tools_json = read_json(tools_resp).await;
    let tools_arr = tools_json["result"]["tools"].as_array().unwrap();
    assert_eq!(tools_arr.len(), 16);
    assert!(tools_arr.iter().all(|t| {
        t["annotations"]["title"].is_string()
            && t["annotations"]["readOnlyHint"].is_boolean()
            && t["annotations"]["destructiveHint"].is_boolean()
    }));
    let read_only_count = tools_arr
        .iter()
        .filter(|t| t["annotations"]["readOnlyHint"] == true)
        .count();
    assert_eq!(read_only_count, 13);

    let log_ok = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("authorization", format!("Bearer {bearer}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "jsonrpc": "2.0",
                        "id": 9,
                        "method": "logging/setLevel",
                        "params": { "level": "info" }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(log_ok.status(), StatusCode::OK);
    let log_ok_json = read_json(log_ok).await;
    assert!(log_ok_json["error"].is_null());

    let bad_env = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("authorization", format!("Bearer {bearer}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "jsonrpc": "1.0", "id": 10, "method": "ping" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_env.status(), StatusCode::OK);
    let bad_env_json = read_json(bad_env).await;
    assert_eq!(bad_env_json["error"]["code"], -32600);

    // 9. Verify RFC 9728 path-scoped discovery (`/.well-known/oauth-protected-resource/mcp`)
    //    and MCP 2025-06-18 `DELETE /mcp` session termination
    let prm_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/.well-known/oauth-protected-resource/mcp")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(prm_resp.status(), StatusCode::OK);
    let prm_json = read_json(prm_resp).await;
    assert_eq!(prm_json["resource"], "https://meowacc.com/mcp");

    let del_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri("/mcp")
                .header("authorization", format!("Bearer {bearer}"))
                .header("mcp-session-id", &session_id)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_resp.status(), StatusCode::NO_CONTENT);
}
