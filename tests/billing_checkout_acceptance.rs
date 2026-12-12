// [LAYER: UI]
//! End-to-end acceptance tests for MEOW/ACC pricing tiers, promo codes, simulated Stripe
//! checkout & sync, open-redirect defense, seat-capacity downgrade guard, Billing Portal,
//! and HMAC-SHA256 verified idempotent Stripe webhooks.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use chrono::Utc;
use http_body_util::BodyExt;
use meowacc::api::build_router;
use meowacc::core::StudioService;
use meowacc::infrastructure::{
    D1Ledger, LocalRateLimitCoordinator, MockReleaseClient, R2ObjectStore,
};
use meowacc::plumbing::hmac_sha256;
use serde_json::{json, Value};
use tower::ServiceExt;

fn build_test_app() -> axum::Router {
    let ledger = Arc::new(D1Ledger::new());
    let storage = Arc::new(R2ObjectStore::new());
    let upstream = Arc::new(MockReleaseClient::with_manifest(json!({})));
    let rate = Arc::new(LocalRateLimitCoordinator::new(
        std::time::Duration::from_secs(60),
        500,
    ));
    let svc = StudioService::new(ledger, storage, upstream, rate);
    build_router(svc)
}

async fn send_json(
    app: &axum::Router,
    method: Method,
    uri: &str,
    bearer: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(tok) = bearer {
        builder = builder.header("authorization", format!("Bearer {tok}"));
    }
    let req = match body {
        Some(v) => builder
            .header("content-type", "application/json")
            .body(Body::from(v.to_string()))
            .unwrap(),
        None => builder.body(Body::empty()).unwrap(),
    };
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let json = serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({}));
    (status, json)
}

#[tokio::test]
async fn pricing_catalog_checkout_promo_sync_and_seat_downgrade_guard() {
    let app = build_test_app();

    // 1. Public pricing catalog matches canonical 1 / 15 / 250 seat & native permissions contract
    let (status, catalog) = send_json(&app, Method::GET, "/api/billing/plans", None, None).await;
    assert_eq!(status, StatusCode::OK);
    let plans = catalog["plans"].as_array().unwrap();
    assert_eq!(plans.len(), 3);
    assert_eq!(plans[0]["tier"], "solo");
    assert_eq!(plans[0]["monthly_price_cents"], 0);
    assert_eq!(plans[0]["native_permissions"]["seat_limit"], 1);
    assert_eq!(plans[1]["tier"], "studio");
    assert_eq!(plans[1]["monthly_price_cents"], 4900);
    assert_eq!(plans[1]["annual_monthly_price_cents"], 3900);
    assert_eq!(plans[1]["native_permissions"]["seat_limit"], 15);
    assert_eq!(plans[2]["tier"], "enterprise");
    assert_eq!(plans[2]["monthly_price_cents"], 29900);
    assert_eq!(plans[2]["native_permissions"]["seat_limit"], 250);

    // 2. Sign up on Solo Maker ($0)
    let (status, signup) = send_json(
        &app,
        Method::POST,
        "/api/auth/signup",
        None,
        Some(json!({
            "email": "founder@northstar.dev",
            "display_name": "Ada Founder",
            "password": "StrongPassword#2026",
            "workspace_name": "Northstar Lab",
            "tier": "solo"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let bearer = signup["bearer_token"].as_str().unwrap().to_string();
    let org_id = signup["account"]["active_org_id"]
        .as_str()
        .unwrap()
        .to_string();

    // 3. Reject open-redirect attempts in checkout URLs
    let (status, _) = send_json(
        &app,
        Method::POST,
        "/api/billing/subscribe",
        Some(&bearer),
        Some(json!({
            "plan": "studio",
            "interval": "annual",
            "success_url": "https://evil.example/phish"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // 4. Start Studio Annual checkout with STUDIO20 (20% off $468.00 = $374.40)
    let (status, sub) = send_json(
        &app,
        Method::POST,
        "/api/billing/subscribe",
        Some(&bearer),
        Some(json!({
            "plan": "studio",
            "interval": "annual",
            "promo_code": "STUDIO20"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(sub["activated"], false);
    assert_eq!(sub["requires_checkout"], true);
    assert_eq!(sub["amount_cents"], 37440);
    let session_id = sub["session_id"].as_str().unwrap().to_string();
    assert!(sub["checkout_url"]
        .as_str()
        .unwrap()
        .starts_with("/checkout?session_id="));

    // 5. Inspect checkout session & sync completion -> upgrades org + emits invoice
    let (status, chk) = send_json(
        &app,
        Method::GET,
        &format!("/api/billing/checkout-session/{session_id}"),
        Some(&bearer),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(chk["discount_cents"], 9360);
    assert_eq!(chk["final_amount_cents"], 37440);

    let (status, synced) = send_json(
        &app,
        Method::POST,
        "/api/billing/checkout-session/sync",
        Some(&bearer),
        Some(json!({ "session_id": session_id })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(synced["billing"]["plan_tier"], "studio");
    assert_eq!(synced["billing"]["subscription_status"], "active");
    assert_eq!(synced["seat_limit"], 15);
    assert_eq!(synced["native_permissions"]["agent_swarm_enabled"], true);
    assert_eq!(synced["invoices"].as_array().unwrap().len(), 1);
    assert_eq!(synced["invoices"][0]["amount_paid_cents"], 37440);

    // 6. In-place upgrade to Enterprise + schedule/resume cancel via portal
    let (status, ent) = send_json(
        &app,
        Method::POST,
        "/api/billing/subscription/change",
        Some(&bearer),
        Some(json!({
            "plan": "enterprise",
            "interval": "monthly"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ent["billing"]["plan_tier"], "enterprise");
    assert_eq!(ent["seat_limit"], 250);
    assert_eq!(ent["native_permissions"]["critical_review_enabled"], true);

    let (status, portal_cancel) = send_json(
        &app,
        Method::POST,
        "/api/billing/portal-session",
        Some(&bearer),
        Some(json!({ "flow": "subscription_cancel" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        portal_cancel["summary"]["billing"]["cancel_at_period_end"],
        true
    );

    // 7. Provision a 2nd seat -> attempting downgrade to Solo (1 seat) must fail with 409 Conflict
    let (status, _) = send_json(
        &app,
        Method::POST,
        &format!("/api/orgs/{org_id}/seats"),
        Some(&bearer),
        Some(json!({
            "display_handle": "grace-eng",
            "department": "Core",
            "role": "engineer"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, _) = send_json(
        &app,
        Method::POST,
        "/api/billing/subscribe",
        Some(&bearer),
        Some(json!({ "plan": "solo", "interval": "monthly" })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn stripe_webhook_verifies_hmac_and_deduplicates_replays() {
    std::env::set_var("MEOWACC_STRIPE_WEBHOOK_SECRET", "whsec_test_acceptance_key");
    let app = build_test_app();

    // Create a Solo org
    let (status, signup) = send_json(
        &app,
        Method::POST,
        "/api/auth/signup",
        None,
        Some(json!({
            "email": "webhook@northstar.dev",
            "display_name": "Webhook Tester",
            "password": "StrongPassword#2026",
            "tier": "solo"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let bearer = signup["bearer_token"].as_str().unwrap().to_string();
    let org_id = signup["account"]["active_org_id"]
        .as_str()
        .unwrap()
        .to_string();

    let payload = json!({
        "id": "evt_test_upgrade_001",
        "type": "checkout.session.completed",
        "livemode": false,
        "created": Utc::now().timestamp(),
        "data": {
            "object": {
                "id": "cs_live_test_1",
                "customer": "cus_live_999",
                "subscription": "sub_live_999",
                "metadata": {
                    "org_id": org_id,
                    "tier": "studio",
                    "interval": "annual"
                }
            }
        }
    })
    .to_string();

    // Missing/bad signature rejected with 401
    let bad_req = Request::builder()
        .method(Method::POST)
        .uri("/api/billing/webhooks/stripe")
        .header("stripe-signature", "t=123,v1=0000")
        .body(Body::from(payload.clone()))
        .unwrap();
    let bad_resp = app.clone().oneshot(bad_req).await.unwrap();
    assert_eq!(bad_resp.status(), StatusCode::UNAUTHORIZED);

    // Valid HMAC-SHA256 Stripe-Signature upgrades org to Studio
    let ts = Utc::now().timestamp();
    let mut signed = format!("{ts}.").into_bytes();
    signed.extend_from_slice(payload.as_bytes());
    let sig = hex::encode(hmac_sha256(b"whsec_test_acceptance_key", &signed));
    let header_val = format!("t={ts},v1={sig}");

    let req1 = Request::builder()
        .method(Method::POST)
        .uri("/api/billing/webhooks/stripe")
        .header("stripe-signature", &header_val)
        .body(Body::from(payload.clone()))
        .unwrap();
    let resp1 = app.clone().oneshot(req1).await.unwrap();
    assert_eq!(resp1.status(), StatusCode::OK);
    let body1: Value =
        serde_json::from_slice(&resp1.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(body1["received"], true);
    assert_eq!(body1["duplicate"], false);

    // Replay returns duplicate=true idempotently
    let req2 = Request::builder()
        .method(Method::POST)
        .uri("/api/billing/webhooks/stripe")
        .header("stripe-signature", &header_val)
        .body(Body::from(payload))
        .unwrap();
    let resp2 = app.clone().oneshot(req2).await.unwrap();
    assert_eq!(resp2.status(), StatusCode::OK);
    let body2: Value =
        serde_json::from_slice(&resp2.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(body2["duplicate"], true);

    // Org billing summary reflects webhook upgrade
    let (status, summary) = send_json(
        &app,
        Method::GET,
        "/api/billing/summary",
        Some(&bearer),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(summary["billing"]["plan_tier"], "studio");
    assert_eq!(summary["billing"]["billing_interval"], "annual");
    assert_eq!(summary["seat_limit"], 15);
}

#[tokio::test]
async fn staged_tier_onboarding_fail_closed_gate_and_workspace_completion() {
    let app = build_test_app();

    // 1. Stage 1 signup with defer_tier_activation=true MUST NOT grant unpaid Enterprise upfront
    let (status, signup) = send_json(
        &app,
        Method::POST,
        "/api/auth/signup",
        None,
        Some(json!({
            "email": "onboard@studio.dev",
            "display_name": "Maya Founder",
            "password": "StrongPassword#2026",
            "workspace_name": "Initial Draft",
            "tier": "enterprise",
            "defer_tier_activation": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(signup["tier_subscribed"], false);
    assert_eq!(signup["subscription_status"], "unsubscribed");
    assert_eq!(signup["onboarding_stage"], "plan");
    assert_eq!(signup["active_org"]["tier"], "solo");
    let bearer = signup["bearer_token"].as_str().unwrap().to_string();

    // 2. Stage 3 workspace completion MUST fail closed with 403 subscription_required until Stage 2 completes
    let (status, blocked) = send_json(
        &app,
        Method::POST,
        "/api/onboarding/complete",
        Some(&bearer),
        Some(json!({
            "workspace_name": "Should Not Unlock Yet",
            "cost_center_code": "GL-6420-ENG",
            "monthly_budget_usd": 2500.0
        })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(blocked["message"]
        .as_str()
        .or_else(|| blocked["error"].as_str())
        .unwrap_or("")
        .contains("subscription_required"));

    // 3. Stage 2: Subscribe to Small Studio via Checkout + Sync -> advances stage to "workspace"
    let (status, sub) = send_json(
        &app,
        Method::POST,
        "/api/billing/subscribe",
        Some(&bearer),
        Some(json!({
            "plan": "studio",
            "interval": "annual",
            "promo_code": "MEOWFOUNDER",
            "success_url": "/onboarding/plan?checkout=success&session_id={CHECKOUT_SESSION_ID}",
            "cancel_url": "/onboarding/plan?checkout=canceled"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let session_id = sub["session_id"].as_str().unwrap().to_string();

    let (status, _) = send_json(
        &app,
        Method::POST,
        "/api/billing/checkout-session/sync",
        Some(&bearer),
        Some(json!({ "session_id": session_id })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, onb_mid) = send_json(
        &app,
        Method::GET,
        "/api/onboarding/status",
        Some(&bearer),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(onb_mid["stage"], "workspace");
    assert_eq!(onb_mid["tier_subscribed"], true);
    assert_eq!(onb_mid["plan_tier"], "studio");
    assert_eq!(onb_mid["seat_limit"], 15);

    // 4. Stage 3: Complete onboarding with archetype, GL, budget & initial teammate seat -> "complete"
    let (status, done) = send_json(
        &app,
        Method::POST,
        "/api/onboarding/complete",
        Some(&bearer),
        Some(json!({
            "workspace_name": "Maya AI Product Studio",
            "archetype": "product_studio",
            "cost_center_code": "gl-6420-eng",
            "monthly_budget_usd": 3000.0,
            "initial_teammate_handle": "linus-lead",
            "initial_teammate_role": "lead",
            "initial_teammate_department": "Core Product"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(done["stage"], "complete");
    assert_eq!(done["onboarding_completed"], true);
    assert_eq!(done["org_name"], "Maya AI Product Studio");
    assert_eq!(done["cost_center_code"], "GL-6420-ENG");
    assert_eq!(done["seats_used"], 2);
    assert_eq!(done["archetype"], "product_studio");
}
