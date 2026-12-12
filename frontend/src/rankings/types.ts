// [LAYER: UI]
/**
 * MEOW/ACC 6-pillar telemetry ranking contracts & pure client helpers.
 * Wire schema mirrors `src/domain/telemetry/types.rs` (`heav3ns.telemetry/v2`).
 */

export type RankingLens =
  | 'zenith'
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

export {
  SYNTHETIC_HERO_SCENARIOS,
  SYNTHETIC_LAB_ECONOMICS,
  SYNTHETIC_LAB_RANKINGS,
  SYNTHETIC_LAB_STORIES,
  SYNTHETIC_LAB_SUMMARY,
  SYNTHETIC_LAB_TRENDS,
  getSyntheticRankingsForWindow,
  type HeroScenario,
  type HeroScenarioKey,
} from './labFixtures';

export function sortRankingsClient(
  rows: ModelRankingEntry[],
  lens: RankingLens,
): ModelRankingEntry[] {
  const copy = [...rows];
  switch (lens) {
    case 'zenith':
      return copy.sort((a, b) => a.rank_zenith - b.rank_zenith);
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

export function buildReplayTurnPayload(kind: 'verified' | 'token_mill' | 'privacy_test') {
  const now = Date.now();
  const suffix = Math.random().toString(16).slice(2, 8);
  if (kind === 'privacy_test') {
    return {
      schema: 'heav3ns.telemetry/v2',
      eventId: `lab-leak-${suffix}`,
      turnId: `turn-leak-${suffix}`,
      frameIndex: 1,
      timestampMs: now,
      provider: 'openai',
      model: 'sk-live-blocked-by-firewall',
      sessionHash: '/Users/alice/private-repo',
      privacyClass: 'structural_only',
      execution: { outcome: 'completed', turnKind: 'interactive', durationMs: 1200 },
    };
  }
  if (kind === 'token_mill') {
    return {
      schema: 'heav3ns.telemetry/v2',
      eventId: `live-mill-${now}-${suffix}`,
      turnId: `turn-mill-${suffix}`,
      frameIndex: 1,
      timestampMs: now,
      provider: 'synthetic-lab',
      model: 'token-mill-9x-loop',
      runtimeVersion: '1.1.2',
      appVersion: '16.4.9',
      arch: 'arm64',
      osFamily: 'macos',
      clientInstallHash: 'lab-replay-host',
      sessionHash: 'lab-session',
      privacyClass: 'structural_only',
      execution: {
        outcome: 'rolled_back',
        turnKind: 'interactive',
        durationMs: 28400,
        ttftMs: 3100,
        llmRounds: 9,
        llmWaitMs: 21400,
        toolExecMs: 5600,
        casMs: 110,
        approvalWaitMs: 920,
      },
      dag: {
        toolsRun: 12,
        parallelToolRounds: 0,
        maxParallelTools: 1,
        coalescedReads: 0,
        serializedEdges: 11,
        retries: 4,
        toolSummaries: [
          {
            name: 'view_file',
            calls: 7,
            successes: 7,
            denied: 0,
            truncated: 2,
            totalDurationMs: 420,
            maxDurationMs: 90,
          },
          {
            name: 'run_command',
            calls: 5,
            successes: 1,
            denied: 1,
            truncated: 1,
            totalDurationMs: 5180,
            maxDurationMs: 1900,
          },
        ],
      },
      tokens: {
        promptTokens: 95000,
        cachedPromptTokens: 4750,
        completionTokens: 4200,
        reasoningTokens: 1800,
        tokensExact: true,
        billingKind: 'metered',
        estimatedUsd: 0.42,
        prefixStatus: 'drift',
        compactionTriggered: false,
        compactionInputTokens: 0,
        compactionOutputTokens: 0,
      },
      ergonomics: {
        posture: 'ask',
        approvalsRequested: 3,
        approvalsGranted: 2,
        approvalsDenied: 1,
        staleFileSaves: 0,
        readBeforeWriteGuards: 1,
        directFastPathHits: 0,
        freshCacheHits: 1,
        notModified304Hits: 0,
        negativeCacheHits: 0,
        singleFlightCoalesced: 0,
        subprocessesAvoided: 0,
        originLoads: 11,
        laneRejections: 2,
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
        ciGateBlockingCount: 3,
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
    model: 'claude-sonnet-4',
    runtimeVersion: '1.1.2',
    appVersion: '16.4.9',
    arch: 'arm64',
    osFamily: 'macos',
    clientInstallHash: 'lab-replay-host',
    sessionHash: 'lab-session',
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
