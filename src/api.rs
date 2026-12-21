// [LAYER: UI]
//! Axum HTTP router and middleware for MEOW/ACC Studio.

use std::time::Instant;

use axum::{
    extract::{Path, Query, Request, State},
    http::{header, HeaderMap, HeaderName, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;

use crate::core::StudioService;
use crate::domain::VerificationRequest;
use crate::ui::admin_cua_vod_api::admin_cua_vod_router;
use crate::ui::admin_sovereign_telemetry_api::admin_sovereign_telemetry_router;
use crate::ui::auth_api::auth_router;
use crate::ui::billing_api::billing_router;
use crate::ui::chess_api::chess_router;
use crate::ui::creditwatch_api::creditwatch_router;
use crate::ui::http_helpers::{
    extract_client_ip, map_error, resolve_request_id, validate_resource_id,
};
use crate::ui::insights_api::insights_router;
use crate::ui::market_api::market_router;
use crate::ui::mcp_api::mcp_router;
use crate::ui::mcp_oauth_api::mcp_oauth_router;
use crate::ui::orgs_api::orgs_router;
use crate::ui::static_assets::serve_nextjs_static_handler;
use crate::ui::telemetry_api::telemetry_router;

pub fn build_router(service: StudioService) -> Router {
    Router::new()
        .route("/healthz", get(healthz_handler))
        .route("/readyz", get(readyz_handler))
        .route("/api/releases", get(list_releases_handler))
        .route("/api/releases/:slug", get(get_release_handler))
        .route(
            "/api/releases/:slug/latest.json",
            get(get_latest_manifest_handler).head(head_latest_manifest_handler),
        )
        .route("/api/releases/:slug/verify", post(verify_release_handler))
        .route("/api/releases/:slug/audit", get(list_release_audit_handler))
        .merge(auth_router())
        .merge(billing_router())
        .merge(insights_router())
        .merge(telemetry_router())
        .merge(market_router())
        .merge(creditwatch_router())
        .merge(chess_router())
        .merge(mcp_router())
        .merge(mcp_oauth_router())
        .merge(orgs_router())
        .merge(admin_sovereign_telemetry_router())
        .merge(admin_cua_vod_router())
        .fallback(serve_nextjs_static_handler)
        .layer(middleware::from_fn_with_state(
            service.clone(),
            studio_edge_middleware,
        ))
        .with_state(service)
}

async fn studio_edge_middleware(
    State(service): State<StudioService>,
    request: Request,
    next: Next,
) -> Response {
    let start = Instant::now();
    let req_id = resolve_request_id(request.headers());
    let path = request.uri().path().to_string();

    if path.starts_with("/api/") || path == "/mcp" || path.starts_with("/oauth/") {
        let client_ip = extract_client_ip(request.headers());
        let decision = service.check_rate_limit(&client_ip);
        if !decision.allowed {
            let mut resp = (
                StatusCode::TOO_MANY_REQUESTS,
                Json(json!({
                    "error": "rate_limited",
                    "retry_after_secs": decision.retry_after_secs,
                })),
            )
                .into_response();
            attach_common_headers(resp.headers_mut(), &req_id, start);
            return resp;
        }
    }

    let mut resp = next.run(request).await;
    attach_common_headers(resp.headers_mut(), &req_id, start);
    resp
}

fn attach_common_headers(headers: &mut HeaderMap, req_id: &str, start: Instant) {
    if let Ok(val) = HeaderValue::from_str(req_id) {
        headers.insert(HeaderName::from_static("x-request-id"), val);
    }
    headers.insert(
        HeaderName::from_static("x-content-type-options"),
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        HeaderName::from_static("x-frame-options"),
        HeaderValue::from_static("DENY"),
    );
    headers.insert(
        HeaderName::from_static("referrer-policy"),
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
    if let Ok(timing) = HeaderValue::from_str(&format!("app;dur={elapsed_ms:.2}")) {
        headers.insert(HeaderName::from_static("server-timing"), timing);
    }
}

async fn healthz_handler() -> impl IntoResponse {
    (
        StatusCode::OK,
        Json(json!({
            "status": "ok",
            "service": "meowacc"
        })),
    )
}

async fn readyz_handler(State(service): State<StudioService>) -> impl IntoResponse {
    let snap = service.health_snapshot();
    let status = if snap.ledger_ready && snap.object_store_ready {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (status, Json(snap))
}

async fn list_releases_handler(State(service): State<StudioService>) -> impl IntoResponse {
    let catalog = service.list_catalog();
    (StatusCode::OK, Json(json!({ "catalog": catalog })))
}

async fn get_release_handler(
    State(service): State<StudioService>,
    Path(slug): Path<String>,
) -> Response {
    let slug = match validate_resource_id(&slug, "release") {
        Ok(s) => s,
        Err(e) => return map_error(e),
    };
    match service.get_catalog_entry(&slug) {
        Ok(entry) => (StatusCode::OK, Json(entry)).into_response(),
        Err(e) => map_error(e),
    }
}

async fn get_latest_manifest_handler(
    State(service): State<StudioService>,
    Path(slug): Path<String>,
    headers: HeaderMap,
) -> Response {
    serve_manifest(service, slug, headers, Method::GET).await
}

async fn head_latest_manifest_handler(
    State(service): State<StudioService>,
    Path(slug): Path<String>,
    headers: HeaderMap,
) -> Response {
    serve_manifest(service, slug, headers, Method::HEAD).await
}

async fn serve_manifest(
    service: StudioService,
    slug: String,
    headers: HeaderMap,
    method: Method,
) -> Response {
    let slug = match validate_resource_id(&slug, "release") {
        Ok(s) => s,
        Err(e) => return map_error(e),
    };
    let req_id = resolve_request_id(&headers);
    match service.get_latest_manifest(&slug, &req_id).await {
        Ok((payload, cache_hit)) => {
            let cache_header = if cache_hit { "HIT" } else { "MISS" };
            let mut resp = if method == Method::HEAD {
                StatusCode::OK.into_response()
            } else {
                (StatusCode::OK, Json(payload)).into_response()
            };
            resp.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/json; charset=utf-8"),
            );
            resp.headers_mut().insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=60, must-revalidate"),
            );
            resp.headers_mut().insert(
                HeaderName::from_static("x-manifest-cache"),
                HeaderValue::from_static(cache_header),
            );
            resp
        }
        Err(e) => map_error(e),
    }
}

async fn verify_release_handler(
    State(service): State<StudioService>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Json(body): Json<VerificationRequest>,
) -> Response {
    let slug = match validate_resource_id(&slug, "release") {
        Ok(s) => s,
        Err(e) => return map_error(e),
    };
    let req_id = resolve_request_id(&headers);
    match service.verify_checksum(&slug, body, &req_id).await {
        Ok(res) => (StatusCode::OK, Json(res)).into_response(),
        Err(e) => map_error(e),
    }
}

#[derive(Debug, Deserialize)]
struct AuditQuery {
    limit: Option<usize>,
}

async fn list_release_audit_handler(
    State(service): State<StudioService>,
    Path(slug): Path<String>,
    Query(query): Query<AuditQuery>,
) -> Response {
    let slug = match validate_resource_id(&slug, "release") {
        Ok(s) => s,
        Err(e) => return map_error(e),
    };
    if let Err(e) = service.get_catalog_entry(&slug) {
        return map_error(e);
    }
    let limit = query.limit.unwrap_or(20).min(100);
    let events = service.list_audit_events(&slug, limit);
    (StatusCode::OK, Json(json!({ "events": events }))).into_response()
}
