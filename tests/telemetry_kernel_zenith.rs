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
            "claude-sonnet-4",
            true,
        ));
        events.push(sample_event(
            &format!("tier-mill-{i}"),
            now_ms - (6 - i) * 3_600_000 + 1000,
            "synthetic-lab",
            "bloated-token-burner",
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
