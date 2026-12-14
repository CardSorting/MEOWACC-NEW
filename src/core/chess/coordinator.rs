// [LAYER: CORE]
//! Single-lock atomic state-machine coordinator for matchmaking queues, private friend
//! challenges, and active-match reservations.
//!
//! ## Formal Invariants
//! - **I1 (Single Active Match)**: Every `account_id` maps to at most one active `match_id`
//!   in `active_matches`. Reservations happen atomically with ticket/challenge consumption
//!   before releasing the coordinator mutex, eliminating TOCTOU double-pairing races.
//! - **I2 (Mutual Exclusion)**: At every quiescent point, every `account_id` belongs to at
//!   most ONE of `{active_matches, queue, challenges}`.
//! - **I3 (Leaf Lock Discipline)**: `ArenaCoordinator` is strictly **Level 2** (leaf lock)
//!   in the lock hierarchy (`match_locks [Level 1] -> coordinator [Level 2]`). No method
//!   here ever performs ledger I/O or acquires `match_locks`.

use std::collections::{HashMap, HashSet};

use uuid::Uuid;

use crate::core::chess::types::{
    expanding_window_for_wait, MAX_OPEN_CHALLENGES, MAX_QUEUE_TICKETS, QUEUE_STALE_TIMEOUT_MS,
    RECENT_OPPONENT_PENALTY,
};
use crate::domain::{
    resolve_time_control, ChessChallengeRecord, ChessMatchRecord, ChessMatchStatus, ChessPool,
    ChessQueueTicket, ChessTimeControl, StudioError,
};

#[derive(Debug)]
pub struct PairedTickets {
    pub match_id: String,
    pub a: ChessQueueTicket,
    pub b: ChessQueueTicket,
    pub tc: ChessTimeControl,
    pub pool_queued: usize,
}

#[derive(Debug)]
pub enum EnqueueOutcome {
    AlreadyActive(String),
    Paired(Box<PairedTickets>),
    Queued {
        ticket: Box<ChessQueueTicket>,
        pool_queued: usize,
    },
}

#[derive(Debug)]
pub enum HeartbeatOutcome {
    AlreadyActive(String),
    Paired(Box<PairedTickets>),
    Queued {
        ticket: Box<ChessQueueTicket>,
        pool_queued: usize,
    },
    Idle,
}

#[derive(Debug, Default)]
pub struct ArenaCoordinator {
    queue: Vec<ChessQueueTicket>,
    challenges: Vec<ChessChallengeRecord>,
    active_matches: HashMap<String, String>,
}

impl ArenaCoordinator {
    pub fn new() -> Self {
        Self::default()
    }

    /// Hydrates live match reservations from persistent ledger records at startup.
    pub fn hydrate_active_matches(&mut self, matches: &[ChessMatchRecord]) {
        for m in matches {
            if m.status == ChessMatchStatus::Active {
                self.active_matches
                    .entry(m.white_account_id.clone())
                    .or_insert_with(|| m.match_id.clone());
                self.active_matches
                    .entry(m.black_account_id.clone())
                    .or_insert_with(|| m.match_id.clone());
            }
        }
    }

    pub fn active_match_id(&self, account_id: &str) -> Option<String> {
        self.active_matches.get(account_id).cloned()
    }

    /// Conditionally releases active-match reservations only if they still point to `match_id`,
    /// guaranteeing a stale finalization can never evict a newer match reservation.
    pub fn release_match(&mut self, match_id: &str, white_id: &str, black_id: &str) {
        if self.active_matches.get(white_id).map(String::as_str) == Some(match_id) {
            self.active_matches.remove(white_id);
        }
        if self.active_matches.get(black_id).map(String::as_str) == Some(match_id) {
            self.active_matches.remove(black_id);
        }
    }

    pub fn effective_tolerance(ticket: &ChessQueueTicket, now_ms: u64) -> i32 {
        let wait_ms = now_ms.saturating_sub(ticket.enqueued_at_ms);
        let expanded = expanding_window_for_wait(wait_ms);
        expanded
            .max(ticket.min_rating_delta)
            .min(ticket.max_rating_delta)
    }

    fn prune_stale_tickets(&mut self, now_ms: u64) {
        self.queue
            .retain(|t| now_ms.saturating_sub(t.last_heartbeat_ms) <= QUEUE_STALE_TIMEOUT_MS);
    }

    fn prune_expired_challenges(&mut self, now_ms: u64) {
        self.challenges.retain(|c| c.expires_at_ms > now_ms);
    }

    fn clear_non_match_entries(&mut self, account_id: &str, now_ms: u64) {
        self.queue.retain(|t| t.account_id != account_id);
        self.challenges
            .retain(|c| c.expires_at_ms > now_ms && c.creator_account_id != account_id);
    }

    fn reserve_pair_locked(
        &mut self,
        first_account_id: &str,
        second_account_id: &str,
        now_ms: u64,
    ) -> String {
        let match_id = format!("cm_{}", Uuid::new_v4().simple());
        self.clear_non_match_entries(first_account_id, now_ms);
        self.clear_non_match_entries(second_account_id, now_ms);
        self.active_matches
            .insert(first_account_id.to_string(), match_id.clone());
        self.active_matches
            .insert(second_account_id.to_string(), match_id.clone());
        match_id
    }

    fn try_pop_best_pair(
        &mut self,
        focus_account_id: &str,
        tc: ChessTimeControl,
        now_ms: u64,
    ) -> Option<(ChessQueueTicket, ChessQueueTicket)> {
        let focus_idx = self.queue.iter().position(|t| {
            t.account_id == focus_account_id && t.pool == tc.pool && t.time_control_id == tc.id
        })?;
        let focus = &self.queue[focus_idx];
        let focus_tol = Self::effective_tolerance(focus, now_ms) as f64;

        let mut best_idx: Option<usize> = None;
        let mut best_score = f64::INFINITY;

        for (idx, cand) in self.queue.iter().enumerate() {
            if idx == focus_idx
                || cand.account_id == focus.account_id
                || cand.pool != tc.pool
                || cand.time_control_id != tc.id
                || self.active_matches.contains_key(&cand.account_id)
            {
                continue;
            }
            let diff = (focus.rating - cand.rating).abs();
            let cand_tol = Self::effective_tolerance(cand, now_ms) as f64;
            if diff > focus_tol || diff > cand_tol {
                continue;
            }
            let repeat_penalty = if focus.last_opponent_id.as_deref()
                == Some(cand.account_id.as_str())
                || cand.last_opponent_id.as_deref() == Some(focus.account_id.as_str())
            {
                RECENT_OPPONENT_PENALTY
            } else {
                0.0
            };
            let score = diff + repeat_penalty;
            if score < best_score {
                best_score = score;
                best_idx = Some(idx);
            }
        }

        let partner_idx = best_idx?;
        let (hi, lo) = if focus_idx > partner_idx {
            (focus_idx, partner_idx)
        } else {
            (partner_idx, focus_idx)
        };
        let second = self.queue.remove(hi);
        let first = self.queue.remove(lo);
        Some((first, second))
    }

    /// Atomically checks active-match state, clears any prior challenge, enqueues the ticket,
    /// and if a match is found, reserves the new `match_id` for both players before returning.
    pub fn enqueue_and_try_pair(
        &mut self,
        ticket: ChessQueueTicket,
        tc: ChessTimeControl,
        now_ms: u64,
    ) -> Result<EnqueueOutcome, StudioError> {
        self.prune_stale_tickets(now_ms);
        self.prune_expired_challenges(now_ms);

        if let Some(existing_id) = self.active_matches.get(&ticket.account_id) {
            return Ok(EnqueueOutcome::AlreadyActive(existing_id.clone()));
        }

        let account_id = ticket.account_id.clone();
        self.clear_non_match_entries(&account_id, now_ms);
        if self.queue.len() >= MAX_QUEUE_TICKETS {
            return Err(StudioError::Conflict(
                "matchmaking queue is temporarily at capacity; retry shortly".to_string(),
            ));
        }
        self.queue.push(ticket.clone());

        if let Some((a, b)) = self.try_pop_best_pair(&account_id, tc, now_ms) {
            let match_id = self.reserve_pair_locked(&a.account_id, &b.account_id, now_ms);
            let pool_queued = self.queue.iter().filter(|t| t.pool == tc.pool).count();
            return Ok(EnqueueOutcome::Paired(Box::new(PairedTickets {
                match_id,
                a,
                b,
                tc,
                pool_queued,
            })));
        }

        let pool_queued = self.queue.iter().filter(|t| t.pool == tc.pool).count();
        Ok(EnqueueOutcome::Queued {
            ticket: Box::new(ticket),
            pool_queued,
        })
    }

    /// Atomically heartbeats an active queue ticket and attempts expanding-window pairing.
    pub fn heartbeat_and_try_pair(&mut self, account_id: &str, now_ms: u64) -> HeartbeatOutcome {
        self.prune_stale_tickets(now_ms);
        self.prune_expired_challenges(now_ms);

        if let Some(existing_id) = self.active_matches.get(account_id) {
            return HeartbeatOutcome::AlreadyActive(existing_id.clone());
        }

        let tc_opt = if let Some(t) = self.queue.iter_mut().find(|t| t.account_id == account_id) {
            t.last_heartbeat_ms = now_ms;
            resolve_time_control(Some(&t.time_control_id), Some(t.pool))
        } else {
            return HeartbeatOutcome::Idle;
        };

        if let Some(tc) = tc_opt {
            if let Some((a, b)) = self.try_pop_best_pair(account_id, tc, now_ms) {
                let match_id = self.reserve_pair_locked(&a.account_id, &b.account_id, now_ms);
                let pool_queued = self.queue.iter().filter(|t| t.pool == tc.pool).count();
                return HeartbeatOutcome::Paired(Box::new(PairedTickets {
                    match_id,
                    a,
                    b,
                    tc,
                    pool_queued,
                }));
            }
            if let Some(updated) = self
                .queue
                .iter()
                .find(|t| t.account_id == account_id)
                .cloned()
            {
                let pool_queued = self.queue.iter().filter(|t| t.pool == tc.pool).count();
                return HeartbeatOutcome::Queued {
                    ticket: Box::new(updated),
                    pool_queued,
                };
            }
        }
        HeartbeatOutcome::Idle
    }

    pub fn cancel_queue(&mut self, account_id: &str) -> bool {
        let before = self.queue.len();
        self.queue.retain(|t| t.account_id != account_id);
        self.queue.len() != before
    }

    pub fn create_challenge(
        &mut self,
        record: ChessChallengeRecord,
        now_ms: u64,
    ) -> Result<ChessChallengeRecord, StudioError> {
        self.prune_stale_tickets(now_ms);
        self.prune_expired_challenges(now_ms);

        if self.active_matches.contains_key(&record.creator_account_id) {
            return Err(StudioError::Conflict(
                "finish or abort your active match before creating a new challenge".to_string(),
            ));
        }

        // Enforce I2: creating a challenge removes any queued ticket or prior challenge.
        self.clear_non_match_entries(&record.creator_account_id, now_ms);
        if self.challenges.len() >= MAX_OPEN_CHALLENGES {
            return Err(StudioError::Conflict(
                "too many open challenges right now; retry shortly".to_string(),
            ));
        }
        self.challenges.push(record.clone());
        Ok(record)
    }

    pub fn peek_challenge_creator(&mut self, code: &str, now_ms: u64) -> Option<String> {
        self.prune_expired_challenges(now_ms);
        self.challenges
            .iter()
            .find(|c| c.code == code)
            .map(|c| c.creator_account_id.clone())
    }

    /// Atomically verifies neither player is in an active match, consumes the challenge,
    /// clears queue tickets for both players, and reserves a fresh `match_id`.
    pub fn accept_challenge_and_reserve(
        &mut self,
        code: &str,
        acceptor_account_id: &str,
        now_ms: u64,
    ) -> Result<(ChessChallengeRecord, String), StudioError> {
        self.prune_stale_tickets(now_ms);
        self.prune_expired_challenges(now_ms);

        if self.active_matches.contains_key(acceptor_account_id) {
            return Err(StudioError::Conflict(
                "you already have an active match in progress".to_string(),
            ));
        }

        let idx = self
            .challenges
            .iter()
            .position(|c| c.code == code)
            .ok_or_else(|| {
                StudioError::NotFound("challenge code not found or expired".to_string())
            })?;
        let creator_id = self.challenges[idx].creator_account_id.clone();
        if creator_id == acceptor_account_id {
            return Err(StudioError::Conflict(
                "cannot accept your own chess challenge".to_string(),
            ));
        }
        if self.active_matches.contains_key(&creator_id) {
            return Err(StudioError::Conflict(
                "challenger is already playing another live match".to_string(),
            ));
        }

        let challenge = self.challenges.remove(idx);
        let match_id = self.reserve_pair_locked(&creator_id, acceptor_account_id, now_ms);
        Ok((challenge, match_id))
    }

    pub fn cancel_challenge(&mut self, code: &str, account_id: &str) -> bool {
        let before = self.challenges.len();
        self.challenges
            .retain(|c| !(c.code == code && c.creator_account_id == account_id));
        self.challenges.len() != before
    }

    pub fn active_challenge_for(
        &mut self,
        account_id: &str,
        now_ms: u64,
    ) -> Option<ChessChallengeRecord> {
        self.prune_expired_challenges(now_ms);
        self.challenges
            .iter()
            .find(|c| c.creator_account_id == account_id)
            .cloned()
    }

    /// Atomically reserves a rematch only if neither participant is in another active match.
    pub fn reserve_rematch(
        &mut self,
        white_id: &str,
        black_id: &str,
        now_ms: u64,
    ) -> Result<String, StudioError> {
        self.prune_stale_tickets(now_ms);
        self.prune_expired_challenges(now_ms);

        if self.active_matches.contains_key(white_id) || self.active_matches.contains_key(black_id)
        {
            return Err(StudioError::Conflict(
                "cannot start rematch while a player is already in another active match"
                    .to_string(),
            ));
        }
        Ok(self.reserve_pair_locked(white_id, black_id, now_ms))
    }

    pub fn count_queued_in_pool(&mut self, pool: ChessPool, now_ms: u64) -> usize {
        self.prune_stale_tickets(now_ms);
        self.queue.iter().filter(|t| t.pool == pool).count()
    }

    /// Formally asserts I1 & I2 across all coordinator data structures.
    pub fn assert_invariants(&self) -> Result<(), String> {
        let mut seen_queued = HashSet::new();
        for t in &self.queue {
            if !seen_queued.insert(&t.account_id) {
                return Err(format!("duplicate queue ticket for {}", t.account_id));
            }
            if self.active_matches.contains_key(&t.account_id) {
                return Err(format!(
                    "I2 violation: {} is both queued and in active match",
                    t.account_id
                ));
            }
        }
        let mut seen_creators = HashSet::new();
        for c in &self.challenges {
            if !seen_creators.insert(&c.creator_account_id) {
                return Err(format!(
                    "duplicate open challenge for {}",
                    c.creator_account_id
                ));
            }
            if self.active_matches.contains_key(&c.creator_account_id) {
                return Err(format!(
                    "I2 violation: {} has open challenge while in active match",
                    c.creator_account_id
                ));
            }
            if seen_queued.contains(&c.creator_account_id) {
                return Err(format!(
                    "I2 violation: {} is both queued and has open challenge",
                    c.creator_account_id
                ));
            }
        }
        let mut match_counts: HashMap<&str, usize> = HashMap::new();
        for mid in self.active_matches.values() {
            *match_counts.entry(mid.as_str()).or_insert(0) += 1;
        }
        for (mid, cnt) in match_counts {
            if cnt != 2 {
                return Err(format!(
                    "I1 symmetry violation: active match {mid} maps to {cnt} accounts (expected 2)"
                ));
            }
        }
        Ok(())
    }
}
