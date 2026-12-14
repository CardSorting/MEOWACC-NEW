// [LAYER: UI]
//! End-to-end acceptance tests for the MEOW/ACC Pooled Chess ELO & Online Matchmaking Arena.

use std::sync::Arc;

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

use meowacc::{
    api::build_router,
    core::StudioService,
    infrastructure::{D1Ledger, LocalRateLimitCoordinator, MockReleaseClient, R2ObjectStore},
};

fn build_test_app() -> (axum::Router, StudioService) {
    let ledger = Arc::new(D1Ledger::new());
    let store = Arc::new(R2ObjectStore::new());
    let upstream = Arc::new(MockReleaseClient::with_manifest(json!({})));
    let rate_limiter = Arc::new(LocalRateLimitCoordinator::new(
        std::time::Duration::from_secs(60),
        10_000,
    ));
    let service = StudioService::new(ledger, store, upstream, rate_limiter);
    (build_router(service.clone()), service)
}

async fn send_json(
    app: &axum::Router,
    method: &str,
    uri: &str,
    bearer: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(tok) = bearer {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {tok}"));
    }
    let req = if let Some(b) = body {
        builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(b.to_string()))
            .unwrap()
    } else {
        builder.body(Body::empty()).unwrap()
    };
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let parsed: Value = serde_json::from_slice(&bytes).unwrap_or(json!({}));
    (status, parsed)
}

async fn signup_player(app: &axum::Router, email: &str, display_name: &str) -> (String, String) {
    let (status, body) = send_json(
        app,
        "POST",
        "/api/auth/signup",
        None,
        Some(json!({
            "email": email,
            "password": "SovereignPassword#2026",
            "display_name": display_name,
            "workspace_name": format!("{display_name} Lab"),
            "tier": "solo"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "signup failed: {body}");
    let token = body["bearer_token"].as_str().unwrap().to_string();
    let account_id = body["account"]["account_id"].as_str().unwrap().to_string();
    (token, account_id)
}

#[tokio::test]
async fn pooled_matchmaking_fools_mate_glicko2_settlement_and_leaderboard() {
    let (app, _svc) = build_test_app();
    let (tok_a, id_a) = signup_player(&app, "kuroha@meowacc.test", "Kuroha").await;
    let (tok_b, id_b) = signup_player(&app, "sora@meowacc.test", "Sora").await;
    let (tok_c, _id_c) = signup_player(&app, "mikan@meowacc.test", "Mikan").await;

    // 1. Player A enters Blitz 3+2 queue -> queued
    let (st, q_a) = send_json(
        &app,
        "POST",
        "/api/chess/v1/queue/join",
        Some(&tok_a),
        Some(json!({ "pool": "blitz", "time_control": "blitz_3_2" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(q_a["state"], "queued");
    assert_eq!(q_a["pool_queued_players"], 1);

    // 2. Player B enters Blitz 3+2 queue -> immediately matched!
    let (st, q_b) = send_json(
        &app,
        "POST",
        "/api/chess/v1/queue/join",
        Some(&tok_b),
        Some(json!({ "pool": "blitz", "time_control": "blitz_3_2" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(q_b["state"], "matched");
    let m = &q_b["active_match"];
    let match_id = m["match_id"].as_str().unwrap().to_string();
    assert_eq!(m["pool"], "blitz");
    assert_eq!(m["time_control_id"], "blitz_3_2");
    assert_eq!(m["status"], "active");
    assert!(m["white_stakes"]["win_delta"].as_i64().unwrap() > 0);
    assert!(m["black_stakes"]["win_delta"].as_i64().unwrap() > 0);

    let (white_tok, black_tok, white_id, black_id) =
        if m["white_account_id"].as_str().unwrap() == id_a {
            (tok_a.as_str(), tok_b.as_str(), id_a.as_str(), id_b.as_str())
        } else {
            (tok_b.as_str(), tok_a.as_str(), id_b.as_str(), id_a.as_str())
        };

    // 3. Player A polling queue recovers the active match immediately
    let (st, poll_a) = send_json(
        &app,
        "GET",
        "/api/chess/v1/queue/status",
        Some(&tok_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(poll_a["state"], "matched");
    assert_eq!(poll_a["active_match"]["match_id"], match_id);

    // 4. Security: Non-participant cannot submit a move; Black cannot move on White's turn; illegal move rejected
    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/chess/v1/matches/{match_id}/move"),
        Some(&tok_c),
        Some(json!({ "uci": "e2e4" })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/chess/v1/matches/{match_id}/move"),
        Some(black_tok),
        Some(json!({ "uci": "e7e5" })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/chess/v1/matches/{match_id}/move"),
        Some(white_tok),
        Some(json!({ "uci": "e2e5" })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // Optimistic concurrency: stale expected_ply is rejected deterministically with 409 Conflict
    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/chess/v1/matches/{match_id}/move"),
        Some(white_tok),
        Some(json!({ "uci": "e2e4", "expected_ply": 3 })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Authenticated GET match stamps authoritative viewer_color
    let (st, black_view) = send_json(
        &app,
        "GET",
        &format!("/api/chess/v1/matches/{match_id}"),
        Some(black_tok),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(black_view["viewer_color"], "black");

    // 5. Play Fool's Mate: 1. f3 e5 2. g4 Qh4#
    for (tok, uci) in [
        (white_tok, "f2f3"),
        (black_tok, "e7e5"),
        (white_tok, "g2g4"),
        (black_tok, "d8h4"),
    ] {
        let (st, mv_resp) = send_json(
            &app,
            "POST",
            &format!("/api/chess/v1/matches/{match_id}/move"),
            Some(tok),
            Some(json!({ "uci": uci })),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "move {uci} failed: {mv_resp}");
    }

    // 6. Verify match finished with Checkmate & Glicko-2 ELO deltas applied
    let (st, final_match) = send_json(
        &app,
        "GET",
        &format!("/api/chess/v1/matches/{match_id}"),
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(final_match["status"], "finished");
    assert_eq!(final_match["outcome"], "black_win");
    assert_eq!(final_match["termination"], "checkmate");
    assert_eq!(final_match["rated_applied"], true);
    let w_delta = final_match["white_delta"].as_i64().unwrap();
    let b_delta = final_match["black_delta"].as_i64().unwrap();
    assert!(
        w_delta < -50,
        "expected large provisional loss delta, got {w_delta}"
    );
    assert!(
        b_delta > 50,
        "expected large provisional win delta, got {b_delta}"
    );
    assert_eq!(final_match["moves"][3]["san"], "Qh4#");

    // 7. Verify Blitz leaderboard ranks Black #1 and White #2, while Bullet pool remains isolated/empty!
    let (st, blitz_lb) = send_json(
        &app,
        "GET",
        "/api/chess/v1/leaderboard?pool=blitz&include_provisional=true",
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(blitz_lb["total"], 2);
    assert_eq!(blitz_lb["entries"][0]["account_id"], black_id);
    assert_eq!(blitz_lb["entries"][0]["rank"], 1);
    assert_eq!(blitz_lb["entries"][1]["account_id"], white_id);
    assert_eq!(blitz_lb["entries"][1]["rank"], 2);

    let (st, bullet_lb) = send_json(
        &app,
        "GET",
        "/api/chess/v1/leaderboard?pool=bullet&include_provisional=true",
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(bullet_lb["total"], 0);

    // 8. Verify profile includes all 3 pools + rating history
    let (st, prof) = send_json(
        &app,
        "GET",
        "/api/chess/v1/profile/me",
        Some(black_tok),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(prof["total_games"], 1);
    assert_eq!(prof["total_wins"], 1);
    assert_eq!(prof["pools"].as_array().unwrap().len(), 3);
    assert_eq!(prof["recent_history"].as_array().unwrap().len(), 1);

    // 9. Verify 2-way Rematch swaps White & Black colors!
    let (st, rm1) = send_json(
        &app,
        "POST",
        &format!("/api/chess/v1/matches/{match_id}/rematch"),
        Some(white_tok),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(rm1["rematch_offered_by"], white_id);

    let (st, rm2) = send_json(
        &app,
        "POST",
        &format!("/api/chess/v1/matches/{match_id}/rematch"),
        Some(black_tok),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(rm2["status"], "active");
    assert_ne!(rm2["match_id"], match_id);
    // Color swap verified: former Black is now White!
    assert_eq!(rm2["white_account_id"], black_id);
    assert_eq!(rm2["black_account_id"], white_id);
}

#[tokio::test]
async fn early_abort_and_draw_agreement_and_wal_persistence_across_restart() {
    let tmp = tempfile::tempdir().unwrap();
    let ledger = Arc::new(D1Ledger::open(tmp.path()).unwrap());
    let store = Arc::new(R2ObjectStore::new());
    let upstream = Arc::new(MockReleaseClient::with_manifest(json!({})));
    let rate_limiter = Arc::new(LocalRateLimitCoordinator::new(
        std::time::Duration::from_secs(60),
        10_000,
    ));
    let service = StudioService::new(ledger, store, upstream, rate_limiter);
    let app = build_router(service);

    let (tok_a, id_a) = signup_player(&app, "haku@meowacc.test", "Haku").await;
    let (tok_b, _id_b) = signup_player(&app, "yoru@meowacc.test", "Yoru").await;

    // Pair in Rapid 10+0 and immediately abort before move 2 -> 0 ELO delta
    let _ = send_json(
        &app,
        "POST",
        "/api/chess/v1/queue/join",
        Some(&tok_a),
        Some(json!({ "pool": "rapid", "time_control": "rapid_10_0" })),
    )
    .await;
    let (_, matched) = send_json(
        &app,
        "POST",
        "/api/chess/v1/queue/join",
        Some(&tok_b),
        Some(json!({ "pool": "rapid", "time_control": "rapid_10_0" })),
    )
    .await;
    let abort_id = matched["active_match"]["match_id"]
        .as_str()
        .unwrap()
        .to_string();
    let (st, aborted) = send_json(
        &app,
        "POST",
        &format!("/api/chess/v1/matches/{abort_id}/abort"),
        Some(&tok_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(aborted["outcome"], "aborted");
    assert_eq!(aborted["white_delta"], 0);
    assert_eq!(aborted["black_delta"], 0);

    // Pair again in Bullet 1+0, play 2 plies, then agree to a draw -> rated draw persisted!
    let _ = send_json(
        &app,
        "POST",
        "/api/chess/v1/queue/join",
        Some(&tok_a),
        Some(json!({ "pool": "bullet", "time_control": "bullet_1_0" })),
    )
    .await;
    let (_, matched2) = send_json(
        &app,
        "POST",
        "/api/chess/v1/queue/join",
        Some(&tok_b),
        Some(json!({ "pool": "bullet", "time_control": "bullet_1_0" })),
    )
    .await;
    let m2_id = matched2["active_match"]["match_id"]
        .as_str()
        .unwrap()
        .to_string();
    let (w_tok, b_tok) = if matched2["active_match"]["white_account_id"]
        .as_str()
        .unwrap()
        == id_a
    {
        (tok_a.as_str(), tok_b.as_str())
    } else {
        (tok_b.as_str(), tok_a.as_str())
    };
    let _ = send_json(
        &app,
        "POST",
        &format!("/api/chess/v1/matches/{m2_id}/move"),
        Some(w_tok),
        Some(json!({ "uci": "e2e4" })),
    )
    .await;
    let _ = send_json(
        &app,
        "POST",
        &format!("/api/chess/v1/matches/{m2_id}/move"),
        Some(b_tok),
        Some(json!({ "uci": "e7e5" })),
    )
    .await;
    let (st, offered) = send_json(
        &app,
        "POST",
        &format!("/api/chess/v1/matches/{m2_id}/draw/offer"),
        Some(w_tok),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(offered["draw_offered_by"], "white");

    let (st, drawn) = send_json(
        &app,
        "POST",
        &format!("/api/chess/v1/matches/{m2_id}/draw/respond"),
        Some(b_tok),
        Some(json!({ "accept": true })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(drawn["outcome"], "draw");
    assert_eq!(drawn["termination"], "draw_agreement");

    // Reopen D1Ledger from disk (simulating full server restart) and verify Bullet rankings survived!
    drop(app);
    let reopened_ledger = Arc::new(D1Ledger::open(tmp.path()).unwrap());
    let reopened_svc = StudioService::new(
        reopened_ledger,
        Arc::new(R2ObjectStore::new()),
        Arc::new(MockReleaseClient::with_manifest(json!({}))),
        Arc::new(LocalRateLimitCoordinator::new(
            std::time::Duration::from_secs(60),
            10_000,
        )),
    );
    let lb = reopened_svc
        .chess()
        .get_leaderboard(meowacc::domain::ChessPool::Bullet, true, 10);
    assert_eq!(lb.len(), 2);
    assert_eq!(lb[0].draws, 1);
    assert_eq!(lb[1].draws, 1);
}

#[tokio::test]
async fn direct_friend_challenge_casual_unrated_and_rematch_active_match_guard() {
    let (app, _svc) = build_test_app();
    let (tok_a, _id_a) = signup_player(&app, "nori@meowacc.test", "Nori").await;
    let (tok_b, _id_b) = signup_player(&app, "kuro2@meowacc.test", "Kuro2").await;
    let (tok_c, _id_c) = signup_player(&app, "sora2@meowacc.test", "Sora2").await;

    // 1. Player A creates a casual (unrated) Bullet 2+1 friend challenge invite code
    let (st, ch) = send_json(
        &app,
        "POST",
        "/api/chess/v1/challenges",
        Some(&tok_a),
        Some(json!({ "pool": "bullet", "time_control": "bullet_2_1", "rated": false, "preferred_color": "white" })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let code = ch["code"].as_str().unwrap().to_string();
    assert_eq!(code.len(), 6);
    assert_eq!(ch["rated"], false);

    // 2. Self-acceptance is strictly blocked with 409 Conflict
    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/chess/v1/challenges/{code}/accept"),
        Some(&tok_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // 3. Player B accepts invite -> instant casual match, B is stamped viewer_color = "black"
    let (st, m) = send_json(
        &app,
        "POST",
        &format!("/api/chess/v1/challenges/{code}/accept"),
        Some(&tok_b),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(m["viewer_color"], "black");
    assert_eq!(m["rated"], false);
    let match_id = m["match_id"].as_str().unwrap().to_string();

    // 4. Fool's mate in casual challenge -> 0 ELO delta and leaderboard stays clean
    for (tok, uci) in [
        (tok_a.as_str(), "f2f3"),
        (tok_b.as_str(), "e7e5"),
        (tok_a.as_str(), "g2g4"),
        (tok_b.as_str(), "d8h4"),
    ] {
        let (st, _) = send_json(
            &app,
            "POST",
            &format!("/api/chess/v1/matches/{match_id}/move"),
            Some(tok),
            Some(json!({ "uci": uci })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
    }
    let (_, finished) = send_json(
        &app,
        "GET",
        &format!("/api/chess/v1/matches/{match_id}"),
        Some(&tok_a),
        None,
    )
    .await;
    assert_eq!(finished["termination"], "checkmate");
    assert_eq!(finished["white_delta"], 0);
    assert_eq!(finished["black_delta"], 0);

    // 5. Player A enters a new live match against Player C; rematch on Match 1 must be blocked!
    let _ = send_json(
        &app,
        "POST",
        "/api/chess/v1/queue/join",
        Some(&tok_a),
        Some(json!({ "pool": "blitz", "time_control": "blitz_3_0" })),
    )
    .await;
    let (_, live_ac) = send_json(
        &app,
        "POST",
        "/api/chess/v1/queue/join",
        Some(&tok_c),
        Some(json!({ "pool": "blitz", "time_control": "blitz_3_0" })),
    )
    .await;
    assert_eq!(live_ac["state"], "matched");

    // B offers rematch on Match 1, then A tries to accept while already in live match with C -> 409 Conflict!
    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/chess/v1/matches/{match_id}/rematch"),
        Some(&tok_b),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/chess/v1/matches/{match_id}/rematch"),
        Some(&tok_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // 6. Verify authoritative PGN export endpoint returns FIDE headers + SAN movetext
    let pgn_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/chess/v1/matches/{match_id}/pgn"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pgn_resp.status(), StatusCode::OK);
    let pgn_text = String::from_utf8(
        pgn_resp
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    assert!(pgn_text.contains("[Event \"MEOW/ACC Casual Bullet 2+1\"]"));
    assert!(pgn_text.contains("1. f3 e5 2. g4 Qh4# 0-1"));

    // 7. Mutual-exclusion race guard: creating a challenge appears in profile/me, and entering the
    //    public queue automatically cancels the open challenge so a friend cannot double-pair!
    let (tok_d, _) = signup_player(&app, "mikan2@meowacc.test", "Mikan2").await;
    let (st, ch2) = send_json(
        &app,
        "POST",
        "/api/chess/v1/challenges",
        Some(&tok_b),
        Some(json!({ "pool": "rapid", "time_control": "rapid_10_0", "rated": true })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let code2 = ch2["code"].as_str().unwrap().to_string();

    let (st, prof_b) = send_json(&app, "GET", "/api/chess/v1/profile/me", Some(&tok_b), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(prof_b["active_challenge"]["code"], code2);

    // B enters public queue -> B's open challenge code2 is atomically cancelled!
    let (st, _) = send_json(
        &app,
        "POST",
        "/api/chess/v1/queue/join",
        Some(&tok_b),
        Some(json!({ "pool": "rapid", "time_control": "rapid_10_0" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/chess/v1/challenges/{code2}/accept"),
        Some(&tok_d),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // 8. Pool vs time_control mismatch must be rejected with 400 Bad Request (never silently misrouted!)
    let (st, _) = send_json(
        &app,
        "POST",
        "/api/chess/v1/queue/join",
        Some(&tok_d),
        Some(json!({ "pool": "bullet", "time_control": "rapid_10_0" })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
}
