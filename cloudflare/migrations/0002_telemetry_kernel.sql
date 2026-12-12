-- [LAYER: INFRASTRUCTURE]
-- MEOW/ACC Streaming Telemetry Kernel D1 Schema (GLXB v3 Shards + 6-Pillar Rollups)

CREATE TABLE IF NOT EXISTS telemetry_shards (
  r2_key TEXT PRIMARY KEY,
  bucket TEXT NOT NULL,
  shard_id INTEGER NOT NULL,
  seq INTEGER NOT NULL,
  format_version INTEGER NOT NULL,
  encoding INTEGER NOT NULL,
  key_interned INTEGER NOT NULL,
  record_count INTEGER NOT NULL,
  byte_size INTEGER NOT NULL,
  raw_byte_size INTEGER NOT NULL,
  min_timestamp_ms INTEGER NOT NULL,
  max_timestamp_ms INTEGER NOT NULL,
  crc32 INTEGER NOT NULL,
  sha256 TEXT NOT NULL,
  created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_telemetry_shards_window
  ON telemetry_shards (min_timestamp_ms, max_timestamp_ms);

CREATE INDEX IF NOT EXISTS idx_telemetry_shards_partition
  ON telemetry_shards (bucket, shard_id, seq);

CREATE TABLE IF NOT EXISTS telemetry_model_rollups (
  bucket TEXT NOT NULL,
  provider TEXT NOT NULL,
  model TEXT NOT NULL,
  turns INTEGER NOT NULL DEFAULT 0,
  completed_turns INTEGER NOT NULL DEFAULT 0,
  verified_shipped_turns INTEGER NOT NULL DEFAULT 0,
  prompt_tokens INTEGER NOT NULL DEFAULT 0,
  cached_prompt_tokens INTEGER NOT NULL DEFAULT 0,
  completion_tokens INTEGER NOT NULL DEFAULT 0,
  verified_lines_changed INTEGER NOT NULL DEFAULT 0,
  friction_events INTEGER NOT NULL DEFAULT 0,
  metered_usd_total REAL NOT NULL DEFAULT 0.0,
  updated_at TEXT NOT NULL,
  PRIMARY KEY (bucket, provider, model)
);
