-- [LAYER: INFRASTRUCTURE]
-- MEOW/ACC Multi-Tenant Organization Accounts, Team Seats & Quarterly Operations Ledger

CREATE TABLE IF NOT EXISTS org_accounts (
  org_id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  tier TEXT NOT NULL CHECK (tier IN ('solo', 'studio', 'enterprise')),
  cost_center_code TEXT NOT NULL DEFAULT 'R&D-6240',
  accounting_category TEXT NOT NULL DEFAULT 'R&D Software Compute — OPEX',
  monthly_budget_usd REAL NOT NULL DEFAULT 500.0,
  seat_limit INTEGER NOT NULL DEFAULT 15,
  desk_key_sha256 TEXT NOT NULL UNIQUE,
  created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS org_team_seats (
  seat_id TEXT PRIMARY KEY,
  org_id TEXT NOT NULL REFERENCES org_accounts(org_id) ON DELETE CASCADE,
  display_handle TEXT NOT NULL,
  role TEXT NOT NULL CHECK (role IN ('owner', 'finance', 'lead', 'engineer')),
  department TEXT NOT NULL DEFAULT 'Engineering',
  status TEXT NOT NULL CHECK (status IN ('active', 'invited', 'idle', 'suspended')),
  monthly_budget_cap_usd REAL,
  install_hash TEXT NOT NULL,
  created_at TEXT NOT NULL,
  last_active_ms INTEGER
);

CREATE INDEX IF NOT EXISTS idx_org_seats_org_id ON org_team_seats (org_id);
CREATE INDEX IF NOT EXISTS idx_org_seats_install_hash ON org_team_seats (install_hash);

CREATE TABLE IF NOT EXISTS org_quarterly_statements (
  statement_id TEXT PRIMARY KEY,
  org_id TEXT NOT NULL REFERENCES org_accounts(org_id) ON DELETE CASCADE,
  period_label TEXT NOT NULL,
  total_metered_api_usd REAL NOT NULL,
  productive_compute_usd REAL NOT NULL,
  failure_waste_usd REAL NOT NULL,
  verified_shipped_turns INTEGER NOT NULL,
  statement_sha256 TEXT NOT NULL,
  generated_at TEXT NOT NULL
);
