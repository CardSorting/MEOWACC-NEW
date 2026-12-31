// [LAYER: INFRASTRUCTURE]
//! Pooled Chess ELO rating, match record, and rating-history ledger persistence operations.

use crate::domain::{
    ChessMatchRecord, ChessPlayerRating, ChessPool, ChessRatingHistoryEntry, StudioError,
};
use crate::infrastructure::ledger::state::{chess_rating_key, D1Ledger, LedgerWalEntry};
use crate::infrastructure::ledger_chess_sql::{
    sql_record_chess_rating_history, sql_save_chess_match, sql_save_chess_player_rating,
};

impl D1Ledger {
    pub(crate) fn save_chess_player_rating_inner(
        &self,
        rating: ChessPlayerRating,
    ) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        let key = chess_rating_key(&rating.account_id, rating.pool);
        guard.chess_player_ratings.insert(key, rating.clone());
        let stmts = vec![sql_save_chess_player_rating(&rating)];
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::SaveChessPlayerRating { rating },
            stmts,
        )
    }

    pub(crate) fn get_chess_player_rating_inner(
        &self,
        account_id: &str,
        pool: ChessPool,
    ) -> Option<ChessPlayerRating> {
        let key = chess_rating_key(account_id, pool);
        self.state.read().chess_player_ratings.get(&key).cloned()
    }

    pub(crate) fn list_chess_player_ratings_inner(
        &self,
        pool: Option<ChessPool>,
    ) -> Vec<ChessPlayerRating> {
        self.state
            .read()
            .chess_player_ratings
            .values()
            .filter(|r| pool.is_none_or(|p| r.pool == p))
            .cloned()
            .collect()
    }

    pub(crate) fn save_chess_match_inner(
        &self,
        record: ChessMatchRecord,
    ) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        guard
            .chess_matches
            .insert(record.match_id.clone(), record.clone());
        let stmts = vec![sql_save_chess_match(&record)];
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::SaveChessMatch {
                record: Box::new(record),
            },
            stmts,
        )
    }

    pub(crate) fn get_chess_match_inner(&self, match_id: &str) -> Option<ChessMatchRecord> {
        self.state.read().chess_matches.get(match_id).cloned()
    }

    pub(crate) fn list_chess_matches_inner(
        &self,
        account_id: Option<&str>,
        pool: Option<ChessPool>,
        limit: usize,
    ) -> Vec<ChessMatchRecord> {
        let guard = self.state.read();
        let mut items: Vec<ChessMatchRecord> = guard
            .chess_matches
            .values()
            .filter(|m| {
                account_id.is_none_or(|aid| m.white_account_id == aid || m.black_account_id == aid)
                    && pool.is_none_or(|p| m.pool == p)
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at_ms.cmp(&a.created_at_ms));
        items.truncate(limit.clamp(1, 500));
        items
    }

    pub(crate) fn record_chess_rating_history_inner(
        &self,
        entry: ChessRatingHistoryEntry,
    ) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        guard
            .chess_rating_history
            .retain(|h| h.history_id != entry.history_id);
        guard.chess_rating_history.push(entry.clone());
        guard
            .chess_rating_history
            .sort_by(|a, b| b.created_at_ms.cmp(&a.created_at_ms));
        if guard.chess_rating_history.len() > 20_000 {
            guard.chess_rating_history.truncate(20_000);
        }
        let stmts = vec![sql_record_chess_rating_history(&entry)];
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::RecordChessRatingHistory { entry },
            stmts,
        )
    }

    pub(crate) fn list_chess_rating_history_inner(
        &self,
        account_id: &str,
        pool: Option<ChessPool>,
        limit: usize,
    ) -> Vec<ChessRatingHistoryEntry> {
        let guard = self.state.read();
        let mut items: Vec<ChessRatingHistoryEntry> = guard
            .chess_rating_history
            .iter()
            .filter(|h| h.account_id == account_id && pool.is_none_or(|p| h.pool == p))
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at_ms.cmp(&a.created_at_ms));
        items.truncate(limit.clamp(1, 200));
        items
    }
}
