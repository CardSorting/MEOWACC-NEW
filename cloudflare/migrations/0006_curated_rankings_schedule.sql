-- [LAYER: INFRASTRUCTURE]
-- MEOW/ACC Curated Rankings Schedule & Versioned Snapshot Publication Catalog

CREATE TABLE IF NOT EXISTS ranking_publication_snapshots (
  revision INTEGER PRIMARY KEY,
  published_at_ms INTEGER NOT NULL,
  next_refresh_at_ms INTEGER NOT NULL,
  cadence_seconds INTEGER NOT NULL,
  trigger_source TEXT NOT NULL,
  observed_turns INTEGER NOT NULL DEFAULT 0,
  observed_models INTEGER NOT NULL DEFAULT 0,
  sealed_shards INTEGER NOT NULL DEFAULT 0,
  newly_sealed_shards INTEGER NOT NULL DEFAULT 0,
  shards_compacted INTEGER NOT NULL DEFAULT 0,
  snapshot_sha256 TEXT NOT NULL,
  created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_ranking_publications_published_at
  ON ranking_publication_snapshots (published_at_ms DESC);

CREATE TABLE IF NOT EXISTS ranking_schedule_state (
  schedule_id TEXT PRIMARY KEY,
  source_telemetry_schema TEXT NOT NULL DEFAULT 'heav3ns.telemetry/v2',
  source_runtime TEXT NOT NULL DEFAULT 'HEAV3NS-MICRO',
  cadence_seconds INTEGER NOT NULL DEFAULT 900,
  cron_expression TEXT NOT NULL DEFAULT '*/15 * * * *',
  latest_revision INTEGER NOT NULL DEFAULT 0,
  last_published_at_ms INTEGER,
  next_refresh_at_ms INTEGER,
  updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

INSERT OR IGNORE INTO ranking_schedule_state (
  schedule_id,
  source_telemetry_schema,
  source_runtime,
  cadence_seconds,
  cron_expression
) VALUES (
  'primary',
  'heav3ns.telemetry/v2',
  'HEAV3NS-MICRO',
  900,
  '*/15 * * * *'
);
