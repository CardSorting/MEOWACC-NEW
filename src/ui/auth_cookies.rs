// [LAYER: UI]
//! HttpOnly session cookie helpers and CSRF verification for cookie-authenticated mutations
//! (ported from GALXAI's `src/ui/auth_cookies.rs`).

use axum::http::{header, HeaderMap, HeaderValue, Method};

use crate::domain::StudioError;

pub const MEOW_SESSION_COOKIE: &str = "meow_session";
pub const SESSION_COOKIE_MAX_AGE_SECS: u64 = 7 * 24 * 3600;

pub fn extract_session_cookie(headers: &HeaderMap) -> Option<String> {
    for raw_hdr in headers.get_all(header::COOKIE) {
        let Ok(cookie_str) = raw_hdr.to_str() else {
            continue;
        };
        for pair in cookie_str.split(';') {
            let trimmed = pair.trim();
            if let Some(val) = trimmed.strip_prefix("meow_session=") {
                let clean = val.trim();
                if !clean.is_empty() && !clean.chars().any(|c| c.is_control() || c.is_whitespace())
                {
                    return Some(clean.to_string());
                }
            }
        }
    }
    None
}

fn is_loopback_host(host: &str) -> bool {
    let lower = host.trim().to_ascii_lowercase();
    let without_port = lower.split(':').next().unwrap_or("");
    without_port == "127.0.0.1" || without_port == "localhost"
}

pub fn is_secure_cookie_request(headers: &HeaderMap) -> bool {
    let forwarded_https = headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next())
        .map(|s| s.trim().eq_ignore_ascii_case("https"))
        .unwrap_or(false);
    if forwarded_https {
        return true;
    }
    let is_cf = std::env::var("MEOWACC_CLOUDFLARE")
        .map(|v| matches!(v.trim(), "1" | "true" | "TRUE"))
        .unwrap_or(false);
    if !is_cf {
        return false;
    }
    let host = headers
        .get("x-forwarded-host")
        .or_else(|| headers.get(header::HOST))
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    !host.is_empty() && !is_loopback_host(host)
}

pub fn build_session_cookie(token: &str, secure: bool) -> Result<HeaderValue, StudioError> {
    let secure_attr = if secure { "; Secure" } else { "" };
    let raw = format!(
        "{MEOW_SESSION_COOKIE}={token}; Path=/api; HttpOnly; SameSite=Lax; Max-Age={SESSION_COOKIE_MAX_AGE_SECS}{secure_attr}"
    );
    HeaderValue::from_str(&raw)
        .map_err(|e| StudioError::Internal(format!("invalid session cookie header: {e}")))
}

pub fn build_clear_session_cookie(secure: bool) -> HeaderValue {
    if secure {
        HeaderValue::from_static(
            "meow_session=; Path=/api; HttpOnly; SameSite=Lax; Max-Age=0; Secure",
        )
    } else {
        HeaderValue::from_static("meow_session=; Path=/api; HttpOnly; SameSite=Lax; Max-Age=0")
    }
}

fn referer_origin(referer: &str) -> Option<String> {
    let trimmed = referer.trim();
    let (scheme, rest) = if let Some(r) = trimmed.strip_prefix("https://") {
        ("https", r)
    } else if let Some(r) = trimmed.strip_prefix("http://") {
        ("http", r)
    } else {
        return None;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') || authority.contains('\\') {
        return None;
    }
    Some(format!("{scheme}://{authority}"))
}

fn origin_matches_request_host(origin: &str, headers: &HeaderMap) -> bool {
    let (origin_scheme, origin_host) = if let Some(h) = origin.strip_prefix("https://") {
        ("https", h)
    } else if let Some(h) = origin.strip_prefix("http://") {
        ("http", h)
    } else {
        return false;
    };
    if origin_host.is_empty()
        || origin_host.contains('/')
        || origin_host.contains('?')
        || origin_host.contains('#')
        || origin_host.contains('@')
    {
        return false;
    }
    let req_host = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next())
        .map(str::trim)
        .unwrap_or("");
    if req_host.is_empty() || !origin_host.eq_ignore_ascii_case(req_host) {
        return false;
    }
    if is_secure_cookie_request(headers) {
        origin_scheme.eq_ignore_ascii_case("https")
    } else if origin_scheme.eq_ignore_ascii_case("https") {
        true
    } else {
        origin_scheme.eq_ignore_ascii_case("http") && is_loopback_host(req_host)
    }
}

/// Rejects cross-site and mismatched-origin state mutations authenticated via session cookies.
pub fn verify_cookie_mutation_csrf(
    method: &Method,
    headers: &HeaderMap,
) -> Result<(), StudioError> {
    if matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS) {
        return Ok(());
    }
    let sec_fetch = headers
        .get("sec-fetch-site")
        .and_then(|v| v.to_str().ok())
        .map(str::trim);
    if let Some(sf) = sec_fetch {
        if sf.eq_ignore_ascii_case("cross-site") {
            return Err(StudioError::Forbidden(
                "cross-site cookie mutation rejected".to_string(),
            ));
        }
    }
    let candidate_origin = headers
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .or_else(|| {
            headers
                .get(header::REFERER)
                .and_then(|v| v.to_str().ok())
                .and_then(referer_origin)
        });
    if let Some(origin) = candidate_origin {
        if origin_matches_request_host(&origin, headers) {
            return Ok(());
        }
        return Err(StudioError::Forbidden(
            "cross-origin cookie mutation rejected".to_string(),
        ));
    }
    if sec_fetch.is_some_and(|sf| sf.eq_ignore_ascii_case("same-origin")) {
        return Ok(());
    }
    Err(StudioError::Forbidden(
        "missing origin or same-origin header on cookie mutation".to_string(),
    ))
}
