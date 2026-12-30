// [LAYER: UI]
//! End-to-end acceptance tests for MEOW/ACC Google OAuth 2.0 (PKCE S256 + HMAC state +
//! single-use nonce cookie + device-link provider routing + account login/signup).

use std::sync::Arc;

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
};
use http_body_util::BodyExt;
use meowacc::api::build_router;
use meowacc::core::StudioService;
use meowacc::infrastructure::{
    D1Ledger, LocalRateLimitCoordinator, MockReleaseClient, R2ObjectStore,
};
use serde_json::{json, Value};
use tower::ServiceExt;

static OAUTH_ENV_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

struct EnvGuard {
    saved: Vec<(&'static str, Option<String>)>,
}

impl EnvGuard {
    fn set(pairs: &[(&'static str, Option<&str>)]) -> Self {
        let mut saved = Vec::with_capacity(pairs.len());
        for &(k, v) in pairs {
            saved.push((k, std::env::var(k).ok()));
            match v {
                Some(val) => std::env::set_var(k, val),
                None => std::env::remove_var(k),
            }
        }
        Self { saved }
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        for (k, prev) in &self.saved {
            match prev {
                Some(val) => std::env::set_var(k, val),
                None => std::env::remove_var(k),
            }
        }
    }
}

async fn read_json(resp: axum::response::Response) -> Value {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn google_oauth_config_start_callback_and_device_provider_routing() {
    let _lock = OAUTH_ENV_LOCK.lock().await;
    let ledger = Arc::new(D1Ledger::new());
    let storage = Arc::new(R2ObjectStore::new());
    let upstream = Arc::new(MockReleaseClient::with_manifest(json!({})));
    let rate = Arc::new(LocalRateLimitCoordinator::new(
        std::time::Duration::from_secs(60),
        500,
    ));
    let service = StudioService::new(ledger, storage, upstream, rate);
    let app = build_router(service.clone());

    // 1. When unconfigured, /api/auth/google/config reports false and /api/auth/device/start falls back cleanly
    {
        let _env = EnvGuard::set(&[
            ("MEOWACC_GOOGLE_CLIENT_ID", None),
            ("GOOGLE_OAUTH_CLIENT_ID", None),
            ("GOOGLE_CLIENT_ID", None),
            ("MEOWACC_GOOGLE_CLIENT_SECRET", None),
            ("GOOGLE_OAUTH_CLIENT_SECRET", None),
            ("GOOGLE_CLIENT_SECRET", None),
        ]);

        let cfg_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/auth/google/config")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cfg_resp.status(), StatusCode::OK);
        assert_eq!(read_json(cfg_resp).await["configured"], false);

        let dev_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/auth/device/start")
                    .header(header::HOST, "meowacc.com")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({
                            "client_name": "HEAV3NS-CODE",
                            "provider": "google"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(dev_resp.status(), StatusCode::CREATED);
        let dev_json = read_json(dev_resp).await;
        assert_eq!(dev_json["auth_provider"], "browser");
        assert!(dev_json["verification_uri"]
            .as_str()
            .unwrap()
            .contains("/auth/device?code=MEOW-"));
    }

    // 2. When configured, /api/auth/google/start sets PKCE + HttpOnly nonce cookie, and device/start routes via Google
    {
        let _env = EnvGuard::set(&[
            (
                "GOOGLE_CLIENT_ID",
                Some("test-client-id.apps.googleusercontent.com"),
            ),
            ("GOOGLE_CLIENT_SECRET", Some("test-client-secret-value")),
            (
                "MEOWACC_GOOGLE_REDIRECT_URI",
                Some("https://meowacc.com/api/auth/google/callback"),
            ),
        ]);

        let cfg_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/auth/google/config")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cfg_resp.status(), StatusCode::OK);
        assert_eq!(read_json(cfg_resp).await["configured"], true);

        let start_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/auth/google/start?mode=login&return_to=%2Fauth%2Fdevice%3Fcode%3DMEOW-998877")
                    .header(header::HOST, "meowacc.com")
                    .header("x-forwarded-proto", "https")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(start_resp.status(), StatusCode::TEMPORARY_REDIRECT);
        let loc = start_resp
            .headers()
            .get(header::LOCATION)
            .unwrap()
            .to_str()
            .unwrap();
        assert!(loc.starts_with("https://accounts.google.com/o/oauth2/v2/auth?"));
        assert!(loc.contains("code_challenge_method=S256"));
        assert!(loc.contains("client_id=test-client-id.apps.googleusercontent.com"));
        assert!(
            loc.contains("redirect_uri=https%3A%2F%2Fmeowacc.com%2Fapi%2Fauth%2Fgoogle%2Fcallback")
        );

        let cookie = start_resp
            .headers()
            .get(header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap();
        assert!(cookie.starts_with("meow_google_oauth_nonce="));
        assert!(cookie.contains("Path=/api/auth/google"));
        assert!(cookie.contains("HttpOnly"));
        assert!(cookie.contains("SameSite=Lax"));
        assert!(cookie.contains("Secure"));

        // Callback error path redirects safely and clears nonce cookie
        let cb_err = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/auth/google/callback?error=access_denied")
                    .header(header::HOST, "meowacc.com")
                    .header("x-forwarded-proto", "https")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cb_err.status(), StatusCode::SEE_OTHER);
        assert_eq!(
            cb_err.headers().get(header::LOCATION).unwrap(),
            "/auth?mode=login&google_error=access_denied"
        );
        let clear_cookie = cb_err
            .headers()
            .get(header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap();
        assert!(clear_cookie.contains("Max-Age=0"));

        // Device start with provider=google returns /api/auth/google/start returning to /auth/device?code=...
        let dev_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/auth/device/start")
                    .header(header::HOST, "meowacc.com")
                    .header("x-forwarded-proto", "https")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({
                            "client_name": "HEAV3NS-CODE",
                            "provider": "google"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(dev_resp.status(), StatusCode::CREATED);
        let dev_json = read_json(dev_resp).await;
        assert_eq!(dev_json["auth_provider"], "google");
        let uri = dev_json["verification_uri"].as_str().unwrap();
        assert!(uri.contains(
            "/api/auth/google/start?mode=login&return_to=%2Fauth%2Fdevice%3Fcode%3DMEOW-"
        ));
    }

    // 3. Service-level Google OAuth login/signup idempotency (all accounts start immediately active)
    let (signup_sess, is_new_1) = service
        .auth_google_oauth_login_or_signup("google.dev@example.com", "Google Dev", true)
        .unwrap();
    assert!(is_new_1);
    assert!(signup_sess.tier_subscribed);
    assert_eq!(signup_sess.account.email, "google.dev@example.com");

    let (login_sess, is_new_2) = service
        .auth_google_oauth_login_or_signup("GOOGLE.DEV@EXAMPLE.COM", "Google Dev", true)
        .unwrap();
    assert!(!is_new_2);
    assert_eq!(
        login_sess.account.account_id,
        signup_sess.account.account_id
    );
    assert_eq!(login_sess.active_org.org_id, signup_sess.active_org.org_id);

    // Desktop device Google signup gets an active Solo Maker seat immediately
    let (desktop_sess, is_new_desktop) = service
        .auth_google_oauth_login_or_signup("native.google@example.com", "Native User", false)
        .unwrap();
    assert!(is_new_desktop);
    assert!(desktop_sess.tier_subscribed);
}
