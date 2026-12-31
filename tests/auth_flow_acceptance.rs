// [LAYER: UI]
//! End-to-end acceptance tests for GALXAI-ported authflow: PBKDF2-HMAC-SHA256 signup/login,
//! HttpOnly session cookies, CSRF mutation enforcement, multi-workspace switching,
//! least-privilege scoped API tokens, account settings, password rotation, and disk persistence.

use std::sync::Arc;
use std::time::Duration;

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tempfile::tempdir;
use tower::ServiceExt;

use meowacc::{
    api::build_router,
    core::{StudioService, TelemetryKernelConfig},
    infrastructure::{D1Ledger, LocalRateLimitCoordinator, MockReleaseClient, R2ObjectStore},
};

fn build_studio(dir: &std::path::Path) -> StudioService {
    let ledger = Arc::new(D1Ledger::open(dir.join("d1")).unwrap());
    let r2 = Arc::new(R2ObjectStore::open(dir.join("r2")).unwrap());
    StudioService::with_telemetry_config(
        ledger,
        r2,
        Arc::new(MockReleaseClient::failing("test")),
        Arc::new(LocalRateLimitCoordinator::new(Duration::from_secs(60), 500)),
        TelemetryKernelConfig {
            shard_count: 4,
            max_records_per_shard: 8,
            max_hot_events: 32,
            dedup_capacity: 10_000,
            ..TelemetryKernelConfig::default()
        },
    )
    .with_pro_desk_key("strict-platform-master-key")
}

async fn body_json(resp: axum::response::Response) -> Value {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

fn extract_set_cookie_pair(resp: &axum::response::Response) -> String {
    let raw = resp
        .headers()
        .get(header::SET_COOKIE)
        .expect("expected Set-Cookie header")
        .to_str()
        .unwrap();
    assert!(raw.contains("HttpOnly"), "cookie must be HttpOnly: {raw}");
    assert!(
        raw.contains("SameSite=Lax"),
        "cookie must be SameSite=Lax: {raw}"
    );
    assert!(raw.contains("Path=/api"), "cookie must be Path=/api: {raw}");
    raw.split(';').next().unwrap().to_string()
}

#[tokio::test]
async fn signup_login_cookie_csrf_and_settings_roundtrip() {
    let dir = tempdir().unwrap();
    let app = build_router(build_studio(dir.path()));

    // 1. Weak password rejected
    let weak = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/signup")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "email": "ada@studio.dev",
                        "display_name": "Ada Lovelace",
                        "password": "short"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(weak.status(), StatusCode::BAD_REQUEST);

    // 2. Valid signup sets HttpOnly session cookie, hides password_hash, provisions org
    let signup_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/signup")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "email": "Ada@Studio.dev",
                        "display_name": "Ada Lovelace",
                        "password": "zenith-password-2026!",
                        "workspace_name": "Analytical Engine Studio",
                        "tier": "studio",
                        "cost_center_code": "GL-6420-AI",
                        "monthly_budget_usd": 4500.0
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(signup_resp.status(), StatusCode::CREATED);
    let cookie = extract_set_cookie_pair(&signup_resp);
    let signup_body = body_json(signup_resp).await;
    assert_eq!(signup_body["account"]["email"], "ada@studio.dev");
    assert!(
        signup_body["account"].get("password_hash").is_none(),
        "password_hash must never be serialized"
    );
    assert!(signup_body["initial_org_desk_key"]
        .as_str()
        .unwrap()
        .starts_with("meow_org_"));
    let org_id = signup_body["active_org"]["org_id"]
        .as_str()
        .unwrap()
        .to_string();

    // 3. Duplicate email signup returns 409 Conflict
    let dup = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/signup")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "email": "ada@studio.dev",
                        "display_name": "Ada Copy",
                        "password": "another-password-123"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dup.status(), StatusCode::CONFLICT);

    // 4. Wrong password & unknown email return 401
    for (email, pass) in [
        ("ada@studio.dev", "wrong-password-123"),
        ("ghost@studio.dev", "zenith-password-2026!"),
    ] {
        let bad_login = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "email": email, "password": pass }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_login.status(), StatusCode::UNAUTHORIZED);
    }

    // 5. Cookie-authenticated GET /api/auth/session returns authenticated=true
    let sess_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/auth/session")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(sess_resp.status(), StatusCode::OK);
    let sess_body = body_json(sess_resp).await;
    assert_eq!(sess_body["authenticated"], true);
    assert_eq!(sess_body["active_org_id"], org_id);

    // 6. CSRF protection rejects cross-site or mismatched-origin cookie mutations
    let cross_site = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri("/api/auth/settings")
                .header(header::COOKIE, &cookie)
                .header(header::HOST, "127.0.0.1:8080")
                .header("sec-fetch-site", "cross-site")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "blended_eng_rate_usd": 145 }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cross_site.status(), StatusCode::FORBIDDEN);

    let bad_origin = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri("/api/auth/settings")
                .header(header::COOKIE, &cookie)
                .header(header::HOST, "127.0.0.1:8080")
                .header(header::ORIGIN, "https://attacker.example")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "blended_eng_rate_usd": 145 }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_origin.status(), StatusCode::FORBIDDEN);

    // 7. Valid same-origin cookie PATCH updates AccountSettings
    let ok_settings = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri("/api/auth/settings")
                .header(header::COOKIE, &cookie)
                .header(header::HOST, "127.0.0.1:8080")
                .header(header::ORIGIN, "http://127.0.0.1:8080")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "default_dashboard": "rankings",
                        "default_rankings_lens": "efficiency",
                        "default_accounting_period": "Q2",
                        "blended_eng_rate_usd": 145,
                        "target_waste_tax_alert_pct": 12.5,
                        "idle_seat_reclaim_days": 21,
                        "telemetry_contributor_opt_in": false,
                        "weekly_drift_digest": true
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ok_settings.status(), StatusCode::OK);
    let settings_body = body_json(ok_settings).await;
    assert_eq!(settings_body["blended_eng_rate_usd"], 145);
    assert_eq!(settings_body["default_rankings_lens"], "efficiency");
    assert_eq!(settings_body["idle_seat_reclaim_days"], 21);
    assert_eq!(settings_body["telemetry_contributor_opt_in"], false);
}

#[tokio::test]
async fn workspace_switching_pro_desk_unlock_scoped_tokens_and_persistence() {
    let dir = tempdir().unwrap();
    let app = build_router(build_studio(dir.path()));

    // Signup user
    let signup_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/signup")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "email": "grace@compiler.dev",
                        "display_name": "Grace Hopper",
                        "password": "cobol-zenith-password!"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(signup_resp.status(), StatusCode::CREATED);
    let cookie1 = extract_set_cookie_pair(&signup_resp);
    let s1 = body_json(signup_resp).await;
    let org1 = s1["active_org"]["org_id"].as_str().unwrap().to_string();

    // Unauthenticated rankings request gets clamped to PublicTape under strict pro desk key
    let pub_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/telemetry/rankings?window=24h")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pub_resp.status(), StatusCode::OK);
    assert_eq!(
        pub_resp.headers().get("x-meowacc-tier").unwrap(),
        "public_tape"
    );

    // Cookie-authenticated user automatically unlocks ProDesk!
    let pro_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/telemetry/rankings?window=24h")
                .header(header::COOKIE, &cookie1)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pro_resp.status(), StatusCode::OK);
    assert_eq!(
        pro_resp.headers().get("x-meowacc-tier").unwrap(),
        "pro_desk"
    );

    // Create a second Enterprise workspace via cookie + same-origin CSRF
    let ws2_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/workspaces")
                .header(header::COOKIE, &cookie1)
                .header(header::HOST, "127.0.0.1:8080")
                .header(header::ORIGIN, "http://127.0.0.1:8080")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "name": "Enterprise Workspace",
                        "tier": "enterprise",
                        "cost_center_code": "GL-9010-FWD",
                        "monthly_budget_usd": 24000.0
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ws2_resp.status(), StatusCode::CREATED);
    let ws2_body = body_json(ws2_resp).await;
    let org2 = ws2_body["org"]["org_id"].as_str().unwrap().to_string();
    assert_ne!(org1, org2);
    assert_eq!(ws2_body["workspaces"].as_array().unwrap().len(), 2);

    // Cookie session directly authorizes quarterly statement for org2 without pasting desk key
    let stmt_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/orgs/{org2}/statement?period=Q4&year=2026"))
                .header(header::COOKIE, &cookie1)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(stmt_resp.status(), StatusCode::OK);
    let stmt_body = body_json(stmt_resp).await;
    assert_eq!(stmt_body["org_id"], org2);

    // Switch back to org1
    let sw_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/switch-workspace")
                .header(header::COOKIE, &cookie1)
                .header(header::HOST, "127.0.0.1:8080")
                .header(header::ORIGIN, "http://127.0.0.1:8080")
                .header("content-type", "application/json")
                .body(Body::from(json!({ "org_id": org1 }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(sw_resp.status(), StatusCode::OK);
    let sw_body = body_json(sw_resp).await;
    assert_eq!(sw_body["active_org_id"], org1);

    // Issue a least-privilege scoped token with ONLY `ops:read` on org1
    let tok_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/tokens")
                .header(header::COOKIE, &cookie1)
                .header(header::HOST, "127.0.0.1:8080")
                .header(header::ORIGIN, "http://127.0.0.1:8080")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "label": "CI Read-Only Observer",
                        "scopes": ["ops:read"],
                        "expires_in_days": 14
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(tok_resp.status(), StatusCode::CREATED);
    let tok_body = body_json(tok_resp).await;
    let raw_tok = tok_body["bearer_token"].as_str().unwrap().to_string();
    let tok_id = tok_body["token_id"].as_str().unwrap().to_string();
    assert!(raw_tok.starts_with("meow_tok_"));

    // Scoped token with only `ops:read` can read org1...
    let read_org1 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/orgs/{org1}"))
                .header(header::AUTHORIZATION, format!("Bearer {raw_tok}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(read_org1.status(), StatusCode::OK);

    // ...cannot read org2 (workspace isolation)
    let read_org2 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/orgs/{org2}"))
                .header(header::AUTHORIZATION, format!("Bearer {raw_tok}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(read_org2.status(), StatusCode::FORBIDDEN);

    // ...cannot manage seats (`seats:manage` missing)
    let add_seat = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/orgs/{org1}/seats"))
                .header(header::AUTHORIZATION, format!("Bearer {raw_tok}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "display_handle": "dev-unauth",
                        "department": "Infra",
                        "role": "engineer",
                        "monthly_budget_cap_usd": 300.0
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(add_seat.status(), StatusCode::FORBIDDEN);

    // ...and does NOT unlock ProDesk on rankings (`rankings:pro` missing)
    let no_pro = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/telemetry/rankings?window=24h")
                .header(header::AUTHORIZATION, format!("Bearer {raw_tok}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        no_pro.headers().get("x-meowacc-tier").unwrap(),
        "public_tape"
    );

    // Revoke token -> immediate 401
    let rev_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/tokens/revoke")
                .header(header::COOKIE, &cookie1)
                .header(header::HOST, "127.0.0.1:8080")
                .header(header::ORIGIN, "http://127.0.0.1:8080")
                .header("content-type", "application/json")
                .body(Body::from(json!({ "token_id": tok_id }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rev_resp.status(), StatusCode::OK);

    let after_rev = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/orgs/{org1}"))
                .header(header::AUTHORIZATION, format!("Bearer {raw_tok}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(after_rev.status(), StatusCode::UNAUTHORIZED);

    // Create a second login session, then rotate password on session 1 -> session 2 must be revoked
    let login2_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/login")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "email": "grace@compiler.dev",
                        "password": "cobol-zenith-password!",
                        "device_label": "Second Laptop"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(login2_resp.status(), StatusCode::OK);
    let cookie2 = extract_set_cookie_pair(&login2_resp);

    let chpw = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/change-password")
                .header(header::COOKIE, &cookie1)
                .header(header::HOST, "127.0.0.1:8080")
                .header(header::ORIGIN, "http://127.0.0.1:8080")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "current_password": "cobol-zenith-password!",
                        "new_password": "new-hardened-password-99!"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(chpw.status(), StatusCode::OK);

    // Session 2 is now revoked!
    let sess2_dead = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/auth/me")
                .header(header::COOKIE, &cookie2)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(sess2_dead.status(), StatusCode::UNAUTHORIZED);

    // Logout clears cookie and revokes session 1
    let logout = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/logout")
                .header(header::COOKIE, &cookie1)
                .header(header::HOST, "127.0.0.1:8080")
                .header(header::ORIGIN, "http://127.0.0.1:8080")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(logout.status(), StatusCode::OK);
    assert!(logout
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .contains("Max-Age=0"));

    // Restart from disk: D1Ledger snapshot preserves account, new password hash, and workspaces
    let restarted = build_router(build_studio(dir.path()));
    let relogin = restarted
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/login")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "email": "grace@compiler.dev",
                        "password": "new-hardened-password-99!"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(relogin.status(), StatusCode::OK);
    let relogin_body = body_json(relogin).await;
    assert_eq!(relogin_body["workspaces"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn native_device_auth_consent_and_spoof_proof_telemetry_ingest() {
    let dir = tempdir().unwrap();
    let app = build_router(build_studio(dir.path()));

    // 1. Direct native client-enroll MUST reject unchecked legal/telemetry agreements
    let rejected = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/client-enroll")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "mode": "signup",
                        "email": "native@heav3ns.dev",
                        "display_name": "Native Lead",
                        "password": "hardened-native-pass!",
                        "workspace_name": "HEAV3NS Native Team",
                        "tier": "studio",
                        "accept_terms": true,
                        "accept_privacy": true,
                        "accept_telemetry_policy": false
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rejected.status(), StatusCode::BAD_REQUEST);

    // 2. Direct native client-enroll with all 3 agreements mints a seat-bound token + binding manifest
    let enrolled = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/client-enroll")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "mode": "signup",
                        "email": "native@heav3ns.dev",
                        "display_name": "Native Lead",
                        "password": "hardened-native-pass!",
                        "workspace_name": "HEAV3NS Native Team",
                        "tier": "studio",
                        "accept_terms": true,
                        "accept_privacy": true,
                        "accept_telemetry_policy": true
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(enrolled.status(), StatusCode::OK);
    let binding = body_json(enrolled).await;
    let device_tok = binding["bearer_token"].as_str().unwrap().to_string();
    let install_hash = binding["client_install_hash"].as_str().unwrap().to_string();
    assert!(device_tok.starts_with("meow_tok_"));
    assert_eq!(binding["plan_tier"], "studio");
    assert_eq!(binding["legal_consent"]["terms_version"], "2026.12");
    assert_eq!(binding["native_permissions"]["seat_limit"], 250);
    assert_eq!(
        binding["native_permissions"]["max_concurrent_workspaces"],
        32
    );
    assert_eq!(binding["native_permissions"]["agent_swarm_enabled"], true);
    assert_eq!(
        binding["native_permissions"]["critical_review_enabled"],
        true
    );

    // 2b. GET /api/tiers exposes unlocked Open Access permission matrix
    let tiers_resp = body_json(
        app.clone()
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri("/api/tiers")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    let tiers = tiers_resp["tiers"].as_array().unwrap();
    assert_eq!(tiers.len(), 1);
    assert_eq!(tiers[0]["tier_label"], "Open Access");
    assert_eq!(tiers[0]["seat_limit"], 250);
    assert_eq!(tiers[0]["max_concurrent_workspaces"], 32);
    assert_eq!(tiers[0]["agent_swarm_enabled"], true);
    assert_eq!(tiers[0]["critical_review_enabled"], true);

    // 3. GET /api/auth/client-entitlement returns live plan, open-access status, seat, and consent
    let ent_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/auth/client-entitlement")
                .header(header::AUTHORIZATION, format!("Bearer {device_tok}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ent_resp.status(), StatusCode::OK);
    let ent = body_json(ent_resp).await;
    assert_eq!(ent["plan_tier"], "studio");
    assert_eq!(ent["subscription_status"], "free");
    assert_eq!(ent["tier_subscribed"], true);
    assert_eq!(ent["native_desktop_entitled"], true);
    assert_eq!(ent["client_install_hash"], install_hash);
    assert_eq!(ent["telemetry_opt_in"], true);

    // 4. Spoofed clientInstallHash is REJECTED (403) when authenticated with a seat-bound token
    let spoofed = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/telemetry/ingest")
                .header("content-type", "application/json")
                .header(header::AUTHORIZATION, format!("Bearer {device_tok}"))
                .body(Body::from(
                    json!({
                        "schema": "heav3ns.telemetry/v2",
                        "eventId": "ev-spoof-001",
                        "turnId": "turn-1",
                        "frameIndex": 1,
                        "timestampMs": 1_765_500_000_000_u64,
                        "provider": "anthropic",
                        "model": "claude-sonnet-4",
                        "runtimeVersion": "1.1.2",
                        "appVersion": "16.4.9",
                        "arch": "arm64",
                        "osFamily": "macos",
                        "clientInstallHash": "inst-forged-other-seat",
                        "sessionHash": "sess-1",
                        "privacyClass": "structural_only",
                        "execution": { "outcome": "completed", "turnKind": "interactive", "durationMs": 1800, "llmRounds": 1, "llmWaitMs": 1200, "toolExecMs": 400, "casMs": 50, "approvalWaitMs": 0 },
                        "dag": { "toolsRun": 2, "parallelToolRounds": 1, "maxParallelTools": 2, "coalescedReads": 0, "serializedEdges": 0, "retries": 0, "toolSummaries": [] },
                        "tokens": { "promptTokens": 4000, "cachedPromptTokens": 3000, "completionTokens": 200, "reasoningTokens": 0, "tokensExact": true, "billingKind": "metered", "estimatedUsd": 0.01, "prefixStatus": "stable", "compactionTriggered": false, "compactionInputTokens": 0, "compactionOutputTokens": 0 },
                        "ergonomics": {},
                        "safety": { "filesChangedCount": 1, "linesAdded": 10, "linesRemoved": 2, "casSnapshotCreated": true, "casUndoInvoked": false, "commandsRun": 0, "commandsSandboxed": 0, "commandsFailed": 0, "ciGateRan": true, "ciGatePassed": true, "ciGateBlockingCount": 0, "ciGateDurationMs": 120 }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(spoofed.status(), StatusCode::FORBIDDEN);

    // 5. Matching clientInstallHash is ACCEPTED (200)
    let valid_ingest = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/telemetry/ingest")
                .header("content-type", "application/json")
                .header(header::AUTHORIZATION, format!("Bearer {device_tok}"))
                .body(Body::from(
                    json!({
                        "schema": "heav3ns.telemetry/v2",
                        "eventId": "ev-valid-001",
                        "turnId": "turn-1",
                        "frameIndex": 1,
                        "timestampMs": 1_765_500_000_000_u64,
                        "provider": "anthropic",
                        "model": "claude-sonnet-4",
                        "runtimeVersion": "1.1.2",
                        "appVersion": "16.4.9",
                        "arch": "arm64",
                        "osFamily": "macos",
                        "clientInstallHash": install_hash,
                        "sessionHash": "sess-1",
                        "privacyClass": "structural_only",
                        "execution": { "outcome": "completed", "turnKind": "interactive", "durationMs": 1800, "llmRounds": 1, "llmWaitMs": 1200, "toolExecMs": 400, "casMs": 50, "approvalWaitMs": 0 },
                        "dag": { "toolsRun": 2, "parallelToolRounds": 1, "maxParallelTools": 2, "coalescedReads": 0, "serializedEdges": 0, "retries": 0, "toolSummaries": [] },
                        "tokens": { "promptTokens": 4000, "cachedPromptTokens": 3000, "completionTokens": 200, "reasoningTokens": 0, "tokensExact": true, "billingKind": "metered", "estimatedUsd": 0.01, "prefixStatus": "stable", "compactionTriggered": false, "compactionInputTokens": 0, "compactionOutputTokens": 0 },
                        "ergonomics": {},
                        "safety": { "filesChangedCount": 1, "linesAdded": 10, "linesRemoved": 2, "casSnapshotCreated": true, "casUndoInvoked": false, "commandsRun": 0, "commandsSandboxed": 0, "commandsFailed": 0, "ciGateRan": true, "ciGatePassed": true, "ciGateBlockingCount": 0, "ciGateDurationMs": 120 }
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(valid_ingest.status(), StatusCode::OK);

    // 6. Browser Device-Code Flow: start -> login web cookie -> approve -> poll once
    let started = body_json(
        app.clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/auth/device/start")
                    .header("content-type", "application/json")
                    .header(header::HOST, "127.0.0.1:8080")
                    .body(Body::from(
                        json!({ "client_name": "HEAV3NS-CODE" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    let dev_code = started["device_code"].as_str().unwrap().to_string();
    let user_code = started["user_code"].as_str().unwrap().to_string();
    assert!(user_code.starts_with("MEOW-"));

    let login_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/login")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "email": "native@heav3ns.dev", "password": "hardened-native-pass!" })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let web_cookie = extract_set_cookie_pair(&login_resp);

    let approve = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/device/approve")
                .header(header::COOKIE, &web_cookie)
                .header(header::HOST, "127.0.0.1:8080")
                .header(header::ORIGIN, "http://127.0.0.1:8080")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "user_code": user_code,
                        "accept_terms": true,
                        "accept_privacy": true,
                        "accept_telemetry_policy": true
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(approve.status(), StatusCode::OK);

    let polled = body_json(
        app.clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/auth/device/poll")
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "device_code": dev_code }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(polled["status"], "approved");
    assert_eq!(polled["binding"]["client_install_hash"], install_hash);

    // Replay poll must return expired (one-time pickup!)
    let replayed = body_json(
        app.oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/device/poll")
                .header("content-type", "application/json")
                .body(Body::from(json!({ "device_code": dev_code }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap(),
    )
    .await;
    assert_eq!(replayed["status"], "expired");
}

#[tokio::test]
async fn meowacc_vs_transport_enroll_settings_telemetry_and_logout_revocation() {
    let tmp = tempdir().unwrap();
    let app = build_router(build_studio(tmp.path()));

    // 1. MEOWACC-VS client-enroll with all 3 mandatory agreements
    let enrolled = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/client-enroll")
                .header("content-type", "application/json")
                .header("x-meowacc-harness", "meowacc-vs")
                .header("x-extension-id", "meowacc.meowacc-vs")
                .body(Body::from(
                    json!({
                        "mode": "signup",
                        "email": "vscode@meowacc.dev",
                        "display_name": "VS Code Pilot",
                        "password": "hardened-vscode-pass!",
                        "workspace_name": "VS Code Studio",
                        "tier": "studio",
                        "device_label": "MEOWACC-VS (macos/arm64)",
                        "accept_terms": true,
                        "accept_privacy": true,
                        "accept_telemetry_policy": true
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(enrolled.status(), StatusCode::OK);
    let binding = body_json(enrolled).await;
    let device_tok = binding["bearer_token"].as_str().unwrap().to_string();
    let install_hash = binding["client_install_hash"].as_str().unwrap().to_string();
    assert!(device_tok.starts_with("meow_tok_"));
    assert_eq!(binding["telemetry_opt_in"], true);

    // 2. PATCH /api/auth/settings syncs telemetry opt-in using the device token
    let patched = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri("/api/auth/settings")
                .header("content-type", "application/json")
                .header(header::AUTHORIZATION, format!("Bearer {device_tok}"))
                .body(Body::from(
                    json!({ "telemetry_contributor_opt_in": false }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(patched.status(), StatusCode::OK);
    let patched_body = body_json(patched).await;
    assert_eq!(patched_body["telemetry_contributor_opt_in"], false);

    // 3. GET /api/auth/client-entitlement reflects updated telemetry_opt_in + no-store + Open Access
    let ent_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/auth/client-entitlement")
                .header(header::AUTHORIZATION, format!("Bearer {device_tok}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ent_resp.status(), StatusCode::OK);
    assert_eq!(
        ent_resp
            .headers()
            .get(header::CACHE_CONTROL)
            .and_then(|v| v.to_str().ok()),
        Some("no-store")
    );
    let ent = body_json(ent_resp).await;
    assert_eq!(ent["telemetry_opt_in"], false);
    assert_eq!(ent["native_permissions"]["tier_label"], "Open Access");
    assert_eq!(ent["native_permissions"]["seat_limit"], 250);
    assert_eq!(ent["native_permissions"]["studio_projects_enabled"], true);
    assert_eq!(ent["native_permissions"]["studio_bots_enabled"], true);
    assert_eq!(ent["native_permissions"]["overlay_enabled"], true);

    // 3b. POST /api/auth/client-switch-workspace preserves explicit telemetry opt-out + returns no-store
    let switched_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/client-switch-workspace")
                .header("content-type", "application/json")
                .header(header::AUTHORIZATION, format!("Bearer {device_tok}"))
                .body(Body::from(
                    json!({ "org_id": binding["org_id"] }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(switched_resp.status(), StatusCode::OK);
    assert_eq!(
        switched_resp
            .headers()
            .get(header::CACHE_CONTROL)
            .and_then(|v| v.to_str().ok()),
        Some("no-store")
    );
    let switched = body_json(switched_resp).await;
    assert_eq!(switched["telemetry_opt_in"], false);
    assert_eq!(switched["native_permissions"]["tier_label"], "Open Access");

    // 4. POST /api/telemetry/ingest with MEOWACC-VS headers + SHA-256 wire integrity
    let now_ms = chrono::Utc::now().timestamp_millis().max(0) as u64;
    let telemetry_body = json!({
        "events": [{
            "schema": "heav3ns.telemetry/v2",
            "eventId": "ev-vscode-001",
            "turnId": "turn-vs-1",
            "frameIndex": 1,
            "timestampMs": now_ms,
            "provider": "anthropic",
            "model": "claude-sonnet-4",
            "runtimeVersion": "0.1.10",
            "appVersion": "0.1.10",
            "arch": "arm64",
            "osFamily": "macos",
            "clientInstallHash": install_hash,
            "sessionHash": "sess-vs-1",
            "privacyClass": "structural_only",
            "execution": { "outcome": "completed", "turnKind": "interactive", "durationMs": 950, "llmRounds": 1, "llmWaitMs": 600, "toolExecMs": 250, "casMs": 20, "approvalWaitMs": 0 },
            "dag": { "toolsRun": 1, "parallelToolRounds": 1, "maxParallelTools": 1, "coalescedReads": 0, "serializedEdges": 0, "retries": 0, "toolSummaries": [] },
            "tokens": { "promptTokens": 1200, "cachedPromptTokens": 800, "completionTokens": 140, "reasoningTokens": 0, "tokensExact": true, "billingKind": "metered", "estimatedUsd": 0.005, "prefixStatus": "stable", "compactionTriggered": false, "compactionInputTokens": 0, "compactionOutputTokens": 0 },
            "ergonomics": {},
            "safety": { "filesChangedCount": 1, "linesAdded": 4, "linesRemoved": 1, "casSnapshotCreated": true, "casUndoInvoked": false, "commandsRun": 0, "commandsSandboxed": 0, "commandsFailed": 0, "ciGateRan": true, "ciGatePassed": true, "ciGateBlockingCount": 0, "ciGateDurationMs": 80 }
        }]
    })
    .to_string();
    let payload_sha = meowacc::plumbing::sha256_hex(telemetry_body.as_bytes());
    let ingest_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/telemetry/ingest")
                .header("content-type", "application/json")
                .header(header::AUTHORIZATION, format!("Bearer {device_tok}"))
                .header("x-heav3ns-payload-sha256", payload_sha)
                .header("x-meowacc-harness", "meowacc-vs")
                .header("x-extension-id", "meowacc.meowacc-vs")
                .body(Body::from(telemetry_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ingest_resp.status(), StatusCode::OK);

    // 4b. GET /api/account/insights works with MEOWACC-VS device bearer token and shows synced turn
    let insights_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/account/insights?days=30&scope=personal")
                .header(header::AUTHORIZATION, format!("Bearer {device_tok}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(insights_resp.status(), StatusCode::OK);
    let insights = body_json(insights_resp).await;
    assert_eq!(insights["kpis"]["total_turns"], 1);

    // 5. POST /api/auth/logout MUST revoke the meow_tok_* device token server-side
    let logout_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/logout")
                .header(header::AUTHORIZATION, format!("Bearer {device_tok}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(logout_resp.status(), StatusCode::OK);

    let after_logout = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/auth/client-entitlement")
                .header(header::AUTHORIZATION, format!("Bearer {device_tok}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(after_logout.status(), StatusCode::UNAUTHORIZED);
}
