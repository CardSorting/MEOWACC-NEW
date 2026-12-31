// [LAYER: UI]
//! Rating Committee governance, CreditWatch independence, external evidence API, WAL durability,
//! ETag/SVG/remediation concurrency, and auth/RBAC acceptance tests for **MEOW/ACC CreditWatch**.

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
    creditwatch_fixtures::{create_admin_bearer, make_turn},
};
use meowacc::{
    api::build_router,
    build_mock_studio,
    core::{studio_service::pinned_heav3ns_code_fallback, StudioService},
    domain::{CreditRating, TelemetryEvent},
    infrastructure::{D1Ledger, LocalRateLimitCoordinator, MockReleaseClient, R2ObjectStore},
};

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
