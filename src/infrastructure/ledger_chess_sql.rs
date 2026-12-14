// [LAYER: INFRASTRUCTURE]
//! Parameterized D1 SQL mirror statements for MEOW/ACC Pooled Chess ELO & Online Matches
//! (matching `cloudflare/migrations/0012_chess_elo_arena.sql`).

use serde_json::{json, Value};

use crate::domain::{
    ChessMatchRecord, ChessOutcome, ChessPlayerRating, ChessPool, ChessRatingHistoryEntry,
    ChessTermination, DEFAULT_RATING, DEFAULT_RD, DEFAULT_VOLATILITY,
};

pub(crate) fn parse_chess_player_rating_row(row: &Value) -> Option<ChessPlayerRating> {
    let account_id = row.get("account_id")?.as_str()?.to_string();
    let pool = ChessPool::parse(row.get("pool")?.as_str()?)?;
    Some(ChessPlayerRating {
        account_id,
        display_name: row
            .get("display_name")
            .and_then(|v| v.as_str())
            .unwrap_or("Player")
            .to_string(),
        pool,
        rating: row
            .get("rating")
            .and_then(|v| v.as_f64())
            .unwrap_or(DEFAULT_RATING),
        rd: row.get("rd").and_then(|v| v.as_f64()).unwrap_or(DEFAULT_RD),
        volatility: row
            .get("volatility")
            .and_then(|v| v.as_f64())
            .unwrap_or(DEFAULT_VOLATILITY),
        games: row.get("games").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
        wins: row.get("wins").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
        draws: row.get("draws").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
        losses: row.get("losses").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
        streak: row.get("streak").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
        best_streak: row.get("best_streak").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
        peak_rating: row
            .get("peak_rating")
            .and_then(|v| v.as_f64())
            .unwrap_or(DEFAULT_RATING),
        color_balance: row
            .get("color_balance")
            .and_then(|v| v.as_i64())
            .unwrap_or(0) as i32,
        last_opponent_id: row
            .get("last_opponent_id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        last_match_at_ms: row.get("last_match_at_ms").and_then(|v| v.as_u64()),
        updated_at_ms: row
            .get("updated_at_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
    })
}

pub(crate) fn parse_chess_match_row(row: &Value) -> Option<ChessMatchRecord> {
    let payload = row.get("payload_json")?.as_str()?;
    serde_json::from_str::<ChessMatchRecord>(payload).ok()
}

pub(crate) fn parse_chess_rating_history_row(row: &Value) -> Option<ChessRatingHistoryEntry> {
    let history_id = row.get("history_id")?.as_str()?.to_string();
    let account_id = row.get("account_id")?.as_str()?.to_string();
    let pool = ChessPool::parse(row.get("pool")?.as_str()?)?;
    let outcome: ChessOutcome =
        serde_json::from_value(Value::String(row.get("outcome")?.as_str()?.to_string())).ok()?;
    let termination: ChessTermination =
        serde_json::from_value(Value::String(row.get("termination")?.as_str()?.to_string()))
            .ok()?;
    Some(ChessRatingHistoryEntry {
        history_id,
        account_id,
        pool,
        match_id: row
            .get("match_id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        opponent_account_id: row
            .get("opponent_account_id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        opponent_name: row
            .get("opponent_name")
            .and_then(|v| v.as_str())
            .unwrap_or("Opponent")
            .to_string(),
        opponent_rating: row
            .get("opponent_rating")
            .and_then(|v| v.as_i64())
            .unwrap_or(1500) as i32,
        rating_before: row
            .get("rating_before")
            .and_then(|v| v.as_i64())
            .unwrap_or(1500) as i32,
        rating_after: row
            .get("rating_after")
            .and_then(|v| v.as_i64())
            .unwrap_or(1500) as i32,
        delta: row.get("delta").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
        outcome,
        termination,
        created_at_ms: row
            .get("created_at_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
    })
}

pub(crate) fn sql_save_chess_player_rating(r: &ChessPlayerRating) -> (String, Vec<Value>) {
    (
        "INSERT OR REPLACE INTO chess_player_ratings (
            account_id, pool, display_name, rating, rd, volatility,
            games, wins, draws, losses, streak, best_streak, peak_rating,
            color_balance, last_opponent_id, last_match_at_ms, updated_at_ms
        ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17)"
            .to_string(),
        vec![
            json!(r.account_id),
            json!(r.pool.as_str()),
            json!(r.display_name),
            json!(r.rating),
            json!(r.rd),
            json!(r.volatility),
            json!(r.games),
            json!(r.wins),
            json!(r.draws),
            json!(r.losses),
            json!(r.streak),
            json!(r.best_streak),
            json!(r.peak_rating),
            json!(r.color_balance),
            json!(r.last_opponent_id),
            json!(r.last_match_at_ms),
            json!(r.updated_at_ms),
        ],
    )
}

pub(crate) fn sql_save_chess_match(m: &ChessMatchRecord) -> (String, Vec<Value>) {
    (
        "INSERT OR REPLACE INTO chess_matches (
            match_id, pool, time_control_id, time_control_label,
            initial_ms, increment_ms, rated,
            white_account_id, black_account_id, white_name, black_name,
            white_rating_before, black_rating_before, white_rating_after, black_rating_after,
            white_delta, black_delta, status, outcome, winner, termination,
            initial_fen, current_fen, turn, moves_json,
            white_remaining_ms, black_remaining_ms, last_move_at_ms,
            rated_applied, created_at_ms, finished_at_ms, payload_json
        ) VALUES (
            ?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23,?24,?25,?26,?27,?28,?29,?30,?31,?32
        )"
        .to_string(),
        vec![
            json!(m.match_id),
            json!(m.pool.as_str()),
            json!(m.time_control_id),
            json!(m.time_control_label),
            json!(m.initial_ms),
            json!(m.increment_ms),
            json!(i32::from(m.rated)),
            json!(m.white_account_id),
            json!(m.black_account_id),
            json!(m.white_name),
            json!(m.black_name),
            json!(m.white_rating_before),
            json!(m.black_rating_before),
            json!(m.white_rating_after),
            json!(m.black_rating_after),
            json!(m.white_delta),
            json!(m.black_delta),
            json!(m.status.as_str()),
            json!(m.outcome.map(|o| o.as_str())),
            json!(m.winner.map(|w| w.as_str())),
            json!(m.termination.map(|t| t.as_str())),
            json!(m.initial_fen),
            json!(m.current_fen),
            json!(m.turn.as_str()),
            json!(serde_json::to_string(&m.moves).unwrap_or_else(|_| "[]".to_string())),
            json!(m.white_remaining_ms),
            json!(m.black_remaining_ms),
            json!(m.last_move_at_ms),
            json!(i32::from(m.rated_applied)),
            json!(m.created_at_ms),
            json!(m.finished_at_ms),
            json!(serde_json::to_string(m).unwrap_or_else(|_| "{}".to_string())),
        ],
    )
}

pub(crate) fn sql_record_chess_rating_history(e: &ChessRatingHistoryEntry) -> (String, Vec<Value>) {
    (
        "INSERT OR REPLACE INTO chess_rating_history (
            history_id, account_id, pool, match_id,
            opponent_account_id, opponent_name, opponent_rating,
            rating_before, rating_after, delta, outcome, termination, created_at_ms
        ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)"
            .to_string(),
        vec![
            json!(e.history_id),
            json!(e.account_id),
            json!(e.pool.as_str()),
            json!(e.match_id),
            json!(e.opponent_account_id),
            json!(e.opponent_name),
            json!(e.opponent_rating),
            json!(e.rating_before),
            json!(e.rating_after),
            json!(e.delta),
            json!(e.outcome.as_str()),
            json!(e.termination.as_str()),
            json!(e.created_at_ms),
        ],
    )
}
