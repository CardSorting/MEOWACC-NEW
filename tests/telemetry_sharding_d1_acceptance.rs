// [LAYER: UI]
//! Sharded GLXB export, brokered tier redaction, curated rankings publish/restore,
//! and D1 generational WAL / async mirror replay acceptance tests.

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

use common::{
    body_json,
    telemetry_fixtures::{build_test_studio, sample_event},
};
use meowacc::{
    api::build_router,
    core::{StudioService, TelemetryKernelConfig},
    domain::{decode_jsonb_shard, TelemetryEvent},
    infrastructure::{D1Ledger, LocalRateLimitCoordinator, MockReleaseClient, R2ObjectStore},
};

#[tokio::test]
async fn brokered_data_tier_redaction_and_export_enforcement() {
    let dir = tempdir().unwrap();
    let studio = build_test_studio(Some(dir.path()), 8).with_pro_desk_key("desk-alpha-secret");

    // Seed recent events across two models so rankings, movers, and exports have real data.
    let now_ms = chrono::Utc::now().timestamp_millis().max(0) as u64;
    let mut events = Vec::new();
    for i in 0..6u64 {
        events.push(sample_event(
            &format!("tier-sonnet-{i}"),
            now_ms - (6 - i) * 3_600_000,
            "anthropic",
            "claude-sonnet-5.5",
            true,
        ));
        events.push(sample_event(
            &format!("tier-slow-{i}"),
            now_ms - (6 - i) * 3_600_000 + 1000,
            "openai",
            "gpt-4o",
            false,
        ));
    }
    let rep = studio.telemetry().ingest_batch(events);
    assert_eq!(rep.accepted, 12);

    let app = build_router(studio);

    // 1. Unauthenticated caller gets PublicTape: 24h clamped to 30d and Pro fields stripped from JSON.
    let pub_rank = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/telemetry/rankings?window=24h")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pub_rank.status(), StatusCode::OK);
    assert_eq!(
        pub_rank.headers().get("x-meowacc-tier").unwrap(),
        "public_tape"
    );
    let pub_json = body_json(pub_rank).await;
    assert_eq!(pub_json["entitlement"]["tier"], "public_tape");
    assert_eq!(pub_json["entitlement"]["window_clamped"], true);
    assert_eq!(pub_json["entitlement"]["effective_window"], "30d");
    let first = &pub_json["rankings"][0];
    assert_eq!(first["pro_fields_redacted"], true);
    assert!(first.get("score_breakdown").is_none());
    assert!(first.get("tokens_per_verified_line").is_none());
    assert!(first.get("ergonomic_friction_per_100_turns").is_none());
    assert!(first["turn_latency"].get("p95_ms").is_none());
    assert!(first["turn_latency"]["p50_ms"].as_u64().is_some());

    // 2. Unauthenticated trends redacts movers and caps public alerts.
    let pub_trends = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/telemetry/trends")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pub_trends.status(), StatusCode::OK);
    let pub_trends_json = body_json(pub_trends).await;
    assert_eq!(pub_trends_json["tier"], "public_tape");
    assert!(pub_trends_json["movers"].as_array().unwrap().is_empty());
    assert!(pub_trends_json["locked_movers_count"].as_u64().unwrap() >= 1);

    // 3. Raw query and live SSE reject PublicTape / wrong keys with 403; bulk export route is removed (404).
    for uri in ["/api/telemetry/query", "/api/telemetry/stream"] {
        let denied = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(uri)
                    .header("x-meowacc-desk-key", "wrong-key")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            denied.status(),
            StatusCode::FORBIDDEN,
            "expected 403 for {uri}"
        );
    }

    let no_export = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/telemetry/export?format=csv")
                .header("x-meowacc-desk-key", "desk-alpha-secret")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(no_export.status(), StatusCode::NOT_FOUND);

    // 4. Public economics hides exact run costs and waste tax while preserving quadrant & role.
    let pub_econ = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/telemetry/economics")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pub_econ.status(), StatusCode::OK);
    let pub_econ_json = body_json(pub_econ).await;
    assert_eq!(pub_econ_json["tier"], "public_tape");
    assert_eq!(pub_econ_json["bulk_export_allowed"], false);
    assert_eq!(pub_econ_json["models"][0]["pro_fields_redacted"], true);
    assert!(pub_econ_json["models"][0].get("cost_per_run_usd").is_none());
    assert!(pub_econ_json["models"][0]
        .get("failure_waste_tax_pct")
        .is_none());

    // 5. Valid Pro Desk key unlocks 24h intraday, full attribution, and terminal org economics (no bulk exports).
    let pro_rank = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/telemetry/rankings?window=24h")
                .header("authorization", "Bearer desk-alpha-secret")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pro_rank.status(), StatusCode::OK);
    assert_eq!(
        pro_rank.headers().get("x-meowacc-tier").unwrap(),
        "pro_desk"
    );
    let pro_json = body_json(pro_rank).await;
    assert_eq!(pro_json["entitlement"]["tier"], "pro_desk");
    assert_eq!(pro_json["entitlement"]["window_clamped"], false);
    assert_eq!(pro_json["entitlement"]["bulk_export_allowed"], false);
    assert_eq!(
        pro_json["entitlement"]["data_delivery_policy"],
        "terminal_only"
    );
    assert_eq!(pro_json["entitlement"]["terminal_analytics_allowed"], true);
    assert!(pro_json["rankings"][0].get("score_breakdown").is_some());
    assert!(pro_json["rankings"][0]["turn_latency"]
        .get("p95_ms")
        .is_some());

    let pro_econ = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/telemetry/economics")
                .header("x-meowacc-desk-key", "desk-alpha-secret")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pro_econ.status(), StatusCode::OK);
    let pro_econ_json = body_json(pro_econ).await;
    assert_eq!(pro_econ_json["tier"], "pro_desk");
    assert_eq!(pro_econ_json["bulk_export_allowed"], false);
    assert!(pro_econ_json["models"][0].get("cost_per_run_usd").is_some());
    assert!(pro_econ_json["models"][0]
        .get("cost_per_shipped_run_usd")
        .is_some());
    assert!(pro_econ_json["models"][0]
        .get("failure_waste_tax_pct")
        .is_some());
}

#[tokio::test]
async fn curated_rankings_schemas_scheduled_publish_cold_restore_and_tier_redaction() {
    let dir = tempdir().unwrap();
    let studio = build_test_studio(Some(dir.path()), 64).with_pro_desk_key("curated-pro-key");
    let app = build_router(studio.clone());

    // 1. Fresh empty kernel honestly reports `awaiting_telemetry` and revision 0
    let empty_overview = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/rankings/overview")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(empty_overview.status(), StatusCode::OK);
    assert_eq!(
        empty_overview.headers().get("x-meowacc-schema").unwrap(),
        "meowacc.rankings.overview/v1"
    );
    assert_eq!(
        empty_overview
            .headers()
            .get("x-meowacc-provenance")
            .unwrap(),
        "awaiting_telemetry"
    );
    let empty_ov_json = body_json(empty_overview).await;
    assert_eq!(empty_ov_json["schema"], "meowacc.rankings.overview/v1");
    assert_eq!(
        empty_ov_json["schedule"]["provenance"],
        "awaiting_telemetry"
    );
    assert_eq!(empty_ov_json["schedule"]["revision"], 0);
    assert_eq!(empty_ov_json["schedule"]["source_runtime"], "HEAV3NS-MICRO");

    // Placeholder/synthetic providers must be rejected fail-closed so fake models never enter rankings
    let bad_placeholder = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/telemetry/ingest")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&sample_event(
                        "bad-placeholder-1",
                        1_765_700_000_000,
                        "synthetic-lab",
                        "token-mill-9x-loop",
                        false,
                    ))
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_placeholder.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // 2. Ingest realistic HEAV3NS-MICRO turns across two real providers/models
    let now_ms = 1_765_700_000_000u64;
    let mut batch = Vec::new();
    for i in 0..8 {
        batch.push(sample_event(
            &format!("curated-fast-{i}"),
            now_ms + (i as u64) * 60_000,
            "anthropic",
            "claude-sonnet-5.5",
            true,
        ));
    }
    for i in 0..6 {
        batch.push(sample_event(
            &format!("curated-slow-{i}"),
            now_ms + (i as u64) * 60_000 + 15_000,
            "openai",
            "gpt-4o",
            false,
        ));
    }
    let ingest_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/telemetry/ingest")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&json!({ "events": batch })).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ingest_resp.status(), StatusCode::OK);

    // Before scheduled publish, hot unsealed turns report `live_streaming`
    let streaming_sched = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/rankings/schedule")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(streaming_sched.status(), StatusCode::OK);
    let sched_before = body_json(streaming_sched).await;
    assert_eq!(sched_before["schema"], "meowacc.rankings.schedule/v1");
    assert_eq!(sched_before["schedule"]["provenance"], "live_streaming");
    assert_eq!(sched_before["schedule"]["observed_turns"], 14);
    assert!(
        sched_before["schedule"]["hot_unsealed_turns"]
            .as_u64()
            .unwrap()
            > 0
    );

    // 3. Trigger scheduled publication (`POST /api/rankings/publish`)
    let pub_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/rankings/publish")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"trigger":"cron:*/15 * * * *"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pub_resp.status(), StatusCode::OK);
    let pub_json = body_json(pub_resp).await;
    assert_eq!(pub_json["published"]["revision"], 1);
    assert_eq!(pub_json["published"]["observed_turns"], 14);
    assert_eq!(pub_json["published"]["observed_models"], 2);
    assert_eq!(pub_json["schedule"]["provenance"], "live_scheduled");
    assert_eq!(pub_json["schedule"]["hot_unsealed_turns"], 0);

    // 4. Verify all 6 unique curated route schemas + Public Tape redaction vs Pro Desk depth
    let models_pub = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/rankings/models?provider=anthropic&search=sonnet")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(models_pub.status(), StatusCode::OK);
    assert_eq!(
        models_pub.headers().get("x-meowacc-schema").unwrap(),
        "meowacc.rankings.models/v1"
    );
    assert_eq!(models_pub.headers().get("x-meowacc-revision").unwrap(), "1");
    let models_json = body_json(models_pub).await;
    assert_eq!(models_json["schema"], "meowacc.rankings.models/v1");
    assert_eq!(models_json["total_unfiltered_models"], 2);
    assert_eq!(models_json["rankings"].as_array().unwrap().len(), 1);
    assert_eq!(models_json["rankings"][0]["model"], "claude-sonnet-5.5");
    assert_eq!(models_json["rankings"][0]["pro_fields_redacted"], true);
    assert!(
        models_json["rankings"][0]["verified_ship_share"]
            .as_f64()
            .unwrap()
            > 0.9
    );
    assert!(
        models_json["rankings"][0]["raw_token_share"]
            .as_f64()
            .unwrap()
            < 0.5
    );
    assert_eq!(
        models_json["market_share"]["providers"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        models_json["market_share"]["categories"][0]["category"],
        "interactive"
    );
    assert_eq!(
        models_json["market_share"]["spotlight"]["fastest_verified_model"],
        "claude-sonnet-5.5"
    );

    // Trending lens & turn_kind workflow category query
    let trending_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/rankings/models?sort_by=trending&turn_kind=interactive")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(trending_resp.status(), StatusCode::OK);
    let trending_json = body_json(trending_resp).await;
    assert_eq!(trending_json["applied_filters"]["sort_by"], "trending");
    assert_eq!(trending_json["applied_filters"]["turn_kind"], "interactive");
    assert_eq!(trending_json["rankings"].as_array().unwrap().len(), 2);

    let econ_pub = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/rankings/economics")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(econ_pub.status(), StatusCode::OK);
    let econ_pub_json = body_json(econ_pub).await;
    assert_eq!(econ_pub_json["schema"], "meowacc.rankings.economics/v1");
    assert_eq!(econ_pub_json["tier"], "public_tape");
    assert!(econ_pub_json["fleet_economics"]["total_metered_usd"].is_null());

    let econ_pro = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/rankings/economics")
                .header("x-meowacc-desk-key", "curated-pro-key")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(econ_pro.status(), StatusCode::OK);
    let econ_pro_json = body_json(econ_pro).await;
    assert_eq!(econ_pro_json["tier"], "pro_desk");
    assert!(
        econ_pro_json["fleet_economics"]["total_metered_usd"]
            .as_f64()
            .unwrap()
            > 0.0
    );
    assert!(econ_pro_json["models"][0]
        .get("cost_per_shipped_run_usd")
        .is_some());

    let tel_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/rankings/telemetry")
                .header("x-meowacc-desk-key", "curated-pro-key")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(tel_resp.status(), StatusCode::OK);
    let tel_json = body_json(tel_resp).await;
    assert_eq!(tel_json["schema"], "meowacc.rankings.telemetry/v1");
    assert_eq!(tel_json["execution"]["total_turns"], 14);
    assert!(tel_json["dag"]["tool_matrix"].as_array().unwrap().len() >= 2);
    assert_eq!(
        tel_json["ergonomics"]["posture_breakdown"]["accept_edits"],
        14
    );
    assert!(tel_json["storage"]["sealed_shard_count"].as_u64().unwrap() >= 1);

    let drift_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/rankings/drift")
                .header("x-meowacc-desk-key", "curated-pro-key")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(drift_resp.status(), StatusCode::OK);
    let drift_json = body_json(drift_resp).await;
    assert_eq!(drift_json["schema"], "meowacc.rankings.drift/v1");
    assert_eq!(
        drift_json["publication_history"].as_array().unwrap().len(),
        1
    );

    let cmp_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/rankings/compare")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cmp_resp.status(), StatusCode::OK);
    let cmp_json = body_json(cmp_resp).await;
    assert_eq!(cmp_json["schema"], "meowacc.rankings.compare/v1");
    assert_eq!(cmp_json["personas"].as_array().unwrap().len(), 4);
    assert_eq!(cmp_json["privacy_guarantees"].as_array().unwrap().len(), 3);

    // 4b. Verify `RankingProviderFactory` directory endpoint + alias normalization (`claude` -> `anthropic`)
    let prov_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/rankings/providers")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(prov_resp.status(), StatusCode::OK);
    assert_eq!(
        prov_resp.headers().get("x-meowacc-schema").unwrap(),
        "meowacc.rankings.providers/v1"
    );
    let prov_json = body_json(prov_resp).await;
    assert_eq!(prov_json["schema"], "meowacc.rankings.providers/v1");
    assert!(prov_json["registered_providers"].as_u64().unwrap() >= 14);
    assert_eq!(prov_json["active_providers"], 2);

    let alias_models_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/rankings/models?provider=claude")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(alias_models_resp.status(), StatusCode::OK);
    let alias_models_json = body_json(alias_models_resp).await;
    assert_eq!(alias_models_json["rankings"].as_array().unwrap().len(), 1);
    assert_eq!(alias_models_json["rankings"][0]["provider"], "anthropic");
    assert_eq!(
        alias_models_json["rankings"][0]["provider_display_name"],
        "Anthropic Claude"
    );
    assert_eq!(alias_models_json["rankings"][0]["provider_monogram"], "CL");
    assert_eq!(
        alias_models_json["rankings"][0]["model_display_name"],
        "Claude 5.5 Sonnet"
    );

    // 5. Cold-start container recovery: fresh empty D1 ledger pointed at the same R2 store
    // automatically restores sealed shards AND the latest curated publication revision!
    let cold_studio = StudioService::with_telemetry_config(
        Arc::new(D1Ledger::new()),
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
    let cold_sched = cold_studio.telemetry().schedule_metadata();
    assert_eq!(cold_sched.observed_turns, 14);
    assert_eq!(cold_sched.revision, 1);
    assert_eq!(cold_sched.provenance.as_str(), "live_scheduled");
}

#[test]
fn sharded_glxb_v2_curated_and_event_export_roundtrip() {
    use meowacc::core::CuratedShardedBundleManifest;
    use meowacc::plumbing::sha256_hex;

    let dir = tempdir().unwrap();
    let studio = StudioService::with_telemetry_config(
        Arc::new(D1Ledger::new()),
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

    let events: Vec<TelemetryEvent> = (0..16)
        .map(|i| {
            sample_event(
                &format!("glxb-shard-evt-{i:03}"),
                1_760_000_000_000 + i * 1_000,
                if i % 2 == 0 { "openai" } else { "anthropic" },
                if i % 2 == 0 {
                    "gpt-6.3-astra"
                } else {
                    "claude-sonnet-5.5"
                },
                true,
            )
        })
        .collect();
    let batch = studio.telemetry().ingest_batch(events);
    assert_eq!(batch.accepted, 16);
    let _ = studio.telemetry().publish_curated_snapshot("test");

    let out_dir = dir.path().join("shards");
    let manifest = studio
        .telemetry()
        .export_curated_sharded_jsonb(&out_dir, 4)
        .expect("export sharded glxb bundle");
    assert_eq!(manifest.format, "GLXB_V2");
    assert_eq!(manifest.curated_shards.len(), 12);
    assert!(manifest
        .curated_shards
        .iter()
        .any(|s| s.route == "harnesses"));
    assert!(manifest
        .curated_shards
        .iter()
        .any(|s| s.route == "categories"));
    assert!(manifest.curated_shards.iter().any(|s| s.route == "methods"));
    assert!(manifest
        .curated_shards
        .iter()
        .any(|s| s.route == "creditwatch"));
    assert_eq!(manifest.event_shard_count, 4);
    assert_eq!(manifest.observed_turns, 16);
    assert!(
        manifest.compression_ratio > 1.0,
        "expected positive compression ratio, got {}",
        manifest.compression_ratio
    );

    // Decode manifest.jsonb and verify magic + SHA-256 of every curated & event shard
    let manifest_bytes = std::fs::read(out_dir.join("manifest.jsonb")).unwrap();
    assert_eq!(&manifest_bytes[..4], b"GLXB");
    let decoded_manifests: Vec<CuratedShardedBundleManifest> =
        decode_jsonb_shard(&manifest_bytes).expect("decode manifest.jsonb");
    assert_eq!(decoded_manifests.len(), 1);
    assert_eq!(decoded_manifests[0].observed_turns, 16);

    for desc in manifest
        .curated_shards
        .iter()
        .chain(manifest.event_shards.iter())
    {
        let raw = std::fs::read(out_dir.join(&desc.file_name)).unwrap();
        assert_eq!(raw.len(), desc.byte_size);
        assert_eq!(sha256_hex(&raw), desc.sha256);
        assert_eq!(&raw[..4], b"GLXB");
    }

    // Stream-ingest events/*.jsonb into a brand-new StudioService (O(single shard) memory)
    let fresh_studio = StudioService::with_telemetry_config(
        Arc::new(D1Ledger::new()),
        Arc::new(R2ObjectStore::open(dir.path().join("r2-fresh")).unwrap()),
        Arc::new(MockReleaseClient::with_manifest(
            meowacc::core::studio_service::pinned_heav3ns_code_fallback(),
        )),
        Arc::new(LocalRateLimitCoordinator::new(
            Duration::from_secs(60),
            1000,
        )),
        TelemetryKernelConfig::default(),
    );
    let summary = fresh_studio
        .telemetry()
        .ingest_sharded_jsonb_dir(&out_dir.join("events"))
        .expect("ingest sharded jsonb dir");
    assert_eq!(summary.accepted, 16);
    assert_eq!(summary.deduplicated, 0);

    // Idempotent replay
    let replay = fresh_studio
        .telemetry()
        .ingest_sharded_jsonb_dir(&out_dir.join("events"))
        .expect("replay sharded jsonb dir");
    assert_eq!(replay.accepted, 0);
    assert_eq!(replay.deduplicated, 16);

    // Re-export with 2 event shards and verify orphan pruning
    let manifest2 = studio
        .telemetry()
        .export_curated_sharded_jsonb(&out_dir, 2)
        .expect("re-export with 2 shards");
    assert_eq!(manifest2.event_shard_count, 2);
    let remaining_event_files: Vec<_> = std::fs::read_dir(out_dir.join("events"))
        .unwrap()
        .flatten()
        .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("jsonb"))
        .collect();
    assert!(remaining_event_files.len() <= 2);
}

#[test]
fn d1_generational_wal_torn_tail_compaction_and_jsonb_snapshot_recovery() {
    use meowacc::domain::{CuratedPublicationRecord, D1GlxbShardCatalogRecord, IReleaseLedger};
    use std::io::Write;

    let dir = tempdir().unwrap();
    let d1_dir = dir.path().join("d1");

    // 1. Open local WAL ledger, write publication + GLXB catalog entries
    {
        let ledger = D1Ledger::open_local(&d1_dir).unwrap();
        ledger
            .save_curated_publication(CuratedPublicationRecord {
                revision: 1,
                published_at_ms: 1_760_000_000_000,
                next_refresh_at_ms: 1_760_000_900_000,
                cadence_seconds: 900,
                trigger_source: "test_wal".to_string(),
                observed_turns: 66,
                observed_models: 5,
                sealed_shards: 2,
                newly_sealed_shards: 1,
                shards_compacted: 0,
                snapshot_sha256: "abc123".to_string(),
            })
            .unwrap();
        ledger
            .save_glxb_shard_catalog(vec![D1GlxbShardCatalogRecord {
                revision: 1,
                route: "overview".to_string(),
                shard_id: 0,
                schema_id: "meowacc.rankings.overview/v1".to_string(),
                file_name: "shard_0000_overview.jsonb".to_string(),
                record_count: 1,
                byte_size: 5733,
                raw_byte_size: 14367,
                compressed: true,
                compression_ratio: 2.506,
                sha256: "deadbeef".to_string(),
                state_version: 0,
                updated_at_ms: 1_760_000_000_000,
            }])
            .unwrap();
        let stats = ledger.persistence_stats();
        assert_eq!(stats.durability_mode, "wal_jsonb");
        assert_eq!(stats.authoritative_seq, 2);
        assert_eq!(stats.state_version, 2);
        assert_eq!(stats.wal_records, 2);
    }

    // 2. Inject a simulated power-loss torn tail (unterminated partial JSON) onto d1_wal_g1.jsonl
    {
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .open(d1_dir.join("d1_wal_g1.jsonl"))
            .unwrap();
        f.write_all(b"{\"seq\":999,\"entry\":{\"op\":\"corrupt_partial")
            .unwrap();
        f.sync_data().unwrap();
    }

    // 3. Re-open: must truncate torn tail, replay both valid WAL records, and compact to GLXB .jsonb
    {
        let recovered = D1Ledger::open_local(&d1_dir).unwrap();
        let stats = recovered.persistence_stats();
        assert!(stats.truncated_torn_tail_bytes > 0);
        assert_eq!(stats.replayed_records, 2);
        assert_eq!(stats.authoritative_seq, 2);
        assert_eq!(recovered.latest_curated_publication().unwrap().revision, 1);
        assert_eq!(recovered.list_glxb_shard_catalog().len(), 1);

        let snap_bytes = recovered.compact_now().unwrap();
        assert!(snap_bytes > 0);
        let raw_snap = std::fs::read(d1_dir.join("d1_ledger.jsonb")).unwrap();
        assert_eq!(&raw_snap[..4], b"GLXB");
        let after = recovered.persistence_stats();
        assert_eq!(after.compactions, 1);
        assert_eq!(after.active_generation, 2);
        assert_eq!(after.wal_records, 0);
    }

    // 4. Re-open purely from compressed GLXB .jsonb snapshot + generation 2
    let final_ledger = D1Ledger::open_local(&d1_dir).unwrap();
    assert_eq!(
        final_ledger
            .latest_curated_publication()
            .unwrap()
            .observed_turns,
        66
    );
    assert_eq!(final_ledger.list_glxb_shard_catalog().len(), 1);
    assert_eq!(final_ledger.persistence_stats().active_generation, 2);
}

#[tokio::test]
async fn d1_async_mirror_dead_letter_replay_and_cold_hydration() {
    use axum::routing::post;
    use meowacc::domain::{CuratedPublicationRecord, IReleaseLedger};
    use meowacc::infrastructure::CloudflareD1Client;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Mutex;

    let healthy = Arc::new(AtomicBool::new(false));
    let recorded_sql: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

    let h_clone = Arc::clone(&healthy);
    let r_clone = Arc::clone(&recorded_sql);
    let mock_d1 = axum::Router::new().route(
        "/accounts/:acct/d1/database/:db/query",
        post(move |axum::Json(body): axum::Json<Value>| {
            let h = Arc::clone(&h_clone);
            let r = Arc::clone(&r_clone);
            async move {
                let sql = body["sql"].as_str().unwrap_or("").to_string();
                if !h.load(Ordering::Acquire) {
                    return (
                        StatusCode::SERVICE_UNAVAILABLE,
                        axum::Json(json!({ "success": false, "errors": [{ "message": "transient d1 outage" }] })),
                    );
                }
                r.lock().unwrap().push(sql.clone());
                if sql.contains("FROM ranking_publication_snapshots") {
                    return (
                        StatusCode::OK,
                        axum::Json(json!({
                            "success": true,
                            "result": [{
                                "results": [{
                                    "revision": 7,
                                    "published_at_ms": 1_760_000_123_000u64,
                                    "next_refresh_at_ms": 1_760_001_023_000u64,
                                    "cadence_seconds": 900,
                                    "trigger_source": "remote_d1",
                                    "observed_turns": 120,
                                    "observed_models": 6,
                                    "sealed_shards": 4,
                                    "newly_sealed_shards": 1,
                                    "shards_compacted": 0,
                                    "snapshot_sha256": "remote-sha-7"
                                }]
                            }]
                        })),
                    );
                }
                (
                    StatusCode::OK,
                    axum::Json(json!({ "success": true, "result": [{ "results": [] }] })),
                )
            }
        }),
    );

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let _ = axum::serve(listener, mock_d1).await;
    });

    let base_url = format!("http://{addr}");
    let client = CloudflareD1Client::with_base_url(&base_url, "acct-test", "db-test", "tok-test");
    let dir = tempdir().unwrap();
    let ledger = Arc::new(
        D1Ledger::open_local(dir.path().join("d1"))
            .unwrap()
            .with_cloudflare_d1(client.clone()),
    );

    // Phase A: D1 is down (503) — local WAL write succeeds immediately, mirror batch lands in dead-letter journal
    ledger
        .save_curated_publication(CuratedPublicationRecord {
            revision: 1,
            published_at_ms: 1_760_000_000_000,
            next_refresh_at_ms: 1_760_000_900_000,
            cadence_seconds: 900,
            trigger_source: "outage_test".to_string(),
            observed_turns: 42,
            observed_models: 4,
            sealed_shards: 1,
            newly_sealed_shards: 1,
            shards_compacted: 0,
            snapshot_sha256: "sha-outage-1".to_string(),
        })
        .unwrap();

    assert!(ledger.drain_d1_mirror(Duration::from_secs(5)).await);
    let degraded = ledger.persistence_stats();
    assert_eq!(degraded.durability_mode, "wal_jsonb_d1_mirror");
    assert_eq!(degraded.unresolved_mirror_count, 1);
    assert_eq!(degraded.mirror_recovery_status, "degraded_unresolved");
    assert!(dir.path().join("d1/d1_mirror_unresolved.jsonl").exists());

    // Phase B: D1 recovers — replay via HTTP `POST /api/rankings/d1-replay` & inspect `GET /api/rankings/d1-health`
    healthy.store(true, Ordering::Release);
    let studio = StudioService::with_telemetry_config(
        ledger.clone(),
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
    let app = build_router(studio);

    let replay_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/rankings/d1-replay")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(replay_resp.status(), StatusCode::OK);
    let replay_json = body_json(replay_resp).await;
    assert_eq!(replay_json["replayed_batches"], 1);
    assert_eq!(replay_json["persistence"]["unresolved_mirror_count"], 0);
    assert_eq!(replay_json["persistence"]["d1_mirror_lag"], 0);
    assert_eq!(
        replay_json["persistence"]["mirror_recovery_status"],
        "healthy"
    );

    let health_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/rankings/d1-health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(health_resp.status(), StatusCode::OK);
    let health_json = body_json(health_resp).await;
    assert_eq!(health_json["status"], "healthy");
    assert!(recorded_sql
        .lock()
        .unwrap()
        .iter()
        .any(|s| s.contains("WHERE schedule_id = 'primary' AND state_version < ?6")));

    // Phase C: Cold-start container hydration directly from remote Cloudflare D1
    let cold_ledger = D1Ledger::new().with_cloudflare_d1(client);
    let hydrated = cold_ledger.hydrate_from_remote_d1().await.unwrap();
    assert_eq!(hydrated, 1);
    let latest = cold_ledger.latest_curated_publication().unwrap();
    assert_eq!(latest.revision, 7);
    assert_eq!(latest.observed_turns, 120);

    server.abort();
}

#[test]
fn sharded_export_unclamped_past_2000_events_and_enriches_reasoning_tokens() {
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

    // 1. Ingest 2,050 unique events (> old 2,000 query() clamp!)
    let batch: Vec<TelemetryEvent> = (0..2_050)
        .map(|i| {
            let mut ev = sample_event(
                &format!("hm-scale-{i:05}"),
                1_767_000_000_000 + i * 100,
                "openai-codex",
                "gpt-6-luna",
                true,
            );
            ev.tokens.reasoning_tokens = 0;
            ev
        })
        .collect();
    let r = studio.telemetry().ingest_batch(batch);
    assert_eq!(r.accepted, 2_050);

    // 2. Late-arriving reasoning_tokens enrichment on event 0 without double-counting
    let mut rich_0 = sample_event(
        "hm-scale-00000",
        1_767_000_000_000,
        "openai-codex",
        "gpt-6-luna",
        true,
    );
    rich_0.tokens.reasoning_tokens = 1_250;
    let re = studio.telemetry().ingest_batch(vec![rich_0]);
    assert_eq!(re.accepted, 0);
    assert_eq!(re.enriched, 1);

    // 3. Export sharded GLXB v2 bundle — must export ALL 2,050 events (zero 2,000-event truncation!)
    let out = dir.path().join("shards_2050");
    let manifest = studio
        .telemetry()
        .export_curated_sharded_jsonb(&out, 8)
        .unwrap();
    let exported_event_total: usize = manifest.event_shards.iter().map(|s| s.record_count).sum();
    assert_eq!(exported_event_total, 2_050);
    assert_eq!(studio.telemetry().summary().total_turns, 2_050);
}
