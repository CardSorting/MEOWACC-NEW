// [LAYER: UI]
//! End-to-end integration tests for MEOW/ACC private backend/admin-only CUA Session VOD
//! bucket API (`/api/admin/cua-vod/*`).

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use meowacc::{api::build_router, build_default_studio};
use serde_json::{json, Value};
use tower::ServiceExt;

const TEST_SECRET: &str = "meowacc-rust-cua-vod-secret-12345678";

fn build_mp4_box(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + payload.len());
    out.extend_from_slice(&((8 + payload.len()) as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(payload);
    out
}

fn synthetic_fmp4() -> Vec<u8> {
    let mut buf = Vec::new();
    buf.extend_from_slice(&build_mp4_box(b"ftyp", b"isom\0\0\x02\0isomiso2mp41"));
    buf.extend_from_slice(&build_mp4_box(b"moov", b"mvhd-cua-vod-header"));
    buf.extend_from_slice(&build_mp4_box(b"moof", b"mfhd-fragment-001"));
    buf.extend_from_slice(&build_mp4_box(b"mdat", &[0x55u8; 48]));
    buf
}

fn test_app() -> axum::Router {
    let svc = build_default_studio().with_admin_telemetry_secret(TEST_SECRET);
    build_router(svc)
}

#[tokio::test]
async fn admin_cua_vod_full_lifecycle_range_stream_and_security_guards() {
    let app = test_app();

    // 1. Browser Origin rejected with 403
    let origin_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/admin/cua-vod/sessions")
                .header("origin", "https://meowacc.com")
                .header("x-meowacc-internal-secret", TEST_SECRET)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(origin_resp.status(), StatusCode::FORBIDDEN);

    // 2. Missing secret rejected with 401
    let unauth = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/admin/cua-vod/sessions")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

    // 3. Create session
    let session_id = "cua_vod_rust_001";
    let create = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/admin/cua-vod/sessions")
                .header("content-type", "application/json")
                .header("x-meowacc-internal-secret", TEST_SECRET)
                .body(Body::from(
                    json!({
                        "sessionId": session_id,
                        "scopeKey": "project:cua-bench",
                        "containerFormat": "video/mp4",
                        "fps": 2,
                        "width": 1280,
                        "height": 800
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create.status(), StatusCode::CREATED);

    // 4. Upload 2 parts
    let mp4 = synthetic_fmp4();
    let mid = mp4.len() / 2;
    let p1 = &mp4[..mid];
    let p2 = &mp4[mid..];
    let sha_full = meowacc::plumbing::sha256_hex(&mp4);

    for (idx, chunk) in [(1usize, p1), (2usize, p2)] {
        let p_sha = meowacc::plumbing::sha256_hex(chunk);
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri(format!(
                        "/api/admin/cua-vod/sessions/{session_id}/parts/{idx}"
                    ))
                    .header("x-meowacc-internal-secret", TEST_SECRET)
                    .header("x-heav3ns-part-sha256", p_sha)
                    .body(Body::from(chunk.to_vec()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }

    // 5. Complete session
    let complete = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/admin/cua-vod/sessions/{session_id}/complete"))
                .header("content-type", "application/json")
                .header("x-meowacc-internal-secret", TEST_SECRET)
                .body(Body::from(
                    json!({
                        "expectedSizeBytes": mp4.len(),
                        "expectedSha256": sha_full,
                        "durationMs": 3100
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(complete.status(), StatusCode::CREATED);

    // 6. Range stream (206 Partial Content)
    let range_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/admin/cua-vod/sessions/{session_id}/stream"))
                .header("x-meowacc-internal-secret", TEST_SECRET)
                .header("range", "bytes=0-11")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(range_resp.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        range_resp.headers().get("content-range").unwrap(),
        &format!("bytes 0-11/{}", mp4.len())
    );
    let body = range_resp.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(&body[..], &mp4[..12]);

    // 7. Timeline upload + secret rejection
    let bad_tl = br#"{"offsetMs":10,"detail":"sk-proj-secretleak1234567890"}"#;
    let bad_tl_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/admin/cua-vod/sessions/{session_id}/timeline"))
                .header("x-meowacc-internal-secret", TEST_SECRET)
                .header(
                    "x-heav3ns-payload-sha256",
                    meowacc::plumbing::sha256_hex(bad_tl),
                )
                .body(Body::from(bad_tl.to_vec()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_tl_resp.status(), StatusCode::FORBIDDEN);

    let good_tl = concat!(
        r#"{"offsetMs":50,"action":"click","targetKey":"el:ok"}"#,
        "\n",
        r#"{"kind":"diagnostics_summary","summary":{"totalActions":1,"dedupHits":0}}"#,
        "\n"
    )
    .as_bytes();
    let good_tl_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/admin/cua-vod/sessions/{session_id}/timeline"))
                .header("x-meowacc-internal-secret", TEST_SECRET)
                .header(
                    "x-heav3ns-payload-sha256",
                    meowacc::plumbing::sha256_hex(good_tl),
                )
                .body(Body::from(good_tl.to_vec()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(good_tl_resp.status(), StatusCode::CREATED);

    // 8. List & verify diagnostics summary propagated into manifest
    let list_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/admin/cua-vod/sessions?status=available")
                .header("x-meowacc-internal-secret", TEST_SECRET)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(list_resp.status(), StatusCode::OK);
    let list_json: Value =
        serde_json::from_slice(&list_resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(list_json["totalSessions"], 1);
    assert_eq!(
        list_json["sessions"][0]["diagnosticsSummary"]["totalActions"],
        1
    );
}
