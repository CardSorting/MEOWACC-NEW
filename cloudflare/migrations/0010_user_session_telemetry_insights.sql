-- [LAYER: INFRASTRUCTURE]
-- MEOW/ACC D1 Migration 0010: Personal Session Telemetry, Crash Forensics, Error-Code Triage & Daily Contribution Squares
-- Dedicated normalized schema powering `meowacc.account.insights/v1` (/account/insights).

CREATE TABLE IF NOT EXISTS user_telemetry_sessions (
  account_id TEXT NOT NULL,
  org_id TEXT NOT NULL,
  session_id TEXT NOT NULL,
  harness TEXT NOT NULL DEFAULT 'meowacc',
  primary_provider TEXT NOT NULL DEFAULT 'unknown',
  primary_model TEXT NOT NULL DEFAULT 'unknown',
  os_family TEXT NOT NULL DEFAULT '',
  arch TEXT NOT NULL DEFAULT '',
  started_at_ms INTEGER NOT NULL,
  last_event_at_ms INTEGER NOT NULL,
  ended_at_ms INTEGER,
  active_duration_ms INTEGER NOT NULL DEFAULT 0,
  wall_duration_ms INTEGER NOT NULL DEFAULT 0,
  llm_wait_ms INTEGER NOT NULL DEFAULT 0,
  tool_exec_ms INTEGER NOT NULL DEFAULT 0,
  approval_wait_ms INTEGER NOT NULL DEFAULT 0,
  turn_count INTEGER NOT NULL DEFAULT 0,
  completed_turns INTEGER NOT NULL DEFAULT 0,
  failed_turns INTEGER NOT NULL DEFAULT 0,
  verified_shipped_turns INTEGER NOT NULL DEFAULT 0,
  prompt_tokens INTEGER NOT NULL DEFAULT 0,
  cached_prompt_tokens INTEGER NOT NULL DEFAULT 0,
  completion_tokens INTEGER NOT NULL DEFAULT 0,
  reasoning_tokens INTEGER NOT NULL DEFAULT 0,
  metered_prompt_tokens INTEGER NOT NULL DEFAULT 0,
  metered_cached_prompt_tokens INTEGER NOT NULL DEFAULT 0,
  metered_tokens INTEGER NOT NULL DEFAULT 0,
  non_metered_tokens INTEGER NOT NULL DEFAULT 0,
  estimated_usd REAL NOT NULL DEFAULT 0.0,
  lines_added INTEGER NOT NULL DEFAULT 0,
  lines_removed INTEGER NOT NULL DEFAULT 0,
  files_changed INTEGER NOT NULL DEFAULT 0,
  status TEXT NOT NULL DEFAULT 'active',
  crashed INTEGER NOT NULL DEFAULT 0,
  crash_stage TEXT,
  crash_component TEXT,
  crash_signal TEXT,
  crash_error_code TEXT,
  crash_at_ms INTEGER,
  crash_fatal INTEGER NOT NULL DEFAULT 0,
  recovered_via TEXT,
  error_codes_json TEXT NOT NULL DEFAULT '[]',
  recorded_days_utc_json TEXT NOT NULL DEFAULT '[]',
  crashed_days_utc_json TEXT NOT NULL DEFAULT '[]',
  PRIMARY KEY (account_id, session_id)
);

CREATE INDEX IF NOT EXISTS idx_user_telemetry_sessions_account_time
  ON user_telemetry_sessions (account_id, org_id, last_event_at_ms DESC);

CREATE INDEX IF NOT EXISTS idx_user_telemetry_sessions_crashes
  ON user_telemetry_sessions (account_id, crashed, last_event_at_ms DESC);

CREATE TABLE IF NOT EXISTS user_daily_activity (
  account_id TEXT NOT NULL,
  org_id TEXT NOT NULL,
  day_utc TEXT NOT NULL,
  sessions_count INTEGER NOT NULL DEFAULT 0,
  crashed_sessions_count INTEGER NOT NULL DEFAULT 0,
  turns_count INTEGER NOT NULL DEFAULT 0,
  verified_ships_count INTEGER NOT NULL DEFAULT 0,
  active_time_ms INTEGER NOT NULL DEFAULT 0,
  total_tokens INTEGER NOT NULL DEFAULT 0,
  prompt_tokens INTEGER NOT NULL DEFAULT 0,
  cached_prompt_tokens INTEGER NOT NULL DEFAULT 0,
  completion_tokens INTEGER NOT NULL DEFAULT 0,
  reasoning_tokens INTEGER NOT NULL DEFAULT 0,
  estimated_usd REAL NOT NULL DEFAULT 0.0,
  error_events_count INTEGER NOT NULL DEFAULT 0,
  lines_changed INTEGER NOT NULL DEFAULT 0,
  top_model TEXT NOT NULL DEFAULT '',
  top_harness TEXT NOT NULL DEFAULT '',
  seen_session_ids_json TEXT NOT NULL DEFAULT '[]',
  crashed_session_ids_json TEXT NOT NULL DEFAULT '[]',
  PRIMARY KEY (account_id, org_id, day_utc)
);

CREATE INDEX IF NOT EXISTS idx_user_daily_activity_account_day
  ON user_daily_activity (account_id, day_utc DESC);

CREATE TABLE IF NOT EXISTS user_error_code_diagnostics (
  account_id TEXT NOT NULL,
  org_id TEXT NOT NULL,
  code TEXT NOT NULL,
  source TEXT NOT NULL DEFAULT 'unknown',
  severity TEXT NOT NULL DEFAULT 'medium',
  stage TEXT NOT NULL DEFAULT 'unknown',
  http_status INTEGER,
  exit_code INTEGER,
  retryable INTEGER NOT NULL DEFAULT 0,
  occurrences INTEGER NOT NULL DEFAULT 0,
  affected_sessions INTEGER NOT NULL DEFAULT 0,
  crashed_sessions INTEGER NOT NULL DEFAULT 0,
  first_seen_ms INTEGER NOT NULL,
  last_seen_ms INTEGER NOT NULL,
  last_session_id TEXT NOT NULL DEFAULT '',
  last_provider TEXT NOT NULL DEFAULT '',
  last_model TEXT NOT NULL DEFAULT '',
  last_harness TEXT NOT NULL DEFAULT '',
  resolution_status TEXT NOT NULL DEFAULT 'needs_attention',
  resolution_note TEXT,
  resolved_at_ms INTEGER,
  affected_session_ids_json TEXT NOT NULL DEFAULT '[]',
  PRIMARY KEY (account_id, org_id, code)
);

CREATE INDEX IF NOT EXISTS idx_user_error_codes_account_status
  ON user_error_code_diagnostics (account_id, resolution_status, occurrences DESC);

CREATE TABLE IF NOT EXISTS session_crash_events (
  crash_event_id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL,
  org_id TEXT NOT NULL,
  session_id TEXT NOT NULL,
  occurred_at_ms INTEGER NOT NULL,
  stage TEXT NOT NULL DEFAULT 'unknown',
  component TEXT,
  signal TEXT,
  error_code TEXT,
  fatal INTEGER NOT NULL DEFAULT 0,
  recovered_via TEXT,
  provider TEXT NOT NULL DEFAULT '',
  model TEXT NOT NULL DEFAULT '',
  harness TEXT NOT NULL DEFAULT ''
);

CREATE INDEX IF NOT EXISTS idx_session_crash_events_account_stage
  ON session_crash_events (account_id, stage, occurred_at_ms DESC);
