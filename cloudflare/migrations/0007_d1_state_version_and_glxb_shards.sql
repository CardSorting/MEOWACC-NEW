-- [LAYER: INFRASTRUCTURE]
-- MEOW/ACC D1 Pattern Hardening (GALXAI-NEW-main 0008 + 0021 strategy):
-- 1. Monotonic `state_version` optimistic concurrency guard on `ranking_schedule_state`
-- 2. Persistent edge-queryable `ranking_glxb_shards` catalog for `GLXB` v2 `.jsonb` bundles
-- 3. Authoritative WAL / mirror watermark checkpoint table (`d1_mirror_checkpoints`)
-- 4. Composite scaling indexes for low-latency edge read-through queries

ALTER TABLE ranking_schedule_state
  ADD COLUMN state_version INTEGER NOT NULL DEFAULT 0;

ALTER TABLE ranking_schedule_state
  ADD COLUMN bundle_sha256 TEXT;

ALTER TABLE ranking_schedule_state
  ADD COLUMN total_compressed_bytes INTEGER NOT NULL DEFAULT 0;

ALTER TABLE ranking_schedule_state
  ADD COLUMN total_raw_bytes INTEGER NOT NULL DEFAULT 0;

CREATE TABLE IF NOT EXISTS ranking_glxb_shards (
  revision INTEGER NOT NULL,
  route TEXT NOT NULL,
  shard_id INTEGER NOT NULL,
  schema_id TEXT NOT NULL,
  file_name TEXT NOT NULL,
  record_count INTEGER NOT NULL DEFAULT 0,
  byte_size INTEGER NOT NULL DEFAULT 0,
  raw_byte_size INTEGER NOT NULL DEFAULT 0,
  compressed INTEGER NOT NULL DEFAULT 1,
  compression_ratio REAL NOT NULL DEFAULT 1.0,
  sha256 TEXT NOT NULL,
  state_version INTEGER NOT NULL DEFAULT 0,
  updated_at_ms INTEGER NOT NULL,
  PRIMARY KEY (revision, route, shard_id)
);

CREATE TABLE IF NOT EXISTS d1_mirror_checkpoints (
  node_id TEXT PRIMARY KEY,
  authoritative_seq INTEGER NOT NULL DEFAULT 0,
  mirrored_seq INTEGER NOT NULL DEFAULT 0,
  state_version INTEGER NOT NULL DEFAULT 0,
  updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

-- Composite scaling indexes for edge-direct D1 read-through & rollup queries
CREATE INDEX IF NOT EXISTS idx_ranking_glxb_shards_route_rev
  ON ranking_glxb_shards (route, revision DESC, shard_id ASC);

CREATE INDEX IF NOT EXISTS idx_ranking_glxb_shards_state_ver
  ON ranking_glxb_shards (revision DESC, state_version DESC);

CREATE INDEX IF NOT EXISTS idx_telemetry_shards_bucket_window
  ON telemetry_shards (bucket, min_timestamp_ms DESC, max_timestamp_ms DESC);

CREATE INDEX IF NOT EXISTS idx_telemetry_model_rollups_provider_turns
  ON telemetry_model_rollups (provider, turns DESC, verified_shipped_turns DESC);
