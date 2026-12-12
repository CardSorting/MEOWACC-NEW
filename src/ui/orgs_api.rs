// [LAYER: UI]
//! Multi-tenant Organization Accounts, Team Seats, and Quarterly Operations/Accounting HTTP API.

use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, patch, post},
    Json, Router,
};
use chrono::Datelike;
use serde::Deserialize;
use serde_json::json;

use crate::core::StudioService;
use crate::domain::{
    AccountingPeriod, CreateOrgRequest, CreateSeatRequest, OrgAccount, StudioError,
    UpdateOrgFinopsRequest, UpdateSeatRequest,
};
use crate::ui::auth_api::extract_auth_principal;
use crate::ui::http_helpers::map_error;

pub fn orgs_router() -> Router<StudioService> {
    Router::new()
        .route("/api/orgs", post(create_org_handler))
        .route(
            "/api/orgs/:org_id",
            get(get_org_handler).patch(update_org_finops_handler),
        )
        .route("/api/orgs/:org_id/seats", post(add_seat_handler))
        .route(
            "/api/orgs/:org_id/seats/reclaim-idle",
            post(reclaim_idle_seats_handler),
        )
        .route(
            "/api/orgs/:org_id/seats/:seat_id",
            patch(update_seat_handler),
        )
        .route(
            "/api/orgs/:org_id/statement",
            get(quarterly_statement_handler),
        )
        .route("/api/orgs/:org_id/audit", get(org_audit_handler))
        .route("/api/orgs/:org_id/rotate-key", post(rotate_org_key_handler))
}

fn extract_org_key(headers: &HeaderMap) -> Option<String> {
    if let Some(val) = headers
        .get("x-meowacc-desk-key")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Some(val.to_string());
    }
    if let Some(auth) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
    {
        if let Some(token) = auth
            .strip_prefix("Bearer ")
            .or_else(|| auth.strip_prefix("bearer "))
        {
            let t = token.trim();
            if !t.is_empty() {
                return Some(t.to_string());
            }
        }
    }
    None
}

fn authorize_org_request(
    service: &StudioService,
    org_id: &str,
    headers: &HeaderMap,
    method: &Method,
    required_scope: &str,
) -> Result<OrgAccount, StudioError> {
    let key = extract_org_key(headers);
    if let Ok(org) = service.authenticate_org(org_id, key.as_deref()) {
        return Ok(org);
    }
    let principal = extract_auth_principal(service, headers, method)?;
    service.authorize_org_principal(org_id, &principal, required_scope)
}

async fn create_org_handler(
    State(service): State<StudioService>,
    Json(req): Json<CreateOrgRequest>,
) -> Response {
    match service.create_org(req) {
        Ok(created) => (StatusCode::CREATED, Json(created)).into_response(),
        Err(e) => map_error(e),
    }
}

async fn get_org_handler(
    State(service): State<StudioService>,
    Path(org_id): Path<String>,
    headers: HeaderMap,
    method: Method,
) -> Response {
    let org = match authorize_org_request(&service, &org_id, &headers, &method, "ops:read") {
        Ok(o) => o,
        Err(e) => return map_error(e),
    };
    let seats = service.list_org_seats(&org_id);
    (StatusCode::OK, Json(json!({ "org": org, "seats": seats }))).into_response()
}

async fn update_org_finops_handler(
    State(service): State<StudioService>,
    Path(org_id): Path<String>,
    headers: HeaderMap,
    method: Method,
    Json(req): Json<UpdateOrgFinopsRequest>,
) -> Response {
    if let Err(e) = authorize_org_request(&service, &org_id, &headers, &method, "ops:write") {
        return map_error(e);
    }
    match service.update_org_finops(&org_id, req) {
        Ok(org) => (StatusCode::OK, Json(json!({ "org": org }))).into_response(),
        Err(e) => map_error(e),
    }
}

async fn add_seat_handler(
    State(service): State<StudioService>,
    Path(org_id): Path<String>,
    headers: HeaderMap,
    method: Method,
    Json(req): Json<CreateSeatRequest>,
) -> Response {
    if let Err(e) = authorize_org_request(&service, &org_id, &headers, &method, "seats:manage") {
        return map_error(e);
    }
    match service.add_org_seat(&org_id, req) {
        Ok(seat) => (StatusCode::CREATED, Json(seat)).into_response(),
        Err(e) => map_error(e),
    }
}

async fn reclaim_idle_seats_handler(
    State(service): State<StudioService>,
    Path(org_id): Path<String>,
    headers: HeaderMap,
    method: Method,
) -> Response {
    if let Err(e) = authorize_org_request(&service, &org_id, &headers, &method, "seats:manage") {
        return map_error(e);
    }
    match service.reclaim_idle_org_seats(&org_id) {
        Ok(res) => (StatusCode::OK, Json(res)).into_response(),
        Err(e) => map_error(e),
    }
}

async fn update_seat_handler(
    State(service): State<StudioService>,
    Path((org_id, seat_id)): Path<(String, String)>,
    headers: HeaderMap,
    method: Method,
    Json(req): Json<UpdateSeatRequest>,
) -> Response {
    if let Err(e) = authorize_org_request(&service, &org_id, &headers, &method, "seats:manage") {
        return map_error(e);
    }
    match service.update_org_seat(&org_id, &seat_id, req) {
        Ok(seat) => (StatusCode::OK, Json(seat)).into_response(),
        Err(e) => map_error(e),
    }
}

#[derive(Debug, Default, Deserialize)]
struct StatementQuery {
    period: Option<String>,
    year: Option<i32>,
}

async fn quarterly_statement_handler(
    State(service): State<StudioService>,
    Path(org_id): Path<String>,
    headers: HeaderMap,
    method: Method,
    Query(q): Query<StatementQuery>,
) -> Response {
    if let Err(e) = authorize_org_request(&service, &org_id, &headers, &method, "statements:read") {
        return map_error(e);
    }
    let now = chrono::Utc::now();
    let default_period = match now.month() {
        1..=3 => AccountingPeriod::Q1,
        4..=6 => AccountingPeriod::Q2,
        7..=9 => AccountingPeriod::Q3,
        _ => AccountingPeriod::Q4,
    };
    let period = q
        .period
        .as_deref()
        .and_then(AccountingPeriod::parse)
        .unwrap_or(default_period);
    let year = q.year.unwrap_or_else(|| now.year()).clamp(2020, 2100);

    match service.generate_quarterly_statement(&org_id, period, year) {
        Ok(stmt) => (StatusCode::OK, Json(stmt)).into_response(),
        Err(e) => map_error(e),
    }
}

#[derive(Debug, Default, Deserialize)]
struct OrgAuditQuery {
    limit: Option<usize>,
}

async fn org_audit_handler(
    State(service): State<StudioService>,
    Path(org_id): Path<String>,
    headers: HeaderMap,
    method: Method,
    Query(q): Query<OrgAuditQuery>,
) -> Response {
    if let Err(e) = authorize_org_request(&service, &org_id, &headers, &method, "ops:read") {
        return map_error(e);
    }
    let events = service.list_org_audit(&org_id, q.limit.unwrap_or(30));
    (StatusCode::OK, Json(json!({ "events": events }))).into_response()
}

async fn rotate_org_key_handler(
    State(service): State<StudioService>,
    Path(org_id): Path<String>,
    headers: HeaderMap,
    method: Method,
) -> Response {
    if let Err(e) = authorize_org_request(&service, &org_id, &headers, &method, "ops:write") {
        return map_error(e);
    }
    match service.rotate_org_desk_key(&org_id) {
        Ok(rotated) => (StatusCode::OK, Json(rotated)).into_response(),
        Err(e) => map_error(e),
    }
}
