// [LAYER: CORE]
//! Authoritative match mutation operations (`submit_move`, `resign_match`, `abort_match`,
//! `offer_draw`, `respond_draw`, `claim_timeout`, `request_rematch`, `export_match_pgn`,
//! and idempotent match finalization) for `ChessArenaService`.
//!
//! Strict lock order (I3): At most one `match_locks` stripe (Level 1) is ever held per thread,
//! and `coordinator` (Level 2) is strictly a leaf lock.

use crate::core::chess::service::ChessArenaService;
use crate::core::chess::settlement::{
    apply_idempotent_glicko2_settlement, build_match_view, compute_live_clocks,
    compute_move_clocks_with_grace, evaluate_active_timeout, load_or_default_rating,
    render_pgn_document,
};
use crate::core::chess::types::{now_ms_utc, ChessMatchView};
use crate::domain::{
    resolve_time_control, ChessColor, ChessMatchRecord, ChessMatchStatus, ChessMoveEntry,
    ChessOutcome, ChessPosition, ChessTermination, PositionStatus, StudioError,
};

impl ChessArenaService {
    pub fn get_match(
        &self,
        match_id: &str,
        viewer_account_id: Option<&str>,
    ) -> Result<ChessMatchView, StudioError> {
        let now_ms = now_ms_utc();
        let settled = self.settle_clock_if_expired(match_id, now_ms)?;
        Ok(build_match_view(settled, now_ms, viewer_account_id))
    }

    pub fn export_match_pgn(&self, match_id: &str) -> Result<String, StudioError> {
        let now_ms = now_ms_utc();
        let rec = self.settle_clock_if_expired(match_id, now_ms)?;
        Ok(render_pgn_document(&rec))
    }

    pub(crate) fn settle_clock_if_expired(
        &self,
        match_id: &str,
        now_ms: u64,
    ) -> Result<ChessMatchRecord, StudioError> {
        let _guard = self.match_locks.lock_key(match_id);
        let mut record = self
            .ledger
            .get_chess_match(match_id)
            .ok_or_else(|| StudioError::NotFound(format!("chess match '{match_id}' not found")))?;
        if record.status != ChessMatchStatus::Active {
            self.release_coordinator_reservation(
                &record.match_id,
                &record.white_account_id,
                &record.black_account_id,
            );
            return Ok(record);
        }
        let _ = self.check_and_settle_timeout_locked(&mut record, now_ms, false)?;
        Ok(record)
    }

    fn check_and_settle_timeout_locked(
        &self,
        record: &mut ChessMatchRecord,
        now_ms: u64,
        with_move_lag_grace: bool,
    ) -> Result<bool, StudioError> {
        if let Some((outcome, termination, eff_w, eff_b)) =
            evaluate_active_timeout(record, now_ms, with_move_lag_grace)
        {
            record.white_remaining_ms = eff_w;
            record.black_remaining_ms = eff_b;
            self.finalize_match_locked(record, outcome, termination, now_ms)?;
            return Ok(true);
        }
        Ok(false)
    }

    /// Server-authoritative move execution with strict turn ownership, FIDE legality validation,
    /// unified timeout adjudication, increment application, and idempotent Glicko-2 settlement.
    pub fn submit_move(
        &self,
        match_id: &str,
        account_id: &str,
        uci: &str,
        claim_draw: bool,
        expected_ply: Option<u32>,
    ) -> Result<ChessMatchView, StudioError> {
        let now_ms = now_ms_utc();
        let _guard = self.match_locks.lock_key(match_id);

        let mut record = self
            .ledger
            .get_chess_match(match_id)
            .ok_or_else(|| StudioError::NotFound(format!("chess match '{match_id}' not found")))?;
        if record.status != ChessMatchStatus::Active {
            return Err(StudioError::Conflict(
                "match has already finished".to_string(),
            ));
        }

        let caller_color = self.resolve_participant_color(&record, account_id)?;
        if let Some(exp) = expected_ply {
            if exp != record.moves.len() as u32 {
                return Err(StudioError::Conflict(format!(
                    "stale move ply: expected {}, server is at {}",
                    exp,
                    record.moves.len()
                )));
            }
        }
        if caller_color != record.turn {
            return Err(StudioError::Conflict("it is not your turn".to_string()));
        }

        // Unified timeout enforcement (covers BOTH 30s first-move auto-abort AND live clock flag).
        if self.check_and_settle_timeout_locked(&mut record, now_ms, true)? {
            return Ok(build_match_view(record, now_ms, Some(account_id)));
        }

        let (eff_w, eff_b) = compute_move_clocks_with_grace(&record, now_ms);
        let prior_uci: Vec<String> = record.moves.iter().map(|m| m.uci.clone()).collect();
        let mut pos = ChessPosition::replay_uci(&record.initial_fen, &prior_uci)
            .map_err(|e| StudioError::Internal(format!("corrupt match replay: {e}")))?;

        let (canonical_uci, san) = pos.apply_uci(uci).map_err(StudioError::BadRequest)?;

        let (mut next_w, mut next_b) = (eff_w, eff_b);
        if record.moves.len() >= 2 {
            match caller_color {
                ChessColor::White => next_w = next_w.saturating_add(record.increment_ms),
                ChessColor::Black => next_b = next_b.saturating_add(record.increment_ms),
            }
        }
        record.white_remaining_ms = next_w;
        record.black_remaining_ms = next_b;
        record.last_move_at_ms = now_ms;
        record.current_fen = pos.to_fen();
        record.turn = pos.turn;
        record.draw_offered_by = None;

        let ply = (record.moves.len() as u32) + 1;
        record.moves.push(ChessMoveEntry {
            ply,
            uci: canonical_uci.clone(),
            san: san.clone(),
            fen_after: record.current_fen.clone(),
            played_by: caller_color,
            played_at_ms: now_ms,
            white_remaining_ms: next_w,
            black_remaining_ms: next_b,
        });

        match pos.evaluate_status() {
            PositionStatus::Finished {
                outcome,
                termination,
            } => {
                self.finalize_match_locked(&mut record, outcome, termination, now_ms)?;
            }
            _ if claim_draw && pos.can_claim_draw() => {
                let term = if pos.halfmove_clock >= 100 {
                    ChessTermination::FiftyMoveRule
                } else {
                    ChessTermination::ThreefoldRepetition
                };
                self.finalize_match_locked(&mut record, ChessOutcome::Draw, term, now_ms)?;
            }
            _ => {
                self.ledger.save_chess_match(record.clone())?;
                self.emit_event(
                    "move_played",
                    Some(&record.match_id),
                    None,
                    Some(record.pool),
                    serde_json::json!({
                        "match_id": record.match_id,
                        "ply": ply,
                        "uci": canonical_uci,
                        "san": san,
                        "turn": record.turn,
                        "white_remaining_ms": next_w,
                        "black_remaining_ms": next_b,
                    }),
                );
            }
        }

        Ok(build_match_view(record, now_ms, Some(account_id)))
    }

    pub fn resign_match(
        &self,
        match_id: &str,
        account_id: &str,
    ) -> Result<ChessMatchView, StudioError> {
        let now_ms = now_ms_utc();
        let _guard = self.match_locks.lock_key(match_id);
        let mut record = self
            .ledger
            .get_chess_match(match_id)
            .ok_or_else(|| StudioError::NotFound(format!("chess match '{match_id}' not found")))?;
        if record.status != ChessMatchStatus::Active {
            return Ok(build_match_view(record, now_ms, Some(account_id)));
        }
        let caller = self.resolve_participant_color(&record, account_id)?;
        if self.check_and_settle_timeout_locked(&mut record, now_ms, false)? {
            return Ok(build_match_view(record, now_ms, Some(account_id)));
        }

        let (eff_w, eff_b) = compute_live_clocks(&record, now_ms);
        record.white_remaining_ms = eff_w;
        record.black_remaining_ms = eff_b;

        if record.moves.len() < 2 {
            self.finalize_match_locked(
                &mut record,
                ChessOutcome::Aborted,
                ChessTermination::Aborted,
                now_ms,
            )?;
        } else {
            let outcome = match caller.opposite() {
                ChessColor::White => ChessOutcome::WhiteWin,
                ChessColor::Black => ChessOutcome::BlackWin,
            };
            self.finalize_match_locked(
                &mut record,
                outcome,
                ChessTermination::Resignation,
                now_ms,
            )?;
        }
        Ok(build_match_view(record, now_ms, Some(account_id)))
    }

    pub fn abort_match(
        &self,
        match_id: &str,
        account_id: &str,
    ) -> Result<ChessMatchView, StudioError> {
        let now_ms = now_ms_utc();
        let _guard = self.match_locks.lock_key(match_id);
        let mut record = self
            .ledger
            .get_chess_match(match_id)
            .ok_or_else(|| StudioError::NotFound(format!("chess match '{match_id}' not found")))?;
        let _ = self.resolve_participant_color(&record, account_id)?;
        if record.status != ChessMatchStatus::Active {
            return Ok(build_match_view(record, now_ms, Some(account_id)));
        }
        if record.moves.len() >= 2 {
            return Err(StudioError::Conflict(
                "cannot abort after both players have moved; resign or offer draw instead"
                    .to_string(),
            ));
        }
        self.finalize_match_locked(
            &mut record,
            ChessOutcome::Aborted,
            ChessTermination::Aborted,
            now_ms,
        )?;
        Ok(build_match_view(record, now_ms, Some(account_id)))
    }

    pub fn offer_draw(
        &self,
        match_id: &str,
        account_id: &str,
    ) -> Result<ChessMatchView, StudioError> {
        let now_ms = now_ms_utc();
        let _guard = self.match_locks.lock_key(match_id);
        let mut record = self
            .ledger
            .get_chess_match(match_id)
            .ok_or_else(|| StudioError::NotFound(format!("chess match '{match_id}' not found")))?;
        if record.status != ChessMatchStatus::Active {
            return Err(StudioError::Conflict(
                "match has already finished".to_string(),
            ));
        }
        let caller = self.resolve_participant_color(&record, account_id)?;
        if self.check_and_settle_timeout_locked(&mut record, now_ms, false)? {
            return Ok(build_match_view(record, now_ms, Some(account_id)));
        }

        let uci_moves: Vec<String> = record.moves.iter().map(|m| m.uci.clone()).collect();
        if let Ok(pos) = ChessPosition::replay_uci(&record.initial_fen, &uci_moves) {
            if pos.can_claim_draw() {
                let term = if pos.halfmove_clock >= 100 {
                    ChessTermination::FiftyMoveRule
                } else {
                    ChessTermination::ThreefoldRepetition
                };
                self.finalize_match_locked(&mut record, ChessOutcome::Draw, term, now_ms)?;
                return Ok(build_match_view(record, now_ms, Some(account_id)));
            }
        }

        if record.draw_offered_by == Some(caller.opposite()) {
            self.finalize_match_locked(
                &mut record,
                ChessOutcome::Draw,
                ChessTermination::DrawAgreement,
                now_ms,
            )?;
            return Ok(build_match_view(record, now_ms, Some(account_id)));
        }

        record.draw_offered_by = Some(caller);
        self.ledger.save_chess_match(record.clone())?;
        self.emit_event(
            "draw_offered",
            Some(&record.match_id),
            None,
            Some(record.pool),
            serde_json::json!({ "match_id": record.match_id, "offered_by": caller }),
        );
        Ok(build_match_view(record, now_ms, Some(account_id)))
    }

    pub fn respond_draw(
        &self,
        match_id: &str,
        account_id: &str,
        accept: bool,
    ) -> Result<ChessMatchView, StudioError> {
        let now_ms = now_ms_utc();
        let _guard = self.match_locks.lock_key(match_id);
        let mut record = self
            .ledger
            .get_chess_match(match_id)
            .ok_or_else(|| StudioError::NotFound(format!("chess match '{match_id}' not found")))?;
        if record.status != ChessMatchStatus::Active {
            return Err(StudioError::Conflict(
                "match has already finished".to_string(),
            ));
        }
        let caller = self.resolve_participant_color(&record, account_id)?;
        if self.check_and_settle_timeout_locked(&mut record, now_ms, false)? {
            return Ok(build_match_view(record, now_ms, Some(account_id)));
        }
        if record.draw_offered_by != Some(caller.opposite()) {
            return Err(StudioError::Conflict(
                "no pending draw offer from opponent".to_string(),
            ));
        }

        if accept {
            self.finalize_match_locked(
                &mut record,
                ChessOutcome::Draw,
                ChessTermination::DrawAgreement,
                now_ms,
            )?;
        } else {
            record.draw_offered_by = None;
            self.ledger.save_chess_match(record.clone())?;
            self.emit_event(
                "draw_declined",
                Some(&record.match_id),
                None,
                Some(record.pool),
                serde_json::json!({ "match_id": record.match_id, "declined_by": caller }),
            );
        }
        Ok(build_match_view(record, now_ms, Some(account_id)))
    }

    pub fn claim_timeout(
        &self,
        match_id: &str,
        account_id: &str,
    ) -> Result<ChessMatchView, StudioError> {
        let now_ms = now_ms_utc();
        let existing = self
            .ledger
            .get_chess_match(match_id)
            .ok_or_else(|| StudioError::NotFound(format!("chess match '{match_id}' not found")))?;
        let _ = self.resolve_participant_color(&existing, account_id)?;
        let settled = self.settle_clock_if_expired(match_id, now_ms)?;
        Ok(build_match_view(settled, now_ms, Some(account_id)))
    }

    /// Two-player rematch handshake on a completed match: swaps White/Black colors in the same pool.
    /// Strict I3 lock discipline: pre-settles any other active match for either player BEFORE
    /// acquiring `match_locks.lock_key(match_id)`, then reserves atomically via `coordinator`.
    pub fn request_rematch(
        &self,
        match_id: &str,
        account_id: &str,
    ) -> Result<ChessMatchView, StudioError> {
        let now_ms = now_ms_utc();

        if let Some(preview) = self.ledger.get_chess_match(match_id) {
            if preview.status == ChessMatchStatus::Finished
                && preview
                    .rematch_offered_by
                    .as_deref()
                    .is_some_and(|o| o != account_id)
            {
                let _ = self.ensure_active_match(&preview.white_account_id, now_ms)?;
                let _ = self.ensure_active_match(&preview.black_account_id, now_ms)?;
            }
        }

        let _guard = self.match_locks.lock_key(match_id);
        let mut record = self
            .ledger
            .get_chess_match(match_id)
            .ok_or_else(|| StudioError::NotFound(format!("chess match '{match_id}' not found")))?;
        let _ = self.resolve_participant_color(&record, account_id)?;
        if record.status != ChessMatchStatus::Finished {
            return Err(StudioError::Conflict(
                "rematch is only available after the match finishes".to_string(),
            ));
        }
        if let Some(ref existing_rematch_id) = record.rematch_match_id {
            if let Some(rematch) = self.ledger.get_chess_match(existing_rematch_id) {
                return Ok(build_match_view(rematch, now_ms, Some(account_id)));
            }
        }

        if let Some(ref offeror) = record.rematch_offered_by {
            if offeror != account_id {
                let tc = resolve_time_control(Some(&record.time_control_id), Some(record.pool))
                    .ok_or_else(|| {
                        StudioError::Internal("unknown match time control".to_string())
                    })?;

                let next_match_id = {
                    let mut coord = self.coordinator.lock().unwrap_or_else(|p| p.into_inner());
                    coord.reserve_rematch(
                        &record.white_account_id,
                        &record.black_account_id,
                        now_ms,
                    )?
                };

                let new_white = load_or_default_rating(
                    &self.ledger,
                    &record.black_account_id,
                    &record.black_name,
                    record.pool,
                    now_ms,
                );
                let new_black = load_or_default_rating(
                    &self.ledger,
                    &record.white_account_id,
                    &record.white_name,
                    record.pool,
                    now_ms,
                );
                let next_match = self.persist_reserved_match(
                    next_match_id,
                    new_white,
                    new_black,
                    tc,
                    record.rated,
                    now_ms,
                )?;
                record.rematch_match_id = Some(next_match.match_id.clone());
                self.ledger.save_chess_match(record.clone())?;
                self.emit_event(
                    "rematch_started",
                    Some(&record.match_id),
                    None,
                    Some(record.pool),
                    serde_json::json!({
                        "previous_match_id": record.match_id,
                        "rematch_match_id": next_match.match_id,
                    }),
                );
                return Ok(build_match_view(next_match, now_ms, Some(account_id)));
            }
        }

        record.rematch_offered_by = Some(account_id.to_string());
        self.ledger.save_chess_match(record.clone())?;
        self.emit_event(
            "rematch_offered",
            Some(&record.match_id),
            Some(account_id),
            Some(record.pool),
            serde_json::json!({
                "match_id": record.match_id,
                "offered_by": account_id,
            }),
        );
        Ok(build_match_view(record, now_ms, Some(account_id)))
    }

    fn resolve_participant_color(
        &self,
        record: &ChessMatchRecord,
        account_id: &str,
    ) -> Result<ChessColor, StudioError> {
        if record.white_account_id == account_id {
            Ok(ChessColor::White)
        } else if record.black_account_id == account_id {
            Ok(ChessColor::Black)
        } else {
            Err(StudioError::Forbidden(
                "you are not a participant in this chess match".to_string(),
            ))
        }
    }

    fn finalize_match_locked(
        &self,
        record: &mut ChessMatchRecord,
        outcome: ChessOutcome,
        termination: ChessTermination,
        now_ms: u64,
    ) -> Result<(), StudioError> {
        if record.status == ChessMatchStatus::Finished && record.rated_applied {
            self.release_coordinator_reservation(
                &record.match_id,
                &record.white_account_id,
                &record.black_account_id,
            );
            return Ok(());
        }

        record.status = ChessMatchStatus::Finished;
        record.outcome = Some(outcome);
        record.winner = outcome.winner();
        record.termination = Some(termination);
        record.draw_offered_by = None;
        record.finished_at_ms = Some(now_ms);

        apply_idempotent_glicko2_settlement(&self.ledger, record, outcome, termination, now_ms)?;
        self.ledger.save_chess_match(record.clone())?;
        self.release_coordinator_reservation(
            &record.match_id,
            &record.white_account_id,
            &record.black_account_id,
        );

        self.emit_event(
            "match_finished",
            Some(&record.match_id),
            None,
            Some(record.pool),
            serde_json::json!({
                "match_id": record.match_id,
                "outcome": outcome,
                "termination": termination,
                "white_delta": record.white_delta,
                "black_delta": record.black_delta,
            }),
        );
        Ok(())
    }
}
