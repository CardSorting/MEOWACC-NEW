// [LAYER: UI]
/**
 * MEOW/ACC 6-pillar telemetry ranking contracts & pure client helpers.
 * Wire schema mirrors `src/domain/telemetry/types.rs` (`heav3ns.telemetry/v2`).
 */

export type DataSourceMode = 'live' | 'lab-replay';

export interface ReplayFeedback {
  tone: 'ok' | 'blocked' | 'offline';
  message: string;
}

export interface DeskFeedback {
  tone: 'ok' | 'warn' | 'info';
  message: string;
}

export type RankingLens =
  | 'zenith'
  | 'trending'
  | 'tokens'
  | 'ship_rate'
  | 'latency'
  | 'kv_cache'
  | 'friction'
  | 'efficiency';

export type RankingWindow = '24h' | '7d' | '30d' | 'all';
export type DataTier = 'public_tape' | 'pro_desk';

export interface EntitlementInfo {
  tier: DataTier;
  enforced: boolean;
  window_clamped: boolean;
  effective_window: RankingWindow;
  bulk_export_allowed: boolean;
  data_delivery_policy: string;
  terminal_analytics_allowed: boolean;
  watchlist_allowed: boolean;
  stream_allowed: boolean;
  redacted_fields: string[];
}
export type ConfidenceTier = 'preliminary' | 'emerging' | 'established';
export type PredictabilityGrade = 'steady' | 'spiky' | 'volatile';
export type BottleneckKind =
  | 'llm_wait'
  | 'tool_exec'
  | 'cas_io'
  | 'approval_wait'
  | 'cache_drift'
  | 'balanced';

export interface WorkdayProjection {
  turns_per_day: number;
  total_wait_minutes: number;
  expected_shipped_turns: number;
  expected_interruptions: number;
  estimated_daily_usd: number | null;
}

export interface LatencyPercentiles {
  count: number;
  min_ms: number;
  p50_ms: number;
  p90_ms: number;
  p95_ms: number;
  p99_ms: number;
  max_ms: number;
  mean_ms: number;
}

export interface ScoreBreakdown {
  verified_ship_pts: number;
  cache_discipline_pts: number;
  responsiveness_pts: number;
  dag_parallelism_pts: number;
  low_friction_pts: number;
  raw_score: number;
  confidence_adjusted_score: number;
}

export interface ModelRankingEntry {
  provider: string;
  model: string;
  rank_zenith: number;
  rank_tokens: number;
  rank_delta_vs_tokens: number;
  turns: number;
  completed_turns: number;
  sample_confidence: number;
  confidence_tier: ConfidenceTier;
  verified_ship_rate: number;
  ci_gate_pass_rate: number | null;
  turn_latency: LatencyPercentiles;
  ttft_latency: LatencyPercentiles;
  tail_jitter_ratio: number;
  predictability_grade: PredictabilityGrade;
  llm_wait_share: number;
  tool_exec_share: number;
  cas_overhead_share: number;
  approval_wait_share: number;
  overhead_share: number;
  avg_llm_rounds: number;
  avg_max_parallel_tools: number;
  coalesced_reads_per_turn: number;
  total_prompt_tokens: number;
  total_cached_prompt_tokens: number;
  total_completion_tokens: number;
  avg_total_tokens_per_turn: number;
  kv_cache_hit_rate: number;
  kv_prefix_stability_rate: number;
  verified_lines_changed: number;
  tokens_per_verified_line: number | null;
  ergonomic_friction_per_100_turns: number;
  metered_usd_total: number;
  local_no_bill_turns: number;
  subscription_turns: number;
  unknown_billing_turns: number;
  score_breakdown: ScoreBreakdown;
  zenith_velocity_score: number;
  workday_40_turns: WorkdayProjection;
  archetype: string;
  dominant_bottleneck: BottleneckKind;
  take_home: string;
  verified_ship_share?: number;
  raw_token_share?: number;
  trend_score_delta?: number | null;
  provider_display_name?: string;
  provider_monogram?: string;
  provider_color?: string;
  provider_tier?: string;
  model_display_name?: string;
  model_role?: string;
  is_catalog_model?: boolean;
  total_uncached_prompt_tokens?: number;
  total_reasoning_tokens?: number;
  avg_prompt_tokens_per_turn?: number;
  avg_cached_tokens_per_turn?: number;
  avg_completion_tokens_per_turn?: number;
  input_output_token_ratio?: number;
  tokens_per_verified_ship?: number | null;
  exact_token_metering_rate?: number;
}

export interface TurnStorySnapshot {
  event_id: string;
  provider: string;
  model: string;
  outcome: 'completed' | 'cancelled' | 'deferred' | 'failed' | 'rolled_back';
  duration_ms: number;
  ttft_ms: number | null;
  llm_rounds: number;
  llm_wait_ms: number;
  tool_exec_ms: number;
  cas_ms: number;
  approval_wait_ms: number;
  max_parallel_tools: number;
  coalesced_reads: number;
  retries: number;
  total_tokens: number;
  cached_prompt_tokens: number;
  kv_cache_hit_rate: number;
  prefix_status: 'pinned_initial' | 'stable' | 'repinned' | 'drift';
  files_changed_count: number;
  lines_added: number;
  lines_removed: number;
  ci_gate_passed: boolean;
  ci_gate_ran: boolean;
  cas_undo_invoked: boolean;
  subprocesses_avoided: number;
  estimated_usd: number | null;
  billing_kind: 'metered' | 'local_no_bill' | 'subscription' | 'unknown';
}

export interface D1PersistenceStats {
  durability_mode: string;
  state_version: number;
  authoritative_seq: number;
  mirrored_seq: number;
  d1_mirror_lag: number;
  wal_records: number;
  wal_bytes: number;
  compactions: number;
  active_generation: number;
  replayed_records: number;
  truncated_torn_tail_bytes: number;
  d1_mirror_queue_depth: number;
  d1_mirror_queue_cap: number;
  d1_mirror_rejected_queue_full: number;
  d1_mirror_retries: number;
  d1_mirror_failures: number;
  unresolved_mirror_count: number;
  oldest_unresolved_seq: number | null;
  replay_count: number;
  last_successful_replay_ms: number;
  last_failed_replay_ms: number;
  mirror_recovery_status: string;
  last_commit_ms: number;
}

export interface StorageCodecTelemetry {
  hot_buffered_events: number;
  sealed_shard_count: number;
  sealed_total_records: number;
  sealed_compressed_bytes: number;
  sealed_raw_bytes: number;
  compression_ratio: number;
  r2_cache_entries: number;
  r2_cache_bytes: number;
  r2_cache_hits: number;
  r2_cache_misses: number;
  r2_cache_evictions: number;
  d1_persistence?: D1PersistenceStats | null;
}

export interface TelemetrySummary {
  schema: string;
  total_turns: number;
  completed_turns: number;
  cancelled_turns: number;
  failed_turns: number;
  rolled_back_turns: number;
  turn_latency: LatencyPercentiles;
  ttft_latency: LatencyPercentiles;
  llm_wait_latency: LatencyPercentiles;
  tool_exec_latency: LatencyPercentiles;
  cas_latency: LatencyPercentiles;
  total_prompt_tokens: number;
  total_cached_prompt_tokens: number;
  total_completion_tokens: number;
  kv_cache_hit_rate: number;
  kv_prefix_stability_rate: number;
  total_tools_run: number;
  total_coalesced_reads: number;
  total_subprocesses_avoided: number;
  roundtrip_cache_hit_rate: number;
  total_stale_file_saves: number;
  total_verified_files_changed: number;
  total_verified_lines_changed: number;
  sandboxed_command_rate: number;
  ci_gate_pass_rate: number | null;
  storage: StorageCodecTelemetry;
}

export interface HeroStoriesResponse {
  schema: string;
  source: 'live' | 'empty' | 'synthetic';
  total_turns_observed: number;
  champion_turn: TurnStorySnapshot | null;
  token_mill_turn: TurnStorySnapshot | null;
  storage: StorageCodecTelemetry;
}

export interface TrendPoint {
  label: string;
  bucket_start_ms: number;
  turns: number;
  verified_ship_rate: number;
  p50_ms: number;
  kv_cache_hit_rate: number;
  total_tokens: number;
  zenith_velocity_score: number;
}

export interface TrendAlert {
  kind: 'latency_regression' | 'cache_cliff' | 'velocity_breakout' | string;
  severity: 'warn' | 'positive' | 'info' | string;
  provider: string;
  model: string;
  headline: string;
  detail: string;
}

export interface ModelTrendSummary {
  provider: string;
  model: string;
  recent_score: number;
  prior_score: number;
  score_delta: number;
  recent_p50_ms: number;
  prior_p50_ms: number;
  recent_ship_rate: number;
  prior_ship_rate: number;
}

export interface TelemetryTrendsResponse {
  schema: string;
  source: 'live' | 'empty' | 'synthetic';
  tier?: DataTier;
  points: TrendPoint[];
  movers: ModelTrendSummary[];
  alerts: TrendAlert[];
  locked_alerts_count?: number;
  locked_movers_count?: number;
}

export type TrendDirection = 'rising' | 'steady' | 'cooling';
export type EfficiencyQuadrant =
  | 'efficiency_leader'
  | 'premium_performer'
  | 'local_value'
  | 'spend_trap';

export interface ModelRunEconomics {
  provider: string;
  model: string;
  archetype: string;
  billing_mode: 'metered' | 'local_no_bill' | 'subscription' | 'unknown' | string;
  turns: number;
  zenith_velocity_score: number;
  verified_ship_rate: number;
  p50_ms: number;
  kv_cache_hit_rate: number;
  cost_per_run_usd?: number | null;
  cost_per_shipped_run_usd?: number | null;
  failure_waste_tax_pct?: number;
  trend_score_delta?: number;
  trend_direction: TrendDirection;
  efficiency_quadrant: EfficiencyQuadrant;
  recommended_role: string;
  pro_fields_redacted?: boolean;
}

export interface OrgEconomicsResponse {
  schema: string;
  source: 'live' | 'empty' | 'synthetic';
  tier?: DataTier;
  bulk_export_allowed?: boolean;
  models: ModelRunEconomics[];
}

export interface SavedOrgPortfolio {
  id: string;
  name: string;
  engineers: number;
  turnsPerDay: number;
  baselineModel: string;
  localOffloadPct: number;
  annualSavingsUsd: number;
  hoursReclaimedMonth: number;
  savedAt: string;
}

export function sortRankingsClient(
  rows: ModelRankingEntry[],
  lens: RankingLens,
): ModelRankingEntry[] {
  const copy = [...rows];
  switch (lens) {
    case 'zenith':
      return copy.sort((a, b) => a.rank_zenith - b.rank_zenith);
    case 'trending':
      return copy.sort(
        (a, b) =>
          (b.trend_score_delta ?? 0) - (a.trend_score_delta ?? 0) ||
          a.rank_zenith - b.rank_zenith,
      );
    case 'tokens':
      return copy.sort((a, b) => a.rank_tokens - b.rank_tokens);
    case 'ship_rate':
      return copy.sort(
        (a, b) => b.verified_ship_rate - a.verified_ship_rate || a.rank_zenith - b.rank_zenith,
      );
    case 'latency':
      return copy.sort(
        (a, b) => a.turn_latency.p50_ms - b.turn_latency.p50_ms || a.rank_zenith - b.rank_zenith,
      );
    case 'kv_cache':
      return copy.sort(
        (a, b) =>
          b.kv_cache_hit_rate - a.kv_cache_hit_rate ||
          b.kv_prefix_stability_rate - a.kv_prefix_stability_rate,
      );
    case 'friction':
      return copy.sort(
        (a, b) => a.ergonomic_friction_per_100_turns - b.ergonomic_friction_per_100_turns,
      );
    case 'efficiency':
      return copy.sort(
        (a, b) =>
          (a.tokens_per_verified_line ?? Number.POSITIVE_INFINITY) -
          (b.tokens_per_verified_line ?? Number.POSITIVE_INFINITY),
      );
  }
}

export function buildReplayTurnPayload(kind: 'verified' | 'heavy_retry' | 'privacy_test') {
  const now = Date.now();
  const suffix = Math.random().toString(16).slice(2, 8);
  if (kind === 'privacy_test') {
    return {
      schema: 'heav3ns.telemetry/v2',
      eventId: `privacy-probe-${suffix}`,
      turnId: `turn-probe-${suffix}`,
      frameIndex: 1,
      timestampMs: now,
      provider: 'openai',
      model: 'sk-live-blocked-by-firewall',
      sessionHash: '/Users/alice/private-repo',
      privacyClass: 'structural_only',
      execution: { outcome: 'completed', turnKind: 'interactive', durationMs: 1200 },
    };
  }
  if (kind === 'heavy_retry') {
    return {
      schema: 'heav3ns.telemetry/v2',
      eventId: `live-retry-${now}-${suffix}`,
      turnId: `turn-retry-${suffix}`,
      frameIndex: 1,
      timestampMs: now,
      provider: 'openai',
      model: 'gpt-6.3-astra',
      runtimeVersion: 'heav3ns-micro',
      appVersion: 'heav3ns-code',
      arch: 'aarch64',
      osFamily: 'macos',
      clientInstallHash: 'heav3ns-local-fleet',
      sessionHash: 'heav3ns-session',
      privacyClass: 'structural_only',
      execution: {
        outcome: 'failed',
        turnKind: 'repair',
        durationMs: 28400,
        ttftMs: 1900,
        llmRounds: 7,
        llmWaitMs: 21400,
        toolExecMs: 5600,
        casMs: 110,
        approvalWaitMs: 920,
      },
      dag: {
        toolsRun: 10,
        parallelToolRounds: 0,
        maxParallelTools: 1,
        coalescedReads: 0,
        serializedEdges: 9,
        retries: 3,
        toolSummaries: [
          {
            name: 'view_file',
            calls: 5,
            successes: 5,
            denied: 0,
            truncated: 1,
            totalDurationMs: 280,
            maxDurationMs: 80,
          },
          {
            name: 'run_command',
            calls: 5,
            successes: 2,
            denied: 1,
            truncated: 1,
            totalDurationMs: 5180,
            maxDurationMs: 1900,
          },
        ],
      },
      tokens: {
        promptTokens: 78000,
        cachedPromptTokens: 6200,
        completionTokens: 3100,
        reasoningTokens: 1200,
        tokensExact: true,
        billingKind: 'metered',
        estimatedUsd: 0.38,
        prefixStatus: 'drift',
        compactionTriggered: false,
        compactionInputTokens: 0,
        compactionOutputTokens: 0,
      },
      ergonomics: {
        posture: 'ask',
        approvalsRequested: 2,
        approvalsGranted: 1,
        approvalsDenied: 1,
        staleFileSaves: 0,
        readBeforeWriteGuards: 1,
        directFastPathHits: 0,
        freshCacheHits: 1,
        notModified304Hits: 0,
        negativeCacheHits: 0,
        singleFlightCoalesced: 0,
        subprocessesAvoided: 0,
        originLoads: 9,
        laneRejections: 1,
        activePods: 1,
      },
      safety: {
        filesChangedCount: 0,
        linesAdded: 0,
        linesRemoved: 0,
        casSnapshotCreated: true,
        casUndoInvoked: true,
        commandsRun: 3,
        commandsSandboxed: 3,
        commandsFailed: 2,
        ciGateRan: true,
        ciGatePassed: false,
        ciGateBlockingCount: 2,
        ciGateDurationMs: 620,
      },
    };
  }
  return {
    schema: 'heav3ns.telemetry/v2',
    eventId: `live-ship-${now}-${suffix}`,
    turnId: `turn-ship-${suffix}`,
    frameIndex: 1,
    timestampMs: now,
    provider: 'anthropic',
    model: 'claude-sonnet-5.5',
    runtimeVersion: 'heav3ns-micro',
    appVersion: 'heav3ns-code',
    arch: 'aarch64',
    osFamily: 'macos',
    clientInstallHash: 'heav3ns-local-fleet',
    sessionHash: 'heav3ns-session',
    privacyClass: 'structural_only',
    execution: {
      outcome: 'completed',
      turnKind: 'interactive',
      durationMs: 2400,
      ttftMs: 280,
      llmRounds: 2,
      llmWaitMs: 1580,
      toolExecMs: 520,
      casMs: 85,
      approvalWaitMs: 0,
    },
    dag: {
      toolsRun: 4,
      parallelToolRounds: 2,
      maxParallelTools: 3,
      coalescedReads: 2,
      serializedEdges: 1,
      retries: 0,
      toolSummaries: [
        {
          name: 'view_file',
          calls: 2,
          successes: 2,
          denied: 0,
          truncated: 0,
          totalDurationMs: 28,
          maxDurationMs: 16,
        },
        {
          name: 'replace_file_content',
          calls: 1,
          successes: 1,
          denied: 0,
          truncated: 0,
          totalDurationMs: 42,
          maxDurationMs: 42,
        },
        {
          name: 'run_command',
          calls: 1,
          successes: 1,
          denied: 0,
          truncated: 0,
          totalDurationMs: 450,
          maxDurationMs: 450,
        },
      ],
    },
    tokens: {
      promptTokens: 12000,
      cachedPromptTokens: 10200,
      completionTokens: 650,
      reasoningTokens: 210,
      tokensExact: true,
      billingKind: 'metered',
      estimatedUsd: 0.015,
      prefixStatus: 'stable',
      compactionTriggered: false,
      compactionInputTokens: 0,
      compactionOutputTokens: 0,
    },
    ergonomics: {
      posture: 'accept_edits',
      approvalsRequested: 1,
      approvalsGranted: 1,
      approvalsDenied: 0,
      staleFileSaves: 1,
      readBeforeWriteGuards: 1,
      directFastPathHits: 3,
      freshCacheHits: 8,
      notModified304Hits: 2,
      negativeCacheHits: 1,
      singleFlightCoalesced: 2,
      subprocessesAvoided: 7,
      originLoads: 2,
      laneRejections: 0,
      activePods: 2,
    },
    safety: {
      filesChangedCount: 2,
      linesAdded: 48,
      linesRemoved: 14,
      casSnapshotCreated: true,
      casUndoInvoked: false,
      commandsRun: 2,
      commandsSandboxed: 2,
      commandsFailed: 0,
      ciGateRan: true,
      ciGatePassed: true,
      ciGateBlockingCount: 0,
      ciGateDurationMs: 410,
    },
  };
}
