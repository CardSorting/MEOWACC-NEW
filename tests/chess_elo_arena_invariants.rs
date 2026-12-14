// [LAYER: UI]
//! Adversarial concurrency, deadlock-freedom, timeout-unification, and ETag/rank-parity
//! invariant tests for the MEOW/ACC Pooled Chess ELO & Online Matchmaking Arena.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tokio::sync::Barrier;
use tower::ServiceExt;

use meowacc::{
    api::build_router,
    core::StudioService,
    domain::{
        ChessColor, ChessMatchRecord, ChessMatchStatus, ChessOutcome, ChessPlayerRating, ChessPool,
        ChessStakesPreview, ChessTermination, CreateChessChallengeRequest, IReleaseLedger,
        JoinChessQueueRequest, DEFAULT_INITIAL_FEN,
    },
    infrastructure::{D1Ledger, LocalRateLimitCoordinator, MockReleaseClient, R2ObjectStore},
};

fn build_test_harness() -> (axum::Router, StudioService, Arc<D1Ledger>) {
    let ledger = Arc::new(D1Ledger::new());
    let store = Arc::new(R2ObjectStore::new());
    let upstream = Arc::new(MockReleaseClient::with_manifest(json!({})));
    let rate_limiter = Arc::new(LocalRateLimitCoordinator::new(
        Duration::from_secs(60),
        50_000,
    ));
    let service = StudioService::new(ledger.clone(), store, upstream, rate_limiter);
    (build_router(service.clone()), service, ledger)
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

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// Adversarial Concurrency Proof for I1 (Single Active Match) & I2 (Mutual Exclusion):
/// 16 players race simultaneously across `join_queue`, `poll_queue_status`, `create_challenge`,
/// and `accept_challenge` behind a strict synchronization barrier.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_16_player_matchmaking_and_challenge_race_preserves_i1_i2_invariants() {
    let (_app, svc, ledger) = build_test_harness();
    let chess = svc.chess().clone();

    // Seed 2 open challenges before the race so acceptors collide with queue joiners.
    let c0 = chess
        .create_challenge(
            "acc_0",
            "Player0",
            CreateChessChallengeRequest {
                pool: Some("blitz".to_string()),
                time_control: Some("blitz_3_2".to_string()),
                rated: true,
                preferred_color: None,
            },
        )
        .unwrap();
    let c1 = chess
        .create_challenge(
            "acc_1",
            "Player1",
            CreateChessChallengeRequest {
                pool: Some("blitz".to_string()),
                time_control: Some("blitz_3_2".to_string()),
                rated: true,
                preferred_color: None,
            },
        )
        .unwrap();

    let barrier = Arc::new(Barrier::new(20));
    let mut handles = Vec::new();

    // 16 players hammer join_queue concurrently (including acc_0 & acc_1 who own open challenges!)
    for idx in 0..16usize {
        let chess_c = chess.clone();
        let b = barrier.clone();
        handles.push(tokio::spawn(async move {
            let aid = format!("acc_{idx}");
            let name = format!("Player{idx}");
            b.wait().await;
            let _ = chess_c.join_queue(
                &aid,
                &name,
                JoinChessQueueRequest {
                    pool: Some("blitz".to_string()),
                    time_control: Some("blitz_3_2".to_string()),
                    min_rating_delta: Some(100),
                    max_rating_delta: Some(600),
                },
            );
            let _ = chess_c.poll_queue_status(&aid);
        }));
    }

    // 4 extra contenders simultaneously race to accept c0 and c1!
    for (idx, code) in [
        (2usize, c0.code.clone()),
        (3usize, c0.code.clone()),
        (4usize, c1.code.clone()),
        (5usize, c1.code.clone()),
    ] {
        let chess_c = chess.clone();
        let b = barrier.clone();
        handles.push(tokio::spawn(async move {
            let aid = format!("acc_{idx}");
            let name = format!("Player{idx}");
            b.wait().await;
            let _ = chess_c.accept_challenge(&code, &aid, &name);
        }));
    }

    tokio::time::timeout(Duration::from_secs(5), async {
        for h in handles {
            h.await.unwrap();
        }
    })
    .await
    .expect("concurrent matchmaking storm must never deadlock");

    // Formally assert coordinator invariants I1 & I2
    chess
        .verify_coordinator_invariants()
        .expect("coordinator invariants I1 & I2 must hold after concurrent race");

    // Independently verify persisted ledger matches: ZERO account appears in >1 active match!
    let all_matches = ledger.list_chess_matches(None, None, 200);
    let mut active_count_by_account: HashMap<String, usize> = HashMap::new();
    let mut active_match_count = 0usize;
    for m in &all_matches {
        if m.status == ChessMatchStatus::Active {
            active_match_count += 1;
            assert_ne!(
                m.white_account_id, m.black_account_id,
                "anti-self-match invariant violated"
            );
            *active_count_by_account
                .entry(m.white_account_id.clone())
                .or_insert(0) += 1;
            *active_count_by_account
                .entry(m.black_account_id.clone())
                .or_insert(0) += 1;
        }
    }
    assert!(
        active_match_count >= 7,
        "expected >= 7 active pairs from 16 contenders, got {active_match_count}"
    );
    for (aid, cnt) in &active_count_by_account {
        assert_eq!(
            *cnt, 1,
            "I1 VIOLATION: account {aid} appeared in {cnt} active matches simultaneously!"
        );
    }
}

/// Formal Deadlock-Freedom Proof for I3 (`request_rematch` under stripe collision & concurrent queue race):
/// Previously, `request_rematch` called `settle_clock_if_expired(&other.match_id)` while holding
/// `match_locks.lock_key(match_id)`, which self-deadlocked whenever stripes collided (1/32 chance).
/// Here we hammer 40 finished matches + live active matches concurrently under a strict timeout.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn rematch_stripe_collision_never_deadlocks_and_blocks_double_active_match() {
    let (_app, svc, ledger) = build_test_harness();
    let chess = svc.chess().clone();

    // Spawn and immediately finish 40 matches between pairs so stripe buckets are guaranteed to collide
    // (40 > 32 stripes -> Pigeonhole Principle guarantees collisions!).
    let mut finished_matches = Vec::new();
    for i in 0..40usize {
        let a = format!("rm_a_{i}");
        let b = format!("rm_b_{i}");
        let _ = chess
            .join_queue(
                &a,
                &a,
                JoinChessQueueRequest {
                    pool: Some("bullet".to_string()),
                    time_control: Some("bullet_1_0".to_string()),
                    min_rating_delta: Some(100),
                    max_rating_delta: Some(600),
                },
            )
            .unwrap();
        let paired = chess
            .join_queue(
                &b,
                &b,
                JoinChessQueueRequest {
                    pool: Some("bullet".to_string()),
                    time_control: Some("bullet_1_0".to_string()),
                    min_rating_delta: Some(100),
                    max_rating_delta: Some(600),
                },
            )
            .unwrap();
        let mid = paired.active_match.unwrap().record.match_id;
        chess.abort_match(&mid, &a).unwrap();
        // Pre-offer rematch from player A
        chess.request_rematch(&mid, &a).unwrap();
        finished_matches.push((mid, a, b));
    }

    // For EVERY pair, concurrently race:
    //   Task 1: player B accepts rematch on finished match `mid`
    //   Task 2: player A joins a fresh public queue (potentially pairing into another match on the SAME stripe!)
    let barrier = Arc::new(Barrier::new(finished_matches.len() * 2));
    let mut handles = Vec::new();
    for (mid, a, b) in finished_matches {
        let chess1 = chess.clone();
        let b1 = barrier.clone();
        handles.push(tokio::spawn(async move {
            b1.wait().await;
            let _ = chess1.request_rematch(&mid, &b);
        }));
        let chess2 = chess.clone();
        let b2 = barrier.clone();
        handles.push(tokio::spawn(async move {
            b2.wait().await;
            let _ = chess2.join_queue(
                &a,
                &a,
                JoinChessQueueRequest {
                    pool: Some("rapid".to_string()),
                    time_control: Some("rapid_10_0".to_string()),
                    min_rating_delta: Some(100),
                    max_rating_delta: Some(600),
                },
            );
        }));
    }

    tokio::time::timeout(Duration::from_secs(5), async {
        for h in handles {
            h.await.unwrap();
        }
    })
    .await
    .expect("I3 VIOLATION: rematch vs queue storm deadlocked under stripe collision!");

    chess
        .verify_coordinator_invariants()
        .expect("coordinator invariants must hold after 40-pair rematch storm");

    // Verify ZERO accounts ended up in >1 active match
    let mut seen: HashSet<String> = HashSet::new();
    for m in ledger.list_chess_matches(None, None, 500) {
        if m.status == ChessMatchStatus::Active {
            assert!(
                seen.insert(m.white_account_id.clone()),
                "I1 VIOLATION: {} in multiple active matches",
                m.white_account_id
            );
            assert!(
                seen.insert(m.black_account_id.clone()),
                "I1 VIOLATION: {} in multiple active matches",
                m.black_account_id
            );
        }
    }
}

/// Formal Proof of I4 (Unified First-Move 30s Auto-Abort, Idempotent Glicko-2 Settlement,
/// Canonical Leaderboard/Profile Rank Parity, and Exact Overview ETag Invalidation).
#[tokio::test]
async fn unified_timeout_idempotent_settlement_rank_parity_and_etag_invalidation() {
    let (app, svc, ledger) = build_test_harness();
    let chess = svc.chess().clone();

    // 1. Unified 30s first-move abandonment enforcement inside `submit_move`!
    // Inject an active match whose `last_move_at_ms` is 35s ago with 0 moves played.
    let stale_ts = now_ms().saturating_sub(35_000);
    let stale_match = ChessMatchRecord {
        match_id: "cm_stale_first_move".to_string(),
        pool: ChessPool::Blitz,
        time_control_id: "blitz_3_2".to_string(),
        time_control_label: "3+2".to_string(),
        initial_ms: 180_000,
        increment_ms: 2_000,
        rated: true,
        white_account_id: "acc_stale_w".to_string(),
        black_account_id: "acc_stale_b".to_string(),
        white_name: "StaleW".to_string(),
        black_name: "StaleB".to_string(),
        white_rating_before: 1500,
        black_rating_before: 1500,
        white_rd_before: 350.0,
        black_rd_before: 350.0,
        white_provisional: true,
        black_provisional: true,
        white_rating_after: None,
        black_rating_after: None,
        white_delta: None,
        black_delta: None,
        white_stakes: ChessStakesPreview {
            win_delta: 0,
            draw_delta: 0,
            loss_delta: 0,
        },
        black_stakes: ChessStakesPreview {
            win_delta: 0,
            draw_delta: 0,
            loss_delta: 0,
        },
        status: ChessMatchStatus::Active,
        outcome: None,
        winner: None,
        termination: None,
        initial_fen: DEFAULT_INITIAL_FEN.to_string(),
        current_fen: DEFAULT_INITIAL_FEN.to_string(),
        turn: ChessColor::White,
        moves: Vec::new(),
        white_remaining_ms: 180_000,
        black_remaining_ms: 180_000,
        last_move_at_ms: stale_ts,
        draw_offered_by: None,
        rematch_offered_by: None,
        rematch_match_id: None,
        rated_applied: false,
        created_at_ms: stale_ts,
        finished_at_ms: None,
    };
    ledger.save_chess_match(stale_match).unwrap();

    // Attempting to submit move 1 five seconds after the 30s grace window MUST auto-abort (not play e2e4!)
    let view = chess
        .submit_move("cm_stale_first_move", "acc_stale_w", "e2e4", false, Some(0))
        .unwrap();
    assert_eq!(view.record.status, ChessMatchStatus::Finished);
    assert_eq!(view.record.outcome, Some(ChessOutcome::Aborted));
    assert_eq!(view.record.termination, Some(ChessTermination::Aborted));
    assert!(
        view.record.moves.is_empty(),
        "stale move must not be appended after first-move grace expired"
    );
    assert_eq!(view.record.white_delta, Some(0));

    // 2. Canonical Leaderboard vs Profile Rank Parity under exact (rating, rd, games) tie!
    let now = now_ms();
    for (aid, name) in [("acc_tie_a", "TieAlpha"), ("acc_tie_b", "TieBeta")] {
        let mut r = ChessPlayerRating::new_unrated(
            aid.to_string(),
            name.to_string(),
            ChessPool::Rapid,
            now,
        );
        r.rating = 1600.0;
        r.rd = 120.0;
        r.games = 5;
        r.wins = 3;
        r.losses = 2;
        ledger.save_chess_player_rating(r).unwrap();
    }
    let lb = chess.get_leaderboard(ChessPool::Rapid, true, 10);
    assert_eq!(lb.len(), 2);
    let prof_a = chess.get_player_profile("acc_tie_a", "TieAlpha").unwrap();
    let prof_b = chess.get_player_profile("acc_tie_b", "TieBeta").unwrap();
    let rank_a = prof_a
        .pools
        .iter()
        .find(|p| p.pool == ChessPool::Rapid)
        .unwrap()
        .rank
        .unwrap();
    let rank_b = prof_b
        .pools
        .iter()
        .find(|p| p.pool == ChessPool::Rapid)
        .unwrap()
        .rank
        .unwrap();
    assert_eq!(
        rank_a,
        lb.iter()
            .find(|e| e.account_id == "acc_tie_a")
            .unwrap()
            .rank
    );
    assert_eq!(
        rank_b,
        lb.iter()
            .find(|e| e.account_id == "acc_tie_b")
            .unwrap()
            .rank
    );
    assert_ne!(
        rank_a, rank_b,
        "tied players must have deterministic distinct ranks matching leaderboard"
    );

    // 3. Exact Overview ETag invalidation when a finished match enters `recent_matches`!
    let (tok_1, _) = signup_player(&app, "etag1@meowacc.test", "Etag1").await;
    let (tok_2, _) = signup_player(&app, "etag2@meowacc.test", "Etag2").await;

    let ov1 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/chess/v1/overview")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let etag1 = ov1
        .headers()
        .get(header::ETAG)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();

    // Create & abort a casual friend match -> does NOT change pool ratings, DOES change `recent_matches`!
    let (_, ch) = send_json(
        &app,
        "POST",
        "/api/chess/v1/challenges",
        Some(&tok_1),
        Some(json!({ "pool": "bullet", "time_control": "bullet_1_0", "rated": false })),
    )
    .await;
    let code = ch["code"].as_str().unwrap();
    let (_, accepted) = send_json(
        &app,
        "POST",
        &format!("/api/chess/v1/challenges/{code}/accept"),
        Some(&tok_2),
        None,
    )
    .await;
    let mid = accepted["match_id"].as_str().unwrap();
    let _ = send_json(
        &app,
        "POST",
        &format!("/api/chess/v1/matches/{mid}/abort"),
        Some(&tok_1),
        None,
    )
    .await;

    // Request overview with old ETag -> MUST return 200 OK with a NEW ETag (never stale 304!)
    let ov2 = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/chess/v1/overview")
                .header(header::IF_NONE_MATCH, etag1.as_str())
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ov2.status(), StatusCode::OK);
    let etag2 = ov2
        .headers()
        .get(header::ETAG)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    assert_ne!(
        etag1, etag2,
        "overview ETag must invalidate when recent_matches changes"
    );

    // 4. Crash-recovery idempotent Glicko-2 settlement proof:
    // Play a rated Blitz match to checkmate, then forcibly flip `rated_applied = false` on disk
    // (simulating a crash right after writing ratings/history before saving the match) and re-settle:
    // ratings & game counts MUST NOT double-count!
    let _ = send_json(
        &app,
        "POST",
        "/api/chess/v1/queue/join",
        Some(&tok_1),
        Some(json!({ "pool": "blitz", "time_control": "blitz_3_0" })),
    )
    .await;
    let (_, matched) = send_json(
        &app,
        "POST",
        "/api/chess/v1/queue/join",
        Some(&tok_2),
        Some(json!({ "pool": "blitz", "time_control": "blitz_3_0" })),
    )
    .await;
    let rated_mid = matched["active_match"]["match_id"]
        .as_str()
        .unwrap()
        .to_string();
    let white_acc = matched["active_match"]["white_account_id"]
        .as_str()
        .unwrap()
        .to_string();
    let black_acc = matched["active_match"]["black_account_id"]
        .as_str()
        .unwrap()
        .to_string();
    let (w_tok, b_tok) = if white_acc
        == chess
            .get_match(&rated_mid, None)
            .unwrap()
            .record
            .white_account_id
    {
        let prof1 = send_json(&app, "GET", "/api/chess/v1/profile/me", Some(&tok_1), None)
            .await
            .1;
        if prof1["account_id"].as_str().unwrap() == white_acc {
            (tok_1.as_str(), tok_2.as_str())
        } else {
            (tok_2.as_str(), tok_1.as_str())
        }
    } else {
        (tok_1.as_str(), tok_2.as_str())
    };
    for (tok, uci) in [(w_tok, "e2e4"), (b_tok, "e7e5")] {
        let (st, _) = send_json(
            &app,
            "POST",
            &format!("/api/chess/v1/matches/{rated_mid}/move"),
            Some(tok),
            Some(json!({ "uci": uci })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
    }
    let (st, _) = send_json(
        &app,
        "POST",
        &format!("/api/chess/v1/matches/{rated_mid}/resign"),
        Some(w_tok),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let w_after_1 = ledger
        .get_chess_player_rating(&white_acc, ChessPool::Blitz)
        .unwrap();
    let b_after_1 = ledger
        .get_chess_player_rating(&black_acc, ChessPool::Blitz)
        .unwrap();
    assert_eq!(w_after_1.games, 1);
    assert_eq!(b_after_1.games, 1);

    // Simulate crash-before-match-save: flip `rated_applied = false` & `status = Active` and re-invoke settlement
    let mut partial = ledger.get_chess_match(&rated_mid).unwrap();
    partial.rated_applied = false;
    partial.status = ChessMatchStatus::Active;
    partial.last_move_at_ms = 0; // force timeout re-settlement
    ledger.save_chess_match(partial).unwrap();

    let resettled = chess.get_match(&rated_mid, None).unwrap();
    assert_eq!(resettled.record.status, ChessMatchStatus::Finished);
    assert!(resettled.record.rated_applied);

    // Ratings and game counts MUST be bit-for-bit identical (ZERO double-rating!)
    let w_after_2 = ledger
        .get_chess_player_rating(&white_acc, ChessPool::Blitz)
        .unwrap();
    let b_after_2 = ledger
        .get_chess_player_rating(&black_acc, ChessPool::Blitz)
        .unwrap();
    assert_eq!(
        w_after_2.games, 1,
        "idempotency violation: white games double-counted!"
    );
    assert_eq!(
        b_after_2.games, 1,
        "idempotency violation: black games double-counted!"
    );
    assert_eq!(w_after_2.display_rating(), w_after_1.display_rating());
    assert_eq!(b_after_2.display_rating(), b_after_1.display_rating());
}
