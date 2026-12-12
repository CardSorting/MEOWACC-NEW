// [LAYER: UI]
//! HTTP routes for MEOW/ACC pricing catalog, subscription checkout, post-redirect sync,
//! in-place plan switching, Billing Portal, invoices, and HMAC-verified Stripe webhooks.

use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::{header, HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;

use crate::core::StudioService;
use crate::domain::{
    billing_plan_for_tier, parse_plan_code_or_tier, AccountTier, BillingInterval,
    ChangeSubscriptionPlanRequest, CompleteOnboardingRequest, CreatePortalSessionRequest,
    StudioError, SubscribePlanRequest, SyncCheckoutSessionRequest,
};
use crate::plumbing::constant_time_eq;
use crate::ui::auth_api::extract_auth_principal;
use crate::ui::http_helpers::map_error;

const MAX_STRIPE_WEBHOOK_BYTES: usize = 256 * 1024;

#[derive(Debug, Default, Deserialize)]
struct StripeStatusQuery {
    #[serde(default)]
    probe: Option<String>,
}

fn is_internal_operator(headers: &HeaderMap) -> bool {
    let expected = std::env::var("MEOWACC_INTERNAL_SECRET").unwrap_or_default();
    let expected = expected.trim();
    if expected.is_empty() {
        return false;
    }
    let provided = headers
        .get("x-meowacc-internal-secret")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .unwrap_or_default();
    !provided.is_empty() && constant_time_eq(provided.as_bytes(), expected.as_bytes())
}

pub fn billing_router() -> Router<StudioService> {
    Router::new()
        .route("/api/billing/plans", get(get_billing_plans_handler))
        .route("/api/billing/summary", get(get_billing_summary_handler))
        .route("/api/billing/invoices", get(list_billing_invoices_handler))
        .route("/api/billing/subscribe", post(subscribe_plan_handler))
        .route(
            "/api/billing/checkout-session",
            post(create_checkout_session_handler),
        )
        .route(
            "/api/billing/checkout-session/:session_id",
            get(get_checkout_session_handler),
        )
        .route(
            "/api/billing/checkout-session/sync",
            post(sync_checkout_session_handler),
        )
        .route(
            "/api/billing/subscription/change",
            post(change_subscription_plan_handler),
        )
        .route("/api/billing/sync", post(sync_live_subscription_handler))
        .route(
            "/api/billing/portal-session",
            post(create_portal_session_handler),
        )
        .route("/api/billing/stripe/status", get(get_stripe_status_handler))
        .route(
            "/api/billing/webhooks/events",
            get(list_webhook_events_handler),
        )
        .route("/api/billing/webhooks/stripe", post(stripe_webhook_handler))
        .route("/api/onboarding/status", get(get_onboarding_status_handler))
        .route(
            "/api/onboarding/complete",
            post(complete_onboarding_handler),
        )
}

fn derive_base_origin(headers: &HeaderMap) -> String {
    if let Ok(origin) = std::env::var("MEOWACC_PUBLIC_ORIGIN") {
        let trimmed = origin.trim().trim_end_matches('/');
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    let host = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("127.0.0.1:8080");
    let scheme = if host.starts_with("127.0.0.1") || host.starts_with("localhost") {
        "http"
    } else {
        "https"
    };
    format!("{scheme}://{host}")
}

/// Validates redirect URLs strictly (same-origin relative path or matching host/allowlisted origin),
/// porting GALXAI's open-redirect defense.
fn resolve_safe_redirect_url(
    headers: &HeaderMap,
    requested: Option<&str>,
    default_path: &str,
) -> Result<String, StudioError> {
    let base = derive_base_origin(headers);
    let Some(raw) = requested.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(format!("{base}{default_path}"));
    };
    if raw.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(StudioError::BadRequest(
            "redirect URL must not contain whitespace or control characters".to_string(),
        ));
    }
    if raw.starts_with('/') && !raw.starts_with("//") && !raw.starts_with("/\\") {
        return Ok(format!("{base}{raw}"));
    }
    if raw.starts_with(&format!("{base}/")) || raw == base {
        return Ok(raw.to_string());
    }
    if (raw.starts_with("http://127.0.0.1:") || raw.starts_with("http://localhost:"))
        && (base.starts_with("http://127.0.0.1") || base.starts_with("http://localhost"))
    {
        return Ok(raw.to_string());
    }
    if let Ok(raw_list) = std::env::var("MEOWACC_ALLOWED_REDIRECT_ORIGINS") {
        for allowed in raw_list.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let clean = allowed.trim_end_matches('/');
            if raw == clean || raw.starts_with(&format!("{clean}/")) {
                return Ok(raw.to_string());
            }
        }
    }
    Err(StudioError::BadRequest(
        "redirect URL must be a same-origin path or allowlisted origin".to_string(),
    ))
}

fn require_billing_write(principal: &crate::domain::AuthPrincipal) -> Result<(), StudioError> {
    if principal
        .permissions
        .iter()
        .any(|p| p == "billing:write" || p == "ops:write")
    {
        return Ok(());
    }
    Err(StudioError::Forbidden(
        "billing:write or ops:write permission required to modify subscription billing".to_string(),
    ))
}

async fn get_billing_plans_handler(State(service): State<StudioService>) -> Response {
    let catalog = service.billing_plans_catalog();
    (
        StatusCode::OK,
        [(header::CACHE_CONTROL, "public, max-age=120")],
        Json(catalog),
    )
        .into_response()
}

async fn get_billing_summary_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    method: Method,
) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &method) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    match service.get_org_billing_summary(&principal.active_org_id) {
        Ok(summary) => (
            StatusCode::OK,
            [(header::CACHE_CONTROL, "no-store")],
            Json(summary),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn list_billing_invoices_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    method: Method,
) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &method) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    let summary = match service.get_org_billing_summary(&principal.active_org_id) {
        Ok(s) => s,
        Err(e) => return map_error(e),
    };
    let invoices = service
        .sync_customer_invoices_live(
            &principal.active_org_id,
            summary.billing.plan_tier,
            summary.billing.billing_interval,
        )
        .await;
    (
        StatusCode::OK,
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({ "invoices": invoices })),
    )
        .into_response()
}

async fn subscribe_plan_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    method: Method,
    Json(req): Json<SubscribePlanRequest>,
) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &method) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    if let Err(e) = require_billing_write(&principal) {
        return map_error(e);
    }
    let success_url = match resolve_safe_redirect_url(
        &headers,
        req.success_url.as_deref(),
        "/account/billing?checkout=success&session_id={CHECKOUT_SESSION_ID}",
    ) {
        Ok(u) => u,
        Err(e) => return map_error(e),
    };
    let cancel_url = match resolve_safe_redirect_url(
        &headers,
        req.cancel_url.as_deref(),
        "/account/billing?checkout=canceled",
    ) {
        Ok(u) => u,
        Err(e) => return map_error(e),
    };
    match service
        .subscribe_org_plan(&principal, req, success_url, cancel_url)
        .await
    {
        Ok(res) => (
            StatusCode::OK,
            [(header::CACHE_CONTROL, "no-store")],
            Json(res),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn create_checkout_session_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    method: Method,
    Json(req): Json<SubscribePlanRequest>,
) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &method) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    if let Err(e) = require_billing_write(&principal) {
        return map_error(e);
    }
    let Some(target_tier) = parse_plan_code_or_tier(&req.plan) else {
        return map_error(StudioError::BadRequest(format!(
            "unknown plan '{}'",
            req.plan
        )));
    };
    let success_url = match resolve_safe_redirect_url(
        &headers,
        req.success_url.as_deref(),
        "/account/billing?checkout=success&session_id={CHECKOUT_SESSION_ID}",
    ) {
        Ok(u) => u,
        Err(e) => return map_error(e),
    };
    let cancel_url = match resolve_safe_redirect_url(
        &headers,
        req.cancel_url.as_deref(),
        "/account/billing?checkout=canceled",
    ) {
        Ok(u) => u,
        Err(e) => return map_error(e),
    };
    match service
        .create_checkout_session_for_org(
            &principal,
            target_tier,
            req.interval,
            req.promo_code.as_deref(),
            success_url,
            cancel_url,
        )
        .await
    {
        Ok(session) => (
            StatusCode::CREATED,
            [(header::CACHE_CONTROL, "no-store")],
            Json(session),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn get_checkout_session_handler(
    State(service): State<StudioService>,
    Path(session_id): Path<String>,
    headers: HeaderMap,
    method: Method,
) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &method) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    match service.get_checkout_session_for_org(&principal.active_org_id, &session_id) {
        Ok(session) => (
            StatusCode::OK,
            [(header::CACHE_CONTROL, "no-store")],
            Json(session),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn sync_checkout_session_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    method: Method,
    Json(req): Json<SyncCheckoutSessionRequest>,
) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &method) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    if let Err(e) = require_billing_write(&principal) {
        return map_error(e);
    }
    match service
        .sync_checkout_session_for_org(&principal, &req.session_id)
        .await
    {
        Ok(summary) => (
            StatusCode::OK,
            [(header::CACHE_CONTROL, "no-store")],
            Json(summary),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn change_subscription_plan_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    method: Method,
    Json(req): Json<ChangeSubscriptionPlanRequest>,
) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &method) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    if let Err(e) = require_billing_write(&principal) {
        return map_error(e);
    }
    match service.change_org_subscription_plan(&principal, req).await {
        Ok(summary) => (
            StatusCode::OK,
            [(header::CACHE_CONTROL, "no-store")],
            Json(summary),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn sync_live_subscription_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    method: Method,
) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &method) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    if let Err(e) = require_billing_write(&principal) {
        return map_error(e);
    }
    match service.sync_live_subscription_for_org(&principal).await {
        Ok(summary) => (
            StatusCode::OK,
            [(header::CACHE_CONTROL, "no-store")],
            Json(summary),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn get_stripe_status_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    method: Method,
    Query(query): Query<StripeStatusQuery>,
) -> Response {
    let is_operator = is_internal_operator(&headers);
    if !is_operator {
        let principal = match extract_auth_principal(&service, &headers, &method) {
            Ok(p) => p,
            Err(e) => return map_error(e),
        };
        let readiness = service.stripe_readiness_report(false).await.redacted();
        let summary = match service.get_org_billing_summary(&principal.active_org_id) {
            Ok(s) => s,
            Err(e) => return map_error(e),
        };
        return (
            StatusCode::OK,
            [(header::CACHE_CONTROL, "no-store")],
            Json(json!({
                "stripe": readiness,
                "org_billing": {
                    "org_id": summary.org_id,
                    "plan_tier": summary.billing.plan_tier,
                    "billing_interval": summary.billing.billing_interval,
                    "subscription_status": summary.billing.subscription_status,
                    "cancel_at_period_end": summary.billing.cancel_at_period_end,
                    "seats_used": summary.seats_used,
                    "seat_limit": summary.seat_limit,
                }
            })),
        )
            .into_response();
    }

    let probe_live = query
        .probe
        .as_deref()
        .is_some_and(|v| matches!(v.trim(), "1" | "true" | "TRUE"));
    let readiness = service.stripe_readiness_report(probe_live).await;
    let records = service.list_all_org_billing_records();
    let mut active_paid_orgs = 0usize;
    let mut estimated_mrr_cents = 0i64;
    for rec in &records {
        if rec.subscription_status.is_paid_entitled() && rec.plan_tier != AccountTier::Solo {
            active_paid_orgs += 1;
            let plan = billing_plan_for_tier(rec.plan_tier);
            let mrr_part = match rec.billing_interval {
                BillingInterval::Annual => plan.annual_monthly_price_cents,
                BillingInterval::Monthly => plan.monthly_price_cents,
            };
            estimated_mrr_cents = estimated_mrr_cents.saturating_add(mrr_part);
        }
    }
    (
        StatusCode::OK,
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({
            "stripe": readiness,
            "platform_rollup": {
                "tracked_orgs": records.len(),
                "active_paid_orgs": active_paid_orgs,
                "estimated_mrr_cents": estimated_mrr_cents,
            }
        })),
    )
        .into_response()
}

async fn list_webhook_events_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    method: Method,
) -> Response {
    let is_operator = is_internal_operator(&headers);
    let scope_org = if is_operator {
        None
    } else {
        match extract_auth_principal(&service, &headers, &method) {
            Ok(p) => Some(p.active_org_id),
            Err(e) => return map_error(e),
        }
    };
    let events = service.list_billing_webhook_events(scope_org.as_deref(), 50);
    (
        StatusCode::OK,
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({ "events": events })),
    )
        .into_response()
}

async fn create_portal_session_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    method: Method,
    Json(req): Json<CreatePortalSessionRequest>,
) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &method) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    if let Err(e) = require_billing_write(&principal) {
        return map_error(e);
    }
    let return_url =
        match resolve_safe_redirect_url(&headers, req.return_url.as_deref(), "/account/billing") {
            Ok(u) => u,
            Err(e) => return map_error(e),
        };
    match service
        .create_billing_portal_session_for_org(&principal, req, return_url)
        .await
    {
        Ok(res) => (
            StatusCode::OK,
            [(header::CACHE_CONTROL, "no-store")],
            Json(res),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn stripe_webhook_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    raw_body: Bytes,
) -> Response {
    if raw_body.len() > MAX_STRIPE_WEBHOOK_BYTES {
        return (
            StatusCode::PAYLOAD_TOO_LARGE,
            Json(json!({ "error": "webhook payload exceeds 256 KiB limit" })),
        )
            .into_response();
    }
    let sig = headers
        .get("stripe-signature")
        .and_then(|v| v.to_str().ok());
    match service.process_stripe_webhook(sig, &raw_body) {
        Ok((duplicate, event_type)) => (
            StatusCode::OK,
            Json(json!({
                "received": true,
                "duplicate": duplicate,
                "event_type": event_type,
            })),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn get_onboarding_status_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    method: Method,
) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &method) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    match service.get_onboarding_status(&principal.active_org_id) {
        Ok(status) => (
            StatusCode::OK,
            [(header::CACHE_CONTROL, "no-store")],
            Json(status),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn complete_onboarding_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    method: Method,
    Json(req): Json<CompleteOnboardingRequest>,
) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &method) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    if let Err(e) = require_billing_write(&principal) {
        return map_error(e);
    }
    match service.complete_org_onboarding(&principal, req) {
        Ok(status) => (
            StatusCode::OK,
            [(header::CACHE_CONTROL, "no-store")],
            Json(status),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}
