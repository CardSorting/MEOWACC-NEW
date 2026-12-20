// [LAYER: UI]
//! Backend & admin-only sovereign telemetry bucket acceptance tests.
//! Proves fail-closed secret enforcement, browser-origin rejection, SHA-256 verification,
//! raw-secret blocking, private-file exclusion, idempotent dedup, CRUD, and zero leakage
//! into public telemetry/shards routes.

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

use meowacc::{api::build_router, build_default_studio, plumbing::sha256_hex};

const TEST_ADMIN_SECRET: &str = "meowacc-admin-sovereign-bucket-secret-99887766";

async fn body_json(resp: axum::response::Response) -> Value {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap_or(Value::Null)
}

#[tokio::test]
async fn admin_bucket_fails_closed_without_secret_and_blocks_browser_origins() {
    let svc_no_secret = build_default_studio().with_admin_telemetry_secret("");
    let app_no_secret = build_router(svc_no_secret);

    let r_unconfigured = app_no_secret
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/admin/sovereign-telemetry/objects")
                .header("x-meowacc-internal-secret", TEST_ADMIN_SECRET)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_unconfigured.status(), StatusCode::FORBIDDEN);

    let svc = build_default_studio()
        .with_pro_desk_key("pro-desk-key-should-never-unlock-admin-bucket")
        .with_admin_telemetry_secret(TEST_ADMIN_SECRET);
    let app = build_router(svc);

    // Unauthenticated rejected (401)
    let r_unauth = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/admin/sovereign-telemetry/objects")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_unauth.status(), StatusCode::UNAUTHORIZED);

    // Pro Desk key cannot access admin bucket (401)
    let r_pro = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/admin/sovereign-telemetry/objects")
                .header(
                    "x-meowacc-desk-key",
                    "pro-desk-key-should-never-unlock-admin-bucket",
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_pro.status(), StatusCode::UNAUTHORIZED);

    // Browser Origin header rejected even with valid secret (403)
    let r_origin = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/admin/sovereign-telemetry/objects")
                .header("origin", "https://meowacc.com")
                .header("x-meowacc-internal-secret", TEST_ADMIN_SECRET)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_origin.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        r_origin.headers().get("x-meowacc-scope").unwrap(),
        "admin-backend-only"
    );
}

#[tokio::test]
async fn admin_bucket_sync_dedup_crud_validation_and_public_isolation() {
    let svc = build_default_studio().with_admin_telemetry_secret(TEST_ADMIN_SECRET);
    let app = build_router(svc);

    let payload = br#"{"episodeId":"ep-nano-1","target":"nano_edge_05b_3b","compressionRatio":2.4}
"#;
    let digest = sha256_hex(payload);

    // 1. Valid admin sync succeeds (201 Created)
    let r_put = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/admin/sovereign-telemetry/sync")
                .header("x-meowacc-internal-secret", TEST_ADMIN_SECRET)
                .header("x-heav3ns-object-key", "vault-01/sft_episodes.jsonl")
                .header("x-heav3ns-payload-sha256", &digest)
                .header("x-heav3ns-target-class", "nano_edge_05b_3b")
                .header("x-heav3ns-compression-ratio", "2.40")
                .body(Body::from(payload.as_slice()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_put.status(), StatusCode::CREATED);
    assert_eq!(
        r_put.headers().get("cache-control").unwrap(),
        "no-store, private"
    );
    assert_eq!(
        r_put.headers().get("x-robots-tag").unwrap(),
        "noindex, nofollow"
    );
    let j_put = body_json(r_put).await;
    assert_eq!(j_put["bucket"], "meowacc-sovereign-telemetry");
    assert_eq!(j_put["deduplicated"], false);
    assert_eq!(j_put["sha256"], digest);

    // 2. Identical re-sync deduplicates cleanly (200 OK)
    let r_dup = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/admin/sovereign-telemetry/sync")
                .header("x-meowacc-internal-secret", TEST_ADMIN_SECRET)
                .header("x-heav3ns-object-key", "vault-01/sft_episodes.jsonl")
                .header("x-heav3ns-payload-sha256", &digest)
                .body(Body::from(payload.as_slice()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_dup.status(), StatusCode::OK);
    let j_dup = body_json(r_dup).await;
    assert_eq!(j_dup["deduplicated"], true);

    // 3. Admin list returns metadata
    let r_list = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/admin/sovereign-telemetry/objects?prefix=vault-01/")
                .header("x-meowacc-internal-secret", TEST_ADMIN_SECRET)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_list.status(), StatusCode::OK);
    let j_list = body_json(r_list).await;
    assert_eq!(j_list["totalObjects"], 1);
    assert_eq!(j_list["objects"][0]["targetClass"], "nano_edge_05b_3b");
    assert_eq!(j_list["objects"][0]["compressionRatio"], "2.40");

    // 4. Admin download returns exact bytes + sha256 header
    let r_get = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/admin/sovereign-telemetry/objects/vault-01/sft_episodes.jsonl")
                .header("x-meowacc-internal-secret", TEST_ADMIN_SECRET)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_get.status(), StatusCode::OK);
    assert_eq!(
        r_get.headers().get("x-heav3ns-payload-sha256").unwrap(),
        digest.as_str()
    );
    let got_bytes = r_get.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(got_bytes.as_ref(), payload);

    // 5. Rejects SHA-256 mismatch, local-only vault files, and unredacted secrets
    let r_bad_sha = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/admin/sovereign-telemetry/sync")
                .header("x-meowacc-internal-secret", TEST_ADMIN_SECRET)
                .header("x-heav3ns-object-key", "vault-01/other.jsonl")
                .header("x-heav3ns-payload-sha256", "0".repeat(64))
                .body(Body::from(payload.as_slice()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_bad_sha.status(), StatusCode::BAD_REQUEST);

    let r_salt = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/admin/sovereign-telemetry/sync")
                .header("x-meowacc-internal-secret", TEST_ADMIN_SECRET)
                .header("x-heav3ns-object-key", "vault-01/.vault_salt.json")
                .header("x-heav3ns-payload-sha256", &digest)
                .body(Body::from(payload.as_slice()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_salt.status(), StatusCode::BAD_REQUEST);

    let secret_leak = [
        r#"{"leak":""#,
        "sk",
        "-proj-",
        "CANARYSECRET1234567890\"}\n",
    ]
    .concat();
    let leak_sha = sha256_hex(secret_leak.as_bytes());
    let r_leak = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/admin/sovereign-telemetry/sync")
                .header("x-meowacc-internal-secret", TEST_ADMIN_SECRET)
                .header("x-heav3ns-object-key", "vault-01/leaked.jsonl")
                .header("x-heav3ns-payload-sha256", &leak_sha)
                .body(Body::from(secret_leak))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_leak.status(), StatusCode::FORBIDDEN);

    // 6. Public `/api/telemetry/shards` never exposes admin sovereign bucket objects
    let r_shards = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/telemetry/shards")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_shards.status(), StatusCode::OK);
    let shards_text = format!("{}", body_json(r_shards).await);
    assert!(!shards_text.contains("sovereign-telemetry"));
    assert!(!shards_text.contains("sft_episodes.jsonl"));

    // 7. Admin delete removes object cleanly
    let r_del = app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri("/api/admin/sovereign-telemetry/objects/vault-01/sft_episodes.jsonl")
                .header("x-meowacc-internal-secret", TEST_ADMIN_SECRET)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_del.status(), StatusCode::OK);
    let r_gone = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/admin/sovereign-telemetry/objects/vault-01/sft_episodes.jsonl")
                .header("x-meowacc-internal-secret", TEST_ADMIN_SECRET)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_gone.status(), StatusCode::NOT_FOUND);
}
