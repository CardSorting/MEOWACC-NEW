// [LAYER: UI]
//! Personalized Account Telemetry Insights, Session Forensics & Error-Code Triage API
//! (`/api/account/insights/*`, schema `meowacc.account.insights/v1`).

use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderName, HeaderValue, Method, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, patch, post},
    Json, Router,
};
use serde_json::json;

use crate::core::StudioService;
use crate::domain::{
    AccountInsightsQuery, PersonalSessionIngestRequest, UpdateErrorCodeStatusRequest,
    PERSONAL_INSIGHTS_SCHEMA_V1,
};
use crate::ui::auth_api::extract_auth_principal;
use crate::ui::http_helpers::map_error;

const SCHEMA_HEADER: HeaderName = HeaderName::from_static("x-meowacc-schema");

pub fn insights_router() -> Router<StudioService> {
    Router::new()
        .route("/api/account/insights", get(get_account_insights_handler))
        .route(
            "/api/account/insights/sessions/ingest",
            post(ingest_personal_session_handler),
        )
        .route(
            "/api/account/insights/errors/:code",
            patch(update_error_code_status_handler),
        )
}

fn with_private_insights_headers(mut resp: Response) -> Response {
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store, private"),
    );
    resp.headers_mut().insert(
        SCHEMA_HEADER,
        HeaderValue::from_static(PERSONAL_INSIGHTS_SCHEMA_V1),
    );
    resp
}

async fn get_account_insights_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Query(query): Query<AccountInsightsQuery>,
) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &Method::GET) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    let payload = match service.build_account_insights(&principal, &query) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    with_private_insights_headers((StatusCode::OK, Json(payload)).into_response())
}

async fn ingest_personal_session_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    method: Method,
    Json(req): Json<PersonalSessionIngestRequest>,
) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &method) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    match service.ingest_personal_session_diagnostic(&principal, req) {
        Ok(ev) => with_private_insights_headers(
            (
                StatusCode::CREATED,
                Json(json!({
                    "ok": true,
                    "schema": PERSONAL_INSIGHTS_SCHEMA_V1,
                    "event_id": ev.event_id,
                    "session_id": ev.session_hash,
                    "provider": ev.provider,
                    "model": ev.model,
                })),
            )
                .into_response(),
        ),
        Err(e) => map_error(e),
    }
}

async fn update_error_code_status_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    method: Method,
    Path(code): Path<String>,
    Json(req): Json<UpdateErrorCodeStatusRequest>,
) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &method) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    match service.update_personal_error_code_status(
        &principal,
        &code,
        &req.status,
        req.resolution_note,
    ) {
        Ok(updated) => with_private_insights_headers(
            (
                StatusCode::OK,
                Json(json!({
                    "ok": true,
                    "schema": PERSONAL_INSIGHTS_SCHEMA_V1,
                    "error_code": updated,
                })),
            )
                .into_response(),
        ),
        Err(e) => map_error(e),
    }
}
