// [LAYER: UI]
//! Market v1 canonical consolidation, arbitrage, exchanges, SVG badges, coalesced SSE,
//! waterfall privacy firewall, exact metered waste, percentiles, and pass-2 enrichment tests.

mod common;

use std::sync::Arc;
use std::time::Duration;

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use tempfile::tempdir;
use tower::ServiceExt;

use common::{
    body_json,
    telemetry_fixtures::{build_test_studio, sample_event},
};
use meowacc::{
    api::build_router,
    core::{StudioService, TelemetryKernelConfig},
    domain::{BillingKind, TurnOutcome},
    infrastructure::{D1Ledger, LocalRateLimitCoordinator, MockReleaseClient, R2ObjectStore},
};

#[tokio::test]
async fn market_v1_canonical_consolidation_arbitrage_exchanges_and_svg_badge() {
    let dir = tempdir().unwrap();
    let studio = StudioService::with_telemetry_config(
        Arc::new(D1Ledger::open_local(dir.path().join("d1")).unwrap()),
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

    // Same canonical model `gpt-5.6-terra` served across TWO provider exchanges (`openai` vs `openai-codex`)
    let mut e1 = sample_event(
        "hm-mkt-1",
        1_767_000_000_000,
        "openai",
        "gpt-5.6-terra",
        true,
    );
    e1.execution.duration_ms = 1_200;
    e1.tokens.estimated_usd = Some(0.06);
    e1.tokens.prompt_tokens = 20_000;
    e1.tokens.cached_prompt_tokens = 16_000;

    let mut e2 = sample_event(
        "hm-mkt-2",
        1_767_086_400_000,
        "openai-codex",
        "gpt-5.6-terra",
        true,
    );
    e2.execution.duration_ms = 3_600;
    e2.tokens.estimated_usd = Some(0.02);
    e2.tokens.prompt_tokens = 24_000;
    e2.tokens.cached_prompt_tokens = 10_000;

    let res = studio.telemetry().ingest_batch(vec![e1, e2]);
    assert_eq!(res.accepted, 2);

    let app = build_router(studio);

    // 1. /api/market/v1/snapshot returns canonical asset consolidating both venues + 65 Factory exchanges + ETag 304
    let snap_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/market/v1/snapshot")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(snap_resp.status(), StatusCode::OK);
    let etag = snap_resp
        .headers()
        .get("etag")
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let snap = body_json(snap_resp).await;
    assert_eq!(snap["schema"], "meowacc.market/v1");
    assert_eq!(snap["assets"].as_array().unwrap().len(), 1);
    assert_eq!(snap["assets"][0]["venue_count"], 2);
    assert!(snap["exchanges"].as_array().unwrap().len() >= 60);

    // Conditional If-None-Match returns 304 Not Modified
    let not_mod = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/market/v1/snapshot")
                .header("if-none-match", etag)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(not_mod.status(), StatusCode::NOT_MODIFIED);

    // 2. /api/market/v1/assets/gpt-5-6-terra resolves canonical model with arbitrage spread
    let asset_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/market/v1/assets/gpt-5-6-terra")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(asset_resp.status(), StatusCode::OK);
    let asset_json = body_json(asset_resp).await;
    assert_eq!(asset_json["asset"]["arbitrage"]["venue_count"], 2);
    assert_eq!(asset_json["asset"]["arbitrage"]["fastest_p50_ms"], 1200);

    // 3. /api/market/v1/providers/openai resolves provider exchange entry
    let prov_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/market/v1/providers/openai")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(prov_resp.status(), StatusCode::OK);
    let prov_json = body_json(prov_resp).await;
    assert_eq!(prov_json["exchange"]["id"], "openai");
    assert_eq!(prov_json["exchange"]["observed_live"], true);

    // 4. /api/market/v1/categories returns authoritative CMC sectors & top assets
    let cat_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/market/v1/categories")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cat_resp.status(), StatusCode::OK);
    let cat_json = body_json(cat_resp).await;
    assert!(cat_json["categories"].as_array().unwrap().len() >= 5);
    assert!(!snap["global"]["chart_series"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(snap["global"]["season_index"]["score"].as_u64().is_some());
    assert!(snap["global"]["meow_composite_index"].as_f64().unwrap() > 0.0);
    assert!(!snap["assets"][0]["chart_series"]
        .as_array()
        .unwrap()
        .is_empty());

    let movers_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/market/v1/movers")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(movers_resp.status(), StatusCode::OK);
    let movers_json = body_json(movers_resp).await;
    assert_eq!(
        movers_json["movers"]["gainers"].as_array().unwrap().len(),
        1
    );
    assert_eq!(
        movers_json["movers"]["fastest"].as_array().unwrap().len(),
        1
    );

    // 5. /api/market/v1/badge/openai/gpt-5.6-terra.svg & canonical ?metric=cap return valid SVG shields
    let badge_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/market/v1/badge/openai/gpt-5.6-terra.svg")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(badge_resp.status(), StatusCode::OK);
    assert!(badge_resp
        .headers()
        .get("content-type")
        .unwrap()
        .to_str()
        .unwrap()
        .contains("image/svg+xml"));
    let svg_bytes = axum::body::to_bytes(badge_resp.into_body(), 65_536)
        .await
        .unwrap();
    let svg_text = String::from_utf8(svg_bytes.to_vec()).unwrap();
    assert!(svg_text.contains("<svg") && svg_text.contains("MEOW/ACC"));

    let canon_badge = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/market/v1/badge/canonical/gpt-5-6-terra.svg?metric=cap")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(canon_badge.status(), StatusCode::OK);
    let canon_svg = String::from_utf8(
        axum::body::to_bytes(canon_badge.into_body(), 65_536)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(canon_svg.contains("vTOK") && canon_svg.contains("% ship"));

    // 6. /api/market/v1/ticker.svg & /api/market/v1/snapshots return live SVG ticker & audit log
    let ticker_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/market/v1/ticker.svg")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ticker_resp.status(), StatusCode::OK);
    let ticker_svg = String::from_utf8(
        axum::body::to_bytes(ticker_resp.into_body(), 65_536)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(ticker_svg.contains("<svg") && ticker_svg.contains("MEOW/ACC"));

    let snaps_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/market/v1/snapshots")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(snaps_resp.status(), StatusCode::OK);
    let snaps_json = body_json(snaps_resp).await;
    assert_eq!(snaps_json["schema"], "meowacc.market/v1");
    assert!(snaps_json["publications"].is_array());

    let signals_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/market/v1/signals")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(signals_resp.status(), StatusCode::OK);
    let signals_json = body_json(signals_resp).await;
    assert!(!signals_json["signals"].as_array().unwrap().is_empty());

    let protos_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/market/v1/protocols")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(protos_resp.status(), StatusCode::OK);
    let protos_json = body_json(protos_resp).await;
    assert!(protos_json["protocols"].as_array().unwrap().len() >= 3);

    let index_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/market/v1/index")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(index_resp.status(), StatusCode::OK);
    let index_json = body_json(index_resp).await;
    assert_eq!(index_json["index"]["symbol"], "MEOW10");
    assert_eq!(index_json["index"]["constituent_count"], 1);

    let idx_badge = app
        .oneshot(
            Request::builder()
                .uri("/api/market/v1/badge/index/meow10.svg")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(idx_badge.status(), StatusCode::OK);
    let idx_svg = String::from_utf8(
        axum::body::to_bytes(idx_badge.into_body(), 65_536)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(idx_svg.contains("MEOW10") && idx_svg.contains("vTOK"));
}

#[tokio::test]
async fn market_methods_pool_stats_and_coalesced_sse_stream_work() {
    let dir = tempdir().unwrap();
    let studio = StudioService::with_telemetry_config(
        Arc::new(D1Ledger::open_local(dir.path().join("d1")).unwrap()),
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

    let now = chrono::Utc::now().timestamp_millis() as u64;
    let mut e1 = sample_event("ev-pool-1", now, "anthropic", "claude-sonnet-4", true);
    e1.harness = "claude-code".to_string();
    e1.classification_source = "mcp_client_info".to_string();
    e1.provider_inference_source = "api_host_endpoint".to_string();
    let mut e2 = sample_event("ev-pool-2", now + 1, "openrouter", "deepseek-r1", true);
    e2.harness = "roo-code".to_string();
    e2.classification_source = "extension_id".to_string();
    e2.provider_inference_source = "model_wire_format".to_string();

    studio.telemetry().ingest_batch(vec![e1, e2]);
    let sealed = studio.telemetry().flush_all().unwrap();
    assert!(!sealed.is_empty());

    // After flush, released partition slabs must be returned to BufferPool!
    let pool = studio.telemetry().pool_stats();
    assert_eq!(pool.stripe_count, 16);
    assert!(pool.event_pool_returns >= 1);
    assert!(pool.batches_ingested >= 1);

    let app = build_router(studio);
    let methods_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/market/v1/methods")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(methods_resp.status(), StatusCode::OK);
    let methods_json = body_json(methods_resp).await;
    assert_eq!(methods_json["schema"], "meowacc.market.methods/v1");
    assert_eq!(methods_json["pool"]["stripe_count"], 16);
    assert!(methods_json["harness_categories"].as_array().unwrap().len() >= 2);
    assert!(methods_json["classification_methods"]
        .as_array()
        .unwrap()
        .iter()
        .any(|m| m["id"] == "extension_id"));
    assert!(methods_json["provider_methods"]
        .as_array()
        .unwrap()
        .iter()
        .any(|m| m["id"] == "api_host_endpoint"));

    // Verify /api/market/v1/stream emits initial `ready` SSE frame with no-buffering headers
    let sse_resp = app
        .oneshot(
            Request::builder()
                .uri("/api/market/v1/stream?category=cli_agent")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(sse_resp.status(), StatusCode::OK);
    assert_eq!(
        sse_resp
            .headers()
            .get("x-accel-buffering")
            .and_then(|v| v.to_str().ok()),
        Some("no")
    );
    let mut body = sse_resp.into_body();
    let frame = body.frame().await.unwrap().unwrap();
    let first_chunk = frame.into_data().unwrap();
    let text = String::from_utf8_lossy(&first_chunk);
    assert!(text.contains("event: ready"));
    assert!(text.contains("meowacc.market.stream/v1"));
    assert!(text.contains("\"category\":\"cli_agent\""));
}

#[test]
fn privacy_firewall_rejects_impossible_waterfall_spans_and_enriches_late_waterfall() {
    let now_ms = chrono::Utc::now().timestamp_millis() as u64;

    // 1. Impossible span: dispatch_ms > duration_ms must be rejected
    let mut bad_dispatch =
        sample_event("bad-disp-1", now_ms, "anthropic", "claude-sonnet-4-5", true);
    bad_dispatch.execution.duration_ms = 1_000;
    bad_dispatch.execution.dispatch_ms = Some(1_500);
    assert!(meowacc::domain::validate_zero_pii_event(&bad_dispatch).is_err());

    // 2. Impossible span: dispatch_ms > orchestration_ms must be rejected
    let mut bad_nested = sample_event("bad-disp-2", now_ms, "anthropic", "claude-sonnet-4-5", true);
    bad_nested.execution.duration_ms = 5_000;
    bad_nested.execution.orchestration_ms = Some(200);
    bad_nested.execution.dispatch_ms = Some(400);
    assert!(meowacc::domain::validate_zero_pii_event(&bad_nested).is_err());

    // 3. Late-arrival FullWaterfall enriches earlier E2eOnly event without double counting
    let dir = tempdir().expect("temp dir");
    let service = build_test_studio(Some(dir.path()), 64);
    let kernel = service.telemetry();

    let mut e2e_first = sample_event(
        "enrich-wf-1",
        now_ms,
        "anthropic",
        "claude-sonnet-4-5",
        true,
    );
    e2e_first.harness = "windsurf".to_string();
    e2e_first.execution.timing_precision = meowacc::domain::TimingPrecision::E2eOnly;
    e2e_first.execution.duration_ms = 4_000;
    e2e_first.execution.llm_wait_ms = 0;
    e2e_first.execution.tool_exec_ms = 0;
    e2e_first.execution.cas_ms = 0;
    e2e_first.execution.dispatch_ms = None;
    e2e_first.execution.orchestration_ms = None;

    let mut wf_second = e2e_first.clone();
    wf_second.execution.timing_precision = meowacc::domain::TimingPrecision::FullWaterfall;
    wf_second.execution.llm_wait_ms = 3_400;
    wf_second.execution.dispatch_ms = Some(80);
    wf_second.execution.orchestration_ms = Some(600);
    wf_second.execution.tool_exec_ms = 420;
    wf_second.execution.cas_ms = 50;

    let r1 = kernel.ingest_batch(vec![e2e_first]);
    assert_eq!(r1.accepted, 1);
    let r2 = kernel.ingest_batch(vec![wf_second]);
    assert_eq!(r2.accepted, 0);
    assert_eq!(r2.enriched, 1);

    let ws = kernel
        .market_harnesses(meowacc::domain::RankingWindow::All)
        .harnesses
        .into_iter()
        .find(|h| h.id == "windsurf")
        .expect("windsurf harness");
    assert_eq!(ws.turns, 1, "enrichment must not double-count turns");
    assert_eq!(ws.attribution.timing_coverage_pct, 100.0);
    assert!(ws.attribution.dispatch_p50_ms.unwrap() <= 100);
    assert!(ws.attribution.orchestration_p50_ms.unwrap() <= 700);
}

#[test]
fn exact_metered_waste_usd_ignores_zero_token_failures_and_distinguishes_verified_ships() {
    let dir = tempdir().expect("temp dir");
    let service = build_test_studio(Some(dir.path()), 64);
    let kernel = service.telemetry();
    let now_ms = chrono::Utc::now().timestamp_millis() as u64;

    let mut events = Vec::new();
    // 2 metered verified ships ($1.00 each)
    for i in 0..2 {
        let mut ev = sample_event(
            &format!("ship-{i}"),
            now_ms - (10 - i) * 60_000,
            "openai",
            "gpt-5.4",
            true,
        );
        ev.tokens.prompt_tokens = 100_000;
        ev.tokens.cached_prompt_tokens = 40_000;
        ev.tokens.completion_tokens = 2_000;
        ev.tokens.tokens_exact = true;
        ev.tokens.estimated_usd = Some(1.00);
        events.push(ev);
    }
    // 1 raw-Completed turn that FAILED CI gate ($0.25 burned, NOT verified shipped)
    let mut ci_fail = sample_event("ci-fail-1", now_ms - 5 * 60_000, "openai", "gpt-5.4", true);
    ci_fail.execution.outcome = TurnOutcome::Completed;
    ci_fail.safety.ci_gate_ran = true;
    ci_fail.safety.ci_gate_passed = false;
    ci_fail.tokens.prompt_tokens = 25_000;
    ci_fail.tokens.cached_prompt_tokens = 5_000;
    ci_fail.tokens.completion_tokens = 500;
    ci_fail.tokens.tokens_exact = true;
    ci_fail.tokens.estimated_usd = Some(0.25);
    events.push(ci_fail);

    // 4 pre-inference failed turns ($0.00 burned, 0 tokens)
    for i in 0..4 {
        let mut fail = sample_event(
            &format!("prefail-{i}"),
            now_ms - (4 - i) * 60_000,
            "openai",
            "gpt-5.4",
            false,
        );
        fail.execution.outcome = TurnOutcome::Failed;
        fail.tokens.prompt_tokens = 0;
        fail.tokens.cached_prompt_tokens = 0;
        fail.tokens.completion_tokens = 0;
        fail.tokens.reasoning_tokens = 0;
        fail.tokens.tokens_exact = false;
        fail.tokens.estimated_usd = Some(0.0);
        events.push(fail);
    }

    let ingest = kernel.ingest_batch(events);
    assert_eq!(ingest.accepted, 7);

    let snap = kernel.market_snapshot(meowacc::domain::RankingWindow::All);
    assert_eq!(snap.global.total_turns, 7);
    assert_eq!(
        snap.global.total_completed_turns, 3,
        "raw Completed turns include CI-failed turn"
    );
    assert_eq!(
        snap.global.total_verified_shipped_turns, 2,
        "only CI-passing Completed turns count as verified shipped"
    );
    assert!(
        (snap.global.blended_ship_rate_pct - (2.0 / 7.0) * 100.0).abs() < 0.05,
        "blended ship rate must be exact 2/7 = 28.57%, got {}",
        snap.global.blended_ship_rate_pct
    );
    assert!(
        (snap.global.total_metered_usd - 2.25).abs() < 1e-6,
        "total_metered_usd should be $2.25, got {}",
        snap.global.total_metered_usd
    );
    assert!(
        (snap.global.estimated_waste_usd - 0.25).abs() < 1e-6,
        "estimated_waste_usd must be exact $0.25 (not inflated by $0 pre-inference failures), got {}",
        snap.global.estimated_waste_usd
    );
    assert!(
        (snap.global.exact_token_metering_rate_pct - (3.0 / 7.0) * 100.0).abs() < 0.05,
        "exact_token_metering_rate_pct should be 3/7 = 42.86%"
    );
    // Exact cache hit rate: (40k + 40k + 5k) / (100k + 100k + 25k) = 85k / 225k = 37.78%
    assert!(
        (snap.global.exact_cache_hit_pct.unwrap() - (85_000.0 / 225_000.0) * 100.0).abs() < 0.05
    );

    let ex = snap
        .exchanges
        .iter()
        .find(|e| e.id == "openai")
        .expect("openai exchange");
    assert_eq!(ex.verified_shipped_turns, 2);
    assert!((ex.metered_usd_total - 2.25).abs() < 1e-6);
    assert!((ex.metered_waste_usd_total - 0.25).abs() < 1e-6);
    let expected_waste_tax = (0.25 / 2.25) * 100.0;
    assert!(
        (ex.failure_waste_tax_pct.unwrap() - expected_waste_tax).abs() < 0.05,
        "exchange failure_waste_tax_pct should be exact 11.11%, got {:?}",
        ex.failure_waste_tax_pct
    );

    // Fleet economics summary must also report exact $0.25 waste
    let econ = kernel.curated_economics(meowacc::domain::DataTier::ProDesk);
    assert!(
        (econ.fleet_economics.estimated_failure_waste_usd.unwrap() - 0.25).abs() < 1e-6,
        "curated_economics waste must be exact $0.25"
    );
}

#[test]
fn canonical_asset_percentiles_are_exact_and_enrichment_busts_market_cache() {
    let dir = tempdir().expect("temp dir");
    let service = build_test_studio(Some(dir.path()), 64);
    let kernel = service.telemetry();
    let now_ms = chrono::Utc::now().timestamp_millis() as u64;

    // Venue A (openai): 3 fast turns (1000, 1100, 1200) -> median 1100
    // Venue B (openrouter): 2 slow turns (9000, 9500) -> median 9250
    // Combined sorted durations: [1000, 1100, 1200, 9000, 9500] -> exact p50 = 1200ms!
    // (Weighted average of medians would wrongly yield (1100*3 + 9250*2)/5 = 4360ms!)
    let mut events = Vec::new();
    for (i, dur) in [1_000u64, 1_100, 1_200].into_iter().enumerate() {
        let mut ev = sample_event(
            &format!("fast-a-{i}"),
            now_ms - (5 - i as u64) * 60_000,
            "openai",
            "gpt-5.4",
            true,
        );
        ev.execution.duration_ms = dur;
        ev.execution.ttft_ms = None;
        events.push(ev);
    }
    for (i, dur) in [9_000u64, 9_500].into_iter().enumerate() {
        let mut ev = sample_event(
            &format!("slow-b-{i}"),
            now_ms - (2 - i as u64) * 60_000,
            "openrouter",
            "openai/gpt-5.4",
            true,
        );
        ev.execution.duration_ms = dur;
        ev.execution.ttft_ms = None;
        events.push(ev);
    }

    let r1 = kernel.ingest_batch(events);
    assert_eq!(r1.accepted, 5);
    let seq_before = kernel.mutation_seq();

    let snap_before = kernel.market_snapshot(meowacc::domain::RankingWindow::All);
    let asset_before = snap_before
        .assets
        .iter()
        .find(|a| a.slug == "gpt-5-4")
        .expect("canonical gpt-5-4 asset");
    assert_eq!(asset_before.venue_count, 2);
    assert_eq!(
        asset_before.p50_ms, 1_200,
        "canonical asset p50 must be exact empirical median 1200ms, not averaged medians"
    );
    assert_eq!(asset_before.ttft_p50_ms, 0);

    // Late-arrival enrichment adds ttft_ms = 333 without changing observed_turns or revision
    let mut enrich_ev = sample_event("fast-a-0", now_ms - 5 * 60_000, "openai", "gpt-5.4", true);
    enrich_ev.execution.duration_ms = 1_000;
    enrich_ev.execution.ttft_ms = Some(333);
    let r2 = kernel.ingest_batch(vec![enrich_ev]);
    assert_eq!(r2.accepted, 0);
    assert_eq!(r2.enriched, 1);
    assert!(
        kernel.mutation_seq() > seq_before,
        "enrichment must advance mutation_seq"
    );

    let snap_after = kernel.market_snapshot(meowacc::domain::RankingWindow::All);
    let asset_after = snap_after
        .assets
        .iter()
        .find(|a| a.slug == "gpt-5-4")
        .expect("canonical gpt-5-4 asset after enrich");
    assert_eq!(
        asset_after.ttft_p50_ms, 333,
        "market_cache must invalidate on enrichment and reflect new ttft_p50_ms"
    );
}

#[test]
fn window_isolation_excludes_old_events_and_privacy_rejects_zero_prompt_cached() {
    let now_ms = chrono::Utc::now().timestamp_millis() as u64;

    // Privacy gate must reject cached_prompt_tokens > 0 when prompt_tokens == 0
    let mut impossible_cache = sample_event("bad-cache-zero", now_ms, "openai", "gpt-5.4", true);
    impossible_cache.tokens.prompt_tokens = 0;
    impossible_cache.tokens.cached_prompt_tokens = 128;
    assert!(
        meowacc::domain::validate_zero_pii_event(&impossible_cache).is_err(),
        "cached_prompt_tokens > prompt_tokens must be rejected even when prompt_tokens == 0"
    );

    let dir = tempdir().expect("temp dir");
    let service = build_test_studio(Some(dir.path()), 64);
    let kernel = service.telemetry();

    let mut old_ev = sample_event(
        "old-10d",
        now_ms - 10 * 24 * 3_600_000,
        "anthropic",
        "claude-sonnet-4-5",
        true,
    );
    old_ev.tokens.estimated_usd = Some(5.00);

    let mut fresh_ev = sample_event("fresh-1h", now_ms - 3_600_000, "openai", "gpt-5.4", true);
    fresh_ev.tokens.estimated_usd = Some(0.10);

    kernel.ingest_batch(vec![old_ev, fresh_ev]);

    let snap_24h = kernel.market_snapshot(meowacc::domain::RankingWindow::Last24h);
    assert_eq!(snap_24h.global.total_turns, 1);
    assert_eq!(snap_24h.global.observed_models, 1);
    assert!((snap_24h.global.total_metered_usd - 0.10).abs() < 1e-6);
    assert!(
        snap_24h.global.global_sparkline.is_empty(),
        "single-bucket 24h window must not fabricate cross-model points in global_sparkline"
    );

    // Bundled seed flag lifecycle check
    assert!(!kernel.has_unsynced_bundled_seed());
    kernel.mark_bundled_seed_only(true);
    assert!(kernel.has_unsynced_bundled_seed());
    kernel.mark_bundled_seed_only(false);
    assert!(!kernel.has_unsynced_bundled_seed());
}

#[test]
fn pass2_exact_token_volume_pct_categories_protocols_harnesses_and_u16_enrichment() {
    let dir = tempdir().expect("temp dir");
    let service = build_test_studio(Some(dir.path()), 64);
    let kernel = service.telemetry();
    let now_ms = chrono::Utc::now().timestamp_millis() as u64;

    // 1. Two flagship OpenAI models with wildly different prompt sizes to prove token-weighted
    //    KV-cache (NOT turn-weighted) & exact empirical p50 in Categories and Protocols:
    //    - gpt-5.4: 1 turn, 1,000 prompt (900 cached = 90%), 1,000ms, $1.00 shipped
    //    - gpt-5.2: 2 turns, 99,000 prompt each (9,900 cached = 10%), 9,000ms & 9,500ms, $0.50 shipped each
    //    - gpt-5.4 failed turn: 0 tokens, $0.00 (must NOT drag exact_token_volume_pct below 100%!)
    //    - gpt-5.4 CI-failed turn: 0 tokens (wait: give 0 tokens so volume is still 100% exact) with $0.25 waste
    let mut e1 = sample_event("p2-a", now_ms - 50_000, "openai", "gpt-5.4", true);
    e1.tokens.prompt_tokens = 1_000;
    e1.tokens.cached_prompt_tokens = 900;
    e1.tokens.completion_tokens = 100;
    e1.tokens.tokens_exact = true;
    e1.tokens.estimated_usd = Some(1.00);
    e1.execution.duration_ms = 1_000;
    e1.execution.llm_wait_ms = 800;
    e1.execution.tool_exec_ms = 100;
    e1.execution.cas_ms = 50;

    let mut e2 = sample_event("p2-b1", now_ms - 40_000, "openai", "gpt-5.2", true);
    e2.tokens.prompt_tokens = 99_000;
    e2.tokens.cached_prompt_tokens = 9_900;
    e2.tokens.completion_tokens = 1_000;
    e2.tokens.tokens_exact = true;
    e2.tokens.estimated_usd = Some(0.50);
    e2.execution.duration_ms = 9_000;
    e2.execution.llm_wait_ms = 8_000;
    e2.execution.tool_exec_ms = 500;
    e2.execution.cas_ms = 100;

    let mut e3 = sample_event("p2-b2", now_ms - 30_000, "openai", "gpt-5.2", true);
    e3.tokens.prompt_tokens = 99_000;
    e3.tokens.cached_prompt_tokens = 9_900;
    e3.tokens.completion_tokens = 1_000;
    e3.tokens.tokens_exact = true;
    e3.tokens.estimated_usd = Some(0.50);
    e3.execution.duration_ms = 9_500;
    e3.execution.llm_wait_ms = 8_500;
    e3.execution.tool_exec_ms = 500;
    e3.execution.cas_ms = 100;

    let mut e_zero_fail = sample_event("p2-zf", now_ms - 20_000, "openai", "gpt-5.4", false);
    e_zero_fail.execution.outcome = TurnOutcome::Failed;
    e_zero_fail.tokens.prompt_tokens = 0;
    e_zero_fail.tokens.cached_prompt_tokens = 0;
    e_zero_fail.tokens.completion_tokens = 0;
    e_zero_fail.tokens.reasoning_tokens = 0;
    e_zero_fail.tokens.tokens_exact = false;
    e_zero_fail.tokens.estimated_usd = Some(0.0);
    e_zero_fail.execution.duration_ms = 500;
    e_zero_fail.execution.ttft_ms = None;
    e_zero_fail.execution.llm_wait_ms = 400;
    e_zero_fail.execution.tool_exec_ms = 0;
    e_zero_fail.execution.cas_ms = 0;
    e_zero_fail.execution.approval_wait_ms = 0;

    let mut e_ci_fail = sample_event("p2-cf", now_ms - 10_000, "openai", "gpt-5.4", true);
    e_ci_fail.execution.outcome = TurnOutcome::Completed;
    e_ci_fail.safety.ci_gate_ran = true;
    e_ci_fail.safety.ci_gate_passed = false;
    e_ci_fail.tokens.prompt_tokens = 1_000;
    e_ci_fail.tokens.cached_prompt_tokens = 100;
    e_ci_fail.tokens.completion_tokens = 100;
    e_ci_fail.tokens.tokens_exact = true;
    e_ci_fail.tokens.estimated_usd = Some(0.25);
    e_ci_fail.execution.duration_ms = 2_000;
    e_ci_fail.execution.llm_wait_ms = 1_500;
    e_ci_fail.execution.tool_exec_ms = 200;
    e_ci_fail.execution.cas_ms = 50;

    let ingest = kernel.ingest_batch(vec![e1, e2, e3, e_zero_fail, e_ci_fail]);
    assert_eq!(ingest.accepted, 5);

    let snap = kernel.market_snapshot(meowacc::domain::RankingWindow::All);
    // All non-zero tokens came from tokens_exact=true turns -> exact_token_volume_pct MUST be 100.0%!
    assert!(
        (snap.global.exact_token_volume_pct - 100.0).abs() < 1e-6,
        "exact_token_volume_pct must be 100.0% when only 0-token failures are non-exact, got {}",
        snap.global.exact_token_volume_pct
    );

    // Category "frontier-labs" token-weighted KV-cache:
    // cached = 900 + 9900 + 9900 + 100 = 20,800; prompt = 1000 + 99000 + 99000 + 1000 = 200,000 => 10.4%!
    // (Turn-weighted average would wrongly be ~35%!)
    let frontier = snap
        .categories
        .iter()
        .find(|c| c.slug == "frontier-labs")
        .expect("frontier-labs category");
    assert!(
        (frontier.avg_kv_cache_hit_rate - 0.104).abs() < 0.002,
        "category KV-cache must be exact token-weighted 10.4%, got {}",
        frontier.avg_kv_cache_hit_rate
    );
    // Pooled durations: [500, 1000, 2000, 9000, 9500] -> exact empirical median = 2000ms!
    assert_eq!(
        frontier.median_p50_ms, 2_000,
        "category median_p50_ms must be exact empirical median 2000ms"
    );

    // Protocol summary must match exact token-weighted KV-cache & exact empirical median!
    let protocols = kernel.market_protocols(meowacc::domain::RankingWindow::All);
    let oai_proto = protocols
        .iter()
        .find(|p| p.turns == 5)
        .expect("openai protocol summary");
    assert!(
        (oai_proto.avg_kv_cache_hit_rate - 0.104).abs() < 0.002,
        "protocol KV-cache must be exact token-weighted 10.4%, got {}",
        oai_proto.avg_kv_cache_hit_rate
    );
    assert_eq!(oai_proto.median_p50_ms, 2_000);

    // Harness failure_waste_tax_pct must be exact USD waste: 0.25 / 2.25 = 11.1% (NOT 2/5 = 40.0%)!
    let native_h = snap
        .harnesses
        .iter()
        .find(|h| h.id == "meowacc")
        .expect("native meowacc harness");
    assert_eq!(
        native_h.failure_waste_tax_pct,
        Some(11.1),
        "harness failure_waste_tax_pct must reflect exact metered USD waste (11.1%)"
    );

    // 2. Late-arrival u16 enrichment upgrades heuristic tokens + unknown billing losslessly!
    let mut bare = sample_event(
        "p2-enrich-exact",
        now_ms - 5_000,
        "anthropic",
        "claude-sonnet-4-5",
        true,
    );
    bare.tokens.prompt_tokens = 10_000;
    bare.tokens.cached_prompt_tokens = 0;
    bare.tokens.cache_creation_tokens = 0;
    bare.tokens.completion_tokens = 400;
    bare.tokens.tokens_exact = false;
    bare.tokens.billing_kind = BillingKind::Unknown;
    bare.tokens.estimated_usd = None;

    let r_bare = kernel.ingest_batch(vec![bare.clone()]);
    assert_eq!(r_bare.accepted, 1);

    let mut rich = bare;
    rich.tokens.prompt_tokens = 12_000;
    rich.tokens.cached_prompt_tokens = 6_000;
    rich.tokens.cache_creation_tokens = 1_500;
    rich.tokens.completion_tokens = 500;
    rich.tokens.tokens_exact = true;
    rich.tokens.billing_kind = BillingKind::Metered;
    rich.tokens.estimated_usd = Some(0.08);

    let r_rich = kernel.ingest_batch(vec![rich]);
    assert_eq!(r_rich.accepted, 0);
    assert_eq!(
        r_rich.enriched, 1,
        "u16 overlay must trigger enrichment for exact tokens & billing"
    );

    let merged = kernel
        .merged_events_since(None)
        .unwrap()
        .into_iter()
        .find(|e| e.event_id == "p2-enrich-exact")
        .expect("enriched event");
    assert!(merged.tokens.tokens_exact);
    assert_eq!(merged.tokens.prompt_tokens, 12_000);
    assert_eq!(merged.tokens.cached_prompt_tokens, 6_000);
    assert_eq!(merged.tokens.cache_creation_tokens, 1_500);
    assert_eq!(merged.tokens.billing_kind, BillingKind::Metered);
    assert_eq!(merged.tokens.estimated_usd, Some(0.08));
}
