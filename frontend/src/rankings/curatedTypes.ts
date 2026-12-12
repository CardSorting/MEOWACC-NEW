// [LAYER: UI]
/**
 * Dedicated per-route curated ranking schemas mirroring `src/domain/telemetry/curated.rs`.
 * Every route under `/rankings/*` consumes its own versioned schema + scheduled publication state.
 */

import type {
  ConfidenceTier,
  DataTier,
  EntitlementInfo,
  LatencyPercentiles,
  ModelRankingEntry,
  ModelRunEconomics,
  ModelTrendSummary,
  RankingLens,
  RankingWindow,
  StorageCodecTelemetry,
  TrendAlert,
  TrendPoint,
  TurnStorySnapshot,
} from './types';

export type RankingsRouteKey =
  | 'overview'
  | 'models'
  | 'economics'
  | 'telemetry'
  | 'drift'
  | 'compare'
  | 'desk';

export type DataProvenance = 'live_scheduled' | 'live_streaming' | 'awaiting_telemetry';
export type FreshnessStatus = 'fresh' | 'stale' | 'pending_first_publish';

export interface CuratedPublicationRecord {
  revision: number;
  published_at_ms: number;
  next_refresh_at_ms: number;
  cadence_seconds: number;
  trigger_source: string;
  observed_turns: number;
  observed_models: number;
  sealed_shards: number;
  newly_sealed_shards: number;
  shards_compacted: number;
  snapshot_sha256: string;
}

export interface Heav3nsSyncDiagnostics {
  last_sync_at_ms: number;
  sync_duration_ms: number;
  incremental_mode: boolean;
  receipt_files_scanned: number;
  files_unchanged_skipped: number;
  receipts_parsed: number;
  spool_events_ingested: number;
  skipped_placeholders: number;
  skipped_test_artifacts: number;
  accepted_last_sync: number;
  deduplicated_last_sync: number;
  glxb_shards_verified?: number;
  corrupt_shards_skipped?: number;
  canonical_dedup_coalesced?: number;
  cursor_checkpoint_persisted?: boolean;
}

export interface FleetTokenBreakdown {
  total_tokens: number;
  fresh_prompt_tokens: number;
  cached_prompt_tokens: number;
  completion_tokens: number;
  reasoning_tokens: number;
  cache_savings_ratio: number;
  input_output_ratio: number;
  exact_metering_rate: number;
  avg_tokens_per_turn: number;
  tokens_per_verified_ship: number | null;
}

export interface CuratedScheduleMetadata {
  schema: string;
  source_telemetry_schema: string;
  source_runtime: string;
  cadence_seconds: number;
  cron_expression: string;
  revision: number;
  published_at_ms: number | null;
  next_refresh_at_ms: number;
  freshness: FreshnessStatus;
  provenance: DataProvenance;
  observed_turns: number;
  observed_models: number;
  sealed_shards: number;
  hot_unsealed_turns: number;
  last_ingest_at_ms: number | null;
  trigger_source: string;
  snapshot_sha256: string | null;
  sync_diagnostics?: Heav3nsSyncDiagnostics | null;
}

export interface FleetPulseMetrics {
  total_turns: number;
  completed_turns: number;
  verified_ship_rate: number;
  median_turn_ms: number;
  p95_turn_ms: number;
  median_ttft_ms: number;
  kv_cache_hit_rate: number;
  kv_prefix_stability_rate: number;
  total_subprocesses_avoided: number;
  total_verified_lines_changed: number;
  sandboxed_command_rate: number;
  ci_gate_pass_rate: number | null;
  total_prompt_tokens?: number;
  total_cached_prompt_tokens?: number;
  total_completion_tokens?: number;
  total_reasoning_tokens?: number;
  exact_token_metering_rate?: number;
  avg_tokens_per_turn?: number;
}

export interface RankingsRouteCounts {
  tracked_models: number;
  efficiency_leaders: number;
  spend_traps: number;
  active_alerts: number;
  tracked_tools: number;
  publication_revisions: number;
}

export interface PedagogicalTakeHome {
  id: string;
  pillar: string;
  headline: string;
  evidence: string;
  rule: string;
}

export type TurnKindFilter =
  | 'all'
  | 'interactive'
  | 'autonomous'
  | 'inspect'
  | 'repair'
  | 'pod_swarm';

export interface ProviderShareEntry {
  provider: string;
  model_count: number;
  turns: number;
  verified_shipped_turns: number;
  total_tokens: number;
  verified_ship_share: number;
  raw_token_share: number;
  share_illusion_delta: number;
  weighted_velocity_score: number;
  verified_ship_rate: number;
  median_p50_ms: number;
  kv_cache_hit_rate: number;
  deployment_class: 'cloud_metered' | 'local_zero_cost' | 'subscription' | 'mixed' | string;
  display_name?: string;
  monogram?: string;
  color_hex?: string;
  tier?: string;
}

export interface DeploymentSplitMetrics {
  cloud_metered_turns: number;
  local_zero_cost_turns: number;
  subscription_turns: number;
  unknown_turns: number;
  cloud_metered_ship_share: number;
  local_zero_cost_ship_share: number;
  subscription_ship_share: number;
  cloud_metered_token_share: number;
  local_zero_cost_token_share: number;
  subscription_token_share: number;
}

export interface CategoryShareEntry {
  category: string;
  label: string;
  turns: number;
  share: number;
  verified_ship_rate: number;
  median_p50_ms: number;
  top_model: string | null;
}

export interface TrendingSpotlight {
  top_mover: ModelTrendSummary | null;
  fastest_verified_model: string | null;
  fastest_verified_p50_ms: number | null;
  best_local_model: string | null;
  best_local_ship_rate: number | null;
  biggest_inversion_model: string | null;
  biggest_inversion_delta: number;
}

export interface MarketShareSnapshot {
  providers: ProviderShareEntry[];
  deployment_split: DeploymentSplitMetrics;
  categories: CategoryShareEntry[];
  spotlight: TrendingSpotlight;
}

/** Schema 1: `meowacc.rankings.overview/v1` */
export interface CuratedOverviewResponse {
  schema: string;
  schedule: CuratedScheduleMetadata;
  entitlement: EntitlementInfo;
  fleet_pulse: FleetPulseMetrics;
  route_counts: RankingsRouteCounts;
  market_share: MarketShareSnapshot;
  podium: ModelRankingEntry[];
  champion_turn: TurnStorySnapshot | null;
  token_mill_turn: TurnStorySnapshot | null;
  take_homes: PedagogicalTakeHome[];
}

export interface AppliedModelFilters {
  sort_by: RankingLens;
  window: RankingWindow;
  provider: string | null;
  turn_kind: string | null;
  arch: string | null;
  confidence_tier: ConfidenceTier | null;
  min_turns: number;
  search: string | null;
}

/** Schema 2: `meowacc.rankings.models/v1` */
export interface CuratedModelsResponse {
  schema: string;
  schedule: CuratedScheduleMetadata;
  entitlement: EntitlementInfo;
  pillars: string[];
  applied_filters: AppliedModelFilters;
  available_providers: string[];
  available_arches: string[];
  total_unfiltered_models: number;
  market_share: MarketShareSnapshot;
  rankings: ModelRankingEntry[];
}

export interface FleetEconomicsSummary {
  total_turns: number;
  metered_turns: number;
  local_no_bill_turns: number;
  subscription_turns: number;
  unknown_billing_turns: number;
  total_metered_usd: number | null;
  estimated_failure_waste_usd: number | null;
  blended_verified_ship_rate: number;
  efficiency_leaders_count: number;
  premium_performers_count: number;
  local_value_count: number;
  spend_traps_count: number;
}

export interface RoutingPresetSpec {
  id: string;
  label: string;
  local_offload_pct: number;
  description: string;
}

/** Schema 3: `meowacc.rankings.economics/v1` */
export interface CuratedEconomicsResponse {
  schema: string;
  schedule: CuratedScheduleMetadata;
  tier: DataTier;
  bulk_export_allowed: boolean;
  fleet_economics: FleetEconomicsSummary;
  recommended_presets: RoutingPresetSpec[];
  models: ModelRunEconomics[];
}

export interface ToolRollupEntry {
  name: string;
  calls: number;
  successes: number;
  denied: number;
  truncated: number;
  success_rate: number;
  mean_duration_ms: number;
  max_duration_ms: number;
}

export interface TelemetryExecutionWaterfall {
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
}

export interface TelemetryDagMechanics {
  total_tools_run: number;
  total_parallel_tool_rounds: number;
  avg_max_parallel_tools: number;
  total_coalesced_reads: number;
  total_retries: number;
  tool_matrix: ToolRollupEntry[];
}

export interface PostureDistribution {
  ask: number;
  accept_edits: number;
  auto: number;
}

export interface TelemetryErgonomicsSnapshot {
  roundtrip_cache_hit_rate: number;
  total_subprocesses_avoided: number;
  total_stale_file_saves: number;
  approvals_requested: number;
  approvals_granted: number;
  approvals_denied: number;
  approval_grant_rate: number | null;
  total_lane_rejections: number;
  posture_breakdown: PostureDistribution;
}

export interface TelemetrySafetySnapshot {
  total_verified_files_changed: number;
  total_verified_lines_changed: number;
  sandboxed_command_rate: number;
  ci_gate_pass_rate: number | null;
  cas_rollback_rate: number;
}

/** Schema 4: `meowacc.rankings.telemetry/v1` */
export interface CuratedTelemetryResponse {
  schema: string;
  schedule: CuratedScheduleMetadata;
  tier: DataTier;
  execution: TelemetryExecutionWaterfall;
  dag: TelemetryDagMechanics;
  ergonomics: TelemetryErgonomicsSnapshot;
  safety: TelemetrySafetySnapshot;
  storage: StorageCodecTelemetry;
  token_breakdown?: FleetTokenBreakdown;
  sync_diagnostics?: Heav3nsSyncDiagnostics | null;
}

/** Schema 5: `meowacc.rankings.drift/v1` */
export interface CuratedDriftResponse {
  schema: string;
  schedule: CuratedScheduleMetadata;
  tier: DataTier;
  points: TrendPoint[];
  movers: ModelTrendSummary[];
  alerts: TrendAlert[];
  locked_alerts_count: number;
  locked_movers_count: number;
  publication_history: CuratedPublicationRecord[];
}

export interface WeightPersonaSpec {
  id: string;
  label: string;
  summary: string;
  ship_weight: number;
  cache_weight: number;
  speed_weight: number;
  parallel_weight: number;
  friction_weight: number;
  is_token_mill: boolean;
}

export interface PrivacyGuaranteeSpec {
  id: string;
  title: string;
  detail: string;
  enforcement_layer: string;
}

/** Schema 6: `meowacc.rankings.compare/v1` */
export interface CuratedCompareResponse {
  schema: string;
  schedule: CuratedScheduleMetadata;
  entitlement: EntitlementInfo;
  default_turns_per_day: number;
  personas: WeightPersonaSpec[];
  models: ModelRankingEntry[];
  privacy_guarantees: PrivacyGuaranteeSpec[];
}

export interface CuratedScheduleResponse {
  schema: string;
  schedule: CuratedScheduleMetadata;
  history: CuratedPublicationRecord[];
}

export interface CuratedDatasetModeInfo {
  mode: 'live' | 'awaiting' | 'lab-preview';
  label: string;
  detail: string;
}
