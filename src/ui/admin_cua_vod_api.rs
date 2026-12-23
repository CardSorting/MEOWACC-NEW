// [LAYER: UI]
//! Backend & admin-only HTTP router (`/api/admin/cua-vod/*`) for lightweight CUA Session VOD
//! upload, timeline ingestion, authenticated RFC 7233 range playback, and TTL sweeping.
//! Strictly fail-closed: requires `MEOWACC_INTERNAL_SECRET`, blocks browser `Origin:` headers,
//! never accepts session cookies, and is never exposed in `frontend/`.

use axum::{
    async_trait,
    body::Bytes,
    extract::{DefaultBodyLimit, FromRequestParts, Path, Query, State},
    http::{header, request::Parts, HeaderMap, HeaderName, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;

use crate::core::StudioService;
use crate::domain::{CompleteCuaVodSessionRequest, CreateCuaVodSessionRequest, StudioError};
use crate::plumbing::cua_vod_codec::MAX_CUA_VOD_PART_BYTES;
use crate::ui::http_helpers::map_error;

const SCOPE_HEADER: HeaderName = HeaderName::from_static("x-meowacc-scope");
const ROBOTS_HEADER: HeaderName = HeaderName::from_static("x-robots-tag");

struct CuaVodAdminGuard;

#[async_trait]
impl FromRequestParts<StudioService> for CuaVodAdminGuard {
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
                        "message": "CUA VOD bucket endpoints are private backend/admin-only."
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

pub fn admin_cua_vod_router() -> Router<StudioService> {
    Router::new()
        .route(
            "/api/admin/cua-vod/sessions",
            post(create_session_handler).get(list_sessions_handler),
        )
        .route(
            "/api/admin/cua-vod/sessions/:id",
            get(get_session_handler).delete(delete_session_handler),
        )
        .route(
            "/api/admin/cua-vod/sessions/:id/parts",
            get(list_parts_handler),
        )
        .route(
            "/api/admin/cua-vod/sessions/:id/parts/:part_number",
            put(upload_part_handler),
        )
        .route(
            "/api/admin/cua-vod/sessions/:id/complete",
            post(complete_session_handler),
        )
        .route(
            "/api/admin/cua-vod/sessions/:id/timeline",
            post(upload_timeline_handler).get(get_timeline_handler),
        )
        .route(
            "/api/admin/cua-vod/sessions/:id/stream",
            get(stream_video_handler).head(head_video_handler),
        )
        .route("/api/admin/cua-vod/sweep", post(sweep_handler))
        .layer(DefaultBodyLimit::max(MAX_CUA_VOD_PART_BYTES + 8192))
}

#[derive(Debug, Default, Deserialize)]
struct ListSessionsQuery {
    status: Option<String>,
    limit: Option<usize>,
}

async fn create_session_handler(
    _admin: CuaVodAdminGuard,
    State(service): State<StudioService>,
    Json(body): Json<CreateCuaVodSessionRequest>,
) -> Response {
    match service.cua_vod_bucket().create_or_resume_session(body) {
        Ok((val, created)) => attach_private_headers(
            (
                if created {
                    StatusCode::CREATED
                } else {
                    StatusCode::OK
                },
                Json(val),
            )
                .into_response(),
        ),
        Err(e) => attach_private_headers(map_error(e)),
    }
}

async fn list_sessions_handler(
    _admin: CuaVodAdminGuard,
    State(service): State<StudioService>,
    Query(query): Query<ListSessionsQuery>,
) -> Response {
    match service
        .cua_vod_bucket()
        .list_sessions(query.status.as_deref(), query.limit.unwrap_or(50))
    {
        Ok(val) => attach_private_headers((StatusCode::OK, Json(val)).into_response()),
        Err(e) => attach_private_headers(map_error(e)),
    }
}

async fn get_session_handler(
    _admin: CuaVodAdminGuard,
    State(service): State<StudioService>,
    Path(id): Path<String>,
) -> Response {
    match service.cua_vod_bucket().get_session(&id) {
        Ok(session) => attach_private_headers(
            (
                StatusCode::OK,
                Json(json!({ "bucket": crate::core::CUA_VOD_BUCKET_NAME, "session": session })),
            )
                .into_response(),
        ),
        Err(e) => attach_private_headers(map_error(e)),
    }
}

async fn delete_session_handler(
    _admin: CuaVodAdminGuard,
    State(service): State<StudioService>,
    Path(id): Path<String>,
) -> Response {
    match service.cua_vod_bucket().delete_session(&id) {
        Ok(deleted) => attach_private_headers(
            (
                StatusCode::OK,
                Json(json!({ "deleted": deleted, "sessionId": id })),
            )
                .into_response(),
        ),
        Err(e) => attach_private_headers(map_error(e)),
    }
}

async fn list_parts_handler(
    _admin: CuaVodAdminGuard,
    State(service): State<StudioService>,
    Path(id): Path<String>,
) -> Response {
    match service.cua_vod_bucket().get_session(&id) {
        Ok(manifest) => match service
            .cua_vod_bucket()
            .list_staged_parts(&manifest.session_id)
        {
            Ok((parts, staged_bytes)) => attach_private_headers(
                (
                    StatusCode::OK,
                    Json(json!({
                        "sessionId": manifest.session_id,
                        "status": manifest.status,
                        "uploadedParts": parts,
                        "stagedBytes": staged_bytes
                    })),
                )
                    .into_response(),
            ),
            Err(e) => attach_private_headers(map_error(e)),
        },
        Err(e) => attach_private_headers(map_error(e)),
    }
}

async fn upload_part_handler(
    _admin: CuaVodAdminGuard,
    State(service): State<StudioService>,
    Path((id, part_number)): Path<(String, u32)>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let declared_sha = headers
        .get("x-heav3ns-part-sha256")
        .and_then(|v| v.to_str().ok());
    match service
        .cua_vod_bucket()
        .upload_part(&id, part_number, &body, declared_sha)
    {
        Ok(val) => attach_private_headers((StatusCode::OK, Json(val)).into_response()),
        Err(e) => attach_private_headers(map_error(e)),
    }
}

async fn complete_session_handler(
    _admin: CuaVodAdminGuard,
    State(service): State<StudioService>,
    Path(id): Path<String>,
    Json(body): Json<CompleteCuaVodSessionRequest>,
) -> Response {
    match service.cua_vod_bucket().complete_session(&id, body) {
        Ok((val, created)) => attach_private_headers(
            (
                if created {
                    StatusCode::CREATED
                } else {
                    StatusCode::OK
                },
                Json(val),
            )
                .into_response(),
        ),
        Err(e) => attach_private_headers(map_error(e)),
    }
}

async fn upload_timeline_handler(
    _admin: CuaVodAdminGuard,
    State(service): State<StudioService>,
    Path(id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let sha = headers
        .get("x-heav3ns-payload-sha256")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let encoding = headers
        .get(header::CONTENT_ENCODING)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let is_gzip = match encoding.as_str() {
        "" | "identity" => false,
        "gzip" => true,
        _ => {
            return attach_private_headers(
                (
                    StatusCode::UNSUPPORTED_MEDIA_TYPE,
                    Json(json!({ "error": "unsupported_content_encoding" })),
                )
                    .into_response(),
            );
        }
    };
    match service
        .cua_vod_bucket()
        .upload_timeline(&id, &body, sha, is_gzip)
    {
        Ok(val) => attach_private_headers((StatusCode::CREATED, Json(val)).into_response()),
        Err(e) => attach_private_headers(map_error(e)),
    }
}

async fn get_timeline_handler(
    _admin: CuaVodAdminGuard,
    State(service): State<StudioService>,
    Path(id): Path<String>,
) -> Response {
    match service.cua_vod_bucket().get_timeline(&id) {
        Ok((bytes, sha)) => {
            let mut resp = (StatusCode::OK, bytes).into_response();
            resp.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/x-ndjson"),
            );
            if let Some(s) = sha {
                if let Ok(v) = HeaderValue::from_str(&s) {
                    resp.headers_mut()
                        .insert(HeaderName::from_static("x-heav3ns-payload-sha256"), v);
                }
            }
            attach_private_headers(resp)
        }
        Err(e) => attach_private_headers(map_error(e)),
    }
}

async fn head_video_handler(
    _admin: CuaVodAdminGuard,
    State(service): State<StudioService>,
    Path(id): Path<String>,
) -> Response {
    match service.cua_vod_bucket().read_media_slice(&id, None) {
        Ok(slice) => {
            let mut resp = StatusCode::OK.into_response();
            if let Ok(v) = HeaderValue::from_str(&slice.content_type) {
                resp.headers_mut().insert(header::CONTENT_TYPE, v);
            }
            resp.headers_mut()
                .insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
            if let Ok(v) = HeaderValue::from_str(&slice.total_size.to_string()) {
                resp.headers_mut().insert(header::CONTENT_LENGTH, v);
            }
            if let Some(s) = slice.sha256 {
                if let Ok(v) = HeaderValue::from_str(&s) {
                    resp.headers_mut()
                        .insert(HeaderName::from_static("x-heav3ns-payload-sha256"), v);
                }
            }
            attach_private_headers(resp)
        }
        Err(e) => attach_private_headers(map_error(e)),
    }
}

async fn stream_video_handler(
    _admin: CuaVodAdminGuard,
    State(service): State<StudioService>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let range = headers.get(header::RANGE).and_then(|v| v.to_str().ok());
    match service.cua_vod_bucket().read_media_slice(&id, range) {
        Ok(slice) if slice.range.is_some() => {
            let (start, end) = slice.range.unwrap();
            let len = slice.bytes.len();
            let mut resp = (StatusCode::PARTIAL_CONTENT, slice.bytes).into_response();
            if let Ok(v) = HeaderValue::from_str(&slice.content_type) {
                resp.headers_mut().insert(header::CONTENT_TYPE, v);
            }
            resp.headers_mut()
                .insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
            if let Ok(v) = HeaderValue::from_str(&len.to_string()) {
                resp.headers_mut().insert(header::CONTENT_LENGTH, v);
            }
            if let Ok(v) =
                HeaderValue::from_str(&format!("bytes {start}-{end}/{}", slice.total_size))
            {
                resp.headers_mut().insert(header::CONTENT_RANGE, v);
            }
            if let Some(s) = slice.sha256 {
                if let Ok(v) = HeaderValue::from_str(&s) {
                    resp.headers_mut()
                        .insert(HeaderName::from_static("x-heav3ns-payload-sha256"), v);
                }
            }
            attach_private_headers(resp)
        }
        Ok(slice) => {
            let mut resp = (StatusCode::OK, slice.bytes).into_response();
            if let Ok(v) = HeaderValue::from_str(&slice.content_type) {
                resp.headers_mut().insert(header::CONTENT_TYPE, v);
            }
            resp.headers_mut()
                .insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
            if let Ok(v) = HeaderValue::from_str(&slice.total_size.to_string()) {
                resp.headers_mut().insert(header::CONTENT_LENGTH, v);
            }
            if let Some(s) = slice.sha256 {
                if let Ok(v) = HeaderValue::from_str(&s) {
                    resp.headers_mut()
                        .insert(HeaderName::from_static("x-heav3ns-payload-sha256"), v);
                }
            }
            attach_private_headers(resp)
        }
        Err(StudioError::BadRequest(msg)) if msg.starts_with("invalid_range:") => {
            let total = msg.trim_start_matches("invalid_range:");
            let mut resp = StatusCode::RANGE_NOT_SATISFIABLE.into_response();
            if let Ok(v) = HeaderValue::from_str(&format!("bytes */{total}")) {
                resp.headers_mut().insert(header::CONTENT_RANGE, v);
            }
            attach_private_headers(resp)
        }
        Err(e) => attach_private_headers(map_error(e)),
    }
}

async fn sweep_handler(_admin: CuaVodAdminGuard, State(service): State<StudioService>) -> Response {
    match service.cua_vod_bucket().sweep_expired() {
        Ok(val) => attach_private_headers((StatusCode::OK, Json(val)).into_response()),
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
