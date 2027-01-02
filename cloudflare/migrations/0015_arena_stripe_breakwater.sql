-- [LAYER: INFRASTRUCTURE]
-- MEOW96 Project Breakwater Stripe Hardening for MA-003 AGENT ARENA:
--   1. Persist-raw-before-processing durable webhook log (`arena_stripe_webhook_events`) with PK dedup
--   2. Cryptographic SHA-256 hash-chained settlement & adjustment journal (`arena_journal_entries`)
--   3. Per-charge incident cases (`arena_payment_incidents`) & unmatched external payments (`arena_unmatched_payments`)
--   4. 1-strike chargeback email quarantine (`arena_quarantined_emails`)
--   5. Emergency global checkout stop policy (`arena_policy` — webhooks remain live during stop!)
--   6. Upgrade `arena_reservations` with `idempotency_key`, `stripe_fee_cents`, `refunded_cents`, `dispute_id`,
--      and expanded Breakwater states (`ASYNC_PAYMENT_PENDING`, `LATE_SETTLEMENT_HOLD`, `DISPUTED_FROZEN`).

CREATE TABLE arena_reservations_new (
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
    'ASYNC_PAYMENT_PENDING',
    'BOOKED_PENDING_SETTLEMENT',
    'CLEARED_FOR_LAUNCH',
    'ROLLED_TO_NEXT_SHUTTLE',
    'LATE_SETTLEMENT_HOLD',
    'DISPUTED_FROZEN',
    'RUNNING',
    'REPORT_READY',
    'EXPIRED',
    'REFUNDED',
    'CANCELLED'
  )),
  hold_expires_at_ms INTEGER NOT NULL,
  idempotency_key TEXT,
  stripe_session_id TEXT,
  stripe_payment_intent_id TEXT,
  stripe_charge_id TEXT,
  stripe_payout_id TEXT,
  stripe_fee_cents INTEGER NOT NULL DEFAULT 0 CHECK (stripe_fee_cents >= 0),
  net_settled_cents INTEGER NOT NULL DEFAULT 0 CHECK (net_settled_cents >= 0),
  refunded_cents INTEGER NOT NULL DEFAULT 0 CHECK (refunded_cents >= 0),
  dispute_id TEXT,
  report_r2_key TEXT,
  summary_json TEXT,
  published_public INTEGER NOT NULL DEFAULT 0,
  created_at_ms INTEGER NOT NULL,
  updated_at_ms INTEGER NOT NULL
);

INSERT INTO arena_reservations_new (
  reservation_id, shuttle_id, tier, amount_cents, visibility,
  agent_name, agent_version, image_ref, preflight_digest, baseline_run_id,
  contact_email, org_name, status_token_sha256, state, hold_expires_at_ms,
  stripe_session_id, stripe_payment_intent_id, stripe_charge_id, stripe_payout_id,
  net_settled_cents, report_r2_key, summary_json, published_public,
  created_at_ms, updated_at_ms
)
SELECT
  reservation_id, shuttle_id, tier, amount_cents, visibility,
  agent_name, agent_version, image_ref, preflight_digest, baseline_run_id,
  contact_email, org_name, status_token_sha256, state, hold_expires_at_ms,
  stripe_session_id, stripe_payment_intent_id, stripe_charge_id, stripe_payout_id,
  net_settled_cents, report_r2_key, summary_json, published_public,
  created_at_ms, updated_at_ms
FROM arena_reservations;

DROP TABLE arena_reservations;
ALTER TABLE arena_reservations_new RENAME TO arena_reservations;

CREATE INDEX IF NOT EXISTS idx_arena_reservations_shuttle_state
  ON arena_reservations (shuttle_id, state, created_at_ms ASC);

CREATE INDEX IF NOT EXISTS idx_arena_reservations_hold_expiry
  ON arena_reservations (state, hold_expires_at_ms ASC);

CREATE INDEX IF NOT EXISTS idx_arena_reservations_stripe_pi
  ON arena_reservations (stripe_payment_intent_id);

CREATE INDEX IF NOT EXISTS idx_arena_reservations_stripe_charge
  ON arena_reservations (stripe_charge_id);

CREATE INDEX IF NOT EXISTS idx_arena_reservations_public
  ON arena_reservations (published_public, state, updated_at_ms DESC);

CREATE UNIQUE INDEX IF NOT EXISTS idx_arena_reservations_idempotency
  ON arena_reservations (idempotency_key)
  WHERE idempotency_key IS NOT NULL;

CREATE TABLE IF NOT EXISTS arena_stripe_webhook_events (
  event_id TEXT PRIMARY KEY,
  event_type TEXT NOT NULL,
  stripe_account_id TEXT,
  payload_sha256 TEXT NOT NULL,
  raw_payload_json TEXT NOT NULL,
  received_at_ms INTEGER NOT NULL,
  processed INTEGER NOT NULL DEFAULT 0,
  effect_summary TEXT
);

CREATE INDEX IF NOT EXISTS idx_arena_webhook_received
  ON arena_stripe_webhook_events (received_at_ms DESC);

CREATE TABLE IF NOT EXISTS arena_journal_entries (
  seq INTEGER PRIMARY KEY AUTOINCREMENT,
  entry_id TEXT NOT NULL UNIQUE,
  reference_id TEXT NOT NULL,
  entry_kind TEXT NOT NULL CHECK (entry_kind IN (
    'checkout_captured',
    'payout_settled',
    'payout_failed',
    'refund_recorded',
    'dispute_opened',
    'dispute_won',
    'dispute_lost',
    'late_settlement_hold'
  )),
  currency TEXT NOT NULL DEFAULT 'usd' CHECK (length(currency) = 3),
  amount_cents INTEGER NOT NULL,
  fee_cents INTEGER NOT NULL DEFAULT 0,
  net_cents INTEGER NOT NULL DEFAULT 0,
  memo TEXT NOT NULL,
  prev_hash TEXT NOT NULL,
  entry_hash TEXT NOT NULL,
  created_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS arena_payment_incidents (
  case_id TEXT PRIMARY KEY,
  reservation_id TEXT,
  shuttle_id TEXT,
  stripe_payment_intent_id TEXT,
  stripe_charge_id TEXT,
  dispute_id TEXT,
  incident_kind TEXT NOT NULL CHECK (incident_kind IN (
    'dispute_opened',
    'dispute_won',
    'dispute_lost',
    'late_settlement_after_stop',
    'amount_mismatch',
    'payout_failed',
    'unmatched_payment'
  )),
  severity TEXT NOT NULL CHECK (severity IN ('warning', 'critical')),
  amount_cents INTEGER NOT NULL DEFAULT 0,
  currency TEXT NOT NULL DEFAULT 'usd',
  dispute_deadline_ms INTEGER,
  status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'resolved', 'escalated')),
  notes TEXT NOT NULL,
  created_at_ms INTEGER NOT NULL,
  updated_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_arena_incidents_status_created
  ON arena_payment_incidents (status, created_at_ms DESC);

CREATE TABLE IF NOT EXISTS arena_unmatched_payments (
  record_id TEXT PRIMARY KEY,
  stripe_event_id TEXT NOT NULL UNIQUE,
  stripe_payment_intent_id TEXT,
  stripe_charge_id TEXT,
  amount_cents INTEGER NOT NULL DEFAULT 0,
  currency TEXT NOT NULL DEFAULT 'usd',
  notes TEXT NOT NULL,
  observed_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS arena_quarantined_emails (
  email TEXT PRIMARY KEY,
  reason TEXT NOT NULL,
  incident_id TEXT,
  quarantined_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS arena_policy (
  policy_id TEXT PRIMARY KEY CHECK (policy_id = 'primary'),
  live_checkout_enabled INTEGER NOT NULL DEFAULT 1,
  global_suspended INTEGER NOT NULL DEFAULT 0,
  pause_reason TEXT,
  updated_at_ms INTEGER NOT NULL
);

INSERT OR IGNORE INTO arena_policy (
  policy_id, live_checkout_enabled, global_suspended, pause_reason, updated_at_ms
) VALUES (
  'primary', 1, 0, NULL, CAST(strftime('%s', 'now') AS INTEGER) * 1000
);
