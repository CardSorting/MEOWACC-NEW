// [LAYER: UI]
//! Serves the split Next.js static export (`frontend/out/`) with clean-URL `.html` resolution.

use std::path::{Component, Path, PathBuf};

use axum::{
    body::Body,
    extract::{Request, State},
    http::{header, Method, StatusCode},
    response::{IntoResponse, Response},
};

use crate::core::StudioService;

pub async fn serve_nextjs_static_handler(
    State(service): State<StudioService>,
    request: Request,
) -> Response {
    if request.method() != Method::GET && request.method() != Method::HEAD {
        return (StatusCode::METHOD_NOT_ALLOWED, "Method Not Allowed").into_response();
    }

    let Some(dist_dir) = service.ui_dist_dir() else {
        return (
            StatusCode::NOT_FOUND,
            "Frontend static export directory not configured (set MEOWACC_UI_DIST_DIR)",
        )
            .into_response();
    };

    let raw_path = request.uri().path();
    let Some(rel) = sanitize_relative_path(raw_path) else {
        return (StatusCode::BAD_REQUEST, "Invalid path").into_response();
    };

    let is_head = request.method() == Method::HEAD;

    if let Some(file_path) = resolve_static_file(dist_dir, &rel) {
        return serve_file_response(&file_path, &rel, is_head, StatusCode::OK).await;
    }

    let not_found_page = dist_dir.join("404.html");
    if not_found_page.is_file() {
        return serve_file_response(&not_found_page, "404.html", is_head, StatusCode::NOT_FOUND)
            .await;
    }

    (StatusCode::NOT_FOUND, "Not Found").into_response()
}

fn percent_decode_path(raw: &str) -> Option<String> {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = (bytes[i + 1] as char).to_digit(16)?;
            let lo = (bytes[i + 2] as char).to_digit(16)?;
            out.push(((hi << 4) | lo) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn sanitize_relative_path(raw: &str) -> Option<String> {
    let decoded = percent_decode_path(raw)?;
    let trimmed = decoded.trim_start_matches('/');
    if trimmed.contains('\\') || trimmed.contains('\0') {
        return None;
    }
    let path = Path::new(trimmed);
    for comp in path.components() {
        match comp {
            Component::Normal(_) => {}
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(trimmed.to_string())
}

fn resolve_static_file(dist_dir: &Path, rel: &str) -> Option<PathBuf> {
    if rel.is_empty() {
        let index = dist_dir.join("index.html");
        return index.is_file().then_some(index);
    }

    let direct = dist_dir.join(rel);
    if direct.is_file() {
        return Some(direct);
    }

    // Next.js static export with trailingSlash: false emits `/code.html` for `/code`.
    let trimmed = rel.trim_end_matches('/');
    if !trimmed.is_empty() && !trimmed.contains('.') {
        let html_file = dist_dir.join(format!("{trimmed}.html"));
        if html_file.is_file() {
            return Some(html_file);
        }
        let dir_index = dist_dir.join(trimmed).join("index.html");
        if dir_index.is_file() {
            return Some(dir_index);
        }
    }

    None
}

async fn serve_file_response(
    path: &Path,
    rel: &str,
    is_head: bool,
    status: StatusCode,
) -> Response {
    let bytes = match tokio::fs::read(path).await {
        Ok(b) => b,
        Err(_) => {
            return (StatusCode::INTERNAL_SERVER_ERROR, "Failed to read asset").into_response()
        }
    };

    let content_type = detect_content_type(path);
    let cache_control = if rel.starts_with("_next/static/") || rel.starts_with("fonts/") {
        "public, max-age=31536000, immutable"
    } else if rel.starts_with("rankings/shards/") || content_type.starts_with("text/html") {
        "public, max-age=60, must-revalidate"
    } else {
        "public, max-age=3600"
    };

    let builder = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CACHE_CONTROL, cache_control)
        .header(header::CONTENT_LENGTH, bytes.len());

    if is_head {
        builder
            .body(Body::empty())
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
    } else {
        builder
            .body(Body::from(bytes))
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
    }
}

fn detect_content_type(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "application/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "mp4" => "video/mp4",
        "woff2" => "font/woff2",
        "xml" => "application/xml; charset=utf-8",
        "txt" => "text/plain; charset=utf-8",
        "ico" => "image/x-icon",
        "jsonb" | "glxb" => "application/octet-stream",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::sanitize_relative_path;

    #[test]
    fn percent_decodes_nextjs_dynamic_route_chunks_safely() {
        assert_eq!(
            sanitize_relative_path("/_next/static/chunks/app/models/%5Bslug%5D/page-abc.js")
                .as_deref(),
            Some("_next/static/chunks/app/models/[slug]/page-abc.js")
        );
        assert_eq!(
            sanitize_relative_path("/_next/static/chunks/app/providers/%5Bid%5D/page-xyz.js")
                .as_deref(),
            Some("_next/static/chunks/app/providers/[id]/page-xyz.js")
        );
    }

    #[test]
    fn rejects_encoded_traversal_null_and_backslash_paths() {
        assert!(sanitize_relative_path("/%2e%2e/secret.txt").is_none());
        assert!(sanitize_relative_path("/foo/%2e%2e/bar").is_none());
        assert!(sanitize_relative_path("/foo%00bar.js").is_none());
        assert!(sanitize_relative_path("/foo%5cbar.js").is_none());
    }
}
