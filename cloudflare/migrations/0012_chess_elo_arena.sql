-- [LAYER: INFRASTRUCTURE]
-- MEOW/ACC D1 Migration 0012: Pooled Chess ELO Ratings, Online Matches & Rating History
-- Powers authoritative Glicko-2 pooled rankings (Bullet / Blitz / Rapid), live online matchmaking,
-- and immutable rating audit trails for the native HEAV3NS-CODE / MEOWACC app and web Arena.

-- ---------------------------------------------------------------------------
-- 1. Pooled Glicko-2 Player Ratings (`bullet`, `blitz`, `rapid`)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS chess_player_ratings (
  account_id TEXT NOT NULL,
  pool TEXT NOT NULL,
  display_name TEXT NOT NULL,
  rating REAL NOT NULL DEFAULT 1500.0,
  rd REAL NOT NULL DEFAULT 350.0,
  volatility REAL NOT NULL DEFAULT 0.06,
  games INTEGER NOT NULL DEFAULT 0,
  wins INTEGER NOT NULL DEFAULT 0,
  draws INTEGER NOT NULL DEFAULT 0,
  losses INTEGER NOT NULL DEFAULT 0,
  streak INTEGER NOT NULL DEFAULT 0,
  best_streak INTEGER NOT NULL DEFAULT 0,
  peak_rating REAL NOT NULL DEFAULT 1500.0,
  color_balance INTEGER NOT NULL DEFAULT 0,
  last_opponent_id TEXT,
  last_match_at_ms INTEGER,
  updated_at_ms INTEGER NOT NULL,
  PRIMARY KEY (account_id, pool)
);

CREATE INDEX IF NOT EXISTS idx_chess_ratings_pool_leaderboard
  ON chess_player_ratings (pool, rating DESC, rd ASC, games DESC);

-- ---------------------------------------------------------------------------
-- 2. Authoritative Server-Adjudicated Online Chess Matches
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS chess_matches (
  match_id TEXT PRIMARY KEY,
  pool TEXT NOT NULL,
  time_control_id TEXT NOT NULL,
  time_control_label TEXT NOT NULL,
  initial_ms INTEGER NOT NULL,
  increment_ms INTEGER NOT NULL,
  rated INTEGER NOT NULL DEFAULT 1,
  white_account_id TEXT NOT NULL,
  black_account_id TEXT NOT NULL,
  white_name TEXT NOT NULL,
  black_name TEXT NOT NULL,
  white_rating_before INTEGER NOT NULL,
  black_rating_before INTEGER NOT NULL,
  white_rating_after INTEGER,
  black_rating_after INTEGER,
  white_delta INTEGER,
  black_delta INTEGER,
  status TEXT NOT NULL,
  outcome TEXT,
  winner TEXT,
  termination TEXT,
  initial_fen TEXT NOT NULL,
  current_fen TEXT NOT NULL,
  turn TEXT NOT NULL,
  moves_json TEXT NOT NULL,
  white_remaining_ms INTEGER NOT NULL,
  black_remaining_ms INTEGER NOT NULL,
  last_move_at_ms INTEGER NOT NULL,
  rated_applied INTEGER NOT NULL DEFAULT 0,
  created_at_ms INTEGER NOT NULL,
  finished_at_ms INTEGER,
  payload_json TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_chess_matches_status_pool
  ON chess_matches (status, pool, created_at_ms DESC);

CREATE INDEX IF NOT EXISTS idx_chess_matches_white
  ON chess_matches (white_account_id, created_at_ms DESC);

CREATE INDEX IF NOT EXISTS idx_chess_matches_black
  ON chess_matches (black_account_id, created_at_ms DESC);

-- ---------------------------------------------------------------------------
-- 3. Immutable Per-Match Rating Progression History
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS chess_rating_history (
  history_id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL,
  pool TEXT NOT NULL,
  match_id TEXT NOT NULL,
  opponent_account_id TEXT NOT NULL,
  opponent_name TEXT NOT NULL,
  opponent_rating INTEGER NOT NULL,
  rating_before INTEGER NOT NULL,
  rating_after INTEGER NOT NULL,
  delta INTEGER NOT NULL,
  outcome TEXT NOT NULL,
  termination TEXT NOT NULL,
  created_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_chess_rating_history_account
  ON chess_rating_history (account_id, pool, created_at_ms DESC);
