// [LAYER: UI]
//! Multi-harness telemetry trends, controlled plumbing vs water-heater speedup stratification,
//! and honest MCP timing precision / QAT anti-thrashing acceptance tests.

mod common;

use std::sync::Arc;
use std::time::Duration;

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use serde_json::json;
use tempfile::tempdir;
use tower::ServiceExt;

use common::{
    body_json,
    telemetry_fixtures::{build_test_studio, sample_event},
};
use meowacc::{
    api::build_router,
    core::{StudioService, TelemetryKernelConfig},
    infrastructure::{D1Ledger, LocalRateLimitCoordinator, MockReleaseClient, R2ObjectStore},
};

#[tokio::test]
async fn harness_trends_api_and_mcp_reflect_live_captured_multi_harness_telemetry() {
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

    // 1. Native HEAV3NS-CODE telemetry (metered, fast, high cache hit, high ship rate -> Pareto frontier)
    let mut native_ev = sample_event(
        "ev-trend-native-1",
        now_ms - 45_000,
        "anthropic",
        "claude-sonnet-4.5",
        true,
    );
    native_ev.harness = "heav3ns-code".to_string();
    native_ev.classification_source = "native_glxb".to_string();
    native_ev.tokens.billing_kind = meowacc::domain::BillingKind::Metered;
    native_ev.tokens.estimated_usd = Some(0.04);
    native_ev.tokens.prompt_tokens = 40_000;
    native_ev.tokens.cached_prompt_tokens = 32_000;
    native_ev.tokens.completion_tokens = 2_000;
    native_ev.execution.duration_ms = 2_400;
    service.telemetry().ingest_batch(vec![native_ev]);

    // 2. Provision authenticated Studio MCP token and ingest external harnesses via POST /mcp
    let studio_sess = service
        .auth_signup(meowacc::domain::SignupRequest {
            email: "trends-mcp@meowacc.test".to_string(),
            display_name: "Trends MCP Tester".to_string(),
            password: "StrongPassword!123".to_string(),
            workspace_name: Some("Trends Lab".to_string()),
            tier: meowacc::domain::AccountTier::Studio,
            cost_center_code: None,
            monthly_budget_usd: None,
            defer_tier_activation: false,
        })
        .expect("signup");
    let principal = service
        .authenticate_token(&studio_sess.bearer_token, false)
        .expect("principal");
    let mcp_token = service
        .auth_issue_scoped_token(
            &principal,
            meowacc::domain::CreateScopedTokenRequest {
                label: "Trends Sync".to_string(),
                scopes: Some(vec![
                    "mcp:connect".to_string(),
                    "mcp:read".to_string(),
                    "telemetry:ingest".to_string(),
                ]),
                expires_in_days: Some(30),
            },
        )
        .expect("scoped token")
        .bearer_token;

    let app = build_router(service);

    // MCP Harness A: Claude Code — higher cost ($0.18 via `cost_usd` alias), slower, lower cache -> dominated on frontier
    let mcp_claude = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("content-type", "application/json")
                .header("authorization", format!("Bearer {mcp_token}"))
                .body(Body::from(
                    json!({
                        "jsonrpc": "2.0",
                        "id": 10,
                        "method": "tools/call",
                        "params": {
                            "name": "report_turn_telemetry",
                            "arguments": {
                                "harness": "claude-code",
                                "provider": "anthropic",
                                "model": "claude-opus-4-6",
                                "prompt_tokens": 80000,
                                "cached_prompt_tokens": 16000,
                                "completion_tokens": 3000,
                                "duration_ms": 9500,
                                "cost_usd": 0.18,
                                "outcome": "completed",
                                "lines_added": 45
                            }
                        }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(mcp_claude.status(), StatusCode::OK);

    // MCP Harness B: Codex CLI — ultra-cheap ($0.015), fast, strong ship rate -> Pareto frontier leader at low cost
    let mcp_codex = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("content-type", "application/json")
                .header("authorization", format!("Bearer {mcp_token}"))
                .body(Body::from(
                    json!({
                        "jsonrpc": "2.0",
                        "id": 11,
                        "method": "tools/call",
                        "params": {
                            "name": "report_turn_telemetry",
                            "arguments": {
                                "harness": "codex-cli",
                                "provider": "openai",
                                "model": "gpt-6-luna",
                                "prompt_tokens": 25000,
                                "cached_prompt_tokens": 15000,
                                "completion_tokens": 1500,
                                "duration_ms": 1800,
                                "estimated_usd": 0.015,
                                "outcome": "completed",
                                "lines_added": 30
                            }
                        }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(mcp_codex.status(), StatusCode::OK);

    // MCP Harness C: Aider on local Ollama ($0 local_no_bill)
    let mcp_aider = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("content-type", "application/json")
                .header("authorization", format!("Bearer {mcp_token}"))
                .body(Body::from(
                    json!({
                        "jsonrpc": "2.0",
                        "id": 12,
                        "method": "tools/call",
                        "params": {
                            "name": "report_turn_telemetry",
                            "arguments": {
                                "harness": "aider",
                                "provider": "ollama",
                                "model": "qwen2.5-coder:32b",
                                "prompt_tokens": 18000,
                                "cached_prompt_tokens": 9000,
                                "completion_tokens": 1200,
                                "duration_ms": 4200,
                                "billing_kind": "local_no_bill",
                                "outcome": "completed",
                                "lines_added": 18
                            }
                        }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(mcp_aider.status(), StatusCode::OK);

    // 3. Query GET /api/market/v1/harnesses/trends (all 5 trends + live capture sources)
    let hub_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/market/v1/harnesses/trends")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(hub_resp.status(), StatusCode::OK);
    let etag = hub_resp
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .unwrap()
        .to_string();
    let hub_json = body_json(hub_resp).await;

    assert_eq!(hub_json["schema"], "meowacc.market.harness_trends/v1");
    assert_eq!(hub_json["trends"].as_array().unwrap().len(), 7);
    assert_eq!(hub_json["telemetry_sources"]["native_glxb_turns"], 1);
    assert_eq!(hub_json["telemetry_sources"]["mcp_turns"], 3);
    assert_eq!(hub_json["telemetry_sources"]["observed_harnesses"], 4);
    assert_eq!(hub_json["telemetry_sources"]["metered_harnesses"], 3);
    assert_eq!(hub_json["telemetry_sources"]["local_free_harnesses"], 1);

    // Verify ETag 304 Not Modified on /api/market/v1/harnesses/trends
    let not_mod = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/market/v1/harnesses/trends")
                .header("if-none-match", etag)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(not_mod.status(), StatusCode::NOT_MODIFIED);

    // Verify per-harness real captured cost_per_turn_usd, billing_mode, telemetry_channels & pair matrix
    let harnesses = hub_json["harnesses"].as_array().unwrap();
    let hc = harnesses.iter().find(|h| h["id"] == "meowacc").unwrap();
    assert_eq!(hc["billing_mode"], "metered");
    assert!((hc["cost_per_turn_usd"].as_f64().unwrap() - 0.04).abs() < 1e-6);
    assert_eq!(hc["telemetry_channels"], json!(["native_glxb"]));
    assert_eq!(hc["provider_model_matrix"][0]["p95_ms"], 2400);
    assert!(
        (hc["provider_model_matrix"][0]["cost_per_turn_usd"]
            .as_f64()
            .unwrap()
            - 0.04)
            .abs()
            < 1e-6
    );

    let cc = harnesses.iter().find(|h| h["id"] == "claude-code").unwrap();
    assert_eq!(cc["billing_mode"], "metered");
    assert!((cc["cost_per_turn_usd"].as_f64().unwrap() - 0.18).abs() < 1e-6);
    assert_eq!(cc["telemetry_channels"], json!(["mcp_streamable_http"]));

    let aider = harnesses.iter().find(|h| h["id"] == "aider").unwrap();
    assert_eq!(aider["billing_mode"], "local_no_bill");
    assert_eq!(aider["cost_per_turn_usd"].as_f64().unwrap(), 0.0);

    // 4. Query focused GET /api/market/v1/harnesses/trends/frontier
    let frontier_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/market/v1/harnesses/trends/frontier")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(frontier_resp.status(), StatusCode::OK);
    let frontier_json = body_json(frontier_resp).await;
    assert_eq!(frontier_json["active_trend"], "frontier");
    assert_eq!(frontier_json["trends"].as_array().unwrap().len(), 1);
    let frontier_ids: Vec<&str> = frontier_json["trends"][0]["pareto_frontier_harness_ids"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    assert!(frontier_ids.contains(&"codex-cli"));
    assert!(frontier_ids.contains(&"meowacc"));
    assert!(
        !frontier_ids.contains(&"claude-code"),
        "expensive lower-velocity harness must be dominated on Pareto frontier: {frontier_ids:?}"
    );

    // 5. Unknown trend slug returns 404
    let bad_trend = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/market/v1/harnesses/trends/does-not-exist")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_trend.status(), StatusCode::NOT_FOUND);

    // 6. MCP `get_harness_trends` tool & `meowacc://rankings/harnesses/trends` resource
    let mcp_trends = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("content-type", "application/json")
                .header("authorization", format!("Bearer {mcp_token}"))
                .body(Body::from(
                    json!({
                        "jsonrpc": "2.0",
                        "id": 20,
                        "method": "tools/call",
                        "params": {
                            "name": "get_harness_trends",
                            "arguments": { "trend": "latency", "window": "all" }
                        }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(mcp_trends.status(), StatusCode::OK);
    let mcp_trends_json = body_json(mcp_trends).await;
    let tool_text = mcp_trends_json["result"]["content"][0]["text"]
        .as_str()
        .unwrap();
    let parsed_tool: serde_json::Value = serde_json::from_str(tool_text).unwrap();
    assert_eq!(parsed_tool["active_trend"], "latency");
    assert_eq!(parsed_tool["telemetry_sources"]["mcp_turns"], 3);

    let mcp_res = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("content-type", "application/json")
                .header("authorization", format!("Bearer {mcp_token}"))
                .body(Body::from(
                    json!({
                        "jsonrpc": "2.0",
                        "id": 21,
                        "method": "resources/read",
                        "params": { "uri": "meowacc://rankings/harnesses/trends" }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(mcp_res.status(), StatusCode::OK);
    let mcp_res_json = body_json(mcp_res).await;
    let res_text = mcp_res_json["result"]["contents"][0]["text"]
        .as_str()
        .unwrap();
    let parsed_res: serde_json::Value = serde_json::from_str(res_text).unwrap();
    assert_eq!(parsed_res["schema"], "meowacc.market.harness_trends/v1");
    assert_eq!(parsed_res["trends"].as_array().unwrap().len(), 7);
}

#[test]
fn harness_plumbing_vs_water_heater_controlled_30x_speedup_and_context_stratification() {
    let dir = tempdir().expect("temp dir");
    let service = build_test_studio(Some(dir.path()), 64);
    let kernel = service.telemetry();

    let now_ms = chrono::Utc::now().timestamp_millis() as u64;

    // Two harnesses calling the EXACT same upstream provider + model + context bucket (32K-128K)
    // with identical 8,000ms external provider wait & 600ms TTFT, but 30x different plumbing:
    // - `meowacc`: 100ms orchestration (25ms dispatch + 40ms local + 20ms tools + 15ms CAS)
    // - `claude-code`: 3,000ms orchestration (750ms dispatch + 1,250ms local + 800ms tools + 200ms CAS)
    let mut batch = Vec::new();
    for i in 0..12u64 {
        let mut fast = sample_event(
            &format!("plumb-fast-lg-{i}"),
            now_ms - (i * 1000),
            "anthropic",
            "claude-sonnet-4-5",
            true,
        );
        fast.harness = "meowacc".to_string();
        fast.tokens.prompt_tokens = 48_000; // 32K-128K bucket
        fast.tokens.cached_prompt_tokens = 38_000;
        fast.tokens.completion_tokens = 1_200;
        fast.safety.lines_added = 45;
        fast.safety.lines_removed = 15;
        fast.execution.timing_precision = meowacc::domain::TimingPrecision::FullWaterfall;
        fast.execution.duration_ms = 8_100;
        fast.execution.llm_wait_ms = 8_000;
        fast.execution.ttft_ms = Some(600);
        fast.execution.llm_rounds = 2;
        fast.execution.dispatch_ms = Some(25);
        fast.execution.local_overhead_ms = Some(40);
        fast.execution.tool_exec_ms = 20;
        fast.execution.cas_ms = 15;
        fast.execution.orchestration_ms = Some(100);
        fast.execution.approval_wait_ms = 0;
        batch.push(fast);

        let mut slow = sample_event(
            &format!("plumb-slow-lg-{i}"),
            now_ms - (i * 1000) - 500,
            "anthropic",
            "claude-sonnet-4-5",
            true,
        );
        slow.harness = "claude-code".to_string();
        slow.tokens.prompt_tokens = 48_000; // identical 32K-128K bucket
        slow.tokens.cached_prompt_tokens = 24_000;
        slow.tokens.completion_tokens = 1_200;
        slow.safety.lines_added = 45;
        slow.safety.lines_removed = 15;
        slow.execution.timing_precision = meowacc::domain::TimingPrecision::FullWaterfall;
        slow.execution.duration_ms = 11_000;
        slow.execution.llm_wait_ms = 8_000;
        slow.execution.ttft_ms = Some(600);
        slow.execution.llm_rounds = 2;
        slow.execution.dispatch_ms = Some(750);
        slow.execution.local_overhead_ms = Some(1_250);
        slow.execution.tool_exec_ms = 800;
        slow.execution.cas_ms = 200;
        slow.execution.orchestration_ms = Some(3_000);
        slow.execution.approval_wait_ms = 0;
        batch.push(slow);
    }

    // Also add <8K small-context turns for `meowacc` to verify context-length stratification
    // isolates smaller provider prefill TTFT (120ms) while plumbing stays flat (~100ms).
    for i in 0..4u64 {
        let mut small = sample_event(
            &format!("plumb-fast-sm-{i}"),
            now_ms - 20_000 - (i * 1000),
            "anthropic",
            "claude-sonnet-4-5",
            true,
        );
        small.harness = "meowacc".to_string();
        small.tokens.prompt_tokens = 4_000; // <8K bucket
        small.tokens.cached_prompt_tokens = 3_200;
        small.execution.timing_precision = meowacc::domain::TimingPrecision::FullWaterfall;
        small.execution.duration_ms = 2_100;
        small.execution.llm_wait_ms = 2_000;
        small.execution.ttft_ms = Some(120);
        small.execution.dispatch_ms = Some(25);
        small.execution.local_overhead_ms = Some(40);
        small.execution.tool_exec_ms = 20;
        small.execution.cas_ms = 15;
        small.execution.orchestration_ms = Some(100);
        batch.push(small);
    }

    let ingest = kernel.ingest_batch(batch);
    assert_eq!(ingest.accepted, 28);

    let resp = kernel.market_harnesses(meowacc::domain::RankingWindow::All);
    let fast_h = resp
        .harnesses
        .iter()
        .find(|h| h.id == "meowacc")
        .expect("meowacc harness");
    let slow_h = resp
        .harnesses
        .iter()
        .find(|h| h.id == "claude-code")
        .expect("claude-code harness");

    // 1. Disjoint plumbing vs provider latency isolation
    assert_eq!(fast_h.attribution.timing_coverage_pct, 100.0);
    assert_eq!(fast_h.attribution.attribution_confidence, "high");
    assert!(fast_h.attribution.orchestration_p50_ms.unwrap() <= 120);
    assert!(fast_h.attribution.dispatch_p50_ms.unwrap() <= 35);
    assert!(slow_h.attribution.orchestration_p50_ms.unwrap() >= 2_600);
    assert!(slow_h.attribution.dispatch_p50_ms.unwrap() >= 650);

    // 2. Dark-time residual SLI (< 1%) since all spans sum cleanly to active_ms
    assert!(fast_h.attribution.waterfall_residual_pct.unwrap() < 1.0);
    assert!(slow_h.attribution.waterfall_residual_pct.unwrap() < 1.0);

    // 3. Controlled same-provider × model × context_bucket 30x plumbing speedup ratio
    assert_eq!(fast_h.attribution.matched_cohorts_count, 1);
    assert_eq!(slow_h.attribution.matched_cohorts_count, 1);
    let fast_mult = fast_h.attribution.plumbing_speedup_vs_fleet.unwrap();
    let slow_mult = slow_h.attribution.plumbing_speedup_vs_fleet.unwrap();
    let relative_speedup = fast_mult / slow_mult;
    assert!(
        (24.0..=36.0).contains(&relative_speedup),
        "expected ~30x controlled plumbing speedup, got {relative_speedup:.2}x (fast={fast_mult}, slow={slow_mult})"
    );
    assert!(fast_h.attribution.plumbing_score > slow_h.attribution.plumbing_score + 5.0);

    // 4. Context stratification isolates provider prefill TTFT growth while plumbing stays flat
    assert_eq!(fast_h.attribution.context_buckets.len(), 2);
    let sm_bucket = fast_h
        .attribution
        .context_buckets
        .iter()
        .find(|b| b.bucket == "lt_8k")
        .expect("lt_8k bucket");
    let lg_bucket = fast_h
        .attribution
        .context_buckets
        .iter()
        .find(|b| b.bucket == "32k_128k")
        .expect("32k_128k bucket");
    assert!(lg_bucket.provider_ttft_p50_ms.unwrap() > sm_bucket.provider_ttft_p50_ms.unwrap() * 3);
    assert!(lg_bucket.orchestration_p50_ms.unwrap() <= 120);

    // 5. Dedicated `plumbing` & `throughput` Pareto frontier trends include `meowacc` on the frontier
    let plumbing_trend =
        kernel.market_harness_trends(meowacc::domain::RankingWindow::All, Some("plumbing"));
    assert_eq!(plumbing_trend.trends.len(), 1);
    assert_eq!(plumbing_trend.trends[0].slug, "plumbing");
    assert!(plumbing_trend.trends[0]
        .pareto_frontier_harness_ids
        .contains(&"meowacc".to_string()));
}

#[tokio::test]
async fn mcp_honest_timing_precision_e2e_only_vs_full_waterfall_and_qat_anti_thrashing() {
    let dir = tempdir().expect("temp dir");
    let service = build_test_studio(Some(dir.path()), 64);
    let studio_sess = service
        .auth_signup(meowacc::domain::SignupRequest {
            email: "plumbing-mcp@meowacc.test".to_string(),
            display_name: "Plumbing MCP Tester".to_string(),
            password: "StrongPassword!123".to_string(),
            workspace_name: Some("Plumbing Lab".to_string()),
            tier: meowacc::domain::AccountTier::Studio,
            cost_center_code: None,
            monthly_budget_usd: None,
            defer_tier_activation: false,
        })
        .expect("signup");
    let principal = service
        .authenticate_token(&studio_sess.bearer_token, false)
        .expect("principal");
    let mcp_token = service
        .auth_issue_scoped_token(
            &principal,
            meowacc::domain::CreateScopedTokenRequest {
                label: "Plumbing Sync".to_string(),
                scopes: Some(vec![
                    "mcp:connect".to_string(),
                    "mcp:read".to_string(),
                    "telemetry:ingest".to_string(),
                ]),
                expires_in_days: Some(30),
            },
        )
        .expect("scoped token")
        .bearer_token;
    let app = build_router(service.clone());

    // 1. E2E-only MCP turn (cursor omits llm_wait_ms & orchestration_ms):
    //    MUST NOT fabricate 0ms orchestration or 100% provider wait!
    let e2e_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("content-type", "application/json")
                .header("authorization", format!("Bearer {mcp_token}"))
                .body(Body::from(
                    json!({
                        "jsonrpc": "2.0",
                        "id": 101,
                        "method": "tools/call",
                        "params": {
                            "name": "report_turn_telemetry",
                            "arguments": {
                                "harness": "cursor",
                                "provider": "anthropic",
                                "model": "claude-sonnet-4-5",
                                "outcome": "completed",
                                "duration_ms": 5000,
                                "ttft_ms": 420,
                                "prompt_tokens": 12000,
                                "cached_prompt_tokens": 8000,
                                "completion_tokens": 600,
                                "lines_added": 20
                            }
                        }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(e2e_resp.status(), StatusCode::OK);

    // 2. Full-waterfall MCP turn with 30s human approval wait (codex-cli):
    //    active_ms = 4,000ms (excludes 30s approval wait!), so QAT stays fast despite 34s E2E.
    let full_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("content-type", "application/json")
                .header("authorization", format!("Bearer {mcp_token}"))
                .body(Body::from(
                    json!({
                        "jsonrpc": "2.0",
                        "id": 102,
                        "method": "tools/call",
                        "params": {
                            "name": "report_turn_telemetry",
                            "arguments": {
                                "harness": "codex-cli",
                                "provider": "openai",
                                "model": "gpt-5.4",
                                "outcome": "completed",
                                "duration_ms": 34000,
                                "approval_wait_ms": 30000,
                                "dispatch_ms": 60,
                                "orchestration_ms": 500,
                                "llm_wait_ms": 3500,
                                "tool_exec_ms": 350,
                                "cas_ms": 40,
                                "ttft_ms": 250,
                                "prompt_tokens": 14000,
                                "cached_prompt_tokens": 10000,
                                "completion_tokens": 800,
                                "lines_added": 50
                            }
                        }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(full_resp.status(), StatusCode::OK);

    // 3. Thrashing harness (aider): 4 failed turns + 1 completed turn, all ultra-fast 1s turns.
    //    High raw throughput (3,600 turns/hr), but QAT collapses 5x because 80% failed!
    for i in 0..5 {
        let outcome = if i == 0 { "completed" } else { "failed" };
        let r = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/mcp")
                    .header("content-type", "application/json")
                    .header("authorization", format!("Bearer {mcp_token}"))
                    .body(Body::from(
                        json!({
                            "jsonrpc": "2.0",
                            "id": 110 + i,
                            "method": "tools/call",
                            "params": {
                                "name": "report_turn_telemetry",
                                "arguments": {
                                    "harness": "aider",
                                    "provider": "openai",
                                    "model": "gpt-5.4",
                                    "outcome": outcome,
                                    "duration_ms": 1000,
                                    "dispatch_ms": 50,
                                    "orchestration_ms": 200,
                                    "llm_wait_ms": 800,
                                    "prompt_tokens": 4000,
                                    "completion_tokens": 300,
                                    "turn_id": format!("aider-thrash-{i}")
                                }
                            }
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK);
    }

    let harnesses = service
        .telemetry()
        .market_harnesses(meowacc::domain::RankingWindow::All)
        .harnesses;

    let cursor = harnesses.iter().find(|h| h.id == "cursor").expect("cursor");
    assert_eq!(cursor.attribution.attribution_confidence, "e2e_only");
    assert_eq!(cursor.attribution.timing_coverage_pct, 0.0);
    assert_eq!(cursor.attribution.orchestration_p50_ms, None);
    assert_eq!(cursor.attribution.dispatch_p50_ms, None);
    assert_eq!(cursor.attribution.provider_wait_p50_ms, None);
    assert_eq!(cursor.attribution.e2e_p50_ms, cursor.median_p50_ms);
    assert!(cursor.attribution.provider_ttft_p50_ms.is_some());

    let codex = harnesses
        .iter()
        .find(|h| h.id == "codex-cli")
        .expect("codex-cli");
    assert_eq!(codex.attribution.timing_coverage_pct, 100.0);
    assert!(codex.attribution.e2e_p50_ms >= 30_000);
    assert!(codex.attribution.active_p50_ms <= 5_000);
    assert!(codex.attribution.dispatch_p50_ms.unwrap() <= 80);
    assert!(codex.attribution.orchestration_p50_ms.unwrap() <= 600);
    assert!(codex.attribution.provider_wait_p50_ms.unwrap() >= 3_000);
    // 1 verified ship in 4s active time = 900 ships/active-hr (unaffected by 30s coffee break!)
    assert!(codex.attribution.qat_verified_ships_per_active_hour >= 850.0);

    let aider = harnesses.iter().find(|h| h.id == "aider").expect("aider");
    assert!(
        aider.attribution.turns_per_active_hour
            > aider.attribution.qat_verified_ships_per_active_hour * 4.5,
        "QAT must discount failed/thrashing turns heavily"
    );
}
