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

    // 1. Public pricing catalog matches canonical 4-tier (Classic / Native / Studio / Enterprise) contract
    let (status, catalog) = send_json(&app, Method::GET, "/api/billing/plans", None, None).await;
    assert_eq!(status, StatusCode::OK);
    let plans = catalog["plans"].as_array().unwrap();
    assert_eq!(plans.len(), 4);
    assert_eq!(plans[0]["tier"], "solo");
    assert_eq!(plans[0]["monthly_price_cents"], 0);
    assert_eq!(plans[0]["native_permissions"]["seat_limit"], 1);
    assert_eq!(plans[1]["tier"], "native");
    assert_eq!(plans[1]["monthly_price_cents"], 1000);
    assert_eq!(plans[1]["annual_monthly_price_cents"], 800);
    assert_eq!(plans[1]["annual_total_cents"], 9600);
    assert_eq!(plans[1]["native_permissions"]["seat_limit"], 1);
    assert_eq!(
        plans[1]["native_permissions"]["max_concurrent_workspaces"],
        4
    );
    assert_eq!(plans[2]["tier"], "studio");
    assert_eq!(plans[2]["monthly_price_cents"], 4900);
    assert_eq!(plans[2]["annual_monthly_price_cents"], 3900);
    assert_eq!(plans[2]["native_permissions"]["seat_limit"], 15);
    assert_eq!(plans[3]["tier"], "enterprise");
    assert_eq!(plans[3]["monthly_price_cents"], 29900);
    assert_eq!(plans[3]["native_permissions"]["seat_limit"], 250);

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

static WEBHOOK_ENV_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[tokio::test]
async fn stripe_webhook_verifies_hmac_and_deduplicates_replays() {
    let _guard = WEBHOOK_ENV_LOCK.lock().await;
    let prev_primary = std::env::var("STRIPE_WEBHOOK_SECRET").ok();
    let prev_alias = std::env::var("MEOWACC_STRIPE_WEBHOOK_SECRET").ok();
    std::env::remove_var("STRIPE_WEBHOOK_SECRET");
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

    match prev_primary {
        Some(v) => std::env::set_var("STRIPE_WEBHOOK_SECRET", v),
        None => std::env::remove_var("STRIPE_WEBHOOK_SECRET"),
    }
    match prev_alias {
        Some(v) => std::env::set_var("MEOWACC_STRIPE_WEBHOOK_SECRET", v),
        None => std::env::remove_var("MEOWACC_STRIPE_WEBHOOK_SECRET"),
    }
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

#[tokio::test]
async fn stripe_webhooks_enforce_monotonic_ordering_secondary_sub_isolation_and_sync_routes() {
    let _guard = WEBHOOK_ENV_LOCK.lock().await;
    let secret = "whsec_meowacc_galxai_strategy_test";
    let prev_wh = std::env::var("STRIPE_WEBHOOK_SECRET").ok();
    std::env::set_var("STRIPE_WEBHOOK_SECRET", secret);

    let app = build_test_app();
    let (status, signup) = send_json(
        &app,
        Method::POST,
        "/api/auth/signup",
        None,
        Some(json!({
            "email": "ops@galx-parity.dev",
            "display_name": "Parity Ops",
            "password": "StrongPassword#2026",
            "workspace_name": "Parity Studio",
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

    let sign_and_send = |app: &axum::Router, payload: Value| {
        let app = app.clone();
        async move {
            let body = serde_json::to_vec(&payload).unwrap();
            let ts = Utc::now().timestamp();
            let mut signed = format!("{ts}.").into_bytes();
            signed.extend_from_slice(&body);
            let sig = hex::encode(hmac_sha256(secret.as_bytes(), &signed));
            let req = Request::builder()
                .method(Method::POST)
                .uri("/api/billing/webhooks/stripe")
                .header("content-type", "application/json")
                .header("stripe-signature", format!("t={ts},v1={sig}"))
                .body(Body::from(body))
                .unwrap();
            let resp = app.oneshot(req).await.unwrap();
            let st = resp.status();
            let bytes = resp.into_body().collect().await.unwrap().to_bytes();
            let val: Value = serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({}));
            (st, val)
        }
    };

    // 1. Async checkout session with payment_status="unpaid" stays incomplete (no premature upgrade!)
    let (st, _) = sign_and_send(
        &app,
        json!({
            "id": "evt_async_unpaid_1",
            "type": "checkout.session.completed",
            "created": 1_750_000_100,
            "livemode": false,
            "data": {
                "object": {
                    "id": "cs_test_async_1",
                    "mode": "subscription",
                    "payment_status": "unpaid",
                    "customer": "cus_parity_1",
                    "subscription": "sub_active_new",
                    "metadata": { "org_id": org_id, "plan_tier": "studio", "billing_interval": "annual" }
                }
            }
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (_, sum) = send_json(
        &app,
        Method::GET,
        "/api/billing/summary",
        Some(&bearer),
        None,
    )
    .await;
    assert_eq!(sum["billing"]["subscription_status"], "incomplete");
    assert_eq!(sum["billing"]["plan_tier"], "solo");

    // 2. async_payment_succeeded activates Small Studio
    let (st, _) = sign_and_send(
        &app,
        json!({
            "id": "evt_async_paid_2",
            "type": "checkout.session.async_payment_succeeded",
            "created": 1_750_000_200,
            "livemode": false,
            "data": {
                "object": {
                    "id": "cs_test_async_1",
                    "mode": "subscription",
                    "payment_status": "paid",
                    "customer": "cus_parity_1",
                    "subscription": "sub_active_new",
                    "metadata": { "org_id": org_id, "plan_tier": "studio", "billing_interval": "annual" }
                }
            }
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (_, sum) = send_json(
        &app,
        Method::GET,
        "/api/billing/summary",
        Some(&bearer),
        None,
    )
    .await;
    assert_eq!(sum["billing"]["subscription_status"], "active");
    assert_eq!(sum["billing"]["plan_tier"], "studio");
    assert_eq!(sum["seat_limit"], 15);

    // 3. Stale/secondary subscription.deleted for a DIFFERENT old subscription MUST NOT cancel active sub!
    let (st, _) = sign_and_send(
        &app,
        json!({
            "id": "evt_stale_del_3",
            "type": "customer.subscription.deleted",
            "created": 1_750_000_300,
            "livemode": false,
            "data": {
                "object": {
                    "id": "sub_old_secondary",
                    "customer": "cus_parity_1",
                    "status": "canceled",
                    "metadata": { "org_id": org_id }
                }
            }
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (_, sum) = send_json(
        &app,
        Method::GET,
        "/api/billing/summary",
        Some(&bearer),
        None,
    )
    .await;
    assert_eq!(sum["billing"]["subscription_status"], "active");
    assert_eq!(sum["billing"]["plan_tier"], "studio");

    // 4. Out-of-order older subscription.updated (created < 1_750_000_200) MUST be ignored
    let (st, _) = sign_and_send(
        &app,
        json!({
            "id": "evt_out_of_order_4",
            "type": "customer.subscription.updated",
            "created": 1_750_000_050,
            "livemode": false,
            "data": {
                "object": {
                    "id": "sub_active_new",
                    "customer": "cus_parity_1",
                    "status": "unpaid",
                    "metadata": { "org_id": org_id, "plan_tier": "studio" }
                }
            }
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (_, sum) = send_json(
        &app,
        Method::GET,
        "/api/billing/summary",
        Some(&bearer),
        None,
    )
    .await;
    assert_eq!(sum["billing"]["subscription_status"], "active");

    // 5. invoice.payment_failed -> past_due, then invoice.paid (Stripe 2025 parent format) -> active + hosted URL
    let (st, _) = sign_and_send(
        &app,
        json!({
            "id": "evt_inv_fail_5",
            "type": "invoice.payment_failed",
            "created": 1_750_000_400,
            "livemode": false,
            "data": {
                "object": {
                    "id": "in_fail_1",
                    "customer": "cus_parity_1",
                    "subscription": "sub_active_new"
                }
            }
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (_, sum) = send_json(
        &app,
        Method::GET,
        "/api/billing/summary",
        Some(&bearer),
        None,
    )
    .await;
    assert_eq!(sum["billing"]["subscription_status"], "past_due");

    let (st, _) = sign_and_send(
        &app,
        json!({
            "id": "evt_inv_paid_6",
            "type": "invoice.paid",
            "created": 1_750_000_500,
            "livemode": false,
            "data": {
                "object": {
                    "id": "in_paid_2025",
                    "customer": "cus_parity_1",
                    "parent": { "subscription_details": { "subscription": "sub_active_new" } },
                    "amount_due": 46800,
                    "amount_paid": 46800,
                    "currency": "usd",
                    "hosted_invoice_url": "https://invoice.stripe.com/i/acct_test/in_paid_2025"
                }
            }
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (_, sum) = send_json(
        &app,
        Method::GET,
        "/api/billing/summary",
        Some(&bearer),
        None,
    )
    .await;
    assert_eq!(sum["billing"]["subscription_status"], "active");
    assert_eq!(
        sum["invoices"][0]["hosted_invoice_url"],
        "https://invoice.stripe.com/i/acct_test/in_paid_2025"
    );

    // 6. Verify /api/billing/sync, /api/billing/stripe/status, and /api/billing/webhooks/events
    let (st, sync_res) =
        send_json(&app, Method::POST, "/api/billing/sync", Some(&bearer), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(sync_res["billing"]["plan_tier"], "studio");

    let (st, status_res) = send_json(
        &app,
        Method::GET,
        "/api/billing/stripe/status",
        Some(&bearer),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(status_res["org_billing"]["plan_tier"], "studio");

    let (st, ev_res) = send_json(
        &app,
        Method::GET,
        "/api/billing/webhooks/events",
        Some(&bearer),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(ev_res["events"].as_array().unwrap().len() >= 6);

    match prev_wh {
        Some(v) => std::env::set_var("STRIPE_WEBHOOK_SECRET", v),
        None => std::env::remove_var("STRIPE_WEBHOOK_SECRET"),
    }
}

#[tokio::test]
async fn solo_finops_is_optional_never_blocks_onboarding_and_toggles_cleanly() {
    let app = build_test_app();

    // 1. Solo signup with defer_tier_activation=true defaults dashboard to "insights" & finops_enabled=false
    let (status, signup) = send_json(
        &app,
        Method::POST,
        "/api/auth/signup",
        None,
        Some(json!({
            "email": "indie@solo.dev",
            "display_name": "Indie Builder",
            "password": "StrongPassword#2026",
            "tier": "solo",
            "defer_tier_activation": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(
        signup["account"]["settings"]["default_dashboard"],
        "insights"
    );
    assert_eq!(signup["active_org"]["finops_enabled"], false);
    assert_eq!(signup["active_org"]["monthly_budget_usd"], 0.0);
    let bearer = signup["bearer_token"].as_str().unwrap().to_string();
    let org_id = signup["active_org"]["org_id"].as_str().unwrap().to_string();

    // 2. 1-click Solo activation with skip_finops=true finishes onboarding immediately without FinOps friction
    let (status, sub) = send_json(
        &app,
        Method::POST,
        "/api/billing/subscribe",
        Some(&bearer),
        Some(json!({
            "plan": "solo",
            "interval": "annual",
            "skip_finops": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(sub["activated"], true);
    assert_eq!(sub["requires_checkout"], false);

    let (status, onb) = send_json(
        &app,
        Method::GET,
        "/api/onboarding/status",
        Some(&bearer),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(onb["stage"], "complete");
    assert_eq!(onb["onboarding_completed"], true);
    assert_eq!(onb["finops_enabled"], false);
    assert_eq!(onb["monthly_budget_usd"], 0.0);
    assert_eq!(onb["cost_center_code"], "PERSONAL");

    // 3. Quarterly statement for Solo with FinOps off must NOT emit false idle-owner or budget-overrun guardrails
    let (status, stmt) = send_json(
        &app,
        Method::GET,
        &format!("/api/orgs/{org_id}/statement?period=Q4&year=2026"),
        Some(&bearer),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(stmt["finops_enabled"], false);
    let guardrails = stmt["guardrails"].as_array().unwrap();
    assert!(
        !guardrails
            .iter()
            .any(|g| g["kind"] == "idle_seat_reclamation" || g["kind"] == "budget_overrun_risk"),
        "Solo owner must not receive false idle-seat or budget-overrun alerts: {guardrails:?}"
    );

    // 4. Solo user can opt into Personal FinOps later, and turn it back off cleanly
    let (status, opt_in) = send_json(
        &app,
        Method::PATCH,
        &format!("/api/orgs/{org_id}"),
        Some(&bearer),
        Some(json!({
            "finops_enabled": true,
            "monthly_budget_usd": 200.0,
            "cost_center_code": "GL-6420-SOLO"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(opt_in["org"]["finops_enabled"], true);
    assert_eq!(opt_in["org"]["monthly_budget_usd"], 200.0);
    assert_eq!(opt_in["org"]["cost_center_code"], "GL-6420-SOLO");

    let (status, opt_out) = send_json(
        &app,
        Method::PATCH,
        &format!("/api/orgs/{org_id}"),
        Some(&bearer),
        Some(json!({ "finops_enabled": false })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(opt_out["org"]["finops_enabled"], false);
    assert_eq!(opt_out["org"]["monthly_budget_usd"], 0.0);

    // 5. Stage 3 complete_org_onboarding accepts monthly_budget_usd=0.0 and skip_finops=true for Solo
    let (status, s2) = send_json(
        &app,
        Method::POST,
        "/api/auth/signup",
        None,
        Some(json!({
            "email": "indie2@solo.dev",
            "display_name": "Indie Two",
            "password": "StrongPassword#2026",
            "tier": "solo",
            "defer_tier_activation": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let bearer2 = s2["bearer_token"].as_str().unwrap().to_string();

    let (status, _) = send_json(
        &app,
        Method::POST,
        "/api/billing/subscribe",
        Some(&bearer2),
        Some(json!({ "plan": "solo", "skip_finops": false })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, done2) = send_json(
        &app,
        Method::POST,
        "/api/onboarding/complete",
        Some(&bearer2),
        Some(json!({
            "workspace_name": "Indie Two Desk",
            "monthly_budget_usd": 0.0,
            "skip_finops": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(done2["stage"], "complete");
    assert_eq!(done2["finops_enabled"], false);
    assert_eq!(done2["monthly_budget_usd"], 0.0);

    // 6. Account settings accepts default_dashboard="insights"
    let (status, set_res) = send_json(
        &app,
        Method::PATCH,
        "/api/auth/settings",
        Some(&bearer),
        Some(json!({ "default_dashboard": "insights" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(set_res["default_dashboard"], "insights");
}

#[tokio::test]
async fn native_tier_promo_checkout_device_entitlement_and_canceled_clamping() {
    struct EnvRestoreGuard {
        key: &'static str,
        prev: Option<String>,
    }
    impl EnvRestoreGuard {
        fn set(key: &'static str, val: &str) -> Self {
            let prev = std::env::var(key).ok();
            std::env::set_var(key, val);
            Self { key, prev }
        }
    }
    impl Drop for EnvRestoreGuard {
        fn drop(&mut self) {
            match &self.prev {
                Some(v) => std::env::set_var(self.key, v),
                None => std::env::remove_var(self.key),
            }
        }
    }

    let _guard = WEBHOOK_ENV_LOCK.lock().await;
    let secret = "whsec_meowacc_native_sync_pass4";
    let _wh_guard = EnvRestoreGuard::set("STRIPE_WEBHOOK_SECRET", secret);

    let app = build_test_app();

    // 1. Sign up on Classic ($0) and upgrade to Native ($8/mo annual = $96/yr) with NATIVE20 (20% off = $76.80)
    let (status, signup) = send_json(
        &app,
        Method::POST,
        "/api/auth/signup",
        None,
        Some(json!({
            "email": "craft@native.dev",
            "display_name": "Craft Maker",
            "password": "StrongPassword#2026",
            "workspace_name": "Craft Cockpit",
            "tier": "solo"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let web_bearer = signup["bearer_token"].as_str().unwrap().to_string();
    let org_id = signup["active_org"]["org_id"].as_str().unwrap().to_string();

    let (status, sub) = send_json(
        &app,
        Method::POST,
        "/api/billing/subscribe",
        Some(&web_bearer),
        Some(json!({
            "plan": "native",
            "interval": "annual",
            "promo_code": "NATIVE20"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(sub["amount_cents"], 7680);
    let session_id = sub["session_id"].as_str().unwrap().to_string();

    let (status, synced) = send_json(
        &app,
        Method::POST,
        "/api/billing/checkout-session/sync",
        Some(&web_bearer),
        Some(json!({ "session_id": session_id })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(synced["billing"]["plan_tier"], "native");
    assert_eq!(synced["billing"]["subscription_status"], "active");
    assert_eq!(synced["native_permissions"]["max_concurrent_workspaces"], 4);
    assert_eq!(synced["native_permissions"]["agent_swarm_enabled"], true);

    // 2. Enroll native Mac device -> DeviceBindingManifest carries authoritative Native subscription fields
    let (status, enrolled) = send_json(
        &app,
        Method::POST,
        "/api/auth/client-enroll",
        None,
        Some(json!({
            "mode": "login",
            "email": "craft@native.dev",
            "password": "StrongPassword#2026",
            "device_label": "MacBook Pro M4",
            "accept_terms": true,
            "accept_privacy": true,
            "accept_telemetry_policy": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(enrolled["plan_tier"], "native");
    assert_eq!(enrolled["subscription_status"], "active");
    assert_eq!(enrolled["billing_interval"], "annual");
    assert_eq!(enrolled["tier_subscribed"], true);
    assert_eq!(enrolled["native_desktop_entitled"], true);
    assert_eq!(
        enrolled["upgrade_url"],
        "https://meowacc.com/account/billing?plan=studio&interval=annual"
    );
    assert_eq!(
        enrolled["native_permissions"]["max_concurrent_workspaces"],
        4
    );
    assert_eq!(enrolled["native_permissions"]["agent_swarm_enabled"], true);
    let device_bearer = enrolled["bearer_token"].as_str().unwrap().to_string();

    // 3. Cancel subscription via signed Stripe webhook -> /api/auth/client-entitlement MUST clamp cleanly to Classic (solo)
    let sub_id = synced["billing"]["stripe_subscription_id"]
        .as_str()
        .unwrap_or("sub_native_cancel_1")
        .to_string();
    let cancel_payload = json!({
        "id": "evt_native_cancel_pass4",
        "type": "customer.subscription.deleted",
        "created": Utc::now().timestamp() + 10,
        "livemode": false,
        "data": {
            "object": {
                "id": sub_id,
                "customer": synced["billing"]["stripe_customer_id"].as_str().unwrap_or("cus_native_1"),
                "status": "canceled",
                "metadata": { "org_id": org_id }
            }
        }
    });
    let cancel_bytes = serde_json::to_vec(&cancel_payload).unwrap();
    let ts = Utc::now().timestamp();
    let mut signed = format!("{ts}.").into_bytes();
    signed.extend_from_slice(&cancel_bytes);
    let sig = hex::encode(hmac_sha256(secret.as_bytes(), &signed));
    let wh_req = Request::builder()
        .method(Method::POST)
        .uri("/api/billing/webhooks/stripe")
        .header("content-type", "application/json")
        .header("stripe-signature", format!("t={ts},v1={sig}"))
        .body(Body::from(cancel_bytes))
        .unwrap();
    let wh_resp = app.clone().oneshot(wh_req).await.unwrap();
    assert_eq!(wh_resp.status(), StatusCode::OK);

    let (status, ent) = send_json(
        &app,
        Method::GET,
        "/api/auth/client-entitlement",
        Some(&device_bearer),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ent["plan_tier"], "solo");
    assert_eq!(ent["subscription_status"], "canceled");
    assert_eq!(ent["native_desktop_entitled"], false);
    assert_eq!(ent["native_permissions"]["max_concurrent_workspaces"], 2);
    assert_eq!(ent["native_permissions"]["agent_swarm_enabled"], false);
    assert_eq!(
        ent["upgrade_url"],
        "https://meowacc.com/account/billing?plan=native&interval=annual"
    );

    // 3b. Zero lock-in: re-enrolling a new Mac on the canceled org MUST succeed clamped to Classic ($0), NOT 403 lockout
    let (status, relogin) = send_json(
        &app,
        Method::POST,
        "/api/auth/client-enroll",
        None,
        Some(json!({
            "mode": "login",
            "email": "craft@native.dev",
            "password": "StrongPassword#2026",
            "device_label": "Mac Mini Replacement",
            "accept_terms": true,
            "accept_privacy": true,
            "accept_telemetry_policy": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(relogin["plan_tier"], "solo");
    assert_eq!(relogin["subscription_status"], "canceled");
    assert_eq!(relogin["native_desktop_entitled"], false);
    assert_eq!(
        relogin["native_permissions"]["max_concurrent_workspaces"],
        2
    );
    assert_eq!(relogin["native_permissions"]["agent_swarm_enabled"], false);
    assert_eq!(
        relogin["upgrade_url"],
        "https://meowacc.com/account/billing?plan=native&interval=annual"
    );

    // 4. Fail-closed defense: under strict Stripe mode, client-enroll(mode="signup", tier="native") MUST NOT mint an unpaid active Native org
    let _strict_guard = EnvRestoreGuard::set("MEOWACC_STRICT_STRIPE_BILLING", "1");
    let (status, blocked) = send_json(
        &app,
        Method::POST,
        "/api/auth/client-enroll",
        None,
        Some(json!({
            "mode": "signup",
            "email": "bypass-attempt@native.dev",
            "password": "StrongPassword#2026",
            "display_name": "Bypass Attempt",
            "workspace_name": "Unpaid Native",
            "tier": "native",
            "device_label": "MacBook Pro",
            "accept_terms": true,
            "accept_privacy": true,
            "accept_telemetry_policy": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let err_text = blocked.to_string();
    assert!(
        err_text.contains("active_tier_required"),
        "expected active_tier_required in 403 body, got: {err_text}"
    );

    // 5. Canonical serde aliases: "classic" / "free" -> Solo and "pro" / "cockpit" -> Native
    assert_eq!(
        serde_json::from_str::<meowacc::domain::AccountTier>("\"classic\"").unwrap(),
        meowacc::domain::AccountTier::Solo
    );
    assert_eq!(
        serde_json::from_str::<meowacc::domain::AccountTier>("\"pro\"").unwrap(),
        meowacc::domain::AccountTier::Native
    );
    assert_eq!(
        serde_json::from_str::<meowacc::domain::AccountTier>("\"cockpit\"").unwrap(),
        meowacc::domain::AccountTier::Native
    );
}
