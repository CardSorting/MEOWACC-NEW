// [LAYER: CORE]
//! Unified clock adjudication, Glicko-2 settlement, PGN rendering, and leaderboard ordering
//! helpers for `ChessArenaService`.

use std::cmp::Ordering;
use std::sync::Arc;

use crate::core::chess::types::{ChessMatchView, FIRST_MOVE_ABORT_GRACE_MS, MOVE_LAG_GRACE_MS};
use crate::domain::{
    apply_inactivity_decay, resolve_head_to_head_match, ChessColor, ChessMatchRecord,
    ChessMatchStatus, ChessOutcome, ChessPlayerRating, ChessPosition, ChessRatingHistoryEntry,
    ChessTermination, Glicko2Rating, IReleaseLedger, StudioError,
};

/// Canonical total order shared by `get_leaderboard` and `get_player_profile` so ranks match 100%.
pub fn compare_leaderboard_order(a: &ChessPlayerRating, b: &ChessPlayerRating) -> Ordering {
    b.rating
        .total_cmp(&a.rating)
        .then_with(|| a.rd.total_cmp(&b.rd))
        .then_with(|| b.games.cmp(&a.games))
        .then_with(|| a.account_id.cmp(&b.account_id))
}

/// Computes live remaining clocks without mutating state.
pub fn compute_live_clocks(record: &ChessMatchRecord, now_ms: u64) -> (u64, u64) {
    if record.status != ChessMatchStatus::Active || record.moves.len() < 2 {
        return (record.white_remaining_ms, record.black_remaining_ms);
    }
    let elapsed = now_ms.saturating_sub(record.last_move_at_ms);
    match record.turn {
        ChessColor::White => (
            record.white_remaining_ms.saturating_sub(elapsed),
            record.black_remaining_ms,
        ),
        ChessColor::Black => (
            record.white_remaining_ms,
            record.black_remaining_ms.saturating_sub(elapsed),
        ),
    }
}

/// Computes effective clocks for an incoming move with bounded transit lag grace (`120ms`).
pub fn compute_move_clocks_with_grace(record: &ChessMatchRecord, now_ms: u64) -> (u64, u64) {
    if record.status != ChessMatchStatus::Active || record.moves.len() < 2 {
        return (record.white_remaining_ms, record.black_remaining_ms);
    }
    let elapsed = now_ms
        .saturating_sub(record.last_move_at_ms)
        .saturating_sub(MOVE_LAG_GRACE_MS);
    match record.turn {
        ChessColor::White => (
            record.white_remaining_ms.saturating_sub(elapsed),
            record.black_remaining_ms,
        ),
        ChessColor::Black => (
            record.white_remaining_ms,
            record.black_remaining_ms.saturating_sub(elapsed),
        ),
    }
}

/// Evaluates unified timeout rules (both 30s first-move abandonment AND live clock expiry).
/// Returns `Some((outcome, termination, eff_w, eff_b))` when the match must terminate.
pub fn evaluate_active_timeout(
    record: &ChessMatchRecord,
    now_ms: u64,
    with_move_lag_grace: bool,
) -> Option<(ChessOutcome, ChessTermination, u64, u64)> {
    if record.status != ChessMatchStatus::Active {
        return None;
    }

    // First-move abandonment protection: auto-abort with 0 ELO change if no move within 30s.
    if record.moves.len() < 2 {
        let elapsed = now_ms.saturating_sub(record.last_move_at_ms);
        let threshold = if with_move_lag_grace {
            FIRST_MOVE_ABORT_GRACE_MS.saturating_add(MOVE_LAG_GRACE_MS)
        } else {
            FIRST_MOVE_ABORT_GRACE_MS
        };
        if elapsed >= threshold {
            return Some((
                ChessOutcome::Aborted,
                ChessTermination::Aborted,
                record.white_remaining_ms,
                record.black_remaining_ms,
            ));
        }
        return None;
    }

    let (eff_w, eff_b) = if with_move_lag_grace {
        compute_move_clocks_with_grace(record, now_ms)
    } else {
        compute_live_clocks(record, now_ms)
    };
    if eff_w == 0 || eff_b == 0 {
        let flagged = if eff_w == 0 {
            ChessColor::White
        } else {
            ChessColor::Black
        };
        let claimant = flagged.opposite();
        let pos = ChessPosition::from_fen(&record.current_fen).unwrap_or_default();
        let (outcome, termination) = if pos.has_mating_material(claimant) {
            let win = match claimant {
                ChessColor::White => ChessOutcome::WhiteWin,
                ChessColor::Black => ChessOutcome::BlackWin,
            };
            (win, ChessTermination::Timeout)
        } else {
            (
                ChessOutcome::Draw,
                ChessTermination::TimeoutInsufficientMaterial,
            )
        };
        return Some((outcome, termination, eff_w, eff_b));
    }
    None
}

pub fn build_match_view(
    record: ChessMatchRecord,
    now_ms: u64,
    viewer_account_id: Option<&str>,
) -> ChessMatchView {
    let (eff_w, eff_b) = compute_live_clocks(&record, now_ms);
    let uci_moves: Vec<String> = record.moves.iter().map(|m| m.uci.clone()).collect();
    let pos = ChessPosition::replay_uci(&record.initial_fen, &uci_moves)
        .or_else(|_| ChessPosition::from_fen(&record.current_fen))
        .unwrap_or_default();
    let legal_uci_moves = if record.status == ChessMatchStatus::Active {
        pos.legal_moves().into_iter().map(|m| m.to_uci()).collect()
    } else {
        Vec::new()
    };
    let in_check = pos.is_in_check(pos.turn);
    let can_abort = record.status == ChessMatchStatus::Active && record.moves.len() < 2;
    let can_claim_draw = record.status == ChessMatchStatus::Active && pos.can_claim_draw();
    let viewer_color = viewer_account_id.and_then(|aid| {
        if record.white_account_id == aid {
            Some(ChessColor::White)
        } else if record.black_account_id == aid {
            Some(ChessColor::Black)
        } else {
            None
        }
    });

    ChessMatchView {
        record,
        server_now_ms: now_ms,
        effective_white_remaining_ms: eff_w,
        effective_black_remaining_ms: eff_b,
        can_abort,
        can_claim_draw,
        legal_uci_moves,
        in_check,
        viewer_color,
    }
}

pub fn render_pgn_document(rec: &ChessMatchRecord) -> String {
    let result_token = match rec.outcome {
        Some(ChessOutcome::WhiteWin) => "1-0",
        Some(ChessOutcome::BlackWin) => "0-1",
        Some(ChessOutcome::Draw) => "1/2-1/2",
        _ => "*",
    };
    let tc_header = format!("{}+{}", rec.initial_ms / 1000, rec.increment_ms / 1000);
    let term = rec
        .termination
        .map(ChessTermination::as_str)
        .unwrap_or("unterminated");
    let rated_tag = if rec.rated { "Rated" } else { "Casual" };
    let mut pgn = format!(
        "[Event \"MEOW/ACC {rated_tag} {} {}\"]\n\
         [Site \"https://meowacc.com/chess\"]\n\
         [White \"{}\"]\n\
         [Black \"{}\"]\n\
         [WhiteElo \"{}\"]\n\
         [BlackElo \"{}\"]\n\
         [TimeControl \"{}\"]\n\
         [Termination \"{}\"]\n\
         [Result \"{}\"]\n\n",
        rec.pool.label(),
        rec.time_control_label,
        rec.white_name.replace('"', "'"),
        rec.black_name.replace('"', "'"),
        rec.white_rating_before,
        rec.black_rating_before,
        tc_header,
        term,
        result_token
    );

    let mut tokens: Vec<String> = Vec::new();
    for (idx, mv) in rec.moves.iter().enumerate() {
        if idx % 2 == 0 {
            tokens.push(format!("{}. {}", (idx / 2) + 1, mv.san));
        } else {
            tokens.push(mv.san.clone());
        }
    }
    tokens.push(result_token.to_string());
    pgn.push_str(&tokens.join(" "));
    pgn.push('\n');
    pgn
}

pub fn load_or_default_rating(
    ledger: &Arc<dyn IReleaseLedger>,
    account_id: &str,
    display_name: &str,
    pool: crate::domain::ChessPool,
    now_ms: u64,
) -> ChessPlayerRating {
    let mut rec = ledger
        .get_chess_player_rating(account_id, pool)
        .unwrap_or_else(|| {
            ChessPlayerRating::new_unrated(
                account_id.to_string(),
                display_name.to_string(),
                pool,
                now_ms,
            )
        });
    if !display_name.trim().is_empty() {
        rec.display_name = display_name.trim().to_string();
    }
    rec
}

fn apply_player_settlement(
    rec: &mut ChessPlayerRating,
    after: Glicko2Rating,
    score: f64,
    color_delta: i32,
    opponent_id: &str,
    now_ms: u64,
) {
    rec.rating = after.rating;
    rec.rd = after.rd;
    rec.volatility = after.volatility;
    rec.games = rec.games.saturating_add(1);
    if score > 0.75 {
        rec.wins = rec.wins.saturating_add(1);
        rec.streak = if rec.streak > 0 { rec.streak + 1 } else { 1 };
        rec.best_streak = rec.best_streak.max(rec.streak as u32);
    } else if score < 0.25 {
        rec.losses = rec.losses.saturating_add(1);
        rec.streak = if rec.streak < 0 { rec.streak - 1 } else { -1 };
    } else {
        rec.draws = rec.draws.saturating_add(1);
        rec.streak = 0;
    }
    if rec.rating > rec.peak_rating {
        rec.peak_rating = rec.rating;
    }
    rec.color_balance = (rec.color_balance + color_delta).clamp(-10, 10);
    rec.last_opponent_id = Some(opponent_id.to_string());
    rec.last_match_at_ms = Some(now_ms);
    rec.updated_at_ms = now_ms;
}

/// Idempotent Glicko-2 rating & history settlement for a finished match.
/// Guards against duplicate rating application via both `record.rated_applied` and persisted
/// per-side `history_id` (`crh_{match_id}_w` / `crh_{match_id}_b`).
pub fn apply_idempotent_glicko2_settlement(
    ledger: &Arc<dyn IReleaseLedger>,
    record: &mut ChessMatchRecord,
    outcome: ChessOutcome,
    termination: ChessTermination,
    now_ms: u64,
) -> Result<(), StudioError> {
    let should_rate = record.rated
        && !record.rated_applied
        && outcome != ChessOutcome::Aborted
        && record.moves.len() >= 2;

    if !should_rate {
        if !record.rated_applied {
            record.rated_applied = true;
            record.white_rating_after = Some(record.white_rating_before);
            record.black_rating_after = Some(record.black_rating_before);
            record.white_delta = Some(0);
            record.black_delta = Some(0);
        }
        return Ok(());
    }

    let w_hist_id = format!("crh_{}_w", record.match_id);
    let b_hist_id = format!("crh_{}_b", record.match_id);

    let existing_w = ledger
        .list_chess_rating_history(&record.white_account_id, Some(record.pool), 20)
        .into_iter()
        .find(|h| h.history_id == w_hist_id);
    let existing_b = ledger
        .list_chess_rating_history(&record.black_account_id, Some(record.pool), 20)
        .into_iter()
        .find(|h| h.history_id == b_hist_id);

    if let (Some(wh), Some(bh)) = (&existing_w, &existing_b) {
        record.white_rating_before = wh.rating_before;
        record.black_rating_before = bh.rating_before;
        record.white_rating_after = Some(wh.rating_after);
        record.black_rating_after = Some(bh.rating_after);
        record.white_delta = Some(wh.delta);
        record.black_delta = Some(bh.delta);
        record.rated_applied = true;
        return Ok(());
    }

    let mut w_rec = load_or_default_rating(
        ledger,
        &record.white_account_id,
        &record.white_name,
        record.pool,
        now_ms,
    );
    let mut b_rec = load_or_default_rating(
        ledger,
        &record.black_account_id,
        &record.black_name,
        record.pool,
        now_ms,
    );

    let w_before_i32 = w_rec.display_rating();
    let b_before_i32 = b_rec.display_rating();

    let w_decayed =
        apply_inactivity_decay(Glicko2Rating::from(&w_rec), w_rec.last_match_at_ms, now_ms);
    let b_decayed =
        apply_inactivity_decay(Glicko2Rating::from(&b_rec), b_rec.last_match_at_ms, now_ms);

    if let Some(settled) = resolve_head_to_head_match(w_decayed, b_decayed, outcome) {
        let w_after_i32 = if let Some(wh) = existing_w {
            wh.rating_after
        } else {
            apply_player_settlement(
                &mut w_rec,
                settled.white_after,
                outcome.score_for(ChessColor::White).unwrap_or(0.5),
                1,
                &b_rec.account_id,
                now_ms,
            );
            let after = w_rec.display_rating();
            ledger.record_chess_rating_history(ChessRatingHistoryEntry {
                history_id: w_hist_id,
                account_id: w_rec.account_id.clone(),
                pool: record.pool,
                match_id: record.match_id.clone(),
                opponent_account_id: b_rec.account_id.clone(),
                opponent_name: b_rec.display_name.clone(),
                opponent_rating: b_before_i32,
                rating_before: w_before_i32,
                rating_after: after,
                delta: after - w_before_i32,
                outcome,
                termination,
                created_at_ms: now_ms,
            })?;
            ledger.save_chess_player_rating(w_rec.clone())?;
            after
        };

        let b_after_i32 = if let Some(bh) = existing_b {
            bh.rating_after
        } else {
            apply_player_settlement(
                &mut b_rec,
                settled.black_after,
                outcome.score_for(ChessColor::Black).unwrap_or(0.5),
                -1,
                &w_rec.account_id,
                now_ms,
            );
            let after = b_rec.display_rating();
            ledger.record_chess_rating_history(ChessRatingHistoryEntry {
                history_id: b_hist_id,
                account_id: b_rec.account_id.clone(),
                pool: record.pool,
                match_id: record.match_id.clone(),
                opponent_account_id: w_rec.account_id.clone(),
                opponent_name: w_rec.display_name.clone(),
                opponent_rating: w_before_i32,
                rating_before: b_before_i32,
                rating_after: after,
                delta: after - b_before_i32,
                outcome,
                termination,
                created_at_ms: now_ms,
            })?;
            ledger.save_chess_player_rating(b_rec.clone())?;
            after
        };

        record.white_rating_before = w_before_i32;
        record.black_rating_before = b_before_i32;
        record.white_rating_after = Some(w_after_i32);
        record.black_rating_after = Some(b_after_i32);
        record.white_delta = Some(w_after_i32 - w_before_i32);
        record.black_delta = Some(b_after_i32 - b_before_i32);
        record.rated_applied = true;
    }

    Ok(())
}
