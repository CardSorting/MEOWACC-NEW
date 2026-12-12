// [LAYER: UI]
//! Shared HTTP helpers for request IDs, client IP extraction, resource validation, and error mapping.

use axum::{
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;
use uuid::Uuid;

use crate::domain::StudioError;

pub fn resolve_request_id(headers: &HeaderMap) -> String {
    headers
        .get("x-request-id")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 128)
        .map(str::to_string)
        .unwrap_or_else(|| Uuid::new_v4().to_string())
}

pub fn extract_client_ip(headers: &HeaderMap) -> String {
    for name in ["cf-connecting-ip", "x-forwarded-for", "x-real-ip"] {
        if let Some(raw) = headers.get(name).and_then(|v| v.to_str().ok()) {
            let first = raw.split(',').next().unwrap_or("").trim();
            if !first.is_empty() {
                return first.to_string();
            }
        }
    }
    "unknown".to_string()
}

pub fn validate_resource_id(raw: &str, kind: &str) -> Result<String, StudioError> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 128
        || trimmed.contains("..")
        || !trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
    {
        return Err(StudioError::BadRequest(format!(
            "invalid {kind} identifier"
        )));
    }
    Ok(trimmed.to_string())
}

pub fn map_error(err: StudioError) -> Response {
    let (status, code) = match &err {
        StudioError::BadRequest(_) => (StatusCode::BAD_REQUEST, "bad_request"),
        StudioError::NotFound(_) => (StatusCode::NOT_FOUND, "not_found"),
        StudioError::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized"),
        StudioError::Forbidden(_) => (StatusCode::FORBIDDEN, "forbidden"),
        StudioError::Conflict(_) => (StatusCode::CONFLICT, "conflict"),
        StudioError::RateLimited { .. } => (StatusCode::TOO_MANY_REQUESTS, "rate_limited"),
        StudioError::UpstreamError(_) => (StatusCode::BAD_GATEWAY, "upstream_error"),
        StudioError::StorageError(_) | StudioError::Internal(_) => {
            (StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
        }
    };
    (
        status,
        Json(json!({
            "error": code,
            "message": err.to_string(),
        })),
    )
        .into_response()
}
