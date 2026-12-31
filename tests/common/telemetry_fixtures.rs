// [LAYER: UI]
//! Shared fixture builders for MEOW/ACC Streaming Telemetry Kernel integration tests.

use std::sync::Arc;
use std::time::Duration;

use meowacc::{
    core::{StudioService, TelemetryKernelConfig},
    domain::{
        BillingKind, DagAndToolsMetrics, ErgonomicsMetrics, ExecutionFlowMetrics, PostureKind,
        PrefixStabilityKind, SafetyAndOutcomeMetrics, TelemetryEvent, TokenAndCacheMetrics,
        ToolMetricSummary, TurnKind, TurnOutcome, TELEMETRY_SCHEMA_V2,
    },
    infrastructure::{D1Ledger, LocalRateLimitCoordinator, MockReleaseClient, R2ObjectStore},
};

pub fn sample_event(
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

pub fn build_test_studio(
    dir: Option<&std::path::Path>,
    max_records_per_shard: usize,
) -> StudioService {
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
