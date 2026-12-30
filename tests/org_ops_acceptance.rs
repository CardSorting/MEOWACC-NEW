// [LAYER: UI]
//! End-to-end acceptance tests for Organization Accounts, Team Seats, Idle-Seat Reclamation,
//! Org Desk Key -> Pro Desk telemetry auth, and SHA-256 Signed Quarterly Accounting Statements.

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
        BillingKind, DagAndToolsMetrics, ErgonomicsMetrics, ExecutionFlowMetrics,
        PrefixStabilityKind, SafetyAndOutcomeMetrics, TelemetryEvent, TokenAndCacheMetrics,
        TurnKind, TurnOutcome, TELEMETRY_SCHEMA_V2,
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
            max_records_per_shard: 8,
            max_hot_events: 32,
            dedup_capacity: 10_000,
            ..TelemetryKernelConfig::default()
        },
    )
    .with_pro_desk_key("platform-master-key")
}

async fn body_json(resp: axum::response::Response) -> Value {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

#[allow(clippy::too_many_arguments)]
fn make_turn(
    id: &str,
    ts_ms: u64,
    install_hash: &str,
    provider: &str,
    model: &str,
    billing: BillingKind,
    usd: Option<f64>,
    shipped: bool,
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
        client_install_hash: install_hash.to_string(),
        session_hash: format!("sess-{id}"),
        privacy_class: "structural_only".to_string(),
        execution: ExecutionFlowMetrics {
            outcome: if shipped {
                TurnOutcome::Completed
            } else {
                TurnOutcome::RolledBack
            },
            turn_kind: TurnKind::Interactive,
            duration_ms: if shipped { 2500 } else { 18400 },
            ttft_ms: Some(290),
            llm_rounds: if shipped { 2 } else { 7 },
            llm_wait_ms: if shipped { 1600 } else { 14200 },
            tool_exec_ms: 600,
            cas_ms: 85,
            approval_wait_ms: 0,
            ..Default::default()
        },
        dag: DagAndToolsMetrics {
            tools_run: 3,
            parallel_tool_rounds: 1,
            max_parallel_tools: 3,
            coalesced_reads: 1,
            serialized_edges: 1,
            retries: if shipped { 0 } else { 3 },
            tool_summaries: Vec::new(),
        },
        tokens: TokenAndCacheMetrics {
            prompt_tokens: 14_000,
            cached_prompt_tokens: if shipped { 11_200 } else { 1_000 },
            cache_creation_tokens: 0,
            completion_tokens: 700,
            reasoning_tokens: 120,
            tokens_exact: true,
            billing_kind: billing,
            estimated_usd: usd,
            prefix_status: if shipped {
                PrefixStabilityKind::Stable
            } else {
                PrefixStabilityKind::Drift
            },
            compaction_triggered: false,
            compaction_input_tokens: 0,
            compaction_output_tokens: 0,
        },
        ergonomics: ErgonomicsMetrics::default(),
        safety: SafetyAndOutcomeMetrics {
            files_changed_count: if shipped { 2 } else { 0 },
            lines_added: if shipped { 42 } else { 0 },
            lines_removed: if shipped { 10 } else { 0 },
            cas_snapshot_created: true,
            cas_undo_invoked: !shipped,
            commands_run: 1,
            commands_sandboxed: 1,
            commands_failed: if shipped { 0 } else { 1 },
            ci_gate_ran: true,
            ci_gate_passed: shipped,
            ci_gate_blocking_count: if shipped { 0 } else { 2 },
            ci_gate_duration_ms: 300,
        },
        provider_credit: Default::default(),
        diagnostics: Default::default(),
    }
}

#[tokio::test]
async fn org_accounts_seats_reclamation_and_quarterly_accounting_statement_work() {
    let dir = tempdir().unwrap();
    let studio = build_studio(dir.path());
    let app = build_router(studio.clone());

    // 1. Provision a Small Studio organization account
    let create_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/orgs")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "name": "Northstar Interactive",
                        "tier": "studio",
                        "cost_center_code": "R&D-6240",
                        "monthly_budget_usd": 600.0,
                        "owner_handle": "maya-lead",
                        "owner_department": "Core Platform"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_resp.status(), StatusCode::CREATED);
    let created = body_json(create_resp).await;
    let org_id = created["org"]["org_id"].as_str().unwrap().to_string();
    let org_key = created["desk_key"].as_str().unwrap().to_string();
    let owner_install = created["owner_seat"]["install_hash"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(org_key.starts_with("meow_org_"));
    assert!(created["org"].get("desk_key_sha256").is_none());

    // 2. Unauthenticated org GET is rejected with 401; valid org key unlocks BOTH /api/orgs AND Pro Desk telemetry!
    let unauth = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/orgs/{org_id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

    let pro_ent = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/telemetry/entitlement")
                .header("x-meowacc-desk-key", &org_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pro_ent.status(), StatusCode::OK);
    let ent_json = body_json(pro_ent).await;
    assert_eq!(ent_json["tier"], "pro_desk");
    assert_eq!(ent_json["bulk_export_allowed"], false);

    // 3. Provision two more seats (one active engineer, one idle seat we will reclaim/suspend)
    let seat2_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/orgs/{org_id}/seats"))
                .header("content-type", "application/json")
                .header("x-meowacc-desk-key", &org_key)
                .body(Body::from(
                    json!({
                        "display_handle": "devon-fde",
                        "role": "engineer",
                        "department": "Forward Deployed",
                        "monthly_budget_cap_usd": 200.0
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(seat2_resp.status(), StatusCode::CREATED);
    let seat2 = body_json(seat2_resp).await;
    let seat2_install = seat2["install_hash"].as_str().unwrap().to_string();

    let seat3_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/orgs/{org_id}/seats"))
                .header("content-type", "application/json")
                .header("x-meowacc-desk-key", &org_key)
                .body(Body::from(
                    json!({
                        "display_handle": "contractor-idle",
                        "role": "engineer",
                        "department": "Forward Deployed"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(seat3_resp.status(), StatusCode::CREATED);
    let seat3_id = body_json(seat3_resp).await["seat_id"]
        .as_str()
        .unwrap()
        .to_string();

    // 4. Ingest Q3 2026 baseline turns + Q4 2026 production turns attributed to these seats!
    // Q3 2026 (2026-08-15) -> 1 shipped, 1 failed (50% prior ship rate)
    let q3_ts = 1_786_752_000_000u64;
    // Q4 2026 (2026-11-10) -> 3 shipped ($0.02 + $0.02 + $0 local) + 1 failed ($0.10 waste) = 75% ship rate
    let q4_ts = 1_794_268_800_000u64;
    let rep = studio.telemetry().ingest_batch(vec![
        make_turn(
            "org-q3-1",
            q3_ts,
            &owner_install,
            "anthropic",
            "claude-sonnet-4",
            BillingKind::Metered,
            Some(0.03),
            true,
        ),
        make_turn(
            "org-q3-2",
            q3_ts + 5000,
            &owner_install,
            "anthropic",
            "claude-sonnet-4",
            BillingKind::Metered,
            Some(0.05),
            false,
        ),
        make_turn(
            "org-q4-1",
            q4_ts,
            &owner_install,
            "anthropic",
            "claude-sonnet-4",
            BillingKind::Metered,
            Some(0.02),
            true,
        ),
        make_turn(
            "org-q4-2",
            q4_ts + 1000,
            &seat2_install,
            "anthropic",
            "claude-sonnet-4",
            BillingKind::Metered,
            Some(0.02),
            true,
        ),
        make_turn(
            "org-q4-3",
            q4_ts + 2000,
            &seat2_install,
            "anthropic",
            "claude-sonnet-4",
            BillingKind::Metered,
            Some(0.10),
            false,
        ),
        make_turn(
            "org-q4-4",
            q4_ts + 3000,
            &seat2_install,
            "ollama",
            "qwen3-coder:local",
            BillingKind::LocalNoBill,
            None,
            true,
        ),
    ]);
    assert_eq!(rep.accepted, 6);

    // 5. Generate Q4 2026 Quarterly Operations & Accounting Statement
    let stmt_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/orgs/{org_id}/statement?period=Q4&year=2026"))
                .header("x-meowacc-desk-key", &org_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(stmt_resp.status(), StatusCode::OK);
    let stmt = body_json(stmt_resp).await;
    assert_eq!(stmt["period_label"], "Q4 2026");
    assert_eq!(stmt["turns_total"], 4);
    assert_eq!(stmt["verified_shipped_turns"], 3);
    assert_eq!(stmt["local_zero_cost_turns"], 1);
    assert!((stmt["total_metered_api_usd"].as_f64().unwrap() - 0.14).abs() < 1e-6);
    assert!((stmt["productive_compute_usd"].as_f64().unwrap() - 0.04).abs() < 1e-6);
    assert!((stmt["failure_waste_usd"].as_f64().unwrap() - 0.10).abs() < 1e-6);
    assert!((stmt["prior_verified_ship_rate"].as_f64().unwrap() - 0.5).abs() < 1e-6);
    assert_eq!(stmt["provisioned_seats"], 3);
    assert_eq!(stmt["active_seats"], 2);
    assert_eq!(stmt["idle_seats"], 1);
    assert_eq!(stmt["provider_lines"].as_array().unwrap().len(), 2);
    assert_eq!(stmt["department_chargebacks"].as_array().unwrap().len(), 2);
    assert_eq!(stmt["statement_sha256"].as_str().unwrap().len(), 64);

    // Verify mathematical reconciliation guarantees & automated guardrails!
    assert_eq!(stmt["guarantees"]["ledger_balanced"], true);
    assert!(
        stmt["guarantees"]["provider_sum_delta_usd"]
            .as_f64()
            .unwrap()
            <= 0.0001
    );
    assert!(stmt["guarantees"]["seat_sum_delta_usd"].as_f64().unwrap() <= 0.0001);
    assert_eq!(stmt["guarantees"]["honest_billing_verified"], true);
    assert!(
        stmt["guarantees"]["break_even_minutes_at_100_hr"]
            .as_f64()
            .unwrap()
            > 0.0
    );
    assert!(!stmt["guardrails"].as_array().unwrap().is_empty());

    // Duplicate handle rejected with 409; suspending the sole Owner seat rejected with 400!
    let dup = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/orgs/{org_id}/seats"))
                .header("content-type", "application/json")
                .header("x-meowacc-desk-key", &org_key)
                .body(Body::from(
                    json!({ "display_handle": "devon-fde" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dup.status(), StatusCode::CONFLICT);

    let owner_seat_id = created["owner_seat"]["seat_id"].as_str().unwrap();
    let lock_owner = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri(format!("/api/orgs/{org_id}/seats/{owner_seat_id}"))
                .header("content-type", "application/json")
                .header("x-meowacc-desk-key", &org_key)
                .body(Body::from(json!({ "status": "suspended" }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(lock_owner.status(), StatusCode::BAD_REQUEST);

    // 6. Suspend/reclaim the idle seat, rotate Desk Key (old key immediately revoked!), and check audit trail
    let patch_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri(format!("/api/orgs/{org_id}/seats/{seat3_id}"))
                .header("content-type", "application/json")
                .header("x-meowacc-desk-key", &org_key)
                .body(Body::from(json!({ "status": "suspended" }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(patch_resp.status(), StatusCode::OK);
    assert_eq!(body_json(patch_resp).await["status"], "suspended");

    let rot_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/orgs/{org_id}/rotate-key"))
                .header("x-meowacc-desk-key", &org_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rot_resp.status(), StatusCode::OK);
    let new_key = body_json(rot_resp).await["desk_key"]
        .as_str()
        .unwrap()
        .to_string();
    assert_ne!(new_key, org_key);

    // Old key must fail with 401; new key reads immutable audit log!
    let revoked = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/orgs/{org_id}/audit"))
                .header("x-meowacc-desk-key", &org_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(revoked.status(), StatusCode::UNAUTHORIZED);

    let audit_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/orgs/{org_id}/audit"))
                .header("x-meowacc-desk-key", &new_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(audit_resp.status(), StatusCode::OK);
    let audit_events = body_json(audit_resp).await["events"]
        .as_array()
        .unwrap()
        .len();
    assert!(
        audit_events >= 4,
        "expected >= 4 audit entries, got {audit_events}"
    );

    // Reopen fresh D1Ledger from disk: org, rotated key, seats, and audit log survive restart!
    let reopened = build_studio(dir.path());
    assert!(reopened.authenticate_org(&org_id, Some(&org_key)).is_err());
    let reloaded_org = reopened.authenticate_org(&org_id, Some(&new_key)).unwrap();
    assert_eq!(reloaded_org.name, "Northstar Interactive");
    assert_eq!(reopened.list_org_seats(&org_id).len(), 3);
    assert!(reopened.list_org_audit(&org_id, 20).len() >= 4);
}

#[tokio::test]
async fn open_access_allows_adding_teammate_seats_without_tier_cap() {
    let dir = tempdir().unwrap();
    let studio = build_studio(dir.path());
    let app = build_router(studio);

    let created = body_json(
        app.clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/orgs")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "name": "Indie Forge", "tier": "solo" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    let org_id = created["org"]["org_id"].as_str().unwrap();
    let org_key = created["desk_key"].as_str().unwrap();

    let extra = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/orgs/{org_id}/seats"))
                .header("content-type", "application/json")
                .header("x-meowacc-desk-key", org_key)
                .body(Body::from(
                    json!({ "display_handle": "second-seat" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(extra.status(), StatusCode::CREATED);
}

#[tokio::test]
async fn batch_idle_seat_reclamation_suspends_ghost_seats_and_audits() {
    let dir = tempdir().unwrap();
    let app = build_router(build_studio(dir.path()));

    let created = body_json(
        app.clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/orgs")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "name": "Batch Reclaim Studio", "tier": "studio" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    let org_id = created["org"]["org_id"].as_str().unwrap();
    let org_key = created["desk_key"].as_str().unwrap();

    // Provision 2 never-active seats with monthly caps
    for (handle, cap) in [("ghost-1", 150.0), ("ghost-2", 225.0)] {
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/orgs/{org_id}/seats"))
                    .header("content-type", "application/json")
                    .header("x-meowacc-desk-key", org_key)
                    .body(Body::from(
                        json!({
                            "display_handle": handle,
                            "monthly_budget_cap_usd": cap
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::CREATED);
    }

    // Atomic batch reclaim suspends both idle seats, preserves Owner, sums freed caps
    let reclaim = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/orgs/{org_id}/seats/reclaim-idle"))
                .header("x-meowacc-desk-key", org_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reclaim.status(), StatusCode::OK);
    let body = body_json(reclaim).await;
    assert_eq!(body["reclaimed_count"], 2);
    assert_eq!(body["freed_monthly_cap_usd"], 375.0);

    // Audit log contains batch_idle_seats_reclaimed entry
    let audit = body_json(
        app.oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/orgs/{org_id}/audit"))
                .header("x-meowacc-desk-key", org_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap(),
    )
    .await;
    assert!(audit["events"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["action"] == "batch_idle_seats_reclaimed"));
}

#[tokio::test]
async fn patch_org_finops_updates_budget_gl_and_records_audit() {
    let dir = tempdir().unwrap();
    let app = build_router(build_studio(dir.path()));

    let created = body_json(
        app.clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/orgs")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "name": "FinOps Control Lab",
                            "tier": "studio",
                            "monthly_budget_usd": 1200.0
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    let org_id = created["org"]["org_id"].as_str().unwrap();
    let org_key = created["desk_key"].as_str().unwrap();

    // Negative budget rejected
    let bad = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri(format!("/api/orgs/{org_id}"))
                .header("content-type", "application/json")
                .header("x-meowacc-desk-key", org_key)
                .body(Body::from(
                    json!({ "monthly_budget_usd": -50.0 }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad.status(), StatusCode::BAD_REQUEST);

    // Valid budget + GL cost center + accounting category update
    let ok = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri(format!("/api/orgs/{org_id}"))
                .header("content-type", "application/json")
                .header("x-meowacc-desk-key", org_key)
                .body(Body::from(
                    json!({
                        "monthly_budget_usd": 4200.0,
                        "cost_center_code": "GL-7710-CORE",
                        "accounting_category": "R&D Inference Compute - OPEX"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ok.status(), StatusCode::OK);
    let updated = body_json(ok).await;
    assert_eq!(updated["org"]["monthly_budget_usd"], 4200.0);
    assert_eq!(updated["org"]["cost_center_code"], "GL-7710-CORE");

    // Audit trail records org_finops_updated
    let audit = body_json(
        app.oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/orgs/{org_id}/audit"))
                .header("x-meowacc-desk-key", org_key)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap(),
    )
    .await;
    assert!(audit["events"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["action"] == "org_finops_updated"));
}
