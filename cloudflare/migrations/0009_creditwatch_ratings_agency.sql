-- [LAYER: INFRASTRUCTURE]
-- MEOW/ACC D1 Migration 0009: CreditWatch Independent Provider Ratings Agency
-- Persists official provider credit ratings, historical rating actions, active/resolved
-- CreditWatch surveillance cases, auditable institutional publications, and external evidence.

CREATE TABLE IF NOT EXISTS creditwatch_provider_ratings (
  provider_id TEXT PRIMARY KEY,
  current_rating TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'not_rated',
  outlook TEXT NOT NULL DEFAULT 'not_meaningful',
  creditwatch TEXT NOT NULL DEFAULT 'none',
  active_creditwatch_case_id TEXT,
  authority TEXT NOT NULL DEFAULT 'algorithmic_surveillance',
  committee_override INTEGER NOT NULL DEFAULT 0,
  methodology_version TEXT NOT NULL DEFAULT 'CW-METH-2026.1',
  last_action_id TEXT,
  last_action_type TEXT,
  last_decided_at_ms INTEGER NOT NULL,
  last_reviewed_at_ms INTEGER NOT NULL,
  next_review_due_ms INTEGER NOT NULL,
  observation_window_start_ms INTEGER,
  observation_window_end_ms INTEGER,
  observed_turns_at_decision INTEGER NOT NULL DEFAULT 0,
  evidence_sufficiency TEXT NOT NULL DEFAULT 'insufficient',
  analyst_notes TEXT,
  state_version INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS creditwatch_rating_actions (
  action_id TEXT PRIMARY KEY,
  provider_id TEXT NOT NULL,
  provider_display_name TEXT NOT NULL,
  action_type TEXT NOT NULL,
  authority TEXT NOT NULL,
  committee_chair TEXT NOT NULL,
  methodology_version TEXT NOT NULL,
  previous_rating TEXT NOT NULL,
  new_rating TEXT NOT NULL,
  previous_outlook TEXT NOT NULL,
  new_outlook TEXT NOT NULL,
  creditwatch_direction TEXT NOT NULL DEFAULT 'none',
  analytical_rationale TEXT NOT NULL,
  supporting_evidence_json TEXT NOT NULL,
  triggering_events_json TEXT NOT NULL,
  observation_window_start_ms INTEGER,
  observation_window_end_ms INTEGER,
  observed_turns INTEGER NOT NULL DEFAULT 0,
  evidence_sufficiency TEXT NOT NULL,
  confidence_assessment TEXT NOT NULL,
  decided_at_ms INTEGER NOT NULL,
  publication_id TEXT NOT NULL,
  record_sha256 TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_cw_actions_provider_time
  ON creditwatch_rating_actions (provider_id, decided_at_ms DESC);

CREATE TABLE IF NOT EXISTS creditwatch_surveillance_cases (
  case_id TEXT PRIMARY KEY,
  provider_id TEXT NOT NULL,
  provider_display_name TEXT NOT NULL,
  rating_at_placement TEXT NOT NULL,
  direction TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'active',
  authority TEXT NOT NULL,
  placed_at_ms INTEGER NOT NULL,
  resolved_at_ms INTEGER,
  expected_resolution_window TEXT NOT NULL,
  trigger_events_json TEXT NOT NULL,
  analytical_basis TEXT NOT NULL,
  monitoring_criteria_json TEXT NOT NULL,
  placement_bulletin_id TEXT NOT NULL,
  resolution_bulletin_id TEXT,
  resolution_action_id TEXT,
  resolution_summary TEXT
);

CREATE INDEX IF NOT EXISTS idx_cw_cases_provider_status
  ON creditwatch_surveillance_cases (provider_id, status, placed_at_ms DESC);

CREATE TABLE IF NOT EXISTS creditwatch_publications (
  publication_id TEXT PRIMARY KEY,
  kind TEXT NOT NULL,
  provider_id TEXT,
  provider_display_name TEXT,
  title TEXT NOT NULL,
  subtitle TEXT NOT NULL,
  dateline TEXT NOT NULL,
  published_at_ms INTEGER NOT NULL,
  methodology_version TEXT NOT NULL,
  authority TEXT NOT NULL,
  rating_at_publication TEXT,
  previous_rating TEXT,
  outlook_at_publication TEXT,
  creditwatch_at_publication TEXT,
  related_action_id TEXT,
  related_case_id TEXT,
  summary TEXT NOT NULL,
  paragraphs_json TEXT NOT NULL,
  key_metrics_json TEXT NOT NULL,
  disclosures_json TEXT NOT NULL,
  document_sha256 TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_cw_publications_kind_time
  ON creditwatch_publications (kind, published_at_ms DESC);

CREATE TABLE IF NOT EXISTS creditwatch_external_evidence (
  evidence_id TEXT PRIMARY KEY,
  provider_id TEXT NOT NULL,
  pillar TEXT NOT NULL,
  category TEXT NOT NULL,
  severity TEXT NOT NULL,
  headline TEXT NOT NULL,
  detail TEXT NOT NULL,
  source_reference TEXT NOT NULL,
  submitted_by TEXT NOT NULL,
  observed_at_ms INTEGER NOT NULL,
  recorded_at_ms INTEGER NOT NULL,
  active INTEGER NOT NULL DEFAULT 1,
  resolved_at_ms INTEGER,
  resolution_note TEXT
);

CREATE INDEX IF NOT EXISTS idx_cw_evidence_provider_pillar
  ON creditwatch_external_evidence (provider_id, pillar, recorded_at_ms DESC);
