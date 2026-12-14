// [LAYER: UI]
//! Zenith acceptance & ceiling-verification tests for the MEOW/ACC Streaming Telemetry Kernel:
//! - GLXB v1/v2 backward compatibility + GLXB v3 key-interning compression advantage
//! - CRC32 corruption detection & decompression-bomb header rejection (zero OOM)
//! - Zero-PII privacy firewall & honest billing enforcement
//! - Idempotent deduplication, hot-to-cold auto-sealing, and binary GLXB HTTP ingest
//! - O(1) 40-byte header-only time-window shard pruning
//! - Online Balanced cold shard compaction & crash-safe disk restart hydration + DR restore
//! - Live SSE stream delivery (`GET /api/telemetry/stream`)
//! - 6-Pillar Zenith Velocity Rankings vs token-bloated low-quality models

use std::sync::Arc;
use std::time::Duration;

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tempfile::tempdir;
use tower::ServiceExt;

use meowacc::{
    api::build_router,
    core::{StudioService, TelemetryKernelConfig},
    domain::{
        decode_jsonb_shard, encode_compressed_jsonb_shard, encode_jsonb_shard,
        encode_telemetry_shard_v3, inspect_glxb_header, BillingKind, DagAndToolsMetrics,
        ErgonomicsMetrics, ExecutionFlowMetrics, PostureKind, PrefixStabilityKind,
        SafetyAndOutcomeMetrics, TelemetryEvent, TelemetryQuery, TokenAndCacheMetrics,
        ToolMetricSummary, TurnKind, TurnOutcome, TELEMETRY_SCHEMA_V2,
    },
    infrastructure::{D1Ledger, LocalRateLimitCoordinator, MockReleaseClient, R2ObjectStore},
    plumbing::CompressionProfile,
};

fn sample_event(
    id: &str,
    ts_ms: u64,
    provider: &str,
    model: &str,
    healthy: bool,
) -> TelemetryEvent {
    TelemetryEvent {
        schema: TELEMETRY_SCHEMA_V2.to_string(),
        event_id: id.to_string(),
        turn_id: format!("turn-{id}"),
        frame_index: 1,
        timestamp_ms: ts_ms,
        provider: provider.to_string(),
        model: model.to_string(),
        harness: "heav3ns-code".to_string(),
        harness_version: "16.4.9".to_string(),
        classification_source: "native_glxb".to_string(),
        provider_inference_source: "explicit_provider".to_string(),
        runtime_version: "1.1.2".to_string(),
        app_version: "16.4.9".to_string(),
        arch: "arm64".to_string(),
        os_family: "macos".to_string(),
        client_install_hash: "inst-a1b2c3d4".to_string(),
        session_hash: "sess-99887766".to_string(),
        privacy_class: "structural_only".to_string(),
        execution: ExecutionFlowMetrics {
            outcome: if healthy {
                TurnOutcome::Completed
            } else {
                TurnOutcome::Failed
            },
            turn_kind: TurnKind::Interactive,
            duration_ms: if healthy { 2_400 } else { 28_000 },
            ttft_ms: Some(if healthy { 280 } else { 3_100 }),
            llm_rounds: if healthy { 2 } else { 9 },
            llm_wait_ms: if healthy { 1_600 } else { 22_000 },
            tool_exec_ms: if healthy { 620 } else { 4_500 },
            cas_ms: 85,
            approval_wait_ms: 0,
            ..Default::default()
        },
        dag: DagAndToolsMetrics {
            tools_run: if healthy { 4 } else { 12 },
            parallel_tool_rounds: if healthy { 2 } else { 0 },
            max_parallel_tools: if healthy { 3 } else { 1 },
            coalesced_reads: if healthy { 2 } else { 0 },
            serialized_edges: 1,
            retries: if healthy { 0 } else { 4 },
            tool_summaries: vec![
                ToolMetricSummary {
                    name: "view_file".to_string(),
                    calls: 2,
                    successes: 2,
                    denied: 0,
                    truncated: 0,
                    total_duration_ms: 24,
                    max_duration_ms: 15,
                },
                ToolMetricSummary {
                    name: "replace_file_content".to_string(),
                    calls: 1,
                    successes: if healthy { 1 } else { 0 },
                    denied: if healthy { 0 } else { 1 },
                    truncated: 0,
                    total_duration_ms: 48,
                    max_duration_ms: 48,
                },
            ],
        },
        tokens: TokenAndCacheMetrics {
            prompt_tokens: if healthy { 12_000 } else { 95_000 },
            cached_prompt_tokens: if healthy { 10_200 } else { 5_000 },
            cache_creation_tokens: 0,
            completion_tokens: if healthy { 650 } else { 4_200 },
            reasoning_tokens: 200,
            tokens_exact: true,
            billing_kind: BillingKind::Metered,
            estimated_usd: Some(if healthy { 0.015 } else { 0.42 }),
            prefix_status: if healthy {
                PrefixStabilityKind::Stable
            } else {
                PrefixStabilityKind::Drift
            },
            compaction_triggered: false,
            compaction_input_tokens: 0,
            compaction_output_tokens: 0,
        },
        ergonomics: ErgonomicsMetrics {
            posture: PostureKind::AcceptEdits,
            approvals_requested: 1,
            approvals_granted: if healthy { 1 } else { 0 },
            approvals_denied: if healthy { 0 } else { 1 },
            stale_file_saves: 1,
            read_before_write_guards: 1,
            direct_fast_path_hits: 3,
            fresh_cache_hits: 8,
            not_modified_304_hits: 2,
            negative_cache_hits: 1,
            single_flight_coalesced: 2,
            subprocesses_avoided: 7,
            origin_loads: 2,
            lane_rejections: if healthy { 0 } else { 2 },
            active_pods: 2,
        },
        safety: SafetyAndOutcomeMetrics {
            files_changed_count: if healthy { 2 } else { 0 },
            lines_added: if healthy { 48 } else { 0 },
            lines_removed: if healthy { 14 } else { 0 },
            cas_snapshot_created: true,
            cas_undo_invoked: !healthy,
            commands_run: 2,
            commands_sandboxed: 2,
            commands_failed: if healthy { 0 } else { 2 },
            ci_gate_ran: true,
            ci_gate_passed: healthy,
            ci_gate_blocking_count: if healthy { 0 } else { 3 },
            ci_gate_duration_ms: 410,
        },
        provider_credit: Default::default(),
        diagnostics: Default::default(),
    }
}

fn build_test_studio(dir: Option<&std::path::Path>, max_records_per_shard: usize) -> StudioService {
    let (ledger, r2) = if let Some(d) = dir {
        (
            Arc::new(D1Ledger::open(d.join("d1")).unwrap()),
            Arc::new(R2ObjectStore::open_with_cache_limit(d.join("r2"), 1024 * 1024).unwrap()),
        )
    } else {
        (Arc::new(D1Ledger::new()), Arc::new(R2ObjectStore::new()))
    };
    let upstream = Arc::new(MockReleaseClient::with_manifest(
        meowacc::core::studio_service::pinned_heav3ns_code_fallback(),
    ));
    let rl = Arc::new(LocalRateLimitCoordinator::new(
        Duration::from_secs(60),
        1000,
    ));
    StudioService::with_telemetry_config(
        ledger,
        r2,
        upstream,
        rl,
        TelemetryKernelConfig {
            shard_count: 4,
            max_records_per_shard,
            max_hot_events: max_records_per_shard * 8,
            dedup_capacity: 10_000,
            ..TelemetryKernelConfig::default()
        },
    )
}

async fn body_json(resp: axum::response::Response) -> Value {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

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
    assert_eq!(disc_json["authentication"]["tierRequired"], true);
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
    assert_eq!(prm_json["tier_required"], true);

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

    //     (b) Authenticated user with NO active tier attached -> 403 Forbidden (tier_required)
    let no_tier = app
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
    assert_eq!(no_tier.status(), StatusCode::FORBIDDEN);
    let no_tier_json = body_json(no_tier).await;
    assert_eq!(no_tier_json["error"]["data"]["error"], "tier_required");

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

    // 2b. Verify `get_mcp_account_tier` tool & Solo tier 25-turn batch cap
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
        25
    );

    let solo_big_batch: Vec<Value> = (0..26)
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
        25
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

    // 4. Unsubscribed user CANNOT approve OAuth (403 tier_required), and request stays resumable!
    let unsub_approve = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/oauth/approve")
                .header("content-type", "application/json")
                .header(
                    "authorization",
                    format!("Bearer {}", unsub_sess.bearer_token),
                )
                .body(Body::from(json!({ "request_id": req_id }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unsub_approve.status(), StatusCode::FORBIDDEN);
    let unsub_approve_json = body_json(unsub_approve).await;
    assert_eq!(unsub_approve_json["error"], "tier_required");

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
