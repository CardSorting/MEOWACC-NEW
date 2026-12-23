-- [LAYER: INFRASTRUCTURE]
-- MEOW/ACC Full D1 Auth, Organization, Seat & Billing Synchronization Schema Hardening:
-- 1. Allow `native` tier and persist `finops_enabled` on `org_accounts` without rewriting child FKs
-- 2. Persist organization governance audit entries (`org_audit_log`)
-- 3. Persist `legal_consent_json` on `user_accounts`, seat/install bindings on `scoped_api_tokens`,
--    and outcome audit fields on `billing_webhook_events`.

CREATE TABLE org_accounts_backup AS
SELECT
  org_id,
  name,
  tier,
  cost_center_code,
  accounting_category,
  monthly_budget_usd,
  seat_limit,
  desk_key_sha256,
  created_at
FROM org_accounts;

DROP TABLE org_accounts;

CREATE TABLE org_accounts (
  org_id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  tier TEXT NOT NULL CHECK (tier IN ('solo', 'native', 'studio', 'enterprise')),
  cost_center_code TEXT NOT NULL DEFAULT 'R&D-6240',
  accounting_category TEXT NOT NULL DEFAULT 'R&D Software Compute — OPEX',
  monthly_budget_usd REAL NOT NULL DEFAULT 500.0,
  seat_limit INTEGER NOT NULL DEFAULT 15,
  finops_enabled INTEGER,
  desk_key_sha256 TEXT NOT NULL UNIQUE,
  created_at TEXT NOT NULL
);

INSERT INTO org_accounts (
  org_id,
  name,
  tier,
  cost_center_code,
  accounting_category,
  monthly_budget_usd,
  seat_limit,
  finops_enabled,
  desk_key_sha256,
  created_at
)
SELECT
  org_id,
  name,
  tier,
  cost_center_code,
  accounting_category,
  monthly_budget_usd,
  seat_limit,
  NULL,
  desk_key_sha256,
  created_at
FROM org_accounts_backup;

DROP TABLE org_accounts_backup;

CREATE TABLE IF NOT EXISTS org_audit_log (
  id TEXT PRIMARY KEY,
  org_id TEXT NOT NULL REFERENCES org_accounts(org_id) ON DELETE CASCADE,
  action TEXT NOT NULL,
  actor TEXT NOT NULL,
  detail TEXT NOT NULL,
  created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_org_audit_log_org_created
  ON org_audit_log (org_id, created_at DESC);

ALTER TABLE user_accounts ADD COLUMN legal_consent_json TEXT;

ALTER TABLE scoped_api_tokens ADD COLUMN bound_seat_id TEXT;
ALTER TABLE scoped_api_tokens ADD COLUMN bound_install_hash TEXT;

ALTER TABLE billing_webhook_events ADD COLUMN org_id TEXT;
ALTER TABLE billing_webhook_events ADD COLUMN outcome TEXT;
ALTER TABLE billing_webhook_events ADD COLUMN detail TEXT;
