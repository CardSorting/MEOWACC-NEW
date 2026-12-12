-- [LAYER: INFRASTRUCTURE]
-- MEOW/ACC D1 Migration 0008: Shards, Categories, Harnesses & Sync Watermarks
-- Extends 0002 (`telemetry_shards`) and 0007 (`ranking_glxb_shards`) for:
-- 1. 11 curated GLXB shards (`overview`..`methods`) + category-clustered event shards
-- 2. Category/harness/stripe metadata on cold sealed `telemetry_shards`
-- 3. Durable incremental sync cursors (`telemetry_sync_cursors`) across HEAV3NS-MICRO, HTTP & MCP
-- 4. Append-only sync & shard export run log (`telemetry_sync_runs`)
-- 5. Harness × category × provider × model × attribution method rollups (`telemetry_harness_rollups`)
-- 6. Zero-PII hash-only quarantine ledger (`telemetry_sync_quarantine`)

-- ---------------------------------------------------------------------------
-- 1. Extend `ranking_glxb_shards` for curated vs category-clustered event shards
-- ---------------------------------------------------------------------------
ALTER TABLE ranking_glxb_shards
  ADD COLUMN shard_kind TEXT NOT NULL DEFAULT 'curated';

ALTER TABLE ranking_glxb_shards
  ADD COLUMN category_slug TEXT;

ALTER TABLE ranking_glxb_shards
  ADD COLUMN format_version INTEGER NOT NULL DEFAULT 2;

ALTER TABLE ranking_glxb_shards
  ADD COLUMN min_timestamp_ms INTEGER;

ALTER TABLE ranking_glxb_shards
  ADD COLUMN max_timestamp_ms INTEGER;

-- ---------------------------------------------------------------------------
-- 2. Extend `telemetry_shards` for category-clustered & lock-striped pooling
-- ---------------------------------------------------------------------------
ALTER TABLE telemetry_shards
  ADD COLUMN category_slug TEXT;

ALTER TABLE telemetry_shards
  ADD COLUMN harness_id TEXT;

ALTER TABLE telemetry_shards
  ADD COLUMN stripe_id INTEGER NOT NULL DEFAULT 0;

-- ---------------------------------------------------------------------------
-- 3. Durable incremental sync cursors (HEAV3NS spool/shards, MCP & HTTP ingest)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS telemetry_sync_cursors (
  source_channel TEXT NOT NULL,
  cursor_key TEXT NOT NULL,
  content_sha256 TEXT NOT NULL,
  byte_offset INTEGER NOT NULL DEFAULT 0,
  records_ingested INTEGER NOT NULL DEFAULT 0,
  records_deduped INTEGER NOT NULL DEFAULT 0,
  records_rejected INTEGER NOT NULL DEFAULT 0,
  last_event_timestamp_ms INTEGER,
  state_version INTEGER NOT NULL DEFAULT 0,
  updated_at_ms INTEGER NOT NULL,
  PRIMARY KEY (source_channel, cursor_key)
);

-- ---------------------------------------------------------------------------
-- 4. Sync & shard export execution audit log
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS telemetry_sync_runs (
  run_id TEXT PRIMARY KEY,
  source_channel TEXT NOT NULL,
  trigger_source TEXT NOT NULL,
  started_at_ms INTEGER NOT NULL,
  finished_at_ms INTEGER NOT NULL,
  elapsed_ms INTEGER NOT NULL DEFAULT 0,
  files_scanned INTEGER NOT NULL DEFAULT 0,
  records_parsed INTEGER NOT NULL DEFAULT 0,
  records_accepted INTEGER NOT NULL DEFAULT 0,
  records_enriched INTEGER NOT NULL DEFAULT 0,
  records_deduped INTEGER NOT NULL DEFAULT 0,
  records_quarantined INTEGER NOT NULL DEFAULT 0,
  shards_sealed INTEGER NOT NULL DEFAULT 0,
  shards_exported INTEGER NOT NULL DEFAULT 0,
  total_compressed_bytes INTEGER NOT NULL DEFAULT 0,
  total_raw_bytes INTEGER NOT NULL DEFAULT 0,
  revision INTEGER NOT NULL DEFAULT 0,
  state_version INTEGER NOT NULL DEFAULT 0,
  status TEXT NOT NULL DEFAULT 'ok',
  error_code TEXT
);

-- ---------------------------------------------------------------------------
-- 5. Harness × category × provider × model × attribution method rollups
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS telemetry_harness_rollups (
  bucket TEXT NOT NULL,
  harness_id TEXT NOT NULL,
  category_slug TEXT NOT NULL,
  provider TEXT NOT NULL,
  model TEXT NOT NULL,
  classification_source TEXT NOT NULL DEFAULT 'unknown',
  provider_inference_source TEXT NOT NULL DEFAULT 'unknown',
  turns INTEGER NOT NULL DEFAULT 0,
  completed_turns INTEGER NOT NULL DEFAULT 0,
  verified_shipped_turns INTEGER NOT NULL DEFAULT 0,
  fresh_prompt_tokens INTEGER NOT NULL DEFAULT 0,
  cached_prompt_tokens INTEGER NOT NULL DEFAULT 0,
  completion_tokens INTEGER NOT NULL DEFAULT 0,
  reasoning_tokens INTEGER NOT NULL DEFAULT 0,
  verified_lines_changed INTEGER NOT NULL DEFAULT 0,
  metered_usd_total REAL NOT NULL DEFAULT 0.0,
  last_harness_version TEXT,
  state_version INTEGER NOT NULL DEFAULT 0,
  updated_at_ms INTEGER NOT NULL,
  PRIMARY KEY (
    bucket,
    harness_id,
    provider,
    model,
    classification_source,
    provider_inference_source
  )
);

-- ---------------------------------------------------------------------------
-- 6. Zero-PII hash-only quarantine registry (never stores prompts or paths)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS telemetry_sync_quarantine (
  quarantine_id TEXT PRIMARY KEY,
  source_channel TEXT NOT NULL,
  artifact_sha256 TEXT NOT NULL,
  reason_code TEXT NOT NULL,
  occurrence_count INTEGER NOT NULL DEFAULT 1,
  first_seen_at_ms INTEGER NOT NULL,
  last_seen_at_ms INTEGER NOT NULL
);

-- ---------------------------------------------------------------------------
-- 7. Composite scaling indexes for low-latency edge & kernel reads
-- ---------------------------------------------------------------------------
CREATE INDEX IF NOT EXISTS idx_ranking_glxb_shards_kind_cat
  ON ranking_glxb_shards (shard_kind, category_slug, revision DESC, shard_id ASC);

CREATE INDEX IF NOT EXISTS idx_telemetry_shards_category_window
  ON telemetry_shards (category_slug, min_timestamp_ms DESC, max_timestamp_ms DESC);

CREATE INDEX IF NOT EXISTS idx_telemetry_shards_harness
  ON telemetry_shards (harness_id, bucket, seq DESC);

CREATE INDEX IF NOT EXISTS idx_telemetry_sync_cursors_channel_updated
  ON telemetry_sync_cursors (source_channel, updated_at_ms DESC);

CREATE INDEX IF NOT EXISTS idx_telemetry_sync_runs_channel_finished
  ON telemetry_sync_runs (source_channel, finished_at_ms DESC);

CREATE INDEX IF NOT EXISTS idx_telemetry_sync_runs_rev
  ON telemetry_sync_runs (revision DESC, state_version DESC);

CREATE INDEX IF NOT EXISTS idx_telemetry_harness_rollups_harness
  ON telemetry_harness_rollups (harness_id, bucket, turns DESC);

CREATE INDEX IF NOT EXISTS idx_telemetry_harness_rollups_cat_methods
  ON telemetry_harness_rollups (category_slug, classification_source, provider_inference_source);

CREATE INDEX IF NOT EXISTS idx_telemetry_sync_quarantine_hash
  ON telemetry_sync_quarantine (artifact_sha256, reason_code);
