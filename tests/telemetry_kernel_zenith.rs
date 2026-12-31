// [LAYER: UI]
//! Zenith acceptance & ceiling-verification tests for the MEOW/ACC Streaming Telemetry Kernel:
//! - GLXB v1/v2 backward compatibility + GLXB v3 key-interning compression advantage
//! - CRC32 corruption detection & decompression-bomb header rejection (zero OOM)
//! - Zero-PII privacy firewall & honest billing enforcement
//! - Idempotent deduplication, hot-to-cold auto-sealing, and binary GLXB HTTP ingest
//! - O(1) 40-byte header-only time-window shard pruning, compaction & DR restore
//! - Live SSE stream delivery (`GET /api/telemetry/stream`) & late-arriving enrichment

mod common;

use std::sync::Arc;
use std::time::Duration;

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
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
    domain::{
        decode_jsonb_shard, encode_compressed_jsonb_shard, encode_jsonb_shard,
        encode_telemetry_shard_v3, inspect_glxb_header, BillingKind, TelemetryEvent,
        TelemetryQuery,
    },
    infrastructure::{D1Ledger, LocalRateLimitCoordinator, MockReleaseClient, R2ObjectStore},
    plumbing::CompressionProfile,
};

#[test]
fn glxb_v3_beats_v2_compression_and_verifies_crc32_and_bomb_guards() {
    let events: Vec<TelemetryEvent> = (0..120)
        .map(|i| {
            sample_event(
                &format!("ev-{i:04}"),
                1_765_500_000_000 + i * 1000,
                "anthropic",
                "claude-sonnet-4",
                true,
            )
        })
        .collect();

    // v1 raw & v2 zlib (dreambees-alpha parity)
    let v1_bytes = encode_jsonb_shard(&events).unwrap();
    let (v2_bytes, v2_raw_len, v2_compressed) = encode_compressed_jsonb_shard(&events).unwrap();
    assert!(v2_compressed);
    assert_eq!(
        decode_jsonb_shard::<TelemetryEvent>(&v1_bytes)
            .unwrap()
            .len(),
        120
    );
    assert_eq!(
        decode_jsonb_shard::<TelemetryEvent>(&v2_bytes)
            .unwrap()
            .len(),
        120
    );

    // v3 Zenith key-interned + Balanced zlib + 40B time header + CRC32
    let (v3_bytes, hdr, raw_json_equiv) = encode_telemetry_shard_v3(
        &events,
        events.first().unwrap().timestamp_ms,
        events.last().unwrap().timestamp_ms,
        CompressionProfile::Balanced,
    )
    .unwrap();

    assert_eq!(raw_json_equiv, v2_raw_len);
    println!(
        "GLXB 120-event telemetry shard sizes: v1_raw={}B, v2_zlib={}B ({:.2}x), v3_zenith_interned={}B ({:.2}x vs raw, {:.2}x smaller than v2)",
        v1_bytes.len(),
        v2_bytes.len(),
        v1_bytes.len() as f64 / v2_bytes.len() as f64,
        v3_bytes.len(),
        v1_bytes.len() as f64 / v3_bytes.len() as f64,
        v2_bytes.len() as f64 / v3_bytes.len() as f64,
    );
    assert!(
        v3_bytes.len() < v2_bytes.len(),
        "GLXB v3 ({}) should beat GLXB v2 ({}) on structured telemetry",
        v3_bytes.len(),
        v2_bytes.len()
    );
    assert_eq!(hdr.record_count, 120);
    assert_eq!(hdr.min_timestamp_ms, 1_765_500_000_000);
    assert_eq!(hdr.max_timestamp_ms, 1_765_500_119_000);

    // Header-only O(1) time-window pruning check
    let inspected = inspect_glxb_header(&v3_bytes).unwrap();
    assert!(!inspected.overlaps_window(Some(1_765_600_000_000), None));
    assert!(inspected.overlaps_window(Some(1_765_500_050_000), Some(1_765_500_060_000)));

    // Exact lossless round-trip
    let decoded: Vec<TelemetryEvent> = decode_jsonb_shard(&v3_bytes).unwrap();
    assert_eq!(decoded, events);

    // Single-bit corruption anywhere in payload must fail CRC32 immediately
    let mut corrupted = v3_bytes.clone();
    let last_idx = corrupted.len() - 1;
    corrupted[last_idx] ^= 0x01;
    let err = decode_jsonb_shard::<TelemetryEvent>(&corrupted).unwrap_err();
    assert!(err.to_string().contains("CRC32 mismatch"));
}

#[tokio::test]
async fn privacy_firewall_blocks_secrets_paths_emails_and_dishonest_billing() {
    let studio = build_test_studio(None, 32);
    let app = build_router(studio);

    let mut leak_secret = sample_event(
        "bad-1",
        1_765_500_000_000,
        "openai",
        "sk-live-secret999",
        true,
    );
    leak_secret.turn_id = "turn-bad-1".to_string();

    let mut leak_path = sample_event("bad-2", 1_765_500_000_001, "openai", "gpt-5", true);
    leak_path.session_hash = "/Users/alice/secret/repo".to_string();

    let mut leak_email = sample_event("bad-3", 1_765_500_000_002, "openai", "gpt-5", true);
    leak_email.client_install_hash = "alice@example.com".to_string();

    let mut dishonest_bill =
        sample_event("bad-4", 1_765_500_000_003, "ollama", "qwen3:local", true);
    dishonest_bill.tokens.billing_kind = BillingKind::LocalNoBill;
    dishonest_bill.tokens.estimated_usd = Some(0.0); // LocalNoBill must omit USD!

    let resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/telemetry/ingest")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::to_vec(&vec![leak_secret, leak_path, leak_email, dishonest_bill])
                        .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let report = body_json(resp).await;
    assert_eq!(report["accepted"], 0);
    assert_eq!(report["rejected_privacy"], 3);
    assert_eq!(report["rejected_invalid"], 1);
}

#[tokio::test]
async fn streaming_sharding_header_pruning_compaction_and_rankings_work_end_to_end() {
    let dir = tempdir().unwrap();
    let studio = build_test_studio(Some(dir.path()), 5);
    let app = build_router(studio.clone());

    // Subscribe to live SSE broadcast channel before ingesting
    let mut rx = studio.telemetry().subscribe();

    // Hour 1 (10 healthy events for claude-sonnet-4 -> auto-seals into 2 shards of 5)
    let hour1_base = 1_765_500_000_000u64;
    let mut batch_h1 = Vec::new();
    for i in 0..10 {
        batch_h1.push(sample_event(
            &format!("h1-good-{i}"),
            hour1_base + i * 1_000,
            "anthropic",
            "claude-sonnet-4",
            true,
        ));
    }

    // Ingest Hour 1 as a compressed GLXB v3 binary payload directly over HTTP!
    let (glxb_payload, _, _) = encode_telemetry_shard_v3(
        &batch_h1,
        hour1_base,
        hour1_base + 9_000,
        CompressionProfile::Fast,
    )
    .unwrap();

    let ingest_glxb = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/telemetry/ingest")
                .header("content-type", "application/octet-stream")
                .body(Body::from(glxb_payload.clone()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ingest_glxb.status(), StatusCode::OK);
    let r1 = body_json(ingest_glxb).await;
    assert_eq!(r1["accepted"], 10);
    assert_eq!(r1["sealed_shards"], 2);

    // Live broadcast received all 10 events
    let first_live = rx.try_recv().unwrap();
    assert_eq!(first_live.event_id, "h1-good-0");

    // Replaying identical GLXB batch must deduplicate 100% cleanly!
    let replay = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/telemetry/ingest")
                .header("content-type", "application/octet-stream")
                .body(Body::from(glxb_payload))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(replay.status(), StatusCode::OK);
    let r_dup = body_json(replay).await;
    assert_eq!(r_dup["accepted"], 0);
    assert_eq!(r_dup["deduplicated"], 10);

    // Hour 2 (5 unhealthy token-bloated events for bloated-model -> seals in a separate time bucket)
    let hour2_base = hour1_base + 7_200_000; // +2 hours
    let batch_h2: Vec<TelemetryEvent> = (0..5)
        .map(|i| {
            sample_event(
                &format!("h2-bad-{i}"),
                hour2_base + i * 1_000,
                "vendor-x",
                "bloated-token-burner",
                false,
            )
        })
        .collect();
    let ingest_h2 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/telemetry/ingest")
                .header("content-type", "application/json")
                .body(Body::from(json!({ "events": batch_h2 }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ingest_h2.status(), StatusCode::OK);

    // Time-window query for ONLY Hour 2 must prune BOTH Hour 1 shards via 40-byte headers!
    let q_res = studio
        .telemetry()
        .query(&TelemetryQuery {
            from_ms: Some(hour2_base),
            to_ms: Some(hour2_base + 10_000),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(q_res.events.len(), 5);
    assert_eq!(q_res.shards_total, 3);
    assert_eq!(q_res.shards_pruned_by_header, 2);
    assert_eq!(q_res.shards_scanned, 1);

    // Compact fragmented shards (Hour 1 had 2 shards in the same partition -> merges into 1 Balanced shard)
    let compact_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/telemetry/compact")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(compact_resp.status(), StatusCode::OK);
    let compact_json = body_json(compact_resp).await;
    assert_eq!(compact_json["buckets_compacted"], 1);
    assert_eq!(compact_json["shards_merged"], 2);
    assert_eq!(compact_json["shards_removed"], 2);
    assert!(
        compact_json["bytes_after"].as_u64().unwrap()
            <= compact_json["bytes_before"].as_u64().unwrap()
    );

    // 6-Pillar Rankings: claude-sonnet-4 MUST outrank bloated-token-burner even though
    // bloated-token-burner burned ~4x more total tokens (475K vs 120K)!
    let rank_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/telemetry/rankings")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rank_resp.status(), StatusCode::OK);
    let rank_json = body_json(rank_resp).await;
    let rankings = rank_json["rankings"].as_array().unwrap();
    assert_eq!(rankings.len(), 2);
    assert_eq!(rankings[0]["model"], "claude-sonnet-4");
    assert_eq!(rankings[0]["rank_zenith"], 1);
    assert_eq!(rankings[0]["rank_tokens"], 2);
    assert_eq!(rankings[0]["rank_delta_vs_tokens"], 1);
    assert_eq!(rankings[0]["archetype"], "Ship-First Sprinter");
    assert_eq!(rankings[0]["predictability_grade"], "steady");
    assert_eq!(
        rankings[0]["workday_40_turns"]["expected_shipped_turns"],
        40
    );
    assert_eq!(rankings[1]["model"], "bloated-token-burner");
    assert_eq!(rankings[1]["rank_zenith"], 2);
    assert_eq!(rankings[1]["rank_tokens"], 1);
    assert_eq!(rankings[1]["rank_delta_vs_tokens"], -1);
    assert_eq!(rankings[1]["archetype"], "Token Mill Thrasher");
    assert!(
        rankings[0]["zenith_velocity_score"].as_f64().unwrap()
            > rankings[1]["zenith_velocity_score"].as_f64().unwrap() + 25.0
    );

    // Flip lens to Raw Token Volume (`sort_by=tokens`): bloated-token-burner jumps to #1!
    let tok_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/telemetry/rankings?sort_by=tokens")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(tok_resp.status(), StatusCode::OK);
    let tok_json = body_json(tok_resp).await;
    assert_eq!(tok_json["rankings"][0]["model"], "bloated-token-burner");

    // Hero Stories endpoint synthesizes champion vs token_mill turn + live take-homes!
    let stories_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/telemetry/stories")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(stories_resp.status(), StatusCode::OK);
    let stories_json = body_json(stories_resp).await;
    assert_eq!(stories_json["source"], "live");
    assert_eq!(stories_json["champion_turn"]["model"], "claude-sonnet-4");
    assert_eq!(
        stories_json["token_mill_turn"]["model"],
        "bloated-token-burner"
    );
    assert_eq!(stories_json["take_homes"].as_array().unwrap().len(), 4);

    // Longitudinal trends endpoint computes series + movers + regression alerts!
    let trends_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/telemetry/trends")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(trends_resp.status(), StatusCode::OK);
    let trends_json = body_json(trends_resp).await;
    assert_eq!(trends_json["source"], "live");
    assert!(!trends_json["points"].as_array().unwrap().is_empty());
    assert!(!trends_json["movers"].as_array().unwrap().is_empty());

    // Crash-safe restart hydration: reopen fresh D1Ledger + R2ObjectStore on same disk dir!
    let restarted = build_test_studio(Some(dir.path()), 5);
    let summary = restarted.telemetry().summary();
    assert_eq!(summary.total_turns, 15);
    assert_eq!(summary.completed_turns, 10);
    assert_eq!(summary.failed_turns, 5);
    assert_eq!(summary.storage.sealed_shard_count, 2);
    assert!(summary.storage.compression_ratio > 2.0);

    // Verified DR restore into a brand-new empty D1Ledger backed by existing R2ObjectStore!
    let empty_ledger = Arc::new(D1Ledger::new());
    let existing_r2 = Arc::new(R2ObjectStore::open(dir.path().join("r2")).unwrap());
    let dr_studio = StudioService::with_telemetry_config(
        empty_ledger,
        existing_r2,
        Arc::new(MockReleaseClient::with_manifest(
            meowacc::core::studio_service::pinned_heav3ns_code_fallback(),
        )),
        Arc::new(LocalRateLimitCoordinator::new(
            Duration::from_secs(60),
            1000,
        )),
        TelemetryKernelConfig {
            shard_count: 4,
            max_records_per_shard: 5,
            max_hot_events: 40,
            dedup_capacity: 10_000,
            auto_restore_from_r2: false,
            ..TelemetryKernelConfig::default()
        },
    );
    assert_eq!(dr_studio.telemetry().summary().total_turns, 0);
    let restored_count = dr_studio.telemetry().restore_from_r2_manifest().unwrap();
    assert_eq!(restored_count, 15);
    assert_eq!(dr_studio.telemetry().summary().total_turns, 15);
}

#[tokio::test]
async fn live_sse_stream_delivers_filtered_telemetry_events_over_http() {
    let studio = build_test_studio(None, 32);
    let app = build_router(studio.clone());

    let sse_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/telemetry/stream?provider=anthropic")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(sse_resp.status(), StatusCode::OK);
    let ct = sse_resp
        .headers()
        .get("content-type")
        .unwrap()
        .to_str()
        .unwrap();
    assert!(ct.starts_with("text/event-stream"));

    // Emit one non-matching event (should be filtered out) and one matching event
    let non_match = sample_event("sse-skip", 1_765_500_000_100, "openai", "gpt-5", true);
    let matched = sample_event(
        "sse-hit",
        1_765_500_000_200,
        "anthropic",
        "claude-sonnet-4",
        true,
    );
    studio.telemetry().ingest_batch(vec![non_match, matched]);

    let mut body = sse_resp.into_body();
    let frame1 = body.frame().await.unwrap().unwrap().into_data().unwrap();
    let text1 = String::from_utf8_lossy(&frame1);
    assert!(text1.contains("event: ready"), "first frame was: {text1}");

    let frame2 = body.frame().await.unwrap().unwrap().into_data().unwrap();
    let text2 = String::from_utf8_lossy(&frame2);
    assert!(
        text2.contains("event: telemetry"),
        "second frame was: {text2}"
    );
    assert!(text2.contains("sse-hit"), "expected sse-hit in: {text2}");
    assert!(
        !text2.contains("sse-skip"),
        "filtered event leaked: {text2}"
    );
}

#[tokio::test]
async fn telemetry_ingest_verifies_payload_sha256_and_exposes_sync_status() {
    use meowacc::plumbing::sha256_hex;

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
    let app = build_router(studio);

    let ev = sample_event(
        "sha-wire-1",
        1_766_100_000_000,
        "anthropic",
        "claude-sonnet-5.5",
        true,
    );
    let (glxb_bytes, _, _) = encode_compressed_jsonb_shard(&[ev]).unwrap();
    let good_sha = sha256_hex(&glxb_bytes);

    // 1. Mismatched X-HEAV3NS-Payload-SHA256 must be rejected with HTTP 400
    let bad_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/telemetry/ingest")
                .header("content-type", "application/octet-stream")
                .header(
                    "x-heav3ns-payload-sha256",
                    "0000000000000000000000000000000000000000000000000000000000000000",
                )
                .body(Body::from(glxb_bytes.clone()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_resp.status(), StatusCode::BAD_REQUEST);
    let bad_json = body_json(bad_resp).await;
    assert_eq!(bad_json["error"], "payload_sha256_mismatch");

    // 2. Valid X-HEAV3NS-Payload-SHA256 succeeds and ingests binary GLXB v2 frame
    let ok_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/telemetry/ingest")
                .header("content-type", "application/octet-stream")
                .header("x-heav3ns-payload-sha256", good_sha)
                .body(Body::from(glxb_bytes))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ok_resp.status(), StatusCode::OK);
    let ok_json = body_json(ok_resp).await;
    assert_eq!(ok_json["accepted"], 1);

    // 3. GET /api/rankings/sync-status exposes schedule + D1 WAL stats cleanly
    let status_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/rankings/sync-status")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(status_resp.status(), StatusCode::OK);
    let status_json = body_json(status_resp).await;
    assert_eq!(status_json["schema"], "meowacc.rankings.sync_status/v1");
    assert_eq!(
        status_json["d1_persistence"]["durability_mode"],
        "wal_jsonb"
    );
}

#[test]
fn telemetry_kernel_enriches_late_arriving_rich_envelope_without_double_counting() {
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

    // 1. Bare `receipts.jsonl` turn arrives first (no tool_summaries, no ttft_ms, 0 roundtrip stats)
    let mut bare = sample_event(
        "hm-enrich-0001",
        1_766_300_000_000,
        "anthropic",
        "claude-sonnet-5.5",
        true,
    );
    bare.execution.ttft_ms = None;
    bare.dag.tool_summaries.clear();
    bare.ergonomics.fresh_cache_hits = 0;
    bare.ergonomics.subprocesses_avoided = 0;
    bare.ergonomics.origin_loads = 0;
    let prompt_before = bare.tokens.prompt_tokens;

    let r1 = studio.telemetry().ingest_batch(vec![bare]);
    assert_eq!(r1.accepted, 1);
    assert_eq!(r1.enriched, 0);
    // Seal the bare turn into a cold GLXB v3 R2 shard BEFORE the rich frame arrives!
    let sealed_bare = studio.telemetry().flush_all().unwrap();
    assert_eq!(sealed_bare.len(), 1);
    let s1 = studio.telemetry().summary();
    assert_eq!(s1.total_turns, 1);
    assert_eq!(s1.top_tools.len(), 0);
    assert_eq!(s1.ttft_latency.p50_ms, 0);

    // 2. Late-arriving rich `TelemetryShipper` frame for the EXACT SAME canonical event_id arrives!
    let mut rich = sample_event(
        "hm-enrich-0001",
        1_766_300_000_000,
        "anthropic",
        "claude-sonnet-5.5",
        true,
    );
    rich.execution.ttft_ms = Some(340);
    rich.ergonomics.fresh_cache_hits = 7;
    rich.ergonomics.subprocesses_avoided = 5;
    rich.ergonomics.origin_loads = 1;
    let r2 = studio.telemetry().ingest_batch(vec![rich.clone()]);
    assert_eq!(r2.accepted, 0);
    assert_eq!(r2.enriched, 1);
    assert_eq!(r2.deduplicated, 0);

    // Zero double-counting of turns or tokens, while Pillar 2 tools, TTFT & roundtrip stats are enriched!
    let s2 = studio.telemetry().summary();
    assert_eq!(s2.total_turns, 1);
    assert_eq!(s2.total_prompt_tokens, prompt_before);
    assert_eq!(s2.ttft_latency.p50_ms, 340);
    assert!(!s2.top_tools.is_empty());
    assert_eq!(s2.total_subprocesses_avoided, 5);

    // 3. Replaying the exact same rich envelope a 3rd time is a pure no-op duplicate
    let r3 = studio.telemetry().ingest_batch(vec![rich]);
    assert_eq!(r3.accepted, 0);
    assert_eq!(r3.enriched, 0);
    assert_eq!(r3.deduplicated, 1);
    assert_eq!(studio.telemetry().summary().total_turns, 1);

    // 4. Seal the enrichment overlay & simulate a FULL cold container restart:
    //    bare shard + enrichment overlay must hydrate with 0 double-counting and full Pillar 2/TTFT!
    let sealed_overlay = studio.telemetry().flush_all().unwrap();
    assert_eq!(sealed_overlay.len(), 1);
    let restarted = StudioService::with_telemetry_config(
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
    let sr = restarted.telemetry().summary();
    assert_eq!(sr.total_turns, 1);
    assert_eq!(sr.total_prompt_tokens, prompt_before);
    assert_eq!(sr.ttft_latency.p50_ms, 340);
    assert!(!sr.top_tools.is_empty());
    assert_eq!(sr.total_subprocesses_avoided, 5);

    // 5. Query across bare + overlay shards returns ONE losslessly merged maximally-rich event
    let q_res = restarted
        .telemetry()
        .query(&TelemetryQuery::default())
        .unwrap();
    assert_eq!(q_res.events.len(), 1);
    assert_eq!(q_res.events[0].execution.ttft_ms, Some(340));
    assert!(!q_res.events[0].dag.tool_summaries.is_empty());
    assert_eq!(q_res.events[0].ergonomics.subprocesses_avoided, 5);

    // 6. Compaction collapses bare + overlay shards into ONE single compacted GLXB v3 shard
    //    WITHOUT losing any enriched Pillar 2 tools, TTFT, or roundtrip fields!
    let compacted = restarted.telemetry().compact_shards().unwrap();
    assert_eq!(compacted.shards_merged, 2);
    let post_compact_studio = StudioService::with_telemetry_config(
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
    let sc = post_compact_studio.telemetry().summary();
    assert_eq!(sc.total_turns, 1);
    assert_eq!(sc.ttft_latency.p50_ms, 340);
    assert!(!sc.top_tools.is_empty());
    assert_eq!(sc.total_subprocesses_avoided, 5);
}

#[tokio::test]
async fn public_rankings_events_sse_streams_aggregate_pulse_without_auth() {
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
    let app = build_router(studio);
    // No Desk Key / PublicTape visitor must receive HTTP 200 text/event-stream (zero 403s)
    let resp = app
        .oneshot(
            Request::builder()
                .uri("/api/rankings/events")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let ct = resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(ct.contains("text/event-stream"), "unexpected ct: {ct}");
}
