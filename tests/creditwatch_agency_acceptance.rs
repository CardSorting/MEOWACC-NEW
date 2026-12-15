// [LAYER: UI]
//! Institutional acceptance tests for **MEOW/ACC CreditWatch — Independent Provider Ratings Agency**.
//!
//! Verifies:
//! 1. Evidence integrity & NR gating (unobserved providers never receive AAA; thin samples are capped).
//! 2. Behavioral volatility predictability premium (steady 300ms provider outrates erratic 100ms–8000ms swings).
//! 3. CreditWatch independence (placing/resolving CreditWatch never mechanically changes current rating).
//! 4. Rating Committee decisions (Assign, Affirm, Upgrade, Downgrade, Suspend, Withdraw) preserve archives
//!    and produce an auditable 8-paragraph Rating Action Report for every action.
//! 5. External Evidence filings (pricing discrepancy, undocumented breaking API change) are segregated
//!    from telemetry, enforce structural ceilings, and surface surveillance triggers.
//! 6. WAL durability across disk-backed D1Ledger reopen.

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
    build_mock_studio,
    core::{studio_service::pinned_heav3ns_code_fallback, StudioService},
    domain::{
        BillingKind, CreditRating, DagAndToolsMetrics, ErgonomicsMetrics, ExecutionFlowMetrics,
        PostureKind, PrefixStabilityKind, SafetyAndOutcomeMetrics, TelemetryEvent,
        TokenAndCacheMetrics, TurnKind, TurnOutcome, TELEMETRY_SCHEMA_V2,
    },
    infrastructure::{D1Ledger, LocalRateLimitCoordinator, MockReleaseClient, R2ObjectStore},
};

async fn create_admin_bearer(service: &StudioService) -> String {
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

async fn body_json(resp: axum::response::Response) -> Value {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

fn make_turn(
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

#[tokio::test]
async fn evidence_integrity_nr_gate_and_predictability_premium_hold() {
    let service = build_mock_studio(pinned_heav3ns_code_fallback());
    let base_ts = 1_765_000_000_000u64;

    // 1. Steady provider (`anthropic`): 60 clean turns across 4 hourly buckets, steady ~300ms latency
    let mut steady_batch = Vec::new();
    for i in 0..60u64 {
        let model = if i % 2 == 0 {
            "claude-sonnet-4-5"
        } else {
            "claude-opus-4-1"
        };
        let ts = base_ts + (i / 15) * 3_600_000 + i * 1_000;
        let dur = 280 + (i % 5) * 15; // 280..340ms rock steady
        steady_batch.push(make_turn(
            &format!("steady-{i}"),
            ts,
            "anthropic",
            model,
            dur,
            true,
        ));
    }
    service.telemetry().ingest_batch(steady_batch);

    // 2. Erratic provider (`openai`): 60 turns across 4 hourly buckets, 100% completed,
    //    but swinging wildly between 100ms and 8,500ms!
    let mut erratic_batch = Vec::new();
    for i in 0..60u64 {
        let model = if i % 2 == 0 {
            "gpt-5.4"
        } else {
            "gpt-5.4-mini"
        };
        let ts = base_ts + (i / 15) * 3_600_000 + i * 1_000;
        let dur = if i % 5 == 0 {
            8_400
        } else if i % 4 == 0 {
            4_200
        } else {
            120
        };
        erratic_batch.push(make_turn(
            &format!("erratic-{i}"),
            ts,
            "openai",
            model,
            dur,
            true,
        ));
    }
    service.telemetry().ingest_batch(erratic_batch);

    // 3. Thin-sample provider (`groq`): only 8 perfect turns -> must be capped <= BBB!
    let mut thin_batch = Vec::new();
    for i in 0..8u64 {
        thin_batch.push(make_turn(
            &format!("thin-{i}"),
            base_ts + i * 2_000,
            "groq",
            "llama-3.3-70b-versatile",
            220,
            true,
        ));
    }
    service.telemetry().ingest_batch(thin_batch);

    let overview = service.creditwatch().overview();
    assert_eq!(overview.methodology_version, "CW-METH-2026.1");

    let steady = overview
        .registry
        .iter()
        .find(|r| r.provider_id == "anthropic")
        .unwrap();
    let erratic = overview
        .registry
        .iter()
        .find(|r| r.provider_id == "openai")
        .unwrap();
    let thin = overview
        .registry
        .iter()
        .find(|r| r.provider_id == "groq")
        .unwrap();
    let unobserved = overview
        .registry
        .iter()
        .find(|r| r.provider_id == "mistral")
        .unwrap();

    // Unobserved provider MUST be NR (never AAA from lack of failures)
    assert_eq!(unobserved.current_rating, CreditRating::NR);

    // Thin-evidence provider MUST be capped at <= BBB
    assert_ne!(thin.current_rating, CreditRating::NR);
    assert!(
        thin.current_rating.credit_rank() <= CreditRating::BBB.credit_rank(),
        "thin evidence provider should be capped <= BBB, got {:?}",
        thin.current_rating
    );

    // Predictability premium: steady 300ms provider MUST strictly outrate erratic 120ms-8400ms provider
    assert!(
        erratic.behavioral_notch_penalty >= 1,
        "erratic provider must incur behavioral volatility notch penalty"
    );
    assert!(
        steady.current_rating.credit_rank() > erratic.current_rating.credit_rank(),
        "steady {:?} must outrate erratic {:?}",
        steady.current_rating,
        erratic.current_rating
    );

    // Initial algorithmic assignments must have created auditable 8-paragraph Rating Action Reports
    assert!(
        overview.recent_actions.len() >= 3,
        "expected algorithmic initial rating actions"
    );
    for pub_doc in &overview.publications {
        if matches!(
            pub_doc.kind,
            meowacc::domain::PublicationKind::RatingActionReport
        ) {
            assert_eq!(
                pub_doc.paragraphs.len(),
                8,
                "every Rating Action Report must have 8 analytical paragraphs"
            );
        }
    }
}

#[tokio::test]
async fn creditwatch_independence_committee_actions_and_external_evidence_api() {
    let service = build_mock_studio(pinned_heav3ns_code_fallback());
    let base_ts = 1_765_000_000_000u64;
    let batch: Vec<TelemetryEvent> = (0..30u64)
        .map(|i| {
            make_turn(
                &format!("oai-{i}"),
                base_ts + (i / 10) * 3_600_000 + i * 1_000,
                "openai",
                "gpt-5.4",
                500,
                true,
            )
        })
        .collect();
    service.telemetry().ingest_batch(batch);

    let admin_auth = create_admin_bearer(&service).await;
    let app = build_router(service);

    // Trigger initial algorithmic overview
    let ov_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/creditwatch/v1/overview")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ov_resp.status(), StatusCode::OK);
    let ov = body_json(ov_resp).await;
    let openai_before = ov["registry"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["provider_id"] == "openai")
        .unwrap();
    let initial_rating = openai_before["current_rating"]
        .as_str()
        .unwrap()
        .to_string();
    assert_ne!(initial_rating, "NR");

    // 1. Place OpenAI on CreditWatch Negative -> MUST NOT alter current rating!
    let cw_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/creditwatch/v1/creditwatch/place")
                .header("authorization", &admin_auth)
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "provider_id": "openai",
                        "direction": "negative",
                        "analytical_basis": "Investigating reported undocumented Responses API schema drift and elevated billing disputes.",
                        "trigger_events": ["Undocumented wire field deprecation", "Customer billing reconciliation notice"],
                        "monitoring_criteria": ["Schema conformance stability over 14 days", "Published deprecation schedule"]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cw_resp.status(), StatusCode::CREATED);
    let cw_body = body_json(cw_resp).await;
    let case_id = cw_body["case"]["case_id"].as_str().unwrap().to_string();
    assert_eq!(cw_body["provider_state"]["current_rating"], initial_rating);
    assert_eq!(cw_body["provider_state"]["creditwatch"], "negative");
    assert_eq!(cw_body["bulletin"]["kind"], "credit_watch_bulletin");

    // 2. Log verifiable External Evidence (Commercial Integrity pricing discrepancy)
    let ext_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/creditwatch/v1/evidence")
                .header("authorization", &admin_auth)
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "provider_id": "openai",
                        "pillar": "commercial_integrity",
                        "category": "Pricing Discrepancy",
                        "severity": "high",
                        "headline": "Observed cached-token invoice rate diverged 14% from published pricing page",
                        "detail": "Independent FinOps reconciliation confirmed billed cached prompt tokens exceeded published tier schedule.",
                        "source_reference": "FinOps Audit Docket #2026-44"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ext_resp.status(), StatusCode::CREATED);

    // 3. Resolve CreditWatch with a formal Committee Downgrade -> emits Resolution Bulletin + 8-paragraph Rating Action Report
    let res_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/creditwatch/v1/creditwatch/{case_id}/resolve"))
                .header("authorization", &admin_auth)
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "resolution_summary": "Committee concluded surveillance review and downgraded rating due to confirmed commercial pricing discrepancy.",
                        "resulting_action_type": "downgraded",
                        "resulting_rating": "BB",
                        "resulting_outlook": "negative",
                        "committee_chair": "EGG, Chief Cat Economist"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_resp.status(), StatusCode::OK);
    let res_body = body_json(res_resp).await;
    assert_eq!(res_body["case"]["status"], "resolved");
    assert_eq!(res_body["linked_action"]["action_type"], "downgraded");
    assert_eq!(res_body["linked_action"]["new_rating"], "BB");
    assert_eq!(res_body["linked_action"]["authority"], "rating_committee");

    let pub_id = res_body["linked_action"]["publication_id"]
        .as_str()
        .unwrap()
        .to_string();
    let pub_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/creditwatch/v1/publications/{pub_id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pub_resp.status(), StatusCode::OK);
    let pub_doc = body_json(pub_resp).await;
    assert_eq!(pub_doc["kind"], "rating_action_report");
    assert_eq!(pub_doc["paragraphs"].as_array().unwrap().len(), 8);

    // 4. Verify Suspended and Withdrawn actions work cleanly
    let susp_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/creditwatch/v1/committee/action")
                .header("authorization", &admin_auth)
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "provider_id": "openai",
                        "action_type": "suspended",
                        "rationale": "Rating temporarily suspended pending audited vendor billing reconciliation statement."
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(susp_resp.status(), StatusCode::CREATED);
    let susp_body = body_json(susp_resp).await;
    assert_eq!(susp_body["provider_state"]["status"], "suspended");

    let withdraw_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/creditwatch/v1/committee/action")
                .header("authorization", &admin_auth)
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "provider_id": "openai",
                        "action_type": "withdrawn",
                        "rationale": "Rating formally withdrawn after sustained lack of commercial disclosure cooperation."
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(withdraw_resp.status(), StatusCode::CREATED);
    let wd_body = body_json(withdraw_resp).await;
    assert_eq!(wd_body["provider_state"]["current_rating"], "NR");
    assert_eq!(wd_body["provider_state"]["status"], "withdrawn");

    // 5. Historical rating actions archive preserves every single transition
    let hist_resp = app
        .oneshot(
            Request::builder()
                .uri("/api/creditwatch/v1/actions?provider=openai")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(hist_resp.status(), StatusCode::OK);
    let hist_body = body_json(hist_resp).await;
    assert!(
        hist_body["actions"].as_array().unwrap().len() >= 4,
        "expected initial assignment + downgrade + suspension + withdrawal preserved in archive"
    );
}

#[tokio::test]
async fn creditwatch_state_and_publications_survive_disk_wal_reopen() {
    let dir = tempdir().unwrap();
    let d1_dir = dir.path().join("d1");
    let r2_dir = dir.path().join("r2");

    {
        let ledger = Arc::new(D1Ledger::open_local(&d1_dir).unwrap());
        let r2 = Arc::new(R2ObjectStore::open(&r2_dir).unwrap());
        let svc = StudioService::new(
            ledger,
            r2,
            Arc::new(MockReleaseClient::with_manifest(
                pinned_heav3ns_code_fallback(),
            )),
            Arc::new(LocalRateLimitCoordinator::new(Duration::from_secs(60), 100)),
        );
        svc.creditwatch()
            .convene_committee_action(meowacc::domain::CommitteeActionRequest {
                provider_id: "anthropic".to_string(),
                action_type: "assigned".to_string(),
                new_rating: Some("AA".to_string()),
                new_outlook: Some("stable".to_string()),
                committee_chair: Some("EGG, Chief Cat Economist".to_string()),
                rationale: "Formal initial committee assignment after institutional dossier audit."
                    .to_string(),
                triggering_events: vec!["Institutional coverage initiation".to_string()],
                analyst_notes: Some("WAL durability verification".to_string()),
            })
            .unwrap();
    }

    // Reopen from disk and confirm rating, action archive, and 8-paragraph publication persisted
    let ledger = Arc::new(D1Ledger::open_local(&d1_dir).unwrap());
    let r2 = Arc::new(R2ObjectStore::open(&r2_dir).unwrap());
    let svc = StudioService::new(
        ledger,
        r2,
        Arc::new(MockReleaseClient::with_manifest(
            pinned_heav3ns_code_fallback(),
        )),
        Arc::new(LocalRateLimitCoordinator::new(Duration::from_secs(60), 100)),
    );
    let profile = svc.creditwatch().provider_profile("anthropic").unwrap();
    assert_eq!(profile.opinion.current_rating, CreditRating::AA);
    assert_eq!(profile.actions.len(), 1);
    assert_eq!(profile.publications.len(), 1);
    assert_eq!(profile.publications[0].paragraphs.len(), 8);
}

#[tokio::test]
async fn zenith_concurrency_etag_304_svg_badge_remediation_and_override_release() {
    let service = build_mock_studio(pinned_heav3ns_code_fallback());
    let base_ts = 1_765_000_000_000u64;
    let batch: Vec<TelemetryEvent> = (0..60u64)
        .map(|i| {
            let model = if i % 2 == 0 {
                "claude-sonnet-4-5"
            } else {
                "claude-opus-4-1"
            };
            make_turn(
                &format!("conc-{i}"),
                base_ts + (i / 15) * 3_600_000 + i * 1_000,
                "anthropic",
                model,
                320,
                true,
            )
        })
        .collect();
    service.telemetry().ingest_batch(batch);

    // 1. Single-flight concurrency safety: 12 concurrent overview calls must produce exactly 1 initial action
    let mut handles = Vec::new();
    for _ in 0..12 {
        let svc_clone = service.clone();
        handles.push(tokio::spawn(
            async move { svc_clone.creditwatch().overview() },
        ));
    }
    for h in handles {
        let ov = h.await.unwrap();
        assert_eq!(ov.recent_actions.len(), 1);
    }

    let admin_auth = create_admin_bearer(&service).await;
    let app = build_router(service);

    // 2. Strong ETag + 304 Not Modified on /api/creditwatch/v1/overview
    let first_ov = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/creditwatch/v1/overview")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(first_ov.status(), StatusCode::OK);
    let etag1 = first_ov
        .headers()
        .get("etag")
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();

    let not_mod = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/creditwatch/v1/overview")
                .header("if-none-match", &etag1)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(not_mod.status(), StatusCode::NOT_MODIFIED);

    // 3. Embeddable institutional SVG Credit Rating Shield
    let badge_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/creditwatch/v1/badge/anthropic.svg")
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
    let svg_bytes = badge_resp.into_body().collect().await.unwrap().to_bytes();
    let svg_text = String::from_utf8(svg_bytes.to_vec()).unwrap();
    assert!(svg_text.contains("<svg"));
    assert!(svg_text.contains("MEOW/ACC CreditWatch"));

    // 4. External Evidence lifecycle: high-severity commercial discrepancy caps at BB, remediation lifts cap
    let ev_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/creditwatch/v1/evidence")
                .header("authorization", &admin_auth)
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "provider_id": "anthropic",
                        "pillar": "commercial_integrity",
                        "category": "Pricing Discrepancy",
                        "severity": "high",
                        "headline": "Billing mismatch on cached prompt tier",
                        "detail": "Observed invoice diverged 12% above published prompt cache rate."
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ev_resp.status(), StatusCode::CREATED);
    let ev_id = body_json(ev_resp).await["evidence"]["evidence_id"]
        .as_str()
        .unwrap()
        .to_string();

    // ETag must have advanced after mutation
    let after_ev_ov = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/creditwatch/v1/overview")
                .header("if-none-match", &etag1)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(after_ev_ov.status(), StatusCode::OK);
    let ov_after = body_json(after_ev_ov).await;
    let anth_capped = ov_after["registry"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["provider_id"] == "anthropic")
        .unwrap();
    assert_eq!(anth_capped["current_rating"], "BB");
    assert_eq!(ov_after["stats"]["transitions"]["fallen_angels_count"], 1);

    // Remediate evidence -> cap lifted -> algorithmic upgrade back to Investment Grade (Rising Star!)
    let rem_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/creditwatch/v1/evidence/{ev_id}/resolve"))
                .header("authorization", &admin_auth)
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "resolution_note": "Vendor issued billing credit and fixed cache metering pipeline.",
                        "resolved_by": "EGG, Chief Cat Economist"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rem_resp.status(), StatusCode::OK);
    let rem_body = body_json(rem_resp).await;
    assert_eq!(rem_body["evidence"]["active"], false);

    let ov_recovered = body_json(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/api/creditwatch/v1/overview")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    let anth_rec = ov_recovered["registry"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["provider_id"] == "anthropic")
        .unwrap();
    assert_ne!(anth_rec["current_rating"], "BB");
    assert_eq!(
        ov_recovered["stats"]["transitions"]["rising_stars_count"],
        1
    );

    // 5. Committee override + Release Override back to Algorithmic Surveillance
    let ovr_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/creditwatch/v1/committee/action")
                .header("authorization", &admin_auth)
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "provider_id": "anthropic",
                        "action_type": "downgraded",
                        "new_rating": "BBB",
                        "new_outlook": "stable",
                        "rationale": "Temporary committee conservatism while monitoring post-remediation stability."
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ovr_resp.status(), StatusCode::CREATED);

    let rel_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/creditwatch/v1/committee/release-override")
                .header("authorization", &admin_auth)
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "provider_id": "anthropic",
                        "committee_chair": "EGG, Chief Cat Economist"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rel_resp.status(), StatusCode::OK);
    let rel_body = body_json(rel_resp).await;
    assert_eq!(rel_body["provider_state"]["committee_override"], false);

    // 6. Publish Comparative Credit Analysis to wire archive
    let comp_pub_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/creditwatch/v1/comparative/publish")
                .header("authorization", &admin_auth)
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "author": "EGG, Chief Cat Economist" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(comp_pub_resp.status(), StatusCode::CREATED);
    let comp_pub = body_json(comp_pub_resp).await;
    assert_eq!(
        comp_pub["publication"]["kind"],
        "comparative_credit_analysis"
    );

    // 7. Boundary validation: cannot suspend an NR provider
    let bad_suspend = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/creditwatch/v1/committee/action")
                .header("authorization", &admin_auth)
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "provider_id": "mistral",
                        "action_type": "suspended",
                        "rationale": "Attempting to suspend an unrated provider must fail cleanly."
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_suspend.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn heav3ns_micro_provider_credit_forensics_drive_pillars_and_surveillance_triggers() {
    let service = build_mock_studio(pinned_heav3ns_code_fallback());
    let base_ts = 1_765_100_000_000u64;

    // 25 turns on `openrouter` with recurring HTTP 429 rate limits and HTTP 400 API contract faults
    let mut batch = Vec::new();
    for i in 0..25u64 {
        let mut ev = make_turn(
            &format!("hm-credit-{i}"),
            base_ts + (i / 8) * 3_600_000 + i * 1_000,
            "openrouter",
            "openai/gpt-5.4",
            620,
            true,
        );
        if i % 3 == 0 {
            ev.provider_credit.rate_limit_hits = 1;
            ev.provider_credit.backoff_wait_ms = 1_400;
            ev.provider_credit.last_http_status = Some(429);
            ev.provider_credit.last_error_category = Some("rate_limit".to_string());
        }
        if i % 5 == 0 {
            ev.provider_credit.contract_error_hits = 1;
            ev.provider_credit.last_http_status = Some(400);
            ev.provider_credit.last_error_category = Some("invalid_input".to_string());
        }
        batch.push(ev);
    }
    service.telemetry().ingest_batch(batch);

    let profile = service
        .creditwatch()
        .provider_profile("openrouter")
        .unwrap();
    assert!(
        profile
            .surveillance_triggers
            .iter()
            .any(|t| t.category.contains("HTTP 429")),
        "expected HTTP 429 capacity throttling trigger from HEAV3NS-MICRO providerCredit telemetry"
    );
    assert!(
        profile
            .surveillance_triggers
            .iter()
            .any(|t| t.category.contains("API Contract")),
        "expected API contract drift trigger from HEAV3NS-MICRO providerCredit telemetry"
    );
    assert!(
        profile
            .opinion
            .behavioral_penalty
            .deduplicated_notch_penalty
            >= 1,
        "recurring 429 throttling must trigger behavioral notch penalty"
    );
}

#[tokio::test]
async fn heav3ns_failover_credits_rescuer_and_attributes_faults_to_failed_primary() {
    let service = build_mock_studio(pinned_heav3ns_code_fallback());
    let base_ts = 1_765_200_000_000u64;
    let mut batch = Vec::new();

    // 20 clean turns for `anthropic`, plus 4 turns where `openai` failed with 503/429 and
    // HEAV3NS-MICRO failed over to `anthropic` as the rescuing fallback provider.
    for i in 0..24u64 {
        let mut ev = make_turn(
            &format!("anth-fo-{i}"),
            base_ts + (i / 6) * 3_600_000 + i * 1_000,
            "anthropic",
            "claude-sonnet-4-5",
            310,
            true,
        );
        if i >= 20 {
            ev.provider_credit.provider_failover_triggered = true;
            ev.provider_credit.failed_primary_provider = Some("openai".to_string());
            ev.provider_credit.server_error_hits = 2;
            ev.provider_credit.rate_limit_hits = 1;
            ev.provider_credit.backoff_wait_ms = 900;
            ev.provider_credit.last_http_status = Some(503);
            ev.provider_credit.last_error_category = Some("server_error".to_string());
        }
        batch.push(ev);
    }
    // 20 direct turns for `openai`
    for i in 0..20u64 {
        batch.push(make_turn(
            &format!("oai-fo-{i}"),
            base_ts + (i / 5) * 3_600_000 + i * 1_000,
            "openai",
            "gpt-5.4",
            350,
            true,
        ));
    }
    service.telemetry().ingest_batch(batch);

    let anth = service.creditwatch().provider_profile("anthropic").unwrap();
    let oai = service.creditwatch().provider_profile("openai").unwrap();

    // Rescuer (`anthropic`) must NOT be penalized for `openai`'s primary failures
    assert_eq!(anth.opinion.transport_forensics.rescue_failover_turns, 4);
    assert_eq!(anth.opinion.transport_forensics.provider_failover_turns, 0);
    assert_eq!(anth.opinion.transport_forensics.server_error_hits, 0);
    assert_eq!(anth.opinion.transport_forensics.rate_limit_hits, 0);

    // Failed primary (`openai`) MUST receive the exact attributed failover & fault counts
    assert_eq!(
        oai.opinion
            .transport_forensics
            .failed_primary_failover_events,
        4
    );
    assert_eq!(oai.opinion.transport_forensics.provider_failover_turns, 4);
    assert_eq!(oai.opinion.transport_forensics.server_error_hits, 8);
    assert_eq!(oai.opinion.transport_forensics.rate_limit_hits, 4);
    assert_eq!(oai.opinion.transport_forensics.backoff_wait_ms_total, 3_600);

    // Failed primary (`openai`) MUST trip both Failover Cascade and 5xx Transport Outage triggers,
    // while rescuing fallback (`anthropic`) must NOT trip either trigger.
    assert!(
        oai.surveillance_triggers
            .iter()
            .any(|t| t.category.contains("Failover Cascade")),
        "expected Primary Provider Failover Cascade surveillance trigger on failed primary openai"
    );
    assert!(
        oai.surveillance_triggers
            .iter()
            .any(|t| t.category.contains("5xx / Timeout")),
        "expected Upstream 5xx / Timeout Transport Outage surveillance trigger on failed primary openai"
    );
    assert!(
        !anth
            .surveillance_triggers
            .iter()
            .any(|t| t.category.contains("Failover Cascade")),
        "rescuing provider anthropic must not inherit failover cascade trigger"
    );

    // MCP discovery manifest advertises `get_provider_credit_rating`
    let app = build_router(service);
    let mcp_disc = app
        .oneshot(
            Request::builder()
                .uri("/.well-known/mcp.json")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(mcp_disc.status(), StatusCode::OK);
    let disc_json = body_json(mcp_disc).await;
    assert!(disc_json["tools"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t.as_str() == Some("get_provider_credit_rating")));
}

#[tokio::test]
async fn sharded_export_writes_authoritative_creditwatch_jsonb_shard() {
    let service = build_mock_studio(pinned_heav3ns_code_fallback());
    let base_ts = 1_765_300_000_000u64;
    let batch: Vec<TelemetryEvent> = (0..12u64)
        .map(|i| {
            make_turn(
                &format!("shard-cw-{i}"),
                base_ts + (i / 4) * 3_600_000 + i * 1_000,
                "anthropic",
                "claude-sonnet-4-5",
                330,
                true,
            )
        })
        .collect();
    service.telemetry().ingest_batch(batch);

    let out_dir = std::env::temp_dir().join(format!(
        "meowacc_cw_shard_test_{}",
        uuid::Uuid::new_v4().simple()
    ));
    let manifest = service
        .telemetry()
        .export_curated_sharded_jsonb(&out_dir, 4)
        .expect("sharded export should succeed");

    let cw_desc = manifest
        .curated_shards
        .iter()
        .find(|s| s.route == "creditwatch")
        .expect("manifest must include creditwatch shard descriptor");
    assert_eq!(cw_desc.file_name, "shard_0011_creditwatch.jsonb");
    assert_eq!(cw_desc.schema, meowacc::domain::CREDITWATCH_SCHEMA_V1);

    let shard_bytes = std::fs::read(out_dir.join(&cw_desc.file_name)).unwrap();
    let decoded: Vec<meowacc::domain::CreditWatchOverviewResponse> =
        meowacc::domain::decode_jsonb_shard(&shard_bytes)
            .expect("shard_0011_creditwatch.jsonb must decode cleanly");
    assert_eq!(decoded.len(), 1);
    assert_eq!(decoded[0].schema, meowacc::domain::CREDITWATCH_SCHEMA_V1);
    assert!(decoded[0]
        .registry
        .iter()
        .any(|r| r.provider_id == "anthropic" && r.observed_turns == 12));

    let _ = std::fs::remove_dir_all(&out_dir);
}

#[tokio::test]
async fn principal_qa_creditwatch_mutations_reject_unauth_before_deserialization_and_forbid_readonly_tokens(
) {
    let service = build_mock_studio(pinned_heav3ns_code_fallback());
    let owner = service
        .auth_signup(meowacc::domain::SignupRequest {
            email: "qa-owner@meowacc.test".to_string(),
            password: "Str0ng!QaPassword".to_string(),
            display_name: "QA Owner".to_string(),
            workspace_name: Some("QA Workspace".to_string()),
            tier: meowacc::domain::AccountTier::Studio,
            cost_center_code: None,
            monthly_budget_usd: None,
            defer_tier_activation: false,
        })
        .unwrap();
    let owner_principal = service
        .authenticate_token(&owner.bearer_token, false)
        .unwrap();
    let readonly_tok = service
        .auth_issue_scoped_token(
            &owner_principal,
            meowacc::domain::CreateScopedTokenRequest {
                label: "readonly-observer".to_string(),
                scopes: Some(vec!["ops:read".to_string()]),
                expires_in_days: Some(7),
            },
        )
        .unwrap();

    let app = build_router(service);

    // 1. Unauthenticated empty JSON `{}` on every CreditWatch POST must fail with 401 BEFORE Json<T> (never 422)
    for uri in [
        "/api/creditwatch/v1/committee/action",
        "/api/creditwatch/v1/committee/release-override",
        "/api/creditwatch/v1/creditwatch/place",
        "/api/creditwatch/v1/creditwatch/case-1/resolve",
        "/api/creditwatch/v1/evidence",
        "/api/creditwatch/v1/evidence/ev-1/resolve",
        "/api/creditwatch/v1/reviews/run",
        "/api/creditwatch/v1/comparative/publish",
    ] {
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(uri)
                    .header("content-type", "application/json")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            resp.status(),
            StatusCode::UNAUTHORIZED,
            "unauthenticated POST {uri} must return 401 before deserializing body"
        );
    }

    // 2. Scoped read-only token (rankings:read only, no ops:write / seats:manage) must fail with 403 Forbidden
    let forbidden_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/creditwatch/v1/committee/action")
                .header(
                    "authorization",
                    format!("Bearer {}", readonly_tok.bearer_token),
                )
                .header("content-type", "application/json")
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(forbidden_resp.status(), StatusCode::FORBIDDEN);

    let bad_tok_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/creditwatch/v1/committee/action")
                .header("authorization", "Bearer invalid-token-xyz")
                .header("content-type", "application/json")
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_tok_resp.status(), StatusCode::UNAUTHORIZED);

    // Scoped token with only rankings:read should still have role check; verify token works on GET overview
    let ok_get = app
        .oneshot(
            Request::builder()
                .uri("/api/creditwatch/v1/overview")
                .header(
                    "authorization",
                    format!("Bearer {}", readonly_tok.bearer_token),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ok_get.status(), StatusCode::OK);
}

#[tokio::test]
async fn principal_qa_verified_lines_and_creditwatch_exclude_ci_failed_and_cas_undone_turns() {
    let service = build_mock_studio(pinned_heav3ns_code_fallback());
    let now_ms = chrono::Utc::now().timestamp_millis().max(0) as u64;
    let old_ts = now_ms.saturating_sub(48 * 3_600_000); // 48h ago (outside 24h window!)

    let mut batch = Vec::new();
    // 4 clean shipped turns (16 lines each = 64 verified lines)
    for i in 0..4u64 {
        batch.push(make_turn(
            &format!("qa-ship-{i}"),
            old_ts + i * 1_000,
            "openai",
            "gpt-5.4",
            1_000 + i * 100,
            true,
        ));
    }
    // 2 failed turns with huge diff lines (must NOT count in verified_lines!)
    for i in 0..2u64 {
        let mut ev = make_turn(
            &format!("qa-fail-{i}"),
            old_ts + 10_000 + i * 1_000,
            "openai",
            "gpt-5.4",
            5_000,
            false,
        );
        ev.safety.lines_added = 500;
        ev.safety.lines_removed = 200;
        batch.push(ev);
    }
    // 2 completed turns that failed CI gate or triggered CAS undo (must NOT count as verified ship in CreditWatch or Market!)
    let mut ci_fail = make_turn(
        "qa-ci-fail",
        old_ts + 20_000,
        "openai",
        "gpt-5.4",
        2_000,
        true,
    );
    ci_fail.safety.ci_gate_ran = true;
    ci_fail.safety.ci_gate_passed = false;
    ci_fail.safety.lines_added = 300;
    batch.push(ci_fail);

    let mut cas_undo = make_turn(
        "qa-cas-undo",
        old_ts + 21_000,
        "openai",
        "gpt-5.4",
        3_000,
        true,
    );
    cas_undo.safety.cas_undo_invoked = true;
    cas_undo.safety.lines_added = 400;
    batch.push(cas_undo);

    service.telemetry().ingest_batch(batch);

    // 1. Verify verified_lines only counts the 4 clean shipped turns (4 * (12 + 4) = 64 lines, NOT 2164!)
    let snap_all = service
        .telemetry()
        .market_snapshot(meowacc::domain::RankingWindow::All);
    assert_eq!(snap_all.global.total_turns, 8);
    assert_eq!(snap_all.global.total_verified_lines, 64);

    // 2. Verify CreditWatch also counts 4/8 = 50% verified ship rate (excluding CI fail & CAS undo)
    let comp = service.creditwatch().comparative_report();
    let openai_peer = comp
        .peers
        .iter()
        .find(|p| p.provider_id == "openai")
        .expect("openai peer must exist");
    assert_eq!(openai_peer.observed_turns, 8);
    assert!((openai_peer.verified_ship_rate - 0.5).abs() < 1e-6);

    // 3. Verify 24h window does NOT leak all-time metrics when 0 events fall inside 24h!
    let snap_24h = service
        .telemetry()
        .market_snapshot(meowacc::domain::RankingWindow::Last24h);
    assert_eq!(snap_24h.global.observed_models, 0);
    assert_eq!(snap_24h.global.total_turns, 0);
    assert_eq!(snap_24h.global.total_completed_turns, 0);
    assert_eq!(snap_24h.global.total_raw_token_volume, 0);
    assert_eq!(snap_24h.global.total_verified_token_cap, 0);
    assert_eq!(snap_24h.global.total_verified_lines, 0);
    assert_eq!(snap_24h.global.sentiment.score, 0);
    assert_eq!(snap_24h.global.sentiment.label, "Awaiting Telemetry");

    // 4. Verify provider exchange uses exact median p50 & token-weighted cache matching CreditWatch
    let openai_ex = snap_all
        .exchanges
        .iter()
        .find(|e| e.id == "openai")
        .unwrap();
    assert_eq!(openai_ex.median_p50_ms, openai_peer.p50_ms);
    assert!((openai_ex.avg_kv_cache_hit_rate - (12_000.0 / 18_000.0)).abs() < 1e-6);
}

#[tokio::test]
async fn zenith_pass3_harness_truth_pillars_kv_cache_per_round_latency_auth_and_cache_coherency() {
    let service = build_mock_studio(pinned_heav3ns_code_fallback());
    let base_ts = 1_765_400_000_000u64;

    // 1. Reliable subscription provider (`openai-codex`):
    //    - 48 shipped multi-round turns (varying 1 to 12 rounds, local tool builds, human approval waits,
    //      but steady ~1,500ms per-round provider wait!)
    //    - 7 user-initiated cancellations (NOT provider faults!)
    //    - 2 actual failed turns (2 / 50 non-cancelled = 4% failure)
    //    - 1 isolated final-hour bucket containing ONLY 1 user-cancelled turn (noise bucket must NOT flip trajectory!)
    //    - 50% exact KV-cache reuse (10,000 cached / 20,000 prompt -> MUST report 50.0%, NOT 33.3%!)
    let mut batch = Vec::new();
    for i in 0..48u64 {
        let rounds = ((i % 6) + 1) as usize;
        // Variable coding output sizes (350 to 12,000 completion tokens) streaming at steady ~45 tok/s!
        let ctok = 350 + (i % 6) * 2_200;
        let llm_wait = (ctok * 1_000) / 45;
        let tool_exec = (rounds as u64) * 2_000;
        let approval_wait = if i % 4 == 0 { 15_000 } else { 0 };
        let mut ev = make_turn(
            &format!("codex-ship-{i}"),
            base_ts + (i / 12) * 3_600_000 + i * 1_000,
            "openai-codex",
            "gpt-5.3-codex",
            llm_wait + tool_exec + approval_wait + 40,
            true,
        );
        ev.execution.llm_rounds = rounds;
        ev.execution.llm_wait_ms = llm_wait;
        ev.execution.ttft_ms = Some(1_800);
        ev.execution.tool_exec_ms = tool_exec;
        ev.execution.approval_wait_ms = approval_wait;
        ev.tokens.billing_kind = BillingKind::Subscription;
        ev.tokens.estimated_usd = None;
        ev.tokens.prompt_tokens = 20_000;
        ev.tokens.cached_prompt_tokens = 10_000;
        ev.tokens.completion_tokens = ctok;
        batch.push(ev);
    }
    for i in 0..7u64 {
        let mut ev = make_turn(
            &format!("codex-cancel-{i}"),
            base_ts + (i % 4) * 3_600_000 + 200_000 + i * 1_000,
            "openai-codex",
            "gpt-5.3-codex",
            3_000,
            false,
        );
        ev.execution.outcome = TurnOutcome::Cancelled;
        ev.tokens.billing_kind = BillingKind::Subscription;
        ev.tokens.estimated_usd = None;
        ev.tokens.prompt_tokens = 20_000;
        ev.tokens.cached_prompt_tokens = 10_000;
        ev.dag.retries = 0;
        batch.push(ev);
    }
    for i in 0..2u64 {
        let mut ev = make_turn(
            &format!("codex-fail-{i}"),
            base_ts + i * 3_600_000 + 300_000,
            "openai-codex",
            "gpt-5.3-codex",
            1_800,
            false,
        );
        ev.tokens.billing_kind = BillingKind::Subscription;
        ev.tokens.estimated_usd = None;
        ev.tokens.prompt_tokens = 20_000;
        ev.tokens.cached_prompt_tokens = 10_000;
        ev.dag.retries = 0;
        batch.push(ev);
    }
    // Isolated 1-turn noise bucket in final hour (user cancel)
    let mut noise_cancel = make_turn(
        "codex-noise-cancel",
        base_ts + 5 * 3_600_000,
        "openai-codex",
        "gpt-5.3-codex",
        800,
        false,
    );
    noise_cancel.execution.outcome = TurnOutcome::Cancelled;
    noise_cancel.tokens.billing_kind = BillingKind::Subscription;
    noise_cancel.tokens.estimated_usd = None;
    noise_cancel.tokens.prompt_tokens = 0;
    noise_cancel.tokens.cached_prompt_tokens = 0;
    noise_cancel.dag.retries = 0;
    batch.push(noise_cancel);

    // 2. Failing provider (`openai`) with 5 zero-token pre-inference auth failures (HTTP 401/403)
    //    and 7 exact shipped turns:
    //    - Must NOT receive Strong Platform Governance just for having an https:// docs_url
    //    - Must emit an Auth / Session Rejection Drift trigger
    //    - 0-token pre-inference aborts must NOT drag exact token volume metering below 100%
    //      or fabricate a massive tail ratio!
    for i in 0..7u64 {
        let mut ev = make_turn(
            &format!("oai-ok-{i}"),
            base_ts + (i / 3) * 3_600_000 + i * 1_000,
            "openai",
            "gpt-5.4",
            2_000,
            true,
        );
        ev.execution.llm_rounds = 1;
        ev.execution.llm_wait_ms = 1_500;
        ev.tokens.prompt_tokens = 10_000;
        ev.tokens.cached_prompt_tokens = 5_000;
        ev.tokens.completion_tokens = 500;
        ev.tokens.tokens_exact = true;
        batch.push(ev);
    }
    for i in 0..5u64 {
        let mut ev = make_turn(
            &format!("oai-auth-fail-{i}"),
            base_ts + (i / 2) * 3_600_000 + 400_000 + i * 1_000,
            "openai",
            "gpt-5.4",
            120,
            false,
        );
        ev.execution.llm_rounds = 1;
        ev.execution.llm_wait_ms = 100;
        ev.execution.ttft_ms = None;
        ev.tokens.prompt_tokens = 0;
        ev.tokens.cached_prompt_tokens = 0;
        ev.tokens.completion_tokens = 0;
        ev.tokens.tokens_exact = false;
        ev.tokens.estimated_usd = None;
        ev.provider_credit.auth_error_hits = 1;
        ev.provider_credit.last_http_status = Some(401);
        ev.provider_credit.last_error_category = Some("auth".to_string());
        batch.push(ev);
    }

    service.telemetry().ingest_batch(batch);

    let codex = service
        .creditwatch()
        .provider_profile("openai-codex")
        .unwrap();
    // Reliable subscription provider with steady 1,500ms/round wait MUST achieve Investment Grade (>= A),
    // NOT speculative junk (CCC)!
    assert!(
        codex.opinion.current_rating.credit_rank() >= CreditRating::A.credit_rank(),
        "steady openai-codex with user cancellations & multi-round turns must rate >= A, got {:?}",
        codex.opinion.current_rating
    );
    assert_eq!(
        codex.opinion.behavioral_penalty.deduplicated_notch_penalty, 0,
        "steady 1,500ms per-round wait must incur 0 behavioral volatility notches"
    );
    // Exact KV-cache hit rate: 10,000 / 20,000 = 50.0% (NOT 10,000 / 30,000 = 33.3%!)
    let p3 = codex
        .opinion
        .pillars
        .iter()
        .find(|p| p.pillar == meowacc::domain::PillarId::InfrastructureResilience)
        .unwrap();
    assert!(
        p3.evidence
            .iter()
            .any(|e| e.value.contains("50.0% cache hit")),
        "expected exact 50.0% KV-cache hit rate in Pillar III evidence, got {:?}",
        p3.evidence
    );
    // Unmetered subscription seat must NOT receive unearned Prime (>= 88) Commercial Integrity
    let p4 = codex
        .opinion
        .pillars
        .iter()
        .find(|p| p.pillar == meowacc::domain::PillarId::CommercialIntegrity)
        .unwrap();
    assert!(
        p4.signal_score.unwrap_or(100.0) <= 82.0,
        "unmetered subscription seat must be capped <= 82.0 below Prime, got {:?}",
        p4.signal_score
    );

    let openai = service.creditwatch().provider_profile("openai").unwrap();
    // Auth errors (5/12 = 41.7%) must drag Pillar V below Strong (< 76) and trigger Auth Drift alert
    let p5 = openai
        .opinion
        .pillars
        .iter()
        .find(|p| p.pillar == meowacc::domain::PillarId::PlatformGovernance)
        .unwrap();
    assert!(
        p5.signal_score.unwrap_or(100.0) < 70.0,
        "provider with 41.7% HTTP 401 auth errors and 0 tool calls must not score Strong governance, got {:?}",
        p5.signal_score
    );
    assert!(
        openai
            .surveillance_triggers
            .iter()
            .any(|t| t.category.contains("HTTP 401/403")),
        "expected Auth / Session Rejection Drift surveillance trigger"
    );
    // 0-token pre-inference aborts must NOT collapse per-round latency p50 to 100ms (tail ratio must stay ~1.0x)
    assert!(
        openai
            .opinion
            .behavioral_penalty
            .latency_tail_ratio
            .unwrap_or(99.0)
            <= 1.5,
        "0-token pre-inference aborts must not distort inference tail ratio, got {:?}",
        openai.opinion.behavioral_penalty.latency_tail_ratio
    );
    // Volume-weighted exact token metering across actual inference turns must stay 100.0%
    let oai_p4 = openai
        .opinion
        .pillars
        .iter()
        .find(|p| p.pillar == meowacc::domain::PillarId::CommercialIntegrity)
        .unwrap();
    assert!(
        oai_p4.evidence.iter().any(|e| e.value == "100.0%"),
        "expected 100.0% exact token volume metering ignoring 0-token aborts, got {:?}",
        oai_p4.evidence
    );

    // 3. Cache & ETag coherency: late-arrival DedupDecision::Enrich MUST bust CreditWatch ETag!
    let etag_before = service.creditwatch().etag_seed("overview");
    let mut enriched = make_turn("oai-ok-0", base_ts, "openai", "gpt-5.4", 2_000, true);
    enriched.tokens.cached_prompt_tokens = 8_000;
    enriched.provider_credit.contract_error_hits = 1;
    let ingest = service.telemetry().ingest_batch(vec![enriched]);
    assert_eq!(
        ingest.enriched, 1,
        "expected late-arrival overlay enrichment"
    );
    let etag_after = service.creditwatch().etag_seed("overview");
    assert_ne!(
        etag_before, etag_after,
        "CreditWatch etag_seed must change immediately on TelemetryKernel DedupDecision::Enrich"
    );
}
