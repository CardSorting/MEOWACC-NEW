// [LAYER: CORE]
//! Read-only leaderboard, arena overview, and player profile queries for `ChessArenaService`.

use std::cmp::Ordering;

use crate::core::chess::service::ChessArenaService;
use crate::core::chess::settlement::{
    build_match_view, compare_leaderboard_order, compute_live_clocks, load_or_default_rating,
};
use crate::core::chess::types::{
    now_ms_utc, ChessArenaOverview, ChessPlayerProfileView, ChessPoolRatingSnapshot,
    FIRST_MOVE_ABORT_GRACE_MS,
};
use crate::domain::{
    ChessLeaderboardEntry, ChessLeagueTier, ChessMatchRecord, ChessMatchStatus, ChessPlayerRating,
    ChessPool, ChessPoolSummary, StudioError, CHESS_ARENA_SCHEMA_V1, CHESS_TIME_CONTROLS,
    DEFAULT_RATING,
};

impl ChessArenaService {
    pub fn get_leaderboard(
        &self,
        pool: ChessPool,
        include_provisional: bool,
        limit: usize,
    ) -> Vec<ChessLeaderboardEntry> {
        let mut rows: Vec<ChessPlayerRating> = self
            .ledger
            .list_chess_player_ratings(Some(pool))
            .into_iter()
            .filter(|r| r.games > 0 && (include_provisional || !r.is_provisional()))
            .collect();

        rows.sort_by(compare_leaderboard_order);

        rows.into_iter()
            .take(limit.clamp(1, 200))
            .enumerate()
            .map(|(i, r)| {
                let league = r.league();
                ChessLeaderboardEntry {
                    rank: i + 1,
                    account_id: r.account_id.clone(),
                    display_name: r.display_name.clone(),
                    pool: r.pool,
                    rating: r.display_rating(),
                    rd: r.rd.round() as i32,
                    provisional: r.is_provisional(),
                    league,
                    league_label: league.label().to_string(),
                    peak_rating: r.peak_rating.round() as i32,
                    games: r.games,
                    wins: r.wins,
                    draws: r.draws,
                    losses: r.losses,
                    win_rate_pct: (r.win_rate_pct() * 10.0).round() / 10.0,
                    streak: r.streak,
                    best_streak: r.best_streak,
                    last_match_at_ms: r.last_match_at_ms,
                }
            })
            .collect()
    }

    pub fn get_arena_overview(&self) -> ChessArenaOverview {
        let now_ms = now_ms_utc();
        let all_matches = self.ledger.list_chess_matches(None, None, 200);

        let pools = ChessPool::ALL
            .into_iter()
            .map(|pool| {
                let ratings: Vec<ChessPlayerRating> = self
                    .ledger
                    .list_chess_player_ratings(Some(pool))
                    .into_iter()
                    .filter(|r| r.games > 0)
                    .collect();
                let ranked_players = ratings.len();
                let average_rating = if ranked_players == 0 {
                    DEFAULT_RATING as i32
                } else {
                    (ratings.iter().map(|r| r.rating).sum::<f64>() / ranked_players as f64).round()
                        as i32
                };
                let top_rating = ratings.iter().map(ChessPlayerRating::display_rating).max();
                let active_matches = all_matches
                    .iter()
                    .filter(|m| {
                        if m.pool != pool || m.status != ChessMatchStatus::Active {
                            return false;
                        }
                        if m.moves.len() < 2 {
                            return now_ms.saturating_sub(m.last_move_at_ms)
                                < FIRST_MOVE_ABORT_GRACE_MS;
                        }
                        let (eff_w, eff_b) = compute_live_clocks(m, now_ms);
                        eff_w > 0 && eff_b > 0
                    })
                    .count();
                let completed_matches = all_matches
                    .iter()
                    .filter(|m| m.pool == pool && m.status == ChessMatchStatus::Finished)
                    .count();

                ChessPoolSummary {
                    pool,
                    label: pool.label().to_string(),
                    queued_players: self.count_queued_in_pool(pool, now_ms),
                    active_matches,
                    ranked_players,
                    completed_matches,
                    average_rating,
                    top_rating,
                }
            })
            .collect();

        let recent_matches: Vec<ChessMatchRecord> = all_matches
            .into_iter()
            .filter(|m| m.status == ChessMatchStatus::Finished)
            .take(20)
            .collect();

        ChessArenaOverview {
            schema: CHESS_ARENA_SCHEMA_V1.to_string(),
            server_now_ms: now_ms,
            time_controls: CHESS_TIME_CONTROLS.to_vec(),
            pools,
            recent_matches,
        }
    }

    pub fn get_player_profile(
        &self,
        account_id: &str,
        display_name: &str,
    ) -> Result<ChessPlayerProfileView, StudioError> {
        let now_ms = now_ms_utc();
        let mut pools = Vec::with_capacity(3);
        let mut total_games = 0u32;
        let mut total_wins = 0u32;
        let mut total_draws = 0u32;
        let mut total_losses = 0u32;
        let mut weighted_rating_sum = 0.0f64;
        let mut weight_sum = 0.0f64;

        for pool in ChessPool::ALL {
            let rec = load_or_default_rating(&self.ledger, account_id, display_name, pool, now_ms);
            let rank = if rec.games > 0 {
                let better = self
                    .ledger
                    .list_chess_player_ratings(Some(pool))
                    .into_iter()
                    .filter(|r| {
                        r.games > 0
                            && r.account_id != account_id
                            && compare_leaderboard_order(r, &rec) == Ordering::Less
                    })
                    .count();
                Some(better + 1)
            } else {
                None
            };
            let league = rec.league();
            total_games = total_games.saturating_add(rec.games);
            total_wins = total_wins.saturating_add(rec.wins);
            total_draws = total_draws.saturating_add(rec.draws);
            total_losses = total_losses.saturating_add(rec.losses);
            if rec.games > 0 {
                let w = (rec.games as f64).sqrt();
                weighted_rating_sum += rec.rating * w;
                weight_sum += w;
            }
            pools.push(ChessPoolRatingSnapshot {
                pool,
                label: pool.label().to_string(),
                rating: rec.display_rating(),
                rd: rec.rd.round() as i32,
                provisional: rec.is_provisional(),
                league,
                league_label: league.label().to_string(),
                peak_rating: rec.peak_rating.round() as i32,
                games: rec.games,
                wins: rec.wins,
                draws: rec.draws,
                losses: rec.losses,
                win_rate_pct: (rec.win_rate_pct() * 10.0).round() / 10.0,
                streak: rec.streak,
                best_streak: rec.best_streak,
                rank,
            });
        }

        let overall_rating = if weight_sum > 0.0 {
            (weighted_rating_sum / weight_sum).round() as i32
        } else {
            DEFAULT_RATING as i32
        };
        let overall_league = ChessLeagueTier::from_rating(overall_rating as f64);

        let active_match = self
            .ensure_active_match(account_id, now_ms)?
            .map(|m| build_match_view(m, now_ms, Some(account_id)));

        let queue_status = self.poll_queue_status(account_id).ok();
        let queue = queue_status.filter(|q| q.state == "queued");
        let active_challenge = {
            let mut coord = self.coordinator.lock().unwrap_or_else(|p| p.into_inner());
            coord.active_challenge_for(account_id, now_ms)
        };
        let recent_history = self.ledger.list_chess_rating_history(account_id, None, 40);
        let recent_matches = self.ledger.list_chess_matches(Some(account_id), None, 20);

        Ok(ChessPlayerProfileView {
            account_id: account_id.to_string(),
            display_name: display_name.to_string(),
            overall_rating,
            overall_league,
            overall_league_label: overall_league.label().to_string(),
            total_games,
            total_wins,
            total_draws,
            total_losses,
            pools,
            active_match,
            queue,
            active_challenge,
            recent_history,
            recent_matches,
        })
    }
}
