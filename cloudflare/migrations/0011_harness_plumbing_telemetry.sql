-- [LAYER: INFRASTRUCTURE]
-- MEOW/ACC D1 Migration 0011: Harness Plumbing vs. Provider Latency Attribution & Controlled Cohorts
-- Extends `telemetry_harness_rollups` (from 0008) with disjoint timing waterfalls,
-- active execution duration, and adds `telemetry_harness_cohort_rollups` keyed by
-- `(bucket, harness_id, provider, model, context_bucket)` for controlled same-provider
-- plumbing speedup & quality-adjusted throughput (QAT) comparisons.

-- ---------------------------------------------------------------------------
-- 1. Extend `telemetry_harness_rollups` with 6-measurement attribution sums
-- ---------------------------------------------------------------------------
ALTER TABLE telemetry_harness_rollups
  ADD COLUMN measured_waterfall_turns INTEGER NOT NULL DEFAULT 0;

ALTER TABLE telemetry_harness_rollups
  ADD COLUMN partial_split_turns INTEGER NOT NULL DEFAULT 0;

ALTER TABLE telemetry_harness_rollups
  ADD COLUMN e2e_only_turns INTEGER NOT NULL DEFAULT 0;

ALTER TABLE telemetry_harness_rollups
  ADD COLUMN total_duration_ms INTEGER NOT NULL DEFAULT 0;

ALTER TABLE telemetry_harness_rollups
  ADD COLUMN total_active_ms INTEGER NOT NULL DEFAULT 0;

ALTER TABLE telemetry_harness_rollups
  ADD COLUMN total_orchestration_ms INTEGER NOT NULL DEFAULT 0;

ALTER TABLE telemetry_harness_rollups
  ADD COLUMN total_dispatch_ms INTEGER NOT NULL DEFAULT 0;

ALTER TABLE telemetry_harness_rollups
  ADD COLUMN total_tool_exec_ms INTEGER NOT NULL DEFAULT 0;

ALTER TABLE telemetry_harness_rollups
  ADD COLUMN total_cas_ms INTEGER NOT NULL DEFAULT 0;

ALTER TABLE telemetry_harness_rollups
  ADD COLUMN total_provider_wait_ms INTEGER NOT NULL DEFAULT 0;

ALTER TABLE telemetry_harness_rollups
  ADD COLUMN total_backoff_wait_ms INTEGER NOT NULL DEFAULT 0;

ALTER TABLE telemetry_harness_rollups
  ADD COLUMN total_approval_wait_ms INTEGER NOT NULL DEFAULT 0;

ALTER TABLE telemetry_harness_rollups
  ADD COLUMN total_tools_run INTEGER NOT NULL DEFAULT 0;

ALTER TABLE telemetry_harness_rollups
  ADD COLUMN total_llm_rounds INTEGER NOT NULL DEFAULT 0;

-- ---------------------------------------------------------------------------
-- 2. Controlled (Harness x Provider x Model x Context-Bucket) cohort rollups
--    Isolates harness plumbing speedups while holding upstream provider,
--    model, and prompt context-length prefill bucket constant.
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS telemetry_harness_cohort_rollups (
  bucket TEXT NOT NULL,
  harness_id TEXT NOT NULL,
  provider TEXT NOT NULL,
  model TEXT NOT NULL,
  context_bucket TEXT NOT NULL,
  turns INTEGER NOT NULL DEFAULT 0,
  verified_shipped_turns INTEGER NOT NULL DEFAULT 0,
  measured_waterfall_turns INTEGER NOT NULL DEFAULT 0,
  total_active_ms INTEGER NOT NULL DEFAULT 0,
  total_orchestration_ms INTEGER NOT NULL DEFAULT 0,
  total_dispatch_ms INTEGER NOT NULL DEFAULT 0,
  total_provider_wait_ms INTEGER NOT NULL DEFAULT 0,
  total_ttft_ms INTEGER NOT NULL DEFAULT 0,
  ttft_samples INTEGER NOT NULL DEFAULT 0,
  prompt_tokens INTEGER NOT NULL DEFAULT 0,
  cached_prompt_tokens INTEGER NOT NULL DEFAULT 0,
  verified_lines_changed INTEGER NOT NULL DEFAULT 0,
  state_version INTEGER NOT NULL DEFAULT 0,
  updated_at_ms INTEGER NOT NULL,
  PRIMARY KEY (bucket, harness_id, provider, model, context_bucket)
);

CREATE INDEX IF NOT EXISTS idx_harness_cohort_lookup
  ON telemetry_harness_cohort_rollups (provider, model, context_bucket, bucket DESC);
