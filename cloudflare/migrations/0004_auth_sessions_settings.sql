-- [LAYER: INFRASTRUCTURE]
-- MEOW/ACC Platform Authentication, HttpOnly Sessions, Scoped API Tokens & Account Settings

CREATE TABLE IF NOT EXISTS user_accounts (
  account_id TEXT PRIMARY KEY,
  email TEXT NOT NULL UNIQUE,
  display_name TEXT NOT NULL,
  password_hash TEXT NOT NULL,
  role TEXT NOT NULL CHECK (role IN ('owner', 'finance', 'lead', 'engineer')),
  active_org_id TEXT NOT NULL REFERENCES org_accounts(org_id),
  org_ids_json TEXT NOT NULL DEFAULT '[]',
  settings_json TEXT NOT NULL DEFAULT '{}',
  created_at TEXT NOT NULL,
  last_login_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS user_sessions (
  session_id TEXT PRIMARY KEY,
  token_hash TEXT NOT NULL UNIQUE,
  account_id TEXT NOT NULL REFERENCES user_accounts(account_id) ON DELETE CASCADE,
  active_org_id TEXT NOT NULL,
  role TEXT NOT NULL,
  device_label TEXT NOT NULL DEFAULT 'Web Browser',
  created_at TEXT NOT NULL,
  expires_at TEXT NOT NULL,
  revoked_at TEXT
);

CREATE INDEX IF NOT EXISTS idx_user_sessions_account ON user_sessions (account_id);

CREATE TABLE IF NOT EXISTS scoped_api_tokens (
  token_id TEXT PRIMARY KEY,
  token_hash TEXT NOT NULL UNIQUE,
  account_id TEXT NOT NULL REFERENCES user_accounts(account_id) ON DELETE CASCADE,
  org_id TEXT NOT NULL REFERENCES org_accounts(org_id) ON DELETE CASCADE,
  label TEXT NOT NULL,
  role TEXT NOT NULL,
  scopes_json TEXT NOT NULL DEFAULT '[]',
  created_at TEXT NOT NULL,
  expires_at TEXT,
  revoked_at TEXT
);

CREATE INDEX IF NOT EXISTS idx_scoped_tokens_org ON scoped_api_tokens (org_id);
