// [LAYER: UI]
//! Regression & acceptance tests verifying FinOps observability is strictly non-blocking,
//! monthly spend uses true calendar-month boundaries (not quarterly rollups),
//! org accounting queries never silently truncate at 2,000 global events,
//! and exact vs heuristic token coverage is reported transparently.

use std::sync::Arc;
use std::time::Duration;

use chrono::{TimeZone, Utc};
use tempfile::tempdir;

use meowacc::{
    core::{StudioService, TelemetryKernelConfig},
    domain::{
        AccountTier, AccountingPeriod, BillingKind, CreateOrgRequest, DagAndToolsMetrics,
        ErgonomicsMetrics, ExecutionFlowMetrics, PrefixStabilityKind, SafetyAndOutcomeMetrics,
        SeatRole, TelemetryEvent, TokenAndCacheMetrics, TurnKind, TurnOutcome, UpdateSeatRequest,
        TELEMETRY_SCHEMA_V2,
    },
    infrastructure::{D1Ledger, LocalRateLimitCoordinator, MockReleaseClient, R2ObjectStore},
};

fn build_studio(dir: &std::path::Path) -> StudioService {
    let ledger = Arc::new(D1Ledger::open(dir.join("d1")).unwrap());
    let r2 = Arc::new(R2ObjectStore::open(dir.join("r2")).unwrap());
    StudioService::with_telemetry_config(
        ledger,
        r2,
        Arc::new(MockReleaseClient::failing("test")),
        Arc::new(LocalRateLimitCoordinator::new(Duration::from_secs(60), 500)),
        TelemetryKernelConfig {
            shard_count: 4,
            max_records_per_shard: 256,
            max_hot_events: 512,
            dedup_capacity: 10_000,
            ..TelemetryKernelConfig::default()
        },
    )
}

fn mk_event(
    id: &str,
    ts_ms: u64,
    install_hash: &str,
    usd: f64,
    tokens_exact: bool,
) -> TelemetryEvent {
    TelemetryEvent {
        schema: TELEMETRY_SCHEMA_V2.to_string(),
        event_id: id.to_string(),
        turn_id: format!("turn-{id}"),
        frame_index: 1,
        timestamp_ms: ts_ms,
        provider: "anthropic".to_string(),
        model: "claude-sonnet-4".to_string(),
        harness: "heav3ns-code".to_string(),
        harness_version: "16.4.9".to_string(),
        classification_source: "native_glxb".to_string(),
        provider_inference_source: "explicit_provider".to_string(),
        runtime_version: "1.1.9".to_string(),
        app_version: "16.4.9".to_string(),
        arch: "arm64".to_string(),
        os_family: "macos".to_string(),
        client_install_hash: install_hash.to_string(),
        session_hash: format!("sess-{id}"),
        privacy_class: "structural_only".to_string(),
        execution: ExecutionFlowMetrics {
            outcome: TurnOutcome::Completed,
            turn_kind: TurnKind::Interactive,
            duration_ms: 2100,
            ttft_ms: Some(250),
            llm_rounds: 2,
            llm_wait_ms: 1400,
            tool_exec_ms: 500,
            cas_ms: 60,
            approval_wait_ms: 0,
            ..Default::default()
        },
        dag: DagAndToolsMetrics::default(),
        tokens: TokenAndCacheMetrics {
            prompt_tokens: 10_000,
            cached_prompt_tokens: 6_000,
            cache_creation_tokens: 0,
            completion_tokens: 800,
            reasoning_tokens: 0,
            tokens_exact,
            billing_kind: BillingKind::Metered,
            estimated_usd: Some(usd),
            prefix_status: PrefixStabilityKind::Stable,
            compaction_triggered: false,
            compaction_input_tokens: 0,
            compaction_output_tokens: 0,
        },
        ergonomics: ErgonomicsMetrics::default(),
        safety: SafetyAndOutcomeMetrics {
            files_changed_count: 1,
            lines_added: 12,
            lines_removed: 3,
            cas_snapshot_created: true,
            ..Default::default()
        },
        provider_credit: Default::default(),
        diagnostics: Default::default(),
    }
}

#[test]
fn finops_never_blocks_postures_uses_calendar_month_and_never_truncates_at_2000() {
    let dir = tempdir().unwrap();
    let studio = build_studio(dir.path());

    // 1. Advisory cap alert must NEVER strip full_access or set org_guardrails_enforced
    let ent_alerted = AccountTier::Enterprise.native_permissions(SeatRole::Owner, true);
    assert!(
        ent_alerted
            .allowed_postures
            .iter()
            .any(|p| p == "full_access"),
        "FinOps cap alert must never strip full_access posture"
    );
    assert!(!ent_alerted.org_guardrails_enforced);

    // 2. Create Enterprise org with Owner seat advisory threshold of $50/mo
    let created = studio
        .create_org(CreateOrgRequest {
            name: "Observability Precision Org".to_string(),
            tier: AccountTier::Enterprise,
            cost_center_code: Some("GL-6240-OBS".to_string()),
            accounting_category: None,
            monthly_budget_usd: Some(100.0),
            finops_enabled: Some(true),
            owner_handle: Some("ada-owner".to_string()),
            owner_department: Some("Platform".to_string()),
        })
        .unwrap();
    let org_id = created.org.org_id.clone();
    let seat_id = created.owner_seat.seat_id.clone();
    let install = created.owner_seat.install_hash.clone();

    studio
        .update_org_seat(
            &org_id,
            &seat_id,
            UpdateSeatRequest {
                role: None,
                department: None,
                status: None,
                monthly_budget_cap_usd: Some(Some(50.0)),
            },
        )
        .unwrap();

    // 3. Ingest Month 1 (Oct 2026: $40) and Month 2 (Nov 2026: $20 exact + $10 heuristic) inside Q4 2026
    let oct_ms = Utc
        .with_ymd_and_hms(2026, 10, 15, 12, 0, 0)
        .single()
        .unwrap()
        .timestamp_millis() as u64;
    let nov_ms = Utc
        .with_ymd_and_hms(2026, 11, 10, 12, 0, 0)
        .single()
        .unwrap()
        .timestamp_millis() as u64;
    let nov_now = Utc
        .with_ymd_and_hms(2026, 11, 20, 12, 0, 0)
        .single()
        .unwrap();

    let mut batch = vec![
        mk_event("org-oct-1", oct_ms, &install, 40.0, true),
        mk_event("org-nov-1", nov_ms, &install, 20.0, true),
        mk_event("org-nov-2", nov_ms + 1_000, &install, 10.0, false),
    ];

    // Add 2,100 unrelated newer events from another tenant to prove org statements never truncate at 2,000!
    for i in 0..2_100u64 {
        batch.push(mk_event(
            &format!("other-tenant-{i}"),
            nov_ms + 10_000 + i,
            "inst_unrelated_tenant",
            0.05,
            true,
        ));
    }
    let ingest = studio.telemetry().ingest_batch(batch);
    assert_eq!(ingest.accepted, 2_103);

    // 4. Calendar-month spend in Nov 2026 MUST be $30.00 (NOT $70.00 quarterly!) and NOT falsely breach $50/mo alert
    let (nov_spend, nov_alert) = studio
        .seat_current_month_spend(&org_id, &seat_id, nov_now)
        .unwrap();
    assert!(
        (nov_spend - 30.0).abs() < 1e-4,
        "Expected true Nov calendar-month spend $30.00, got ${nov_spend}"
    );
    assert!(
        !nov_alert,
        "Nov spend ($30) must not falsely breach $50/mo alert due to Oct spend ($40)"
    );

    // 5. Quarterly statement for Q4 2026 MUST capture ALL 3 org events ($70.00) despite 2,100 newer global events
    let stmt = studio
        .generate_quarterly_statement(&org_id, AccountingPeriod::Q4, 2026)
        .unwrap();
    assert_eq!(stmt.turns_total, 3);
    assert!((stmt.total_metered_api_usd - 70.0).abs() < 1e-4);
    assert!(stmt.guarantees.ledger_balanced);
    assert!(stmt.guarantees.advisory_only);
    assert_eq!(stmt.guarantees.exact_token_turns, 2);
    assert_eq!(stmt.guarantees.estimated_token_turns, 1);
    assert!((stmt.guarantees.exact_token_coverage_pct - 66.6667).abs() < 0.01);

    // 6. Setting monthly_budget_cap_usd to 0.0 cleanly clears the advisory alert threshold to None
    let cleared = studio
        .update_org_seat(
            &org_id,
            &seat_id,
            UpdateSeatRequest {
                role: None,
                department: None,
                status: None,
                monthly_budget_cap_usd: Some(Some(0.0)),
            },
        )
        .unwrap();
    assert_eq!(cleared.monthly_budget_cap_usd, None);
}
