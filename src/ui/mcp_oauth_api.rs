// [LAYER: UI]
//! MCP 2025-03-26 / 2025-06-18 Native OAuth 2.1 Authorization Server with:
//! - Stateless HMAC-SHA256 signed client registrations, authorization requests, codes & refresh tokens
//!   (100% resilient across Cloudflare Firecracker container restarts, rollovers, and horizontal scaling!)
//! - Mandatory PKCE S256 (RFC 7636) with constant-time verification
//! - RFC 8414 Authorization Server Metadata (`/.well-known/oauth-authorization-server`)
//! - RFC 7591 Dynamic Client Registration (`POST /oauth/register`) with strict anti-SSRF redirect URI policy
//! - RFC 8707 Resource Indicator validation (`resource=https://meowacc.com/mcp`)
//! - OAuth 2.1 Refresh Token Rotation (`grant_type=refresh_token`) with live active-tier re-verification
//! - RFC 7662 Token Introspection (`POST /oauth/introspect`)
//! - RFC 7009 Token Revocation (`POST /oauth/revoke`)

use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

use axum::{
    body::Bytes,
    extract::{Query, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    response::{IntoResponse, Redirect, Response},
    routing::{get, post},
    Json, Router,
};
use chrono::Utc;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::core::StudioService;
use crate::domain::{AccountTier, CreateScopedTokenRequest, OrgAuditEntry, SeatRole, StudioError};
use crate::plumbing::{constant_time_eq, sha256_hex};
use crate::ui::auth_api::extract_auth_principal;
use crate::ui::http_helpers::map_error;

const MAX_CONSUMED_JTIS: usize = 16_384;
const AUTH_REQUEST_TTL_MS: u64 = 15 * 60 * 1_000;
const AUTH_CODE_TTL_MS: u64 = 5 * 60 * 1_000;
const REFRESH_TOKEN_TTL_MS: u64 = 90 * 86_400 * 1_000;
const ISSUED_TOKEN_TTL_DAYS: u64 = 90;

const CLIENT_PREFIX: &str = "meow_cli_v1";
const REQ_PREFIX: &str = "meow_req_v1";
const CODE_PREFIX: &str = "meow_code_v1";
const REFRESH_PREFIX: &str = "meow_ref_v1";

const ALLOWED_NATIVE_SCHEMES: &[&str] = &[
    "cursor://",
    "vscode://",
    "vscode-insiders://",
    "windsurf://",
    "zed://",
    "claude://",
    "antigravity://",
    "heav3ns://",
    "kiro://",
    "trae://",
    "void://",
    "pearai://",
    "cline://",
    "roo://",
    "opencode://",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SignedClientClaims {
    n: String,
    u: Vec<String>,
    iat: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SignedAuthReqClaims {
    cid: String,
    cname: String,
    ruri: String,
    scopes: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    state: Option<String>,
    ch: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    res: Option<String>,
    exp: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SignedAuthCodeClaims {
    jti: String,
    cid: String,
    cname: String,
    ruri: String,
    ch: String,
    uid: String,
    oid: String,
    role: SeatRole,
    scopes: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    res: Option<String>,
    exp: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SignedRefreshClaims {
    jti: String,
    cid: String,
    cname: String,
    uid: String,
    oid: String,
    role: SeatRole,
    scopes: Vec<String>,
    exp: u64,
}

fn consumed_jtis() -> &'static RwLock<HashMap<String, u64>> {
    static STORE: OnceLock<RwLock<HashMap<String, u64>>> = OnceLock::new();
    STORE.get_or_init(|| RwLock::new(HashMap::new()))
}

fn claim_single_use_jti(jti: &str, expires_at_ms: u64) -> bool {
    let now = now_ms();
    let Ok(mut guard) = consumed_jtis().write() else {
        return false;
    };
    if guard.len() >= MAX_CONSUMED_JTIS {
        guard.retain(|_, exp| *exp > now);
    }
    if guard.contains_key(jti) {
        return false;
    }
    guard.insert(jti.to_string(), expires_at_ms);
    true
}

fn now_ms() -> u64 {
    Utc::now().timestamp_millis().max(0) as u64
}

fn oauth_signing_key() -> [u8; 32] {
    static KEY: OnceLock<[u8; 32]> = OnceLock::new();
    *KEY.get_or_init(|| {
        let seed = std::env::var("MEOWACC_OAUTH_STATE_SECRET")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                std::env::var("MEOWACC_INTERNAL_SECRET")
                    .ok()
                    .filter(|s| !s.trim().is_empty())
            })
            .unwrap_or_else(|| "meowacc-mcp-oauth21-local-dev-signing-key-v1".to_string());
        let mut hasher = Sha256::new();
        hasher.update(b"meowacc.mcp.oauth21.hmac.v1:");
        hasher.update(seed.as_bytes());
        let digest = hasher.finalize();
        let mut out = [0u8; 32];
        out.copy_from_slice(&digest);
        out
    })
}

fn hmac_sha256(key: &[u8; 32], msg: &[u8]) -> [u8; 32] {
    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..32 {
        ipad[i] ^= key[i];
        opad[i] ^= key[i];
    }
    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(msg);
    let inner_hash = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    let digest = outer.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

fn sign_token<T: Serialize>(prefix: &str, claims: &T) -> Result<String, String> {
    let json_bytes = serde_json::to_vec(claims).map_err(|e| e.to_string())?;
    let payload_b64 = encode_base64url_nopad(&json_bytes);
    let signing_input = format!("{prefix}.{payload_b64}");
    let mac = hmac_sha256(&oauth_signing_key(), signing_input.as_bytes());
    let sig_b64 = encode_base64url_nopad(&mac);
    Ok(format!("{signing_input}.{sig_b64}"))
}

fn verify_token<T: DeserializeOwned>(expected_prefix: &str, token: &str) -> Option<T> {
    let mut parts = token.trim().split('.');
    let prefix = parts.next()?;
    let payload_b64 = parts.next()?;
    let sig_b64 = parts.next()?;
    if parts.next().is_some() || prefix != expected_prefix {
        return None;
    }
    let signing_input = format!("{prefix}.{payload_b64}");
    let expected_mac = hmac_sha256(&oauth_signing_key(), signing_input.as_bytes());
    let provided_mac = decode_base64url_nopad(sig_b64)?;
    if provided_mac.len() != 32 || !constant_time_eq(&provided_mac, &expected_mac) {
        return None;
    }
    let payload_bytes = decode_base64url_nopad(payload_b64)?;
    serde_json::from_slice(&payload_bytes).ok()
}

pub fn mcp_oauth_router() -> Router<StudioService> {
    Router::new()
        .route(
            "/.well-known/oauth-authorization-server",
            get(oauth_server_metadata_handler).options(oauth_options_handler),
        )
        .route(
            "/oauth/register",
            post(oauth_dynamic_register_handler).options(oauth_options_handler),
        )
        .route("/oauth/authorize", get(oauth_authorize_redirect_handler))
        .route(
            "/oauth/token",
            post(oauth_token_exchange_handler).options(oauth_options_handler),
        )
        .route(
            "/oauth/introspect",
            post(oauth_introspect_token_handler).options(oauth_options_handler),
        )
        .route(
            "/oauth/revoke",
            post(oauth_revoke_token_handler).options(oauth_options_handler),
        )
        .route("/api/oauth/request", get(oauth_get_pending_request_handler))
        .route("/api/oauth/approve", post(oauth_approve_request_handler))
}

fn attach_oauth_cors(mut resp: Response) -> Response {
    let hdrs = resp.headers_mut();
    hdrs.insert(
        header::ACCESS_CONTROL_ALLOW_ORIGIN,
        HeaderValue::from_static("*"),
    );
    hdrs.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static("GET, POST, OPTIONS"),
    );
    hdrs.insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        HeaderValue::from_static("Content-Type, Accept, Authorization"),
    );
    hdrs.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp
}

async fn oauth_options_handler() -> Response {
    attach_oauth_cors(StatusCode::NO_CONTENT.into_response())
}

fn public_issuer(headers: &HeaderMap) -> String {
    if let Ok(explicit) = std::env::var("MEOWACC_PUBLIC_URL") {
        let trimmed = explicit.trim().trim_end_matches('/');
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    let host = headers
        .get("x-forwarded-host")
        .or_else(|| headers.get(header::HOST))
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("meowacc.com");
    let proto = headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| *s == "http" || *s == "https")
        .unwrap_or_else(|| {
            if host.starts_with("localhost") || host.starts_with("127.0.0.1") {
                "http"
            } else {
                "https"
            }
        });
    format!("{proto}://{host}")
}

/// Validates RFC 8707 `resource` indicator when provided by MCP 2025-06-18+ clients.
pub fn is_allowed_mcp_resource_indicator(raw: &str, issuer: &str) -> bool {
    let clean = raw.trim().trim_end_matches('/').to_ascii_lowercase();
    let expected_prod = "https://meowacc.com/mcp";
    let expected_issuer = format!(
        "{}/mcp",
        issuer.trim().trim_end_matches('/').to_ascii_lowercase()
    );
    let expected_issuer_root = issuer.trim().trim_end_matches('/').to_ascii_lowercase();
    clean == expected_prod
        || clean == "https://meowacc.com"
        || clean == "https://www.meowacc.com/mcp"
        || clean == expected_issuer
        || clean == expected_issuer_root
}

/// Validates an OAuth 2.1 redirect URI against SSRF & open-redirect attacks.
/// Allows ONLY loopback callbacks, non-private HTTPS callbacks, and verified native IDE schemes.
pub fn is_allowed_oauth_redirect_uri(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 512
        || trimmed.contains('#')
        || trimmed.chars().any(char::is_control)
    {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    if ALLOWED_NATIVE_SCHEMES
        .iter()
        .any(|scheme| lower.starts_with(scheme))
    {
        return trimmed.len() > 10;
    }
    if let Some(rest) = lower.strip_prefix("http://") {
        let authority = rest.split('/').next().unwrap_or("");
        let host = if authority.starts_with("[::1]") {
            "[::1]"
        } else {
            authority.split(':').next().unwrap_or("")
        };
        return host == "127.0.0.1" || host == "localhost" || host == "[::1]";
    }
    if let Some(rest) = lower.strip_prefix("https://") {
        let authority = rest.split('/').next().unwrap_or("");
        if authority.is_empty() || authority.contains('@') {
            return false;
        }
        let host = authority.split(':').next().unwrap_or("");
        if host.is_empty()
            || !host.contains('.')
            || host == "localhost"
            || host.starts_with("127.")
            || host.starts_with("10.")
            || host.starts_with("192.168.")
            || host.starts_with("169.254.")
            || host.ends_with(".internal")
            || host.ends_with(".local")
        {
            return false;
        }
        return true;
    }
    false
}

fn encode_base64url_nopad(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity((bytes.len() * 4).div_ceil(3));
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3f) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3f) as usize] as char);
        }
    }
    out
}

fn decode_base64url_nopad(raw: &str) -> Option<Vec<u8>> {
    fn val(b: u8) -> Option<u32> {
        match b {
            b'A'..=b'Z' => Some((b - b'A') as u32),
            b'a'..=b'z' => Some((b - b'a' + 26) as u32),
            b'0'..=b'9' => Some((b - b'0' + 52) as u32),
            b'-' => Some(62),
            b'_' => Some(63),
            _ => None,
        }
    }
    let bytes = raw.as_bytes();
    if bytes.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity((bytes.len() * 3) / 4);
    for chunk in bytes.chunks(4) {
        let v0 = val(chunk[0])?;
        let v1 = val(chunk[1])?;
        let v2 = if chunk.len() > 2 { val(chunk[2])? } else { 0 };
        let v3 = if chunk.len() > 3 { val(chunk[3])? } else { 0 };
        let triple = (v0 << 18) | (v1 << 12) | (v2 << 6) | v3;
        out.push(((triple >> 16) & 0xff) as u8);
        if chunk.len() > 2 {
            out.push(((triple >> 8) & 0xff) as u8);
        }
        if chunk.len() > 3 {
            out.push((triple & 0xff) as u8);
        }
    }
    Some(out)
}

pub fn pkce_s256(verifier: &str) -> String {
    let digest = Sha256::digest(verifier.as_bytes());
    encode_base64url_nopad(&digest)
}

fn is_valid_pkce_token(s: &str) -> bool {
    let len = s.len();
    (43..=128).contains(&len)
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~'))
}

fn normalize_requested_mcp_scopes(raw: Option<&str>) -> Vec<String> {
    const ALLOWED: &[&str] = &[
        "mcp:connect",
        "mcp:read",
        "telemetry:ingest",
        "rankings:pro",
    ];
    let mut out = Vec::new();
    if let Some(s) = raw {
        for part in s.split(|c: char| c.is_whitespace() || c == ',') {
            let clean = part.trim().to_ascii_lowercase();
            if ALLOWED.contains(&clean.as_str()) && !out.contains(&clean) {
                out.push(clean);
            }
        }
    }
    if out.is_empty() {
        out.push("mcp:connect".to_string());
        out.push("mcp:read".to_string());
        out.push("telemetry:ingest".to_string());
    }
    out
}

fn redirect_display_host(uri: &str) -> String {
    if let Some((scheme, rest)) = uri.split_once("://") {
        let host = rest.split('/').next().unwrap_or("");
        format!("{scheme}://{host}")
    } else {
        uri.to_string()
    }
}

fn url_encode_component(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn append_query_params(base_uri: &str, params: &[(&str, &str)]) -> String {
    let sep = if base_uri.contains('?') { '&' } else { '?' };
    let qs = params
        .iter()
        .map(|(k, v)| format!("{}={}", url_encode_component(k), url_encode_component(v)))
        .collect::<Vec<_>>()
        .join("&");
    format!("{base_uri}{sep}{qs}")
}

/// RFC 8414 OAuth 2.1 Authorization Server Metadata for MCP 2025-03-26 / 2025-06-18 discovery.
async fn oauth_server_metadata_handler(headers: HeaderMap) -> Response {
    let issuer = public_issuer(&headers);
    let payload = json!({
        "issuer": issuer,
        "authorization_endpoint": format!("{issuer}/oauth/authorize"),
        "token_endpoint": format!("{issuer}/oauth/token"),
        "registration_endpoint": format!("{issuer}/oauth/register"),
        "introspection_endpoint": format!("{issuer}/oauth/introspect"),
        "revocation_endpoint": format!("{issuer}/oauth/revoke"),
        "device_authorization_endpoint": format!("{issuer}/api/auth/device/start"),
        "response_types_supported": ["code"],
        "grant_types_supported": ["authorization_code", "refresh_token"],
        "code_challenge_methods_supported": ["S256"],
        "token_endpoint_auth_methods_supported": ["none", "client_secret_post"],
        "scopes_supported": ["mcp:connect", "mcp:read", "telemetry:ingest", "rankings:pro"],
        "resource_indicators_supported": true,
        "service_documentation": format!("{issuer}/harnesses#mcp-sync")
    });
    attach_oauth_cors((StatusCode::OK, Json(payload)).into_response())
}

#[derive(Debug, Deserialize)]
struct DynamicClientRegistrationRequest {
    #[serde(default)]
    client_name: Option<String>,
    #[serde(default)]
    redirect_uris: Vec<String>,
}

/// RFC 7591 Dynamic Client Registration issuing a stateless HMAC-SHA256 signed `client_id`
/// that verifies identically across container restarts and horizontal replicas.
async fn oauth_dynamic_register_handler(
    Json(req): Json<DynamicClientRegistrationRequest>,
) -> Response {
    if req.redirect_uris.is_empty() || req.redirect_uris.len() > 8 {
        return attach_oauth_cors(
            (
                StatusCode::BAD_REQUEST,
                Json(json!({
                    "error": "invalid_redirect_uri",
                    "error_description": "Provide between 1 and 8 valid loopback, HTTPS, or allowlisted IDE redirect_uris."
                })),
            )
                .into_response(),
        );
    }
    let mut clean_uris = Vec::with_capacity(req.redirect_uris.len());
    for u in &req.redirect_uris {
        let trimmed = u.trim();
        if !is_allowed_oauth_redirect_uri(trimmed) {
            return attach_oauth_cors(
                (
                    StatusCode::BAD_REQUEST,
                    Json(json!({
                        "error": "invalid_redirect_uri",
                        "error_description": format!("Redirect URI '{trimmed}' is not permitted by MEOW/ACC MCP OAuth policy.")
                    })),
                )
                    .into_response(),
            );
        }
        if !clean_uris
            .iter()
            .any(|existing: &String| existing == trimmed)
        {
            clean_uris.push(trimmed.to_string());
        }
    }

    let client_name = req
        .client_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 64 && !s.chars().any(char::is_control))
        .unwrap_or("MCP Coding Harness")
        .to_string();

    let created_at_secs = now_ms() / 1_000;
    let claims = SignedClientClaims {
        n: client_name.clone(),
        u: clean_uris.clone(),
        iat: created_at_secs,
    };
    let Ok(client_id) = sign_token(CLIENT_PREFIX, &claims) else {
        return oauth_token_err(
            StatusCode::INTERNAL_SERVER_ERROR,
            "server_error",
            "failed to sign client registration",
        );
    };

    attach_oauth_cors(
        (
            StatusCode::CREATED,
            Json(json!({
                "client_id": client_id,
                "client_name": client_name,
                "redirect_uris": clean_uris,
                "grant_types": ["authorization_code", "refresh_token"],
                "response_types": ["code"],
                "token_endpoint_auth_method": "none",
                "client_id_issued_at": created_at_secs
            })),
        )
            .into_response(),
    )
}

#[derive(Debug, Deserialize)]
struct AuthorizeQuery {
    response_type: Option<String>,
    client_id: Option<String>,
    redirect_uri: Option<String>,
    code_challenge: Option<String>,
    code_challenge_method: Option<String>,
    scope: Option<String>,
    state: Option<String>,
    resource: Option<String>,
}

/// OAuth 2.1 `/oauth/authorize`: validates signed client + redirect_uri + mandatory PKCE S256
/// + optional RFC 8707 `resource` indicator and redirects into `/auth/mcp?req=...`.
async fn oauth_authorize_redirect_handler(
    headers: HeaderMap,
    Query(q): Query<AuthorizeQuery>,
) -> Response {
    if q.response_type.as_deref().unwrap_or("") != "code" {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "error": "unsupported_response_type",
                "error_description": "Only response_type=code with PKCE S256 is supported."
            })),
        )
            .into_response();
    }
    let Some(client_id) = q
        .client_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return (
            StatusCode::BAD_REQUEST,
            Json(
                json!({ "error": "invalid_request", "error_description": "client_id is required" }),
            ),
        )
            .into_response();
    };
    let Some(redirect_uri) = q
        .redirect_uri
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "invalid_request", "error_description": "redirect_uri is required" })),
        )
            .into_response();
    };
    let Some(client) = verify_token::<SignedClientClaims>(CLIENT_PREFIX, client_id) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "error": "invalid_client",
                "error_description": "Unknown or invalid client_id. Register via POST /oauth/register first."
            })),
        )
            .into_response();
    };
    if !client.u.iter().any(|u| u == redirect_uri) {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "error": "invalid_redirect_uri",
                "error_description": "redirect_uri does not match registered client redirect_uris."
            })),
        )
            .into_response();
    }

    let issuer = public_issuer(&headers);
    let validated_resource = match q
        .resource
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(res) => {
            if !is_allowed_mcp_resource_indicator(res, &issuer) {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({
                        "error": "invalid_target",
                        "error_description": format!("Resource indicator '{res}' does not match https://meowacc.com/mcp.")
                    })),
                )
                    .into_response();
            }
            Some(res.to_string())
        }
        None => None,
    };

    let method = q.code_challenge_method.as_deref().unwrap_or("");
    let challenge = q.code_challenge.as_deref().unwrap_or("").trim();
    if method != "S256" || !is_valid_pkce_token(challenge) {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "error": "invalid_request",
                "error_description": "OAuth 2.1 requires code_challenge_method=S256 and a valid PKCE code_challenge."
            })),
        )
            .into_response();
    }

    let scopes = normalize_requested_mcp_scopes(q.scope.as_deref());
    let req_claims = SignedAuthReqClaims {
        cid: client_id.to_string(),
        cname: client.n,
        ruri: redirect_uri.to_string(),
        scopes,
        state: q.state.filter(|s| s.len() <= 256),
        ch: challenge.to_string(),
        res: validated_resource,
        exp: now_ms() + AUTH_REQUEST_TTL_MS,
    };
    let Ok(request_token) = sign_token(REQ_PREFIX, &req_claims) else {
        return oauth_token_err(
            StatusCode::INTERNAL_SERVER_ERROR,
            "server_error",
            "failed to sign authorization request",
        );
    };

    Redirect::temporary(&format!(
        "/auth/mcp?req={}",
        url_encode_component(&request_token)
    ))
    .into_response()
}

#[derive(Debug, Deserialize)]
struct PendingReqQuery {
    req: String,
}

#[derive(Debug, Serialize)]
struct PendingReqView {
    request_id: String,
    client_name: String,
    redirect_host: String,
    scopes: Vec<String>,
    expires_in_seconds: u64,
}

/// Returns sanitized OAuth request metadata for the `/auth/mcp` browser authorization screen.
async fn oauth_get_pending_request_handler(Query(q): Query<PendingReqQuery>) -> Response {
    let now = now_ms();
    let Some(req) =
        verify_token::<SignedAuthReqClaims>(REQ_PREFIX, q.req.trim()).filter(|r| r.exp > now)
    else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({
                "error": "request_expired",
                "message": "Authorization request expired or invalid. Re-initiate sign-in from your MCP harness."
            })),
        )
            .into_response();
    };
    let view = PendingReqView {
        request_id: q.req.trim().to_string(),
        client_name: req.cname,
        redirect_host: redirect_display_host(&req.ruri),
        scopes: req.scopes,
        expires_in_seconds: req.exp.saturating_sub(now) / 1_000,
    };
    let mut resp = (StatusCode::OK, Json(view)).into_response();
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp
}

#[derive(Debug, Deserialize)]
struct ApproveOAuthRequest {
    request_id: String,
    #[serde(default)]
    org_id: Option<String>,
    #[serde(default)]
    scopes: Option<Vec<String>>,
    #[serde(default)]
    deny: bool,
}

/// Approves (or denies) a pending OAuth 2.1 MCP authorization request from an authenticated
/// browser session, strictly enforcing that the selected workspace has an active tier attached.
async fn oauth_approve_request_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    method: Method,
    Json(body): Json<ApproveOAuthRequest>,
) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &method) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };

    let now = now_ms();
    let Some(pending) = verify_token::<SignedAuthReqClaims>(REQ_PREFIX, body.request_id.trim())
        .filter(|r| r.exp > now)
    else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({
                "error": "request_expired",
                "message": "Authorization request not found or expired."
            })),
        )
            .into_response();
    };

    if body.deny {
        let mut params = vec![("error", "access_denied")];
        if let Some(ref st) = pending.state {
            params.push(("state", st.as_str()));
        }
        return (
            StatusCode::OK,
            Json(json!({
                "approved": false,
                "redirect_url": append_query_params(&pending.ruri, &params)
            })),
        )
            .into_response();
    }

    let user = match service.ledger().get_user(&principal.account_id) {
        Ok(u) => u,
        Err(e) => return map_error(e),
    };
    let target_org_id = body
        .org_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&principal.active_org_id)
        .to_string();
    if !user.org_ids.iter().any(|id| id == &target_org_id) {
        return map_error(StudioError::Forbidden(
            "selected workspace is not linked to your account".to_string(),
        ));
    }
    let org = match service.ledger().get_org(&target_org_id) {
        Ok(o) => o,
        Err(e) => return map_error(e),
    };
    let (tier_subscribed, subscription_status, _, _) =
        service.resolve_onboarding_flags(&org.org_id, org.tier);
    if !tier_subscribed {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({
                "error": "tier_required",
                "message": format!(
                    "Workspace '{}' has subscription status '{}' — attach Solo ($0), Studio, or Enterprise before authorizing MCP.",
                    org.name,
                    subscription_status.as_str()
                ),
                "plan_activation_url": "/onboarding/plan"
            })),
        )
            .into_response();
    }

    // Allow least-privilege scope narrowing (strictly a non-empty subset of requested scopes).
    let granted_scopes: Vec<String> = match body.scopes {
        Some(chosen) if !chosen.is_empty() => {
            let narrowed: Vec<String> = chosen
                .into_iter()
                .map(|s| s.trim().to_ascii_lowercase())
                .filter(|s| pending.scopes.iter().any(|allowed| allowed == s))
                .collect();
            if narrowed.is_empty() {
                pending.scopes.clone()
            } else {
                narrowed
            }
        }
        _ => pending.scopes.clone(),
    };

    let code_claims = SignedAuthCodeClaims {
        jti: Uuid::new_v4().simple().to_string(),
        cid: pending.cid,
        cname: pending.cname,
        ruri: pending.ruri.clone(),
        ch: pending.ch,
        uid: principal.account_id,
        oid: org.org_id.clone(),
        role: principal.role,
        scopes: granted_scopes,
        res: pending.res,
        exp: now + AUTH_CODE_TTL_MS,
    };
    let Ok(code) = sign_token(CODE_PREFIX, &code_claims) else {
        return oauth_token_err(
            StatusCode::INTERNAL_SERVER_ERROR,
            "server_error",
            "failed to sign authorization code",
        );
    };

    let mut params = vec![("code", code.as_str())];
    if let Some(ref st) = pending.state {
        params.push(("state", st.as_str()));
    }
    let redirect_url = append_query_params(&pending.ruri, &params);
    (
        StatusCode::OK,
        Json(json!({
            "approved": true,
            "org_id": org.org_id,
            "org_name": org.name,
            "tier": org.tier,
            "redirect_url": redirect_url
        })),
    )
        .into_response()
}

#[derive(Debug, Default, Deserialize)]
struct TokenExchangeInput {
    #[serde(default)]
    grant_type: String,
    #[serde(default)]
    code: String,
    #[serde(default)]
    refresh_token: String,
    #[serde(default)]
    client_id: String,
    #[serde(default)]
    redirect_uri: String,
    #[serde(default)]
    code_verifier: String,
    #[serde(default)]
    resource: String,
}

fn parse_form_urlencoded(raw: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for pair in raw.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        map.insert(percent_decode(k), percent_decode(v));
    }
    map
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
        } else if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (
                (bytes[i + 1] as char).to_digit(16),
                (bytes[i + 2] as char).to_digit(16),
            ) {
                out.push(((h << 4) | l) as u8);
                i += 3;
                continue;
            }
            out.push(bytes[i]);
            i += 1;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn oauth_token_err(status: StatusCode, code: &str, desc: impl Into<String>) -> Response {
    attach_oauth_cors(
        (
            status,
            Json(json!({
                "error": code,
                "error_description": desc.into()
            })),
        )
            .into_response(),
    )
}

#[allow(clippy::too_many_arguments)]
fn mint_oauth_token_response(
    service: &StudioService,
    account_id: &str,
    org_id: &str,
    role: SeatRole,
    client_id: &str,
    client_name: &str,
    scopes: &[String],
) -> Response {
    let org = match service.ledger().get_org(org_id) {
        Ok(o) => o,
        Err(_) => {
            return oauth_token_err(
                StatusCode::FORBIDDEN,
                "access_denied",
                "Workspace is no longer available.",
            )
        }
    };
    let (tier_subscribed, subscription_status, _, _) =
        service.resolve_onboarding_flags(&org.org_id, org.tier);
    if !tier_subscribed {
        return oauth_token_err(
            StatusCode::FORBIDDEN,
            "access_denied",
            format!(
                "Workspace '{}' no longer has an active tier attached (status: {}).",
                org.name,
                subscription_status.as_str()
            ),
        );
    }

    let user = match service.ledger().get_user(account_id) {
        Ok(u) => u,
        Err(_) => {
            return oauth_token_err(
                StatusCode::BAD_REQUEST,
                "invalid_grant",
                "User account not found.",
            )
        }
    };
    let synthetic_principal = crate::domain::AuthPrincipal {
        account_id: user.account_id.clone(),
        email: user.email,
        display_name: user.display_name,
        active_org_id: org.org_id.clone(),
        role,
        permissions: crate::domain::permissions_for_role(role),
        session_id: None,
        token_id: None,
        bound_seat_id: None,
        bound_install_hash: None,
        is_cookie_auth: false,
    };

    let label = format!("MCP OAuth: {client_name}")
        .chars()
        .take(64)
        .collect::<String>();
    let issued = match service.auth_issue_scoped_token(
        &synthetic_principal,
        CreateScopedTokenRequest {
            label,
            scopes: Some(scopes.to_vec()),
            expires_in_days: Some(ISSUED_TOKEN_TTL_DAYS),
        },
    ) {
        Ok(tok) => tok,
        Err(err) => {
            return oauth_token_err(
                StatusCode::INTERNAL_SERVER_ERROR,
                "server_error",
                err.to_string(),
            )
        }
    };

    let refresh_claims = SignedRefreshClaims {
        jti: Uuid::new_v4().simple().to_string(),
        cid: client_id.to_string(),
        cname: client_name.to_string(),
        uid: user.account_id,
        oid: org.org_id.clone(),
        role,
        scopes: issued.scopes.clone(),
        exp: now_ms() + REFRESH_TOKEN_TTL_MS,
    };
    let refresh_token = sign_token(REFRESH_PREFIX, &refresh_claims).unwrap_or_default();

    let tier_slug = match org.tier {
        AccountTier::Solo => "solo",
        AccountTier::Native => "native",
        AccountTier::Studio => "studio",
        AccountTier::Enterprise => "enterprise",
    };
    attach_oauth_cors(
        (
            StatusCode::OK,
            Json(json!({
                "access_token": issued.bearer_token,
                "refresh_token": refresh_token,
                "token_type": "Bearer",
                "expires_in": ISSUED_TOKEN_TTL_DAYS * 86_400,
                "scope": issued.scopes.join(" "),
                "token_id": issued.token_id,
                "org_id": org.org_id,
                "org_name": org.name,
                "tier": tier_slug,
                "subscription_status": subscription_status.as_str()
            })),
        )
            .into_response(),
    )
}

/// OAuth 2.1 `/oauth/token`: supports both `authorization_code` (with mandatory PKCE S256 &
/// single-use JTI replay protection) and `refresh_token` rotation (re-verifying active tier live).
async fn oauth_token_exchange_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let ct = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();

    let input = if ct.contains("application/json") {
        match serde_json::from_slice::<TokenExchangeInput>(&body) {
            Ok(v) => v,
            Err(_) => {
                return oauth_token_err(
                    StatusCode::BAD_REQUEST,
                    "invalid_request",
                    "malformed JSON token request",
                )
            }
        }
    } else {
        let raw = String::from_utf8_lossy(&body);
        let form = parse_form_urlencoded(&raw);
        TokenExchangeInput {
            grant_type: form.get("grant_type").cloned().unwrap_or_default(),
            code: form.get("code").cloned().unwrap_or_default(),
            refresh_token: form.get("refresh_token").cloned().unwrap_or_default(),
            client_id: form.get("client_id").cloned().unwrap_or_default(),
            redirect_uri: form.get("redirect_uri").cloned().unwrap_or_default(),
            code_verifier: form.get("code_verifier").cloned().unwrap_or_default(),
            resource: form.get("resource").cloned().unwrap_or_default(),
        }
    };

    let issuer = public_issuer(&headers);
    if !input.resource.trim().is_empty()
        && !is_allowed_mcp_resource_indicator(input.resource.trim(), &issuer)
    {
        return oauth_token_err(
            StatusCode::BAD_REQUEST,
            "invalid_target",
            "Resource indicator does not match https://meowacc.com/mcp.",
        );
    }

    let now = now_ms();
    match input.grant_type.trim() {
        "authorization_code" => {
            if input.code.trim().is_empty() || !is_valid_pkce_token(input.code_verifier.trim()) {
                return oauth_token_err(
                    StatusCode::BAD_REQUEST,
                    "invalid_request",
                    "code and a valid PKCE code_verifier (43..=128 chars) are required.",
                );
            }
            let Some(entry) = verify_token::<SignedAuthCodeClaims>(CODE_PREFIX, input.code.trim())
                .filter(|c| c.exp > now)
            else {
                return oauth_token_err(
                    StatusCode::BAD_REQUEST,
                    "invalid_grant",
                    "Authorization code is invalid or expired.",
                );
            };
            if !claim_single_use_jti(&entry.jti, entry.exp) {
                return oauth_token_err(
                    StatusCode::BAD_REQUEST,
                    "invalid_grant",
                    "Authorization code has already been used.",
                );
            }
            if entry.cid != input.client_id.trim() || entry.ruri != input.redirect_uri.trim() {
                return oauth_token_err(
                    StatusCode::BAD_REQUEST,
                    "invalid_grant",
                    "client_id or redirect_uri did not match authorization request.",
                );
            }
            let computed_challenge = pkce_s256(input.code_verifier.trim());
            if !constant_time_eq(computed_challenge.as_bytes(), entry.ch.as_bytes()) {
                return oauth_token_err(
                    StatusCode::BAD_REQUEST,
                    "invalid_grant",
                    "PKCE S256 code_verifier verification failed.",
                );
            }
            mint_oauth_token_response(
                &service,
                &entry.uid,
                &entry.oid,
                entry.role,
                &entry.cid,
                &entry.cname,
                &entry.scopes,
            )
        }
        "refresh_token" => {
            let Some(ref_claims) =
                verify_token::<SignedRefreshClaims>(REFRESH_PREFIX, input.refresh_token.trim())
                    .filter(|c| c.exp > now)
            else {
                return oauth_token_err(
                    StatusCode::BAD_REQUEST,
                    "invalid_grant",
                    "Refresh token is invalid or expired.",
                );
            };
            if !input.client_id.trim().is_empty() && ref_claims.cid != input.client_id.trim() {
                return oauth_token_err(
                    StatusCode::BAD_REQUEST,
                    "invalid_grant",
                    "client_id does not match refresh token.",
                );
            }
            if !claim_single_use_jti(&ref_claims.jti, ref_claims.exp) {
                return oauth_token_err(
                    StatusCode::BAD_REQUEST,
                    "invalid_grant",
                    "Refresh token has already been rotated.",
                );
            }
            mint_oauth_token_response(
                &service,
                &ref_claims.uid,
                &ref_claims.oid,
                ref_claims.role,
                &ref_claims.cid,
                &ref_claims.cname,
                &ref_claims.scopes,
            )
        }
        _ => oauth_token_err(
            StatusCode::BAD_REQUEST,
            "unsupported_grant_type",
            "Supported grant_types: authorization_code, refresh_token.",
        ),
    }
}

#[derive(Debug, Default, Deserialize)]
struct TokenParamInput {
    #[serde(default)]
    token: String,
}

fn extract_token_param(headers: &HeaderMap, body: &Bytes) -> String {
    let ct = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ct.contains("application/json") {
        serde_json::from_slice::<TokenParamInput>(body)
            .map(|r| r.token)
            .unwrap_or_default()
    } else {
        let raw = String::from_utf8_lossy(body);
        parse_form_urlencoded(&raw)
            .get("token")
            .cloned()
            .unwrap_or_default()
    }
}

/// RFC 7662 Token Introspection: reports live active state, attached tier, and MCP quotas.
async fn oauth_introspect_token_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let raw_token = extract_token_param(&headers, &body);
    let trimmed = raw_token.trim();
    if trimmed.is_empty() {
        return attach_oauth_cors(
            (StatusCode::OK, Json(json!({ "active": false }))).into_response(),
        );
    }
    match service.authenticate_mcp_token(trimmed, false) {
        Ok(ctx) => attach_oauth_cors(
            (
                StatusCode::OK,
                Json(json!({
                    "active": true,
                    "sub": ctx.account_id,
                    "username": ctx.display_name,
                    "org_id": ctx.org_id,
                    "org_name": ctx.org_name,
                    "tier": ctx.tier,
                    "tier_label": ctx.limits.tier_label,
                    "subscription_status": ctx.subscription_status,
                    "scope": ctx.scopes.join(" "),
                    "token_type": "Bearer",
                    "limits": ctx.limits
                })),
            )
                .into_response(),
        ),
        Err(StudioError::Forbidden(reason)) => attach_oauth_cors(
            (
                StatusCode::OK,
                Json(json!({
                    "active": false,
                    "inactive_reason": reason
                })),
            )
                .into_response(),
        ),
        Err(_) => {
            attach_oauth_cors((StatusCode::OK, Json(json!({ "active": false }))).into_response())
        }
    }
}

/// RFC 7009 Token Revocation endpoint so MCP clients can cleanly disconnect & invalidate their token.
async fn oauth_revoke_token_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let raw_token = extract_token_param(&headers, &body);
    let trimmed = raw_token.trim();
    if !trimmed.is_empty() {
        let digest = sha256_hex(trimmed.as_bytes());
        if let Some(tok) = service.ledger().find_scoped_token_by_hash(&digest) {
            let _ = service
                .ledger()
                .revoke_scoped_token(&tok.org_id, &tok.token_id);
            let _ = service.ledger().record_org_audit(OrgAuditEntry {
                id: format!("aud_{}", &Uuid::new_v4().simple().to_string()[..10]),
                org_id: tok.org_id,
                action: "mcp_oauth_token_revoked".to_string(),
                actor: "oauth_client".to_string(),
                detail: format!("Revoked MCP OAuth token '{}'", tok.token_id),
                created_at: Utc::now(),
            });
        }
    }
    attach_oauth_cors((StatusCode::OK, Json(json!({ "revoked": true }))).into_response())
}

#[cfg(test)]
mod tests {
    use super::{
        is_allowed_mcp_resource_indicator, is_allowed_oauth_redirect_uri, pkce_s256, sign_token,
        verify_token, SignedClientClaims, CLIENT_PREFIX,
    };

    #[test]
    fn pkce_s256_matches_rfc7636_vector() {
        assert_eq!(
            pkce_s256("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn stateless_signed_tokens_roundtrip_and_reject_tampering() {
        let claims = SignedClientClaims {
            n: "Claude Code".to_string(),
            u: vec!["http://127.0.0.1:43123/callback".to_string()],
            iat: 1_765_000_000,
        };
        let tok = sign_token(CLIENT_PREFIX, &claims).expect("sign");
        let parsed: SignedClientClaims = verify_token(CLIENT_PREFIX, &tok).expect("verify");
        assert_eq!(parsed.n, "Claude Code");
        assert!(verify_token::<SignedClientClaims>(CLIENT_PREFIX, &format!("{tok}x")).is_none());
    }

    #[test]
    fn redirect_uri_and_resource_indicator_policies_block_ssrf_and_mismatch() {
        assert!(is_allowed_oauth_redirect_uri(
            "http://127.0.0.1:43123/callback"
        ));
        assert!(is_allowed_oauth_redirect_uri(
            "http://localhost:8976/oauth/cb"
        ));
        assert!(is_allowed_oauth_redirect_uri(
            "cursor://anysphere.cursor-mcp/callback"
        ));
        assert!(is_allowed_oauth_redirect_uri(
            "vscode://meowacc.mcp/callback"
        ));
        assert!(is_allowed_oauth_redirect_uri(
            "https://claude.ai/api/mcp/auth_callback"
        ));

        assert!(!is_allowed_oauth_redirect_uri("javascript:alert(1)"));
        assert!(!is_allowed_oauth_redirect_uri("http://evil.example/cb"));
        assert!(!is_allowed_oauth_redirect_uri(
            "https://169.254.169.254/latest/meta-data"
        ));
        assert!(!is_allowed_oauth_redirect_uri("https://10.0.0.1/internal"));
        assert!(!is_allowed_oauth_redirect_uri("file:///etc/passwd"));

        assert!(is_allowed_mcp_resource_indicator(
            "https://meowacc.com/mcp",
            "https://meowacc.com"
        ));
        assert!(!is_allowed_mcp_resource_indicator(
            "https://evil.example/mcp",
            "https://meowacc.com"
        ));
    }
}
