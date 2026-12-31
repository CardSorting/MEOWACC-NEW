// [LAYER: UI]
//! Shared fixture builders for MEOW/ACC CreditWatch integration tests.

use meowacc::{
    core::StudioService,
    domain::{
        BillingKind, DagAndToolsMetrics, ErgonomicsMetrics, ExecutionFlowMetrics, PostureKind,
        PrefixStabilityKind, SafetyAndOutcomeMetrics, TelemetryEvent, TokenAndCacheMetrics,
        TurnKind, TurnOutcome, TELEMETRY_SCHEMA_V2,
    },
};

pub async fn create_admin_bearer(service: &StudioService) -> String {
    let sess = service
        .auth_signup(meowacc::domain::SignupRequest {
            email: "committee-chair@meowacc.test".to_string(),
            password: "Str0ng!CommitteePassword".to_string(),
            display_name: "Committee Chair".to_string(),
            workspace_name: Some("CreditWatch Agency".to_string()),
            tier: meowacc::domain::AccountTier::Studio,
            cost_center_code: None,
            monthly_budget_usd: None,
            defer_tier_activation: false,
        })
        .expect("signup committee owner");
    format!("Bearer {}", sess.bearer_token)
}

pub fn make_turn(
    id: &str,
    ts_ms: u64,
    provider: &str,
    model: &str,
    duration_ms: u64,
    completed: bool,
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
        client_install_hash: "inst-cw-001".to_string(),
        session_hash: "sess-cw-001".to_string(),
        privacy_class: "structural_only".to_string(),
        execution: ExecutionFlowMetrics {
            outcome: if completed {
                TurnOutcome::Completed
            } else {
                TurnOutcome::Failed
            },
            turn_kind: TurnKind::Interactive,
            duration_ms,
            ttft_ms: Some((duration_ms / 5).max(40)),
            llm_rounds: 2,
            llm_wait_ms: duration_ms / 2,
            tool_exec_ms: duration_ms / 4,
            cas_ms: 40,
            approval_wait_ms: 0,
            ..Default::default()
        },
        dag: DagAndToolsMetrics {
            tools_run: 3,
            parallel_tool_rounds: 1,
            max_parallel_tools: 2,
            coalesced_reads: 1,
            serialized_edges: 0,
            retries: if completed { 0 } else { 3 },
            tool_summaries: Vec::new(),
        },
        tokens: TokenAndCacheMetrics {
            prompt_tokens: 18_000,
            cached_prompt_tokens: 12_000,
            cache_creation_tokens: 0,
            completion_tokens: 1_200,
            reasoning_tokens: 0,
            tokens_exact: true,
            billing_kind: BillingKind::Metered,
            estimated_usd: Some(0.024),
            prefix_status: PrefixStabilityKind::Stable,
            compaction_triggered: false,
            compaction_input_tokens: 0,
            compaction_output_tokens: 0,
        },
        ergonomics: ErgonomicsMetrics {
            posture: PostureKind::AcceptEdits,
            ..Default::default()
        },
        safety: SafetyAndOutcomeMetrics {
            files_changed_count: 1,
            lines_added: 12,
            lines_removed: 4,
            cas_snapshot_created: true,
            cas_undo_invoked: false,
            commands_run: 1,
            commands_sandboxed: 1,
            commands_failed: usize::from(!completed),
            ci_gate_ran: true,
            ci_gate_passed: completed,
            ..Default::default()
        },
        provider_credit: Default::default(),
        diagnostics: Default::default(),
    }
}
