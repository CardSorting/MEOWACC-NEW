// [LAYER: UI]
//! Platform authentication, account profile, workspace switcher, scoped API tokens, and
//! settings HTTP router (`/api/auth/*`) with HttpOnly cookies + CSRF verification.

use axum::{
    extract::State,
    http::{header, HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, patch, post},
    Json, Router,
};
use serde_json::json;

use crate::core::StudioService;
use crate::domain::{
    AccountTier, AuthPrincipal, ChangePasswordRequest, ClientEnrollRequest,
    CompleteOnboardingRequest, CreateOrgRequest, CreateScopedTokenRequest,
    DeviceAuthApproveRequest, DeviceAuthPollRequest, DeviceAuthStartRequest, LoginRequest,
    RevokeSessionRequest, RevokeTokenRequest, SeatRole, SignupRequest, StudioError,
    SwitchWorkspaceRequest, UpdateProfileRequest, UpdateSettingsRequest,
};
use crate::ui::auth_cookies::{
    build_clear_session_cookie, build_session_cookie, extract_session_cookie,
    is_secure_cookie_request, verify_cookie_mutation_csrf,
};
use crate::ui::auth_google_oauth::{
    google_oauth_callback_handler, google_oauth_config_handler, google_oauth_start_handler,
    is_google_oauth_configured,
};
use crate::ui::http_helpers::map_error;

pub fn auth_router() -> Router<StudioService> {
    Router::new()
        .route("/api/auth/signup", post(signup_handler))
        .route("/api/auth/login", post(login_handler))
        .route("/api/auth/logout", post(logout_handler))
        .route("/api/auth/google/config", get(google_oauth_config_handler))
        .route("/api/auth/google/start", get(google_oauth_start_handler))
        .route(
            "/api/auth/google/callback",
            get(google_oauth_callback_handler),
        )
        .route("/api/auth/session", get(session_status_handler))
        .route("/api/auth/me", get(me_handler))
        .route("/api/auth/profile", patch(update_profile_handler))
        .route("/api/auth/change-password", post(change_password_handler))
        .route(
            "/api/auth/settings",
            get(get_settings_handler).patch(update_settings_handler),
        )
        .route("/api/auth/workspaces", post(create_workspace_handler))
        .route("/api/auth/switch-workspace", post(switch_workspace_handler))
        .route("/api/auth/sessions", get(list_sessions_handler))
        .route("/api/auth/sessions/revoke", post(revoke_session_handler))
        .route(
            "/api/auth/tokens",
            get(list_tokens_handler).post(issue_token_handler),
        )
        .route("/api/auth/tokens/revoke", post(revoke_token_handler))
        .route("/api/auth/device/start", post(device_start_handler))
        .route("/api/auth/device/approve", post(device_approve_handler))
        .route("/api/auth/device/poll", post(device_poll_handler))
        .route("/api/auth/client-enroll", post(client_enroll_handler))
        .route(
            "/api/auth/client-entitlement",
            get(client_entitlement_handler),
        )
        .route(
            "/api/auth/client-switch-workspace",
            post(client_switch_workspace_handler),
        )
        .route("/api/tiers", get(list_tiers_handler))
        .route("/api/onboarding/status", get(get_onboarding_status_handler))
        .route(
            "/api/onboarding/complete",
            post(complete_onboarding_handler),
        )
}

pub fn extract_bearer_token(headers: &HeaderMap) -> Option<&str> {
    let auth = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    auth.strip_prefix("Bearer ")
        .or_else(|| auth.strip_prefix("bearer "))
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

pub fn extract_auth_principal(
    service: &StudioService,
    headers: &HeaderMap,
    method: &Method,
) -> Result<AuthPrincipal, StudioError> {
    if let Some(bearer) = extract_bearer_token(headers) {
        return service.authenticate_token(bearer, false);
    }
    if let Some(cookie_tok) = extract_session_cookie(headers) {
        verify_cookie_mutation_csrf(method, headers)?;
        return service.authenticate_token(&cookie_tok, true);
    }
    Err(StudioError::Unauthorized)
}

async fn signup_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Json(req): Json<SignupRequest>,
) -> Response {
    let secure = is_secure_cookie_request(&headers);
    match service.auth_signup(req) {
        Ok(session) => {
            let mut resp = (StatusCode::CREATED, Json(&session)).into_response();
            if let Ok(cookie) = build_session_cookie(&session.bearer_token, secure) {
                resp.headers_mut().append(header::SET_COOKIE, cookie);
            }
            resp
        }
        Err(e) => map_error(e),
    }
}

async fn login_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Json(req): Json<LoginRequest>,
) -> Response {
    let secure = is_secure_cookie_request(&headers);
    match service.auth_login(req) {
        Ok(session) => {
            let mut resp = (StatusCode::OK, Json(&session)).into_response();
            if let Ok(cookie) = build_session_cookie(&session.bearer_token, secure) {
                resp.headers_mut().append(header::SET_COOKIE, cookie);
            }
            resp
        }
        Err(e) => map_error(e),
    }
}

async fn logout_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    method: Method,
) -> Response {
    let secure = is_secure_cookie_request(&headers);
    if let Some(bearer) = extract_bearer_token(&headers) {
        let _ = service.auth_logout(bearer);
    } else if let Some(cookie_tok) = extract_session_cookie(&headers) {
        if let Err(e) = verify_cookie_mutation_csrf(&method, &headers) {
            return map_error(e);
        }
        let _ = service.auth_logout(&cookie_tok);
    }
    let mut resp = (StatusCode::OK, Json(json!({ "ok": true }))).into_response();
    resp.headers_mut()
        .append(header::SET_COOKIE, build_clear_session_cookie(secure));
    resp
}

async fn session_status_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
) -> Response {
    let mut resp = match extract_auth_principal(&service, &headers, &Method::GET) {
        Ok(principal) => match service.auth_get_me(&principal) {
            Ok((account, workspaces)) => {
                let active_tier = workspaces
                    .iter()
                    .find(|w| w.org_id == principal.active_org_id)
                    .map(|w| w.tier)
                    .unwrap_or(AccountTier::Solo);
                let (tier_subscribed, subscription_status, onboarding_completed, onboarding_stage) =
                    service.resolve_onboarding_flags(&principal.active_org_id, active_tier);
                (
                    StatusCode::OK,
                    Json(json!({
                        "authenticated": true,
                        "account": account,
                        "active_org_id": principal.active_org_id,
                        "role": principal.role,
                        "permissions": principal.permissions,
                        "workspaces": workspaces,
                        "session_id": principal.session_id,
                        "tier_subscribed": tier_subscribed,
                        "subscription_status": subscription_status,
                        "onboarding_completed": onboarding_completed,
                        "onboarding_stage": onboarding_stage
                    })),
                )
                    .into_response()
            }
            Err(_) => (StatusCode::OK, Json(json!({ "authenticated": false }))).into_response(),
        },
        Err(_) => (StatusCode::OK, Json(json!({ "authenticated": false }))).into_response(),
    };
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    resp
}

async fn me_handler(State(service): State<StudioService>, headers: HeaderMap) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &Method::GET) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    match service.auth_get_me(&principal) {
        Ok((account, workspaces)) => {
            let active_tier = workspaces
                .iter()
                .find(|w| w.org_id == principal.active_org_id)
                .map(|w| w.tier)
                .unwrap_or(AccountTier::Solo);
            let (tier_subscribed, subscription_status, onboarding_completed, onboarding_stage) =
                service.resolve_onboarding_flags(&principal.active_org_id, active_tier);
            (
                StatusCode::OK,
                Json(json!({
                    "account": account,
                    "active_org_id": principal.active_org_id,
                    "role": principal.role,
                    "permissions": principal.permissions,
                    "workspaces": workspaces,
                    "session_id": principal.session_id,
                    "tier_subscribed": tier_subscribed,
                    "subscription_status": subscription_status,
                    "onboarding_completed": onboarding_completed,
                    "onboarding_stage": onboarding_stage
                })),
            )
                .into_response()
        }
        Err(e) => map_error(e),
    }
}

async fn update_profile_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    method: Method,
    Json(req): Json<UpdateProfileRequest>,
) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &method) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    match service.auth_update_profile(&principal, req) {
        Ok(account) => (StatusCode::OK, Json(json!({ "account": account }))).into_response(),
        Err(e) => map_error(e),
    }
}

async fn change_password_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    method: Method,
    Json(req): Json<ChangePasswordRequest>,
) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &method) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    match service.auth_change_password(&principal, req) {
        Ok(()) => (
            StatusCode::OK,
            Json(json!({ "ok": true, "message": "Password rotated and other sessions revoked." })),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn get_settings_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &Method::GET) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    match service.auth_get_me(&principal) {
        Ok((account, _)) => (StatusCode::OK, Json(account.settings)).into_response(),
        Err(e) => map_error(e),
    }
}

async fn update_settings_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    method: Method,
    Json(req): Json<UpdateSettingsRequest>,
) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &method) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    match service.auth_update_settings(&principal, req) {
        Ok(settings) => (StatusCode::OK, Json(settings)).into_response(),
        Err(e) => map_error(e),
    }
}

async fn create_workspace_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    method: Method,
    Json(req): Json<CreateOrgRequest>,
) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &method) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    match service.auth_create_workspace_for_user(&principal, req) {
        Ok((created, workspaces)) => (
            StatusCode::CREATED,
            Json(json!({
                "org": created.org,
                "owner_seat": created.owner_seat,
                "desk_key": created.desk_key,
                "workspaces": workspaces
            })),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn switch_workspace_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    method: Method,
    Json(req): Json<SwitchWorkspaceRequest>,
) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &method) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    match service.auth_switch_workspace(&principal, &req.org_id) {
        Ok((account, workspaces)) => (
            StatusCode::OK,
            Json(json!({
                "account": account,
                "active_org_id": account.active_org_id,
                "workspaces": workspaces
            })),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn list_sessions_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &Method::GET) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    let sessions = service.auth_list_sessions(&principal);
    (StatusCode::OK, Json(json!({ "sessions": sessions }))).into_response()
}

async fn revoke_session_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    method: Method,
    Json(req): Json<RevokeSessionRequest>,
) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &method) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    match service.auth_revoke_session(&principal, &req.session_id) {
        Ok(()) => (StatusCode::OK, Json(json!({ "ok": true }))).into_response(),
        Err(e) => map_error(e),
    }
}

async fn list_tokens_handler(State(service): State<StudioService>, headers: HeaderMap) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &Method::GET) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    let tokens = service.auth_list_scoped_tokens(&principal);
    (StatusCode::OK, Json(json!({ "tokens": tokens }))).into_response()
}

async fn issue_token_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    method: Method,
    Json(req): Json<CreateScopedTokenRequest>,
) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &method) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    match service.auth_issue_scoped_token(&principal, req) {
        Ok(issued) => (StatusCode::CREATED, Json(issued)).into_response(),
        Err(e) => map_error(e),
    }
}

async fn revoke_token_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    method: Method,
    Json(req): Json<RevokeTokenRequest>,
) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &method) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    match service.auth_revoke_scoped_token(&principal, &req.token_id) {
        Ok(()) => (StatusCode::OK, Json(json!({ "ok": true }))).into_response(),
        Err(e) => map_error(e),
    }
}

fn infer_public_base_url(headers: &HeaderMap) -> String {
    if let Ok(explicit) = std::env::var("MEOWACC_PUBLIC_URL") {
        let trimmed = explicit.trim();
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
    let scheme = if is_secure_cookie_request(headers) {
        "https"
    } else {
        "http"
    };
    format!("{scheme}://{host}")
}

async fn device_start_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Json(req): Json<DeviceAuthStartRequest>,
) -> Response {
    let base = infer_public_base_url(&headers);
    let google_configured = is_google_oauth_configured();
    match service.auth_device_start(req, &base, google_configured) {
        Ok(resp) => (
            StatusCode::CREATED,
            [(header::CACHE_CONTROL, "no-store")],
            Json(resp),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn device_approve_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    method: Method,
    Json(req): Json<DeviceAuthApproveRequest>,
) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &method) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    match service.auth_device_approve(&principal, req) {
        Ok(binding) => (
            StatusCode::OK,
            [(header::CACHE_CONTROL, "no-store")],
            Json(json!({ "ok": true, "binding": binding })),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn device_poll_handler(
    State(service): State<StudioService>,
    Json(req): Json<DeviceAuthPollRequest>,
) -> Response {
    match service.auth_device_poll(req) {
        Ok(resp) => (
            StatusCode::OK,
            [(header::CACHE_CONTROL, "no-store")],
            Json(resp),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn client_enroll_handler(
    State(service): State<StudioService>,
    Json(req): Json<ClientEnrollRequest>,
) -> Response {
    match service.auth_client_enroll(req) {
        Ok(binding) => (
            StatusCode::OK,
            [(header::CACHE_CONTROL, "no-store")],
            Json(binding),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn client_entitlement_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &Method::GET) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    match service.auth_client_entitlement(&principal) {
        Ok(ent) => (
            StatusCode::OK,
            [(header::CACHE_CONTROL, "no-store")],
            Json(ent),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn client_switch_workspace_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    method: Method,
    Json(req): Json<SwitchWorkspaceRequest>,
) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &method) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    match service.auth_client_switch_workspace(&principal, &req.org_id) {
        Ok(binding) => (
            StatusCode::OK,
            [(header::CACHE_CONTROL, "no-store")],
            Json(binding),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn list_tiers_handler() -> impl IntoResponse {
    let tiers = [AccountTier::Solo.native_permissions(SeatRole::Owner, false)];
    (StatusCode::OK, Json(json!({ "tiers": tiers })))
}

async fn get_onboarding_status_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    method: Method,
) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &method) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    match service.get_onboarding_status(&principal.active_org_id) {
        Ok(status) => (
            StatusCode::OK,
            [(header::CACHE_CONTROL, "no-store")],
            Json(status),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn complete_onboarding_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    method: Method,
    Json(req): Json<CompleteOnboardingRequest>,
) -> Response {
    let principal = match extract_auth_principal(&service, &headers, &method) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    match service.complete_org_onboarding(&principal, req) {
        Ok(status) => (
            StatusCode::OK,
            [(header::CACHE_CONTROL, "no-store")],
            Json(status),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}
