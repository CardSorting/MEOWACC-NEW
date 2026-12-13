// [LAYER: UI]
//! Google OAuth 2.0 (Authorization Code + PKCE S256 + HMAC-SHA256 signed state + single-use
//! HttpOnly nonce cookie) for MEOW/ACC web accounts and HEAV3NS-CODE desktop device linking.
//! Ported from GALXAI's `src/ui/auth_google_oauth.rs`.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use axum::{
    extract::{Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Redirect, Response},
    Json,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::core::StudioService;
use crate::plumbing::{constant_time_eq_fixed, hmac_sha256, random_session_token};
use crate::ui::auth_cookies::{build_session_cookie, is_secure_cookie_request};

const GOOGLE_AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const GOOGLE_TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const GOOGLE_USERINFO_URL: &str = "https://openidconnect.googleapis.com/v1/userinfo";
const GOOGLE_OAUTH_NONCE_COOKIE: &str = "meow_google_oauth_nonce";
const GOOGLE_OAUTH_STATE_TTL_SECS: i64 = 600;
const GOOGLE_OAUTH_MAX_REPLAY_ENTRIES: usize = 2048;

#[derive(Debug, Clone)]
struct GoogleOAuthConfig {
    client_id: String,
    client_secret: String,
    redirect_uri: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GoogleOAuthStartQuery {
    #[serde(default)]
    pub return_to: Option<String>,
    #[serde(default)]
    pub mode: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GoogleOAuthCallbackQuery {
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct GoogleOAuthStatePayload {
    nonce: String,
    return_to: String,
    mode: String,
    exp: i64,
}

fn first_non_empty_env(keys: &[&str]) -> Option<String> {
    for key in keys {
        if let Ok(val) = std::env::var(key) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn infer_public_origin(headers: &HeaderMap) -> String {
    if let Some(explicit) = first_non_empty_env(&["MEOWACC_PUBLIC_URL", "MEOWACC_PUBLIC_ORIGIN"]) {
        return explicit.trim_end_matches('/').to_string();
    }
    let host = headers
        .get("x-forwarded-host")
        .or_else(|| headers.get(header::HOST))
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("meowacc.com");
    let scheme = if is_secure_cookie_request(headers) {
        "https"
    } else {
        "http"
    };
    format!("{scheme}://{host}")
}

fn load_google_oauth_config(headers: &HeaderMap) -> Option<GoogleOAuthConfig> {
    let client_id = first_non_empty_env(&[
        "MEOWACC_GOOGLE_CLIENT_ID",
        "GOOGLE_OAUTH_CLIENT_ID",
        "GOOGLE_CLIENT_ID",
    ])?;
    let client_secret = first_non_empty_env(&[
        "MEOWACC_GOOGLE_CLIENT_SECRET",
        "GOOGLE_OAUTH_CLIENT_SECRET",
        "GOOGLE_CLIENT_SECRET",
    ])?;
    let redirect_uri = first_non_empty_env(&["MEOWACC_GOOGLE_REDIRECT_URI", "GOOGLE_REDIRECT_URI"])
        .unwrap_or_else(|| format!("{}/api/auth/google/callback", infer_public_origin(headers)));
    Some(GoogleOAuthConfig {
        client_id,
        client_secret,
        redirect_uri,
    })
}

/// Returns true when both Google OAuth client ID and client secret are configured.
pub fn is_google_oauth_configured() -> bool {
    first_non_empty_env(&[
        "MEOWACC_GOOGLE_CLIENT_ID",
        "GOOGLE_OAUTH_CLIENT_ID",
        "GOOGLE_CLIENT_ID",
    ])
    .is_some()
        && first_non_empty_env(&[
            "MEOWACC_GOOGLE_CLIENT_SECRET",
            "GOOGLE_OAUTH_CLIENT_SECRET",
            "GOOGLE_CLIENT_SECRET",
        ])
        .is_some()
}

fn oauth_state_signing_key() -> Vec<u8> {
    if let Some(secret) =
        first_non_empty_env(&["MEOWACC_OAUTH_STATE_SECRET", "MEOWACC_INTERNAL_SECRET"])
    {
        return secret.into_bytes();
    }
    static EPHEMERAL_DEV_KEY: OnceLock<[u8; 32]> = OnceLock::new();
    let key = EPHEMERAL_DEV_KEY.get_or_init(|| {
        let raw = random_session_token("meow_oauth_state_key_");
        let digest = Sha256::digest(raw.as_bytes());
        let mut out = [0u8; 32];
        out.copy_from_slice(&digest);
        out
    });
    key.to_vec()
}

fn encode_b64url(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0];
        let b1 = if chunk.len() > 1 { chunk[1] } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] } else { 0 };
        out.push(TABLE[(b0 >> 2) as usize] as char);
        out.push(TABLE[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[(((b1 & 0x0f) << 2) | (b2 >> 6)) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(TABLE[(b2 & 0x3f) as usize] as char);
        }
    }
    out
}

fn decode_b64url(input: &str) -> Option<Vec<u8>> {
    fn val(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'-' => Some(62),
            b'_' => Some(63),
            _ => None,
        }
    }
    let bytes = input.as_bytes();
    if bytes.is_empty() || bytes.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity((bytes.len() * 3) / 4);
    for chunk in bytes.chunks(4) {
        let v0 = val(chunk[0])?;
        let v1 = val(chunk[1])?;
        out.push((v0 << 2) | (v1 >> 4));
        if chunk.len() >= 3 {
            let v2 = val(chunk[2])?;
            out.push((v1 << 4) | (v2 >> 2));
            if chunk.len() == 4 {
                let v3 = val(chunk[3])?;
                out.push((v2 << 6) | v3);
            }
        }
    }
    Some(out)
}

fn url_encode_component(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 16);
    for &b in raw.as_bytes() {
        let safe = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~');
        if safe {
            out.push(b as char);
        } else {
            out.push('%');
            out.push_str(&format!("{b:02X}"));
        }
    }
    out
}

fn sanitize_google_mode(raw: Option<&str>) -> String {
    match raw.map(str::trim).unwrap_or("login") {
        "signup" => "signup".to_string(),
        _ => "login".to_string(),
    }
}

fn is_analytics_return_to(return_to: &str) -> bool {
    let path_only = return_to.split(['?', '#']).next().unwrap_or(return_to);
    path_only == "/analytics" || path_only.starts_with("/analytics/")
}

fn resolve_google_post_auth_destination(
    return_to: &str,
    mode: &str,
    is_new_account: bool,
    tier_subscribed: bool,
) -> String {
    let is_device_flow = return_to.starts_with("/auth/device");
    let is_mcp_oauth_flow = return_to.starts_with("/auth/mcp");
    if is_device_flow {
        return_to.to_string()
    } else if is_new_account && !tier_subscribed {
        if return_to.starts_with("/onboarding") {
            return_to.to_string()
        } else if is_mcp_oauth_flow
            || return_to.starts_with("/harnesses")
            || is_analytics_return_to(return_to)
        {
            format!(
                "/onboarding/plan?return_to={}",
                url_encode_component(return_to)
            )
        } else {
            "/onboarding/plan".to_string()
        }
    } else {
        sanitize_google_return_to(Some(return_to), mode)
    }
}

/// Validates and normalizes `return_to` to prevent open-redirect attacks while supporting
/// MEOW/ACC workspace routes and `/auth/device?code=MEOW-XXXXXX` desktop linking.
fn sanitize_google_return_to(raw: Option<&str>, mode: &str) -> String {
    let default_target = if mode == "signup" {
        "/onboarding/plan"
    } else {
        "/account"
    };
    let Some(candidate) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return default_target.to_string();
    };
    if candidate.len() > 512
        || !candidate.starts_with('/')
        || candidate.starts_with("//")
        || candidate.contains("://")
        || candidate.contains('\\')
        || candidate.chars().any(char::is_control)
    {
        return default_target.to_string();
    }
    let path_only = candidate.split(['?', '#']).next().unwrap_or(candidate);
    let allowed_prefix = path_only == "/account"
        || path_only.starts_with("/account/")
        || path_only == "/ops"
        || path_only.starts_with("/ops/")
        || path_only == "/onboarding"
        || path_only.starts_with("/onboarding/")
        || path_only == "/settings"
        || path_only.starts_with("/settings/")
        || path_only == "/pricing"
        || path_only.starts_with("/pricing/")
        || path_only == "/rankings"
        || path_only.starts_with("/rankings/")
        || path_only == "/analytics"
        || path_only.starts_with("/analytics/")
        || path_only == "/harnesses"
        || path_only.starts_with("/harnesses/")
        || path_only == "/auth/device"
        || path_only == "/auth/mcp";
    if !allowed_prefix {
        return default_target.to_string();
    }
    candidate.to_string()
}

fn sign_google_state(payload: &GoogleOAuthStatePayload) -> Result<String, String> {
    let encoded = serde_json::to_vec(payload).map_err(|e| e.to_string())?;
    let sig = hmac_sha256(&oauth_state_signing_key(), &encoded);
    Ok(format!(
        "{}.{}",
        encode_b64url(&encoded),
        encode_b64url(&sig)
    ))
}

fn verify_google_state(token: &str, now_unix: i64) -> Option<GoogleOAuthStatePayload> {
    let (body_b64, sig_b64) = token.split_once('.')?;
    let body = decode_b64url(body_b64)?;
    let sig = decode_b64url(sig_b64)?;
    if sig.len() != 32 {
        return None;
    }
    let expected = hmac_sha256(&oauth_state_signing_key(), &body);
    if !constant_time_eq_fixed(&sig, &expected) {
        return None;
    }
    let payload: GoogleOAuthStatePayload = serde_json::from_slice(&body).ok()?;
    if payload.exp < now_unix || payload.nonce.len() < 16 {
        return None;
    }
    Some(payload)
}

fn pkce_s256_challenge(verifier: &str) -> String {
    let digest = Sha256::digest(verifier.as_bytes());
    encode_b64url(&digest)
}

fn build_google_nonce_cookie(
    nonce: &str,
    verifier: &str,
    secure: bool,
) -> Result<HeaderValue, String> {
    let secure_attr = if secure { "; Secure" } else { "" };
    let value = format!(
        "{GOOGLE_OAUTH_NONCE_COOKIE}={nonce}.{verifier}; Path=/api/auth/google; HttpOnly; SameSite=Lax; Max-Age={GOOGLE_OAUTH_STATE_TTL_SECS}{secure_attr}"
    );
    HeaderValue::from_str(&value).map_err(|e| e.to_string())
}

fn build_clear_google_nonce_cookie(secure: bool) -> HeaderValue {
    if secure {
        HeaderValue::from_static(
            "meow_google_oauth_nonce=; Path=/api/auth/google; HttpOnly; SameSite=Lax; Max-Age=0; Secure",
        )
    } else {
        HeaderValue::from_static(
            "meow_google_oauth_nonce=; Path=/api/auth/google; HttpOnly; SameSite=Lax; Max-Age=0",
        )
    }
}

fn extract_google_nonce_cookie(headers: &HeaderMap) -> Option<(String, String)> {
    for raw_hdr in headers.get_all(header::COOKIE) {
        let Ok(cookie_str) = raw_hdr.to_str() else {
            continue;
        };
        for pair in cookie_str.split(';') {
            let trimmed = pair.trim();
            if let Some(val) = trimmed.strip_prefix("meow_google_oauth_nonce=") {
                let (nonce, verifier) = val.trim().split_once('.')?;
                if nonce.len() >= 16 && verifier.len() >= 32 {
                    return Some((nonce.to_string(), verifier.to_string()));
                }
            }
        }
    }
    None
}

fn consume_google_oauth_nonce(nonce: &str, now_unix: i64) -> bool {
    static USED_NONCES: OnceLock<Mutex<HashMap<String, i64>>> = OnceLock::new();
    let map = USED_NONCES.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = map.lock().unwrap_or_else(|e| e.into_inner());
    guard.retain(|_, exp| *exp >= now_unix);
    if guard.contains_key(nonce) {
        return false;
    }
    if guard.len() >= GOOGLE_OAUTH_MAX_REPLAY_ENTRIES {
        guard.clear();
    }
    guard.insert(nonce.to_string(), now_unix + GOOGLE_OAUTH_STATE_TTL_SECS);
    true
}

fn redirect_auth_error(
    mode: &str,
    code: &str,
    return_to: Option<&str>,
    secure: bool,
    clear_nonce: bool,
) -> Response {
    let safe_mode = sanitize_google_mode(Some(mode));
    let mut location = format!(
        "/auth?mode={safe_mode}&google_error={}",
        url_encode_component(code)
    );
    if let Some(rt) = return_to.filter(|s| !s.is_empty()) {
        let safe_rt = sanitize_google_return_to(Some(rt), &safe_mode);
        location.push_str("&return_to=");
        location.push_str(&url_encode_component(&safe_rt));
    }
    let mut resp = Redirect::to(&location).into_response();
    if clear_nonce {
        resp.headers_mut()
            .append(header::SET_COOKIE, build_clear_google_nonce_cookie(secure));
    }
    resp
}

fn oauth_http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|e| format!("failed to build oauth http client: {e}"))
}

/// `GET /api/auth/google/config` — reports whether Google OAuth is active on this server.
pub async fn google_oauth_config_handler() -> Response {
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "configured": is_google_oauth_configured()
        })),
    )
        .into_response()
}

/// `GET /api/auth/google/start` — generates PKCE S256 + signed state + HttpOnly nonce cookie,
/// then redirects the browser to Google's OAuth 2.0 authorization screen.
pub async fn google_oauth_start_handler(
    headers: HeaderMap,
    Query(query): Query<GoogleOAuthStartQuery>,
) -> Response {
    let mode = sanitize_google_mode(query.mode.as_deref());
    let return_to = sanitize_google_return_to(query.return_to.as_deref(), &mode);
    let secure = is_secure_cookie_request(&headers);

    let Some(cfg) = load_google_oauth_config(&headers) else {
        return redirect_auth_error(&mode, "not_configured", Some(&return_to), secure, false);
    };

    let nonce = random_session_token("gn_");
    let code_verifier = random_session_token("gv_");
    let code_challenge = pkce_s256_challenge(&code_verifier);
    let exp = chrono::Utc::now().timestamp() + GOOGLE_OAUTH_STATE_TTL_SECS;

    let state = match sign_google_state(&GoogleOAuthStatePayload {
        nonce: nonce.clone(),
        return_to: return_to.clone(),
        mode: mode.clone(),
        exp,
    }) {
        Ok(s) => s,
        Err(_) => {
            return redirect_auth_error(&mode, "state_error", Some(&return_to), secure, false)
        }
    };

    let nonce_cookie = match build_google_nonce_cookie(&nonce, &code_verifier, secure) {
        Ok(c) => c,
        Err(_) => {
            return redirect_auth_error(&mode, "state_error", Some(&return_to), secure, false)
        }
    };

    let auth_url = format!(
        "{GOOGLE_AUTH_URL}?client_id={}&redirect_uri={}&response_type=code&scope={}&state={}&code_challenge={}&code_challenge_method=S256&prompt=select_account",
        url_encode_component(&cfg.client_id),
        url_encode_component(&cfg.redirect_uri),
        url_encode_component("openid email profile"),
        url_encode_component(&state),
        url_encode_component(&code_challenge),
    );

    let mut resp = Redirect::temporary(&auth_url).into_response();
    resp.headers_mut().append(header::SET_COOKIE, nonce_cookie);
    resp
}

/// `GET /api/auth/google/callback` — validates state + PKCE + single-use nonce, exchanges the
/// code with Google, verifies `email_verified == true`, signs in or provisions the MEOW/ACC
/// account, sets the `meow_session` HttpOnly cookie, and redirects to `return_to`.
pub async fn google_oauth_callback_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Query(query): Query<GoogleOAuthCallbackQuery>,
) -> Response {
    let secure = is_secure_cookie_request(&headers);
    let now_unix = chrono::Utc::now().timestamp();

    let state_payload = query
        .state
        .as_deref()
        .and_then(|raw| verify_google_state(raw, now_unix));
    let fallback_mode = state_payload
        .as_ref()
        .map(|s| s.mode.as_str())
        .unwrap_or("login");
    let fallback_return_to = state_payload.as_ref().map(|s| s.return_to.as_str());

    if let Some(err_code) = query
        .error
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let code = if err_code == "access_denied" {
            "access_denied"
        } else {
            "oauth_failed"
        };
        return redirect_auth_error(fallback_mode, code, fallback_return_to, secure, true);
    }

    let Some(state) = state_payload else {
        return redirect_auth_error("login", "invalid_state", None, secure, true);
    };

    let Some(cfg) = load_google_oauth_config(&headers) else {
        return redirect_auth_error(
            &state.mode,
            "not_configured",
            Some(&state.return_to),
            secure,
            true,
        );
    };

    let Some((cookie_nonce, code_verifier)) = extract_google_nonce_cookie(&headers) else {
        return redirect_auth_error(
            &state.mode,
            "invalid_state",
            Some(&state.return_to),
            secure,
            true,
        );
    };
    if cookie_nonce.len() != state.nonce.len()
        || !constant_time_eq_fixed(cookie_nonce.as_bytes(), state.nonce.as_bytes())
    {
        return redirect_auth_error(
            &state.mode,
            "invalid_state",
            Some(&state.return_to),
            secure,
            true,
        );
    }
    if !consume_google_oauth_nonce(&state.nonce, now_unix) {
        return redirect_auth_error(
            &state.mode,
            "invalid_state",
            Some(&state.return_to),
            secure,
            true,
        );
    }

    let Some(code) = query
        .code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return redirect_auth_error(
            &state.mode,
            "missing_code",
            Some(&state.return_to),
            secure,
            true,
        );
    };

    let client = match oauth_http_client() {
        Ok(c) => c,
        Err(_) => {
            return redirect_auth_error(
                &state.mode,
                "exchange_failed",
                Some(&state.return_to),
                secure,
                true,
            )
        }
    };

    let token_res = match client
        .post(GOOGLE_TOKEN_URL)
        .form(&[
            ("code", code),
            ("client_id", cfg.client_id.as_str()),
            ("client_secret", cfg.client_secret.as_str()),
            ("redirect_uri", cfg.redirect_uri.as_str()),
            ("grant_type", "authorization_code"),
            ("code_verifier", code_verifier.as_str()),
        ])
        .send()
        .await
    {
        Ok(r) => r,
        Err(_) => {
            return redirect_auth_error(
                &state.mode,
                "exchange_failed",
                Some(&state.return_to),
                secure,
                true,
            )
        }
    };

    if !token_res.status().is_success() {
        return redirect_auth_error(
            &state.mode,
            "exchange_failed",
            Some(&state.return_to),
            secure,
            true,
        );
    }

    let token_json: serde_json::Value = match token_res.json().await {
        Ok(v) => v,
        Err(_) => {
            return redirect_auth_error(
                &state.mode,
                "exchange_failed",
                Some(&state.return_to),
                secure,
                true,
            )
        }
    };
    let Some(access_token) = token_json
        .get("access_token")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return redirect_auth_error(
            &state.mode,
            "exchange_failed",
            Some(&state.return_to),
            secure,
            true,
        );
    };

    let user_res = match client
        .get(GOOGLE_USERINFO_URL)
        .bearer_auth(access_token)
        .send()
        .await
    {
        Ok(r) => r,
        Err(_) => {
            return redirect_auth_error(
                &state.mode,
                "profile_failed",
                Some(&state.return_to),
                secure,
                true,
            )
        }
    };
    if !user_res.status().is_success() {
        return redirect_auth_error(
            &state.mode,
            "profile_failed",
            Some(&state.return_to),
            secure,
            true,
        );
    }

    let user_json: serde_json::Value = match user_res.json().await {
        Ok(v) => v,
        Err(_) => {
            return redirect_auth_error(
                &state.mode,
                "profile_failed",
                Some(&state.return_to),
                secure,
                true,
            )
        }
    };

    let email_verified = user_json
        .get("email_verified")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let Some(email) = user_json
        .get("email")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return redirect_auth_error(
            &state.mode,
            "email_unverified",
            Some(&state.return_to),
            secure,
            true,
        );
    };
    if !email_verified {
        return redirect_auth_error(
            &state.mode,
            "email_unverified",
            Some(&state.return_to),
            secure,
            true,
        );
    }

    let display_name = user_json
        .get("name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| email.split('@').next().unwrap_or("MEOW/ACC Member"));

    let is_device_flow = state.return_to.starts_with("/auth/device");
    let is_mcp_oauth_flow = state.return_to.starts_with("/auth/mcp");
    let defer_tier_activation = !is_device_flow && (state.mode == "signup" || is_mcp_oauth_flow);

    let (session, is_new_account) =
        match service.auth_google_oauth_login_or_signup(email, display_name, defer_tier_activation)
        {
            Ok(res) => res,
            Err(_) => {
                return redirect_auth_error(
                    &state.mode,
                    "account_failed",
                    Some(&state.return_to),
                    secure,
                    true,
                )
            }
        };

    let destination = resolve_google_post_auth_destination(
        &state.return_to,
        &state.mode,
        is_new_account,
        session.tier_subscribed,
    );

    let mut resp = Redirect::to(&destination).into_response();
    if let Ok(cookie) = build_session_cookie(&session.bearer_token, secure) {
        resp.headers_mut().append(header::SET_COOKIE, cookie);
    }
    resp.headers_mut()
        .append(header::SET_COOKIE, build_clear_google_nonce_cookie(secure));
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn google_oauth_state_pkce_return_to_and_nonce_checks() {
        let now = chrono::Utc::now().timestamp();
        let payload = GoogleOAuthStatePayload {
            nonce: "gn_1234567890abcdef1234567890abcdef".to_string(),
            return_to: "/auth/device?code=MEOW-AB12CD".to_string(),
            mode: "login".to_string(),
            exp: now + 300,
        };
        let signed = sign_google_state(&payload).expect("sign state");
        let parsed = verify_google_state(&signed, now).expect("verify state");
        assert_eq!(parsed.nonce, payload.nonce);
        assert_eq!(parsed.return_to, "/auth/device?code=MEOW-AB12CD");
        assert_eq!(parsed.mode, "login");

        // Tampered state must fail verification
        assert!(verify_google_state(&format!("{signed}x"), now).is_none());
        // Expired state must fail verification
        assert!(verify_google_state(&signed, now + 601).is_none());

        // RFC 7636 Appendix B known PKCE S256 test vector
        assert_eq!(
            pkce_s256_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );

        // Open-redirect protection + allowed desktop device-link route
        assert_eq!(
            sanitize_google_return_to(Some("/auth/device?code=MEOW-123456"), "login"),
            "/auth/device?code=MEOW-123456"
        );
        assert_eq!(
            sanitize_google_return_to(Some("/onboarding/plan?plan=studio"), "signup"),
            "/onboarding/plan?plan=studio"
        );
        assert_eq!(
            sanitize_google_return_to(Some("/analytics/economics"), "login"),
            "/analytics/economics"
        );
        assert_eq!(
            sanitize_google_return_to(Some("/analytics"), "login"),
            "/analytics"
        );
        assert_eq!(
            sanitize_google_return_to(Some("https://evil.example/phish"), "login"),
            "/account"
        );
        assert_eq!(
            sanitize_google_return_to(Some("//evil.example/phish"), "login"),
            "/account"
        );
        assert_eq!(
            sanitize_google_return_to(Some("/auth?mode=login"), "login"),
            "/account"
        );
        assert_eq!(
            sanitize_google_return_to(Some("/evil"), "signup"),
            "/onboarding/plan"
        );

        // Single-use nonce replay rejection
        assert!(consume_google_oauth_nonce("gn_unique_replay_test_01", now));
        assert!(!consume_google_oauth_nonce("gn_unique_replay_test_01", now));

        // Analytics return_to survives both existing-account login and new-account onboarding
        assert_eq!(
            resolve_google_post_auth_destination(
                "/analytics/economics?window=30d",
                "login",
                false,
                true
            ),
            "/analytics/economics?window=30d"
        );
        assert_eq!(
            resolve_google_post_auth_destination("/analytics/models", "login", true, false),
            "/onboarding/plan?return_to=%2Fanalytics%2Fmodels"
        );
    }
}
