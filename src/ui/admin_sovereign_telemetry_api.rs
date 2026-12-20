// [LAYER: UI]
//! Backend & admin-only HTTP router (`/api/admin/sovereign-telemetry/*`) for syncing
//! scrubbed, compressed `heav3ns-telemetry` vault objects into MEOW/ACC's private bucket.
//! Strictly fail-closed: requires `MEOWACC_INTERNAL_SECRET` (>= 16 chars), rejects browser
//! `Origin:` requests, never accepts session cookies or user/ProDesk tokens, and is never
//! exposed in `frontend/`.

use axum::{
    async_trait,
    body::Bytes,
    extract::{DefaultBodyLimit, FromRequestParts, Path, Query, State},
    http::{header, request::Parts, HeaderMap, HeaderName, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;

use crate::core::{StudioService, MAX_SOVEREIGN_OBJECT_BYTES};
use crate::ui::http_helpers::map_error;

const SCOPE_HEADER: HeaderName = HeaderName::from_static("x-meowacc-scope");
const ROBOTS_HEADER: HeaderName = HeaderName::from_static("x-robots-tag");

/// Fail-closed admin/backend guard executed BEFORE body extraction.
struct AdminBackendGuard;

#[async_trait]
impl FromRequestParts<StudioService> for AdminBackendGuard {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        service: &StudioService,
    ) -> Result<Self, Self::Rejection> {
        if parts.headers.contains_key(header::ORIGIN) {
            return Err(attach_private_headers(
                (
                    StatusCode::FORBIDDEN,
                    Json(json!({
                        "error": "forbidden_browser_origin",
                        "message": "Admin sovereign telemetry bucket is backend-only and not exposed to browsers."
                    })),
                )
                    .into_response(),
            ));
        }
        let provided = parts
            .headers
            .get("x-meowacc-internal-secret")
            .and_then(|v| v.to_str().ok())
            .map(str::trim);
        service
            .verify_admin_backend_secret(provided)
            .map_err(|e| attach_private_headers(map_error(e)))?;
        Ok(Self)
    }
}

pub fn admin_sovereign_telemetry_router() -> Router<StudioService> {
    Router::new()
        .route(
            "/api/admin/sovereign-telemetry/sync",
            post(sync_sovereign_object_handler),
        )
        .route(
            "/api/admin/sovereign-telemetry/objects",
            get(list_sovereign_objects_handler),
        )
        .route(
            "/api/admin/sovereign-telemetry/objects/*key",
            get(get_sovereign_object_handler)
                .put(put_sovereign_object_handler)
                .delete(delete_sovereign_object_handler),
        )
        .layer(DefaultBodyLimit::max(MAX_SOVEREIGN_OBJECT_BYTES + 4096))
}

#[derive(Debug, Default, Deserialize)]
struct SyncQuery {
    key: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct ListObjectsQuery {
    prefix: Option<String>,
    limit: Option<usize>,
}

async fn sync_sovereign_object_handler(
    _admin: AdminBackendGuard,
    State(service): State<StudioService>,
    Query(query): Query<SyncQuery>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let raw_key = headers
        .get("x-heav3ns-object-key")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or(query.key.as_deref())
        .unwrap_or("");
    handle_put_bytes(&service, raw_key, &headers, &body)
}

async fn put_sovereign_object_handler(
    _admin: AdminBackendGuard,
    State(service): State<StudioService>,
    Path(key): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    handle_put_bytes(&service, &key, &headers, &body)
}

fn handle_put_bytes(
    service: &StudioService,
    raw_key: &str,
    headers: &HeaderMap,
    body: &Bytes,
) -> Response {
    let expected_sha = headers
        .get("x-heav3ns-payload-sha256")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let schema = headers
        .get("x-heav3ns-schema")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("heav3ns.sovereign_telemetry/v1");
    let target_class = headers
        .get("x-heav3ns-target-class")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("workstation_dense_14b_32b");
    let compression_ratio = headers
        .get("x-heav3ns-compression-ratio")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("1.0");

    match service.sovereign_bucket().sync_object(
        raw_key,
        body,
        expected_sha,
        schema,
        target_class,
        compression_ratio,
    ) {
        Ok(receipt) => {
            let status = if receipt.deduplicated {
                StatusCode::OK
            } else {
                StatusCode::CREATED
            };
            attach_private_headers((status, Json(receipt)).into_response())
        }
        Err(e) => attach_private_headers(map_error(e)),
    }
}

async fn list_sovereign_objects_handler(
    _admin: AdminBackendGuard,
    State(service): State<StudioService>,
    Query(query): Query<ListObjectsQuery>,
) -> Response {
    let limit = query.limit.unwrap_or(100);
    match service
        .sovereign_bucket()
        .list_objects(query.prefix.as_deref(), limit)
    {
        Ok(list) => attach_private_headers((StatusCode::OK, Json(list)).into_response()),
        Err(e) => attach_private_headers(map_error(e)),
    }
}

async fn get_sovereign_object_handler(
    _admin: AdminBackendGuard,
    State(service): State<StudioService>,
    Path(key): Path<String>,
) -> Response {
    match service.sovereign_bucket().get_object(&key) {
        Ok((bytes, meta)) => {
            let mut resp = (StatusCode::OK, bytes).into_response();
            resp.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/x-ndjson"),
            );
            if let Some(m) = meta {
                if let Ok(val) = HeaderValue::from_str(&m.sha256) {
                    resp.headers_mut()
                        .insert(HeaderName::from_static("x-heav3ns-payload-sha256"), val);
                }
            }
            attach_private_headers(resp)
        }
        Err(e) => attach_private_headers(map_error(e)),
    }
}

async fn delete_sovereign_object_handler(
    _admin: AdminBackendGuard,
    State(service): State<StudioService>,
    Path(key): Path<String>,
) -> Response {
    match service.sovereign_bucket().delete_object(&key) {
        Ok(deleted) => attach_private_headers(
            (
                StatusCode::OK,
                Json(json!({ "deleted": deleted, "key": key })),
            )
                .into_response(),
        ),
        Err(e) => attach_private_headers(map_error(e)),
    }
}

fn attach_private_headers(mut resp: Response) -> Response {
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store, private"),
    );
    resp.headers_mut()
        .insert(ROBOTS_HEADER, HeaderValue::from_static("noindex, nofollow"));
    resp.headers_mut()
        .insert(SCOPE_HEADER, HeaderValue::from_static("admin-backend-only"));
    resp
}
