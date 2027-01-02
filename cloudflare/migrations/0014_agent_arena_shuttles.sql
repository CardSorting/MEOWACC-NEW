-- [LAYER: INFRASTRUCTURE]
-- MA-003 AGENT ARENA — Zero-Overdraft Fixed-Capacity Calendar Shuttles,
-- Atomic Slot Reservations, Cash-Cleared Settlement Ledger & Audit Trail.
--
-- Design invariants:
--   1. Capacity is hard-capped per calendar shuttle (`capacity <= 48`).
--      Atomic `UPDATE ... WHERE (reserved_slots + booked_slots) < capacity` makes overselling impossible.
--   2. Reservations NEVER trigger GPU compute on checkout; they enter `BOOKED_PENDING_SETTLEMENT`
--      and advance to `CLEARED_FOR_LAUNCH` ONLY after Stripe `payout.paid` confirms settled bank funds.
--   3. Unsettled tickets roll cleanly to the next open shuttle on launch cron — zero overdrafts.

CREATE TABLE IF NOT EXISTS arena_shuttles (
  shuttle_id TEXT PRIMARY KEY,
  season_id TEXT NOT NULL DEFAULT 'season-0',
  title TEXT NOT NULL,
  cadence_kind TEXT NOT NULL CHECK (cadence_kind IN ('inaugural_14d_hold', 'weekly_t2_thursday')),
  suite_version TEXT NOT NULL DEFAULT 'arena-s0-v6.0.0',
  suite_sha256 TEXT NOT NULL DEFAULT '376e464e3964eda7eed3c179d726314881672d532d7228ccb164990a60629a1f',
  model_id TEXT NOT NULL DEFAULT 'DeepSeek-V4.1-Flash-1214',
  hardware_profile TEXT NOT NULL DEFAULT '2x RTX PRO 6000 Blackwell (HEAV3NS-FLOW x HyperFlare 0.8.1)',
  capacity INTEGER NOT NULL CHECK (capacity > 0 AND capacity <= 48),
  reserved_slots INTEGER NOT NULL DEFAULT 0 CHECK (reserved_slots >= 0),
  booked_slots INTEGER NOT NULL DEFAULT 0 CHECK (booked_slots >= 0),
  cleared_slots INTEGER NOT NULL DEFAULT 0 CHECK (cleared_slots >= 0),
  max_gpu_spend_cap_cents INTEGER NOT NULL DEFAULT 15000 CHECK (max_gpu_spend_cap_cents > 0),
  settled_cash_cents INTEGER NOT NULL DEFAULT 0 CHECK (settled_cash_cents >= 0),
  cutoff_at_ms INTEGER NOT NULL,
  settlement_target_at_ms INTEGER NOT NULL,
  launch_at_ms INTEGER NOT NULL,
  status TEXT NOT NULL CHECK (status IN (
    'open',
    'full',
    'sealed_awaiting_settlement',
    'cleared_for_launch',
    'running',
    'completed',
    'paused'
  )),
  created_at_ms INTEGER NOT NULL,
  updated_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_arena_shuttles_status_launch
  ON arena_shuttles (status, launch_at_ms ASC);

CREATE TABLE IF NOT EXISTS arena_reservations (
  reservation_id TEXT PRIMARY KEY,
  shuttle_id TEXT NOT NULL REFERENCES arena_shuttles(shuttle_id),
  tier TEXT NOT NULL CHECK (tier IN ('arena', 'replay', 'xray')),
  amount_cents INTEGER NOT NULL CHECK (amount_cents > 0),
  visibility TEXT NOT NULL CHECK (visibility IN ('public', 'private')),
  agent_name TEXT NOT NULL,
  agent_version TEXT NOT NULL,
  image_ref TEXT NOT NULL,
  preflight_digest TEXT NOT NULL,
  baseline_run_id TEXT,
  contact_email TEXT NOT NULL,
  org_name TEXT,
  status_token_sha256 TEXT NOT NULL,
  state TEXT NOT NULL CHECK (state IN (
    'RESERVED',
    'BOOKED_PENDING_SETTLEMENT',
    'CLEARED_FOR_LAUNCH',
    'ROLLED_TO_NEXT_SHUTTLE',
    'RUNNING',
    'REPORT_READY',
    'EXPIRED',
    'REFUNDED',
    'CANCELLED'
  )),
  hold_expires_at_ms INTEGER NOT NULL,
  stripe_session_id TEXT,
  stripe_payment_intent_id TEXT,
  stripe_charge_id TEXT,
  stripe_payout_id TEXT,
  net_settled_cents INTEGER NOT NULL DEFAULT 0,
  report_r2_key TEXT,
  summary_json TEXT,
  published_public INTEGER NOT NULL DEFAULT 0,
  created_at_ms INTEGER NOT NULL,
  updated_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_arena_reservations_shuttle_state
  ON arena_reservations (shuttle_id, state, created_at_ms ASC);

CREATE INDEX IF NOT EXISTS idx_arena_reservations_hold_expiry
  ON arena_reservations (state, hold_expires_at_ms ASC);

CREATE INDEX IF NOT EXISTS idx_arena_reservations_stripe_pi
  ON arena_reservations (stripe_payment_intent_id);

CREATE INDEX IF NOT EXISTS idx_arena_reservations_public
  ON arena_reservations (published_public, state, updated_at_ms DESC);

CREATE TABLE IF NOT EXISTS arena_settlement_ledger (
  ledger_id TEXT PRIMARY KEY,
  stripe_payout_id TEXT NOT NULL UNIQUE,
  arrival_date_ms INTEGER NOT NULL,
  amount_cents INTEGER NOT NULL,
  currency TEXT NOT NULL DEFAULT 'usd',
  matched_reservations INTEGER NOT NULL DEFAULT 0,
  status TEXT NOT NULL DEFAULT 'paid',
  created_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS arena_events (
  event_id TEXT PRIMARY KEY,
  entity_type TEXT NOT NULL CHECK (entity_type IN ('shuttle', 'reservation', 'settlement')),
  entity_id TEXT NOT NULL,
  event_kind TEXT NOT NULL,
  detail_json TEXT NOT NULL,
  created_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_arena_events_entity_created
  ON arena_events (entity_id, created_at_ms DESC);

-- Seed 3 initial hard-capped 12-slot Calendar Shuttles anchored to live Cloudflare D1 UTC time.
-- SHUTTLE-01 clears Stripe's mandatory 7-14 day new-account first-payout hold before launch (Day +16).
-- SHUTTLE-02 & SHUTTLE-03 follow steady-state T+2 settlement (Cutoff -> +2d Settlement -> +3d Launch).
INSERT OR IGNORE INTO arena_shuttles (
  shuttle_id, season_id, title, cadence_kind, capacity, max_gpu_spend_cap_cents,
  cutoff_at_ms, settlement_target_at_ms, launch_at_ms, status, created_at_ms, updated_at_ms
) VALUES (
  'SHUTTLE-01',
  'season-0',
  'Inaugural Founding Shuttle #01 (14-Day Settlement Clearance)',
  'inaugural_14d_hold',
  12,
  15000,
  (CAST(strftime('%s', 'now') AS INTEGER) + 5 * 86400) * 1000,
  (CAST(strftime('%s', 'now') AS INTEGER) + 15 * 86400) * 1000,
  (CAST(strftime('%s', 'now') AS INTEGER) + 16 * 86400) * 1000,
  'open',
  CAST(strftime('%s', 'now') AS INTEGER) * 1000,
  CAST(strftime('%s', 'now') AS INTEGER) * 1000
);

INSERT OR IGNORE INTO arena_shuttles (
  shuttle_id, season_id, title, cadence_kind, capacity, max_gpu_spend_cap_cents,
  cutoff_at_ms, settlement_target_at_ms, launch_at_ms, status, created_at_ms, updated_at_ms
) VALUES (
  'SHUTTLE-02',
  'season-0',
  'Blackwell Verification Shuttle #02 (Weekly T+2 Cadence)',
  'weekly_t2_thursday',
  12,
  15000,
  (CAST(strftime('%s', 'now') AS INTEGER) + 20 * 86400) * 1000,
  (CAST(strftime('%s', 'now') AS INTEGER) + 22 * 86400) * 1000,
  (CAST(strftime('%s', 'now') AS INTEGER) + 23 * 86400) * 1000,
  'open',
  CAST(strftime('%s', 'now') AS INTEGER) * 1000,
  CAST(strftime('%s', 'now') AS INTEGER) * 1000
);

INSERT OR IGNORE INTO arena_shuttles (
  shuttle_id, season_id, title, cadence_kind, capacity, max_gpu_spend_cap_cents,
  cutoff_at_ms, settlement_target_at_ms, launch_at_ms, status, created_at_ms, updated_at_ms
) VALUES (
  'SHUTTLE-03',
  'season-0',
  'Blackwell Verification Shuttle #03 (Weekly T+2 Cadence)',
  'weekly_t2_thursday',
  12,
  15000,
  (CAST(strftime('%s', 'now') AS INTEGER) + 27 * 86400) * 1000,
  (CAST(strftime('%s', 'now') AS INTEGER) + 29 * 86400) * 1000,
  (CAST(strftime('%s', 'now') AS INTEGER) + 30 * 86400) * 1000,
  'open',
  CAST(strftime('%s', 'now') AS INTEGER) * 1000,
  CAST(strftime('%s', 'now') AS INTEGER) * 1000
);
