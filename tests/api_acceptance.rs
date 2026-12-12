// [LAYER: UI]
//! Integration & acceptance tests for MEOW/ACC Studio Rust server.

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

use meowacc::{
    api::build_router, build_mock_studio, core::studio_service::pinned_heav3ns_code_fallback,
};

async fn body_json(resp: axum::response::Response) -> Value {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn healthz_and_readyz_return_ok() {
    let app = build_router(build_mock_studio(pinned_heav3ns_code_fallback()));

    let health = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/healthz")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(health.status(), StatusCode::OK);
    assert!(health.headers().contains_key("x-request-id"));
    assert!(health.headers().contains_key("server-timing"));
    assert_eq!(
        health.headers().get("x-content-type-options").unwrap(),
        "nosniff"
    );

    let ready = app
        .oneshot(
            Request::builder()
                .uri("/readyz")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ready.status(), StatusCode::OK);
    let body = body_json(ready).await;
    assert_eq!(body["status"], "ok");
    assert_eq!(body["catalog_count"], 1);
}

#[tokio::test]
async fn releases_catalog_and_manifest_cache_work() {
    let app = build_router(build_mock_studio(pinned_heav3ns_code_fallback()));

    let list_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/releases")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(list_resp.status(), StatusCode::OK);
    let list_body = body_json(list_resp).await;
    assert_eq!(list_body["catalog"][0]["slug"], "heav3ns-code");

    // First fetch -> MISS
    let first = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/releases/heav3ns-code/latest.json")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(first.status(), StatusCode::OK);
    assert_eq!(first.headers().get("x-manifest-cache").unwrap(), "MISS");

    // Second fetch -> HIT
    let second = app
        .oneshot(
            Request::builder()
                .uri("/api/releases/heav3ns-code/latest.json")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(second.status(), StatusCode::OK);
    assert_eq!(second.headers().get("x-manifest-cache").unwrap(), "HIT");
}

#[tokio::test]
async fn verify_checksum_validates_and_records_audit() {
    let app = build_router(build_mock_studio(pinned_heav3ns_code_fallback()));

    let valid_sha = "725d8629d01bc3f51b66148996e26a95244aa5133342e2f25afef33d271a2c18";
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/releases/heav3ns-code/verify")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "arch": "arm64",
                        "artifact": "dmg",
                        "sha256": valid_sha
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = body_json(resp).await;
    assert_eq!(body["valid"], true);

    let audit_resp = app
        .oneshot(
            Request::builder()
                .uri("/api/releases/heav3ns-code/audit")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(audit_resp.status(), StatusCode::OK);
    let audit_body = body_json(audit_resp).await;
    assert!(!audit_body["events"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn static_export_serves_nextjs_out_if_present() {
    let mut studio = build_mock_studio(pinned_heav3ns_code_fallback());
    let dist = std::path::PathBuf::from("frontend/out");
    if dist.is_dir() {
        studio = studio.with_ui_dist_dir(dist);
        let app = build_router(studio);
        let home = app
            .clone()
            .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(home.status(), StatusCode::OK);

        let code = app
            .clone()
            .oneshot(Request::builder().uri("/code").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(code.status(), StatusCode::OK);

        let rankings = app
            .oneshot(
                Request::builder()
                    .uri("/rankings")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rankings.status(), StatusCode::OK);
    }
}
