// [LAYER: UI]
/**
 * TypeScript contract mirroring `src/domain/telemetry/market.rs` (`meowacc.market/v1`).
 */

import type { CuratedScheduleMetadata } from './curatedTypes';
import type { RankingProviderTier } from './providers/types';
import type {
  BottleneckKind,
  ConfidenceTier,
  EfficiencyQuadrant,
  ScoreBreakdown,
  WorkdayProjection,
} from './types';
import { buildInitialSchedule } from './heav3nsShards';
import { rankingProviderFactory } from './factory';
import { rankingHarnessFactory } from './harnesses';

export interface MarketChartPoint {
  ts_ms: number;
  turns: number;
  verified_ships: number;
  ship_rate: number;
  velocity: number;
  verified_token_cap: number;
  raw_token_volume: number;
  kv_cache_hit_rate: number;
  p50_ms: number;
}

export interface CategoryTopAsset {
  slug: string;
  display_name: string;
  ticker: string;
  provider_monogram: string;
  provider_color: string;
  verified_token_cap: number;
}

export interface MarketCategorySummary {
  slug: string;
  name: string;
  tagline: string;
  kind: string;
  verified_token_cap: number;
  verified_cap_share_pct: number;
  raw_token_volume: number;
  turns: number;
  verified_ship_rate: number;
  avg_kv_cache_hit_rate: number;
  median_p50_ms: number;
  asset_count: number;
  live_providers_count: number;
  catalog_providers_count: number;
  top_assets: CategoryTopAsset[];
  sparkline_7d: number[];
  sparkline_tone: 'up' | 'down' | 'flat' | string;
}

export interface MarketVelocitySentiment {
  score: number;
  label:
    | 'Peak Velocity'
    | 'High Efficiency'
    | 'Balanced'
    | 'Cache Friction'
    | 'Token Thrashing'
    | string;
  tone: 'emerald' | 'lime' | 'amber' | 'coral' | 'crimson' | string;
  ship_component: number;
  cache_component: number;
  speed_component: number;
  hygiene_component: number;
}

export interface MarketSeasonIndex {
  score: number;
  label: string;
  local_share_pct: number;
  subscription_share_pct: number;
  cloud_metered_share_pct: number;
  local_outperforming_count: number;
  evaluated_models_count: number;
}

export interface MarketDominanceSlice {
  provider: string;
  display_name: string;
  monogram: string;
  color_hex: string;
  verified_share_pct: number;
  raw_token_share_pct: number;
  turns: number;
}

export interface MarketGlobalPulse {
  observed_models: number;
  observed_venues: number;
  observed_providers: number;
  factory_providers_count: number;
  registered_providers_count?: number;
  total_verified_token_cap: number;
  total_raw_token_volume: number;
  total_prompt_tokens?: number;
  total_cached_prompt_tokens?: number;
  total_completion_tokens?: number;
  total_reasoning_tokens?: number;
  total_turns: number;
  total_completed_turns: number;
  total_verified_shipped_turns?: number;
  total_verified_lines: number;
  blended_ship_rate_pct: number;
  blended_cache_hit_pct: number;
  exact_cache_hit_pct?: number | null;
  exact_token_metering_rate_pct?: number;
  exact_token_volume_pct?: number;
  last_event_at_ms?: number | null;
  observed_harnesses_count?: number;
  native_heav3ns_turns?: number;
  median_turn_ms: number;
  p95_turn_ms: number;
  total_metered_usd: number;
  estimated_waste_usd: number;
  top_dominance: MarketDominanceSlice[];
  cloud_ship_share_pct: number;
  subscription_ship_share_pct: number;
  local_ship_share_pct: number;
  sentiment: MarketVelocitySentiment;
  season_index?: MarketSeasonIndex | null;
  meow_composite_index?: number;
  global_sparkline: number[];
  global_sparkline_delta: number;
  chart_series?: MarketChartPoint[];
  efficiency_leaders_count: number;
  spend_traps_count: number;
}

export interface VenueArbitrageSummary {
  venue_count: number;
  cheapest_provider: string | null;
  cheapest_ship_cost_usd: number | null;
  fastest_provider: string | null;
  fastest_p50_ms: number;
  best_cache_provider: string | null;
  best_cache_hit_rate: number;
  cost_spread_pct: number | null;
  latency_spread_ratio: number | null;
}

export interface ModelVenueMarket {
  key: string;
  canonical_slug: string;
  provider: string;
  provider_display_name: string;
  provider_monogram: string;
  provider_color: string;
  provider_tier: RankingProviderTier;
  wire_protocol: string;
  model: string;
  display_name: string;
  ticker: string;
  model_role: string;
  context_window_tokens: number;
  is_local: boolean;

  rank_verified_cap: number;
  rank_raw_cap: number;
  cap_inversion_delta: number;

  zenith_velocity_score: number;
  verified_ship_rate: number;
  confidence_tier: ConfidenceTier;
  sample_confidence: number;
  turns: number;
  completed_turns: number;
  verified_shipped_turns?: number;

  verified_token_cap: number;
  verified_cap_share_pct: number;
  raw_token_volume: number;
  raw_cap_share_pct: number;

  fresh_prompt_tokens: number;
  cached_prompt_tokens: number;
  completion_tokens: number;
  reasoning_tokens: number;
  kv_cache_hit_rate: number;
  exact_kv_cache_hit_rate?: number | null;
  kv_prefix_stability_rate: number;
  exact_token_metering_rate: number;

  unit_ship_cost_usd: number | null;
  cost_per_run_usd: number | null;
  effective_cost_per_1m_tok_usd: number | null;
  failure_waste_tax_pct: number | null;
  metered_usd_total?: number;
  metered_waste_usd_total?: number;
  billing_mode: 'metered' | 'local_no_bill' | 'subscription' | 'unknown' | string;
  billing_badge: string;
  efficiency_quadrant: EfficiencyQuadrant;

  p50_ms: number;
  p95_ms: number;
  ttft_p50_ms: number;
  tokens_per_verified_line: number | null;
  verified_lines_changed: number;

  momentum_delta: number;
  latency_delta_pct: number | null;
  sparkline_7d: number[];
  sparkline_24h: number[];
  sparkline_tone: 'up' | 'down' | 'flat' | string;
  sparkline_source: string;
  chart_series?: MarketChartPoint[];

  score_breakdown: ScoreBreakdown;
  workday_40_turns: WorkdayProjection;
  archetype: string;
  dominant_bottleneck: BottleneckKind;
  take_home: string;
}

export interface CanonicalModelAsset {
  slug: string;
  canonical_model_id: string;
  display_name: string;
  ticker: string;
  model_role: string;
  context_window_tokens: number;

  primary_provider: string;
  primary_provider_display_name: string;
  primary_provider_monogram: string;
  primary_provider_color: string;
  primary_provider_tier: RankingProviderTier;
  is_local: boolean;

  rank_verified_cap: number;
  rank_raw_cap: number;
  cap_inversion_delta: number;
  venue_count: number;

  zenith_velocity_score: number;
  verified_ship_rate: number;
  confidence_tier: ConfidenceTier;
  sample_confidence: number;
  turns: number;
  completed_turns: number;
  verified_shipped_turns?: number;

  verified_token_cap: number;
  verified_cap_share_pct: number;
  raw_token_volume: number;
  raw_cap_share_pct: number;

  fresh_prompt_tokens: number;
  cached_prompt_tokens: number;
  completion_tokens: number;
  reasoning_tokens: number;
  kv_cache_hit_rate: number;
  exact_kv_cache_hit_rate?: number | null;
  kv_prefix_stability_rate: number;
  exact_token_metering_rate: number;

  best_unit_ship_cost_usd: number | null;
  effective_cost_per_1m_tok_usd: number | null;
  failure_waste_tax_pct: number | null;
  metered_usd_total?: number;
  metered_waste_usd_total?: number;
  billing_mode: string;
  billing_badge: string;
  efficiency_quadrant: EfficiencyQuadrant;

  p50_ms: number;
  p95_ms: number;
  ttft_p50_ms: number;
  tokens_per_verified_line: number | null;
  verified_lines_changed: number;

  momentum_delta: number;
  sparkline_7d: number[];
  sparkline_24h: number[];
  sparkline_tone: 'up' | 'down' | 'flat' | string;
  sparkline_source: string;
  chart_series?: MarketChartPoint[];
  first_seen_at_ms?: number | null;
  last_seen_at_ms?: number | null;

  score_breakdown: ScoreBreakdown;
  workday_40_turns: WorkdayProjection;
  archetype: string;
  dominant_bottleneck: BottleneckKind;
  take_home: string;

  arbitrage: VenueArbitrageSummary;
  venues: ModelVenueMarket[];
}

export interface ProviderExchangeEntry {
  id: string;
  display_name: string;
  monogram: string;
  color_hex: string;
  tier: RankingProviderTier;
  wire_protocol: string;
  billing_hint: string;
  is_local: boolean;
  observed_live: boolean;

  rank_exchange: number | null;
  exchange_score: number;
  verified_ship_rate: number;
  turns: number;
  completed_turns: number;
  verified_shipped_turns?: number;
  active_models_count: number;
  catalog_models_count: number;

  verified_token_cap: number;
  verified_ship_share_pct: number;
  raw_token_volume: number;
  raw_token_share_pct: number;
  share_illusion_delta_pct: number;

  avg_kv_cache_hit_rate: number;
  median_p50_ms: number;
  median_ttft_ms: number;
  metered_usd_total: number;
  metered_waste_usd_total?: number;
  failure_waste_tax_pct: number | null;

  sparkline_7d: number[];
  sparkline_tone: 'up' | 'down' | 'flat' | string;
  chart_series?: MarketChartPoint[];
  listed_models: ModelVenueMarket[];
  catalog_model_ids: string[];
}

export interface HarnessTopModel {
  slug: string;
  display_name: string;
  ticker: string;
  provider?: string;
  provider_display_name?: string;
  raw_token_volume: number;
  raw_token_share_pct?: number;
  turns: number;
}

export interface HarnessProviderShare {
  provider: string;
  provider_display_name: string;
  provider_monogram: string;
  provider_color: string;
  wire_protocol: string;
  turns: number;
  completed_turns: number;
  verified_ship_rate: number;
  raw_token_volume: number;
  raw_token_share_pct: number;
  verified_token_cap: number;
  avg_kv_cache_hit_rate: number;
  median_p50_ms: number;
  unique_models_count: number;
  attribution?: HarnessLatencyAttribution;
}

export interface HarnessContextBucketSummary {
  bucket: string;
  label: string;
  turns: number;
  measured_waterfall_turns: number;
  orchestration_p50_ms?: number | null;
  dispatch_p50_ms?: number | null;
  provider_wait_p50_ms?: number | null;
  provider_ttft_p50_ms?: number | null;
  e2e_p50_ms: number;
  kv_cache_hit_rate: number;
  qat_verified_ships_per_active_hour: number;
}

export interface HarnessLatencyAttribution {
  measured_waterfall_turns: number;
  partial_split_turns: number;
  e2e_only_turns: number;
  timing_coverage_pct: number;
  waterfall_residual_pct?: number | null;
  attribution_confidence: string;

  orchestration_p50_ms?: number | null;
  orchestration_p95_ms?: number | null;
  harness_control_p50_ms?: number | null;
  tool_exec_p50_ms?: number | null;
  cas_p50_ms?: number | null;
  orchestration_share_pct?: number | null;

  dispatch_p50_ms?: number | null;
  dispatch_p95_ms?: number | null;

  provider_wait_p50_ms?: number | null;
  provider_wait_p95_ms?: number | null;
  provider_per_round_p50_ms?: number | null;
  provider_ttft_p50_ms?: number | null;
  provider_stream_p50_ms?: number | null;
  provider_output_tps?: number | null;
  provider_wait_share_pct?: number | null;
  backoff_wait_share_pct?: number | null;
  avg_llm_rounds: number;

  e2e_p50_ms: number;
  e2e_p90_ms: number;
  e2e_p95_ms: number;
  e2e_p99_ms: number;
  active_p50_ms: number;
  active_p95_ms: number;
  tail_jitter_ratio: number;
  approval_wait_share_pct?: number | null;
  total_active_ms: number;

  turns_per_active_hour: number;
  tokens_per_active_sec: number;
  tools_per_active_min: number;

  qat_verified_ships_per_active_hour: number;
  qat_verified_lines_per_active_min: number;
  qat_vtok_per_active_sec: number;

  plumbing_score: number;
  matched_cohorts_count: number;
  plumbing_speedup_vs_fleet?: number | null;
  dispatch_speedup_vs_fleet?: number | null;
  qat_multiplier_vs_fleet?: number | null;

  context_buckets?: HarnessContextBucketSummary[];
}

export interface HarnessProviderModelPair {
  key: string;
  provider: string;
  provider_display_name: string;
  provider_monogram: string;
  provider_color: string;
  model_slug: string;
  model_display_name: string;
  model_ticker: string;
  turns: number;
  completed_turns: number;
  verified_ship_rate: number;
  raw_token_volume: number;
  raw_token_share_pct: number;
  verified_token_cap: number;
  avg_kv_cache_hit_rate: number;
  median_p50_ms: number;
  p95_ms?: number;
  tokens_per_turn?: number;
  velocity_score?: number;
  failure_waste_tax_pct?: number | null;
  metered_usd_total?: number;
  metered_turns?: number;
  cost_per_turn_usd?: number | null;
  billing_mode?: string;
  verified_lines_changed: number;
  attribution?: HarnessLatencyAttribution;
}

export interface MarketHarnessSummary {
  id: string;
  display_name: string;
  monogram: string;
  color_hex: string;
  category: string;
  category_slug: string;
  sync_transport: string;
  provider_strategy?: string;
  provider_strategy_label?: string;
  native_providers?: string[];
  supports_byok?: boolean;
  supports_local_models?: boolean;
  config_path: string;
  summary: string;
  observed_live: boolean;
  rank_harness: number | null;

  turns: number;
  completed_turns: number;
  verified_ship_rate: number;
  verified_token_cap: number;
  verified_cap_share_pct: number;
  raw_token_volume: number;
  raw_token_share_pct: number;
  fresh_prompt_tokens: number;
  cached_prompt_tokens: number;
  completion_tokens: number;
  reasoning_tokens: number;

  avg_kv_cache_hit_rate: number;
  median_p50_ms: number;
  p95_ms: number;
  verified_lines_changed: number;
  tokens_per_turn: number;
  velocity_score: number;
  failure_waste_tax_pct: number | null;
  metered_usd_total: number;
  metered_turns?: number;
  local_turns?: number;
  subscription_turns?: number;
  cost_per_turn_usd?: number | null;
  billing_mode?: string;
  telemetry_channels?: string[];

  unique_models_count: number;
  unique_providers_count: number;
  top_models: HarnessTopModel[];
  top_providers: string[];
  provider_breakdown?: HarnessProviderShare[];
  provider_model_matrix?: HarnessProviderModelPair[];
  chart_series?: MarketChartPoint[];
  observed_versions?: string[];
  classification_sources?: string[];
  auto_classified_pct?: number;
  first_seen_at_ms?: number | null;
  last_seen_at_ms?: number | null;
  attribution?: HarnessLatencyAttribution;
}

export interface HarnessTrendTelemetrySources {
  total_turns: number;
  native_glxb_turns: number;
  mcp_turns: number;
  http_ingest_turns: number;
  observed_harnesses: number;
  observed_pairs: number;
  metered_harnesses: number;
  local_free_harnesses: number;
}

export interface HarnessTrendSummary {
  slug: string;
  default_y: string;
  default_x: string;
  x_better: string;
  y_better: string;
  default_x_scale: string;
  plotted_harnesses: number;
  plotted_pairs: number;
  pareto_frontier_harness_ids: string[];
  pareto_frontier_pair_keys: string[];
}

export interface MarketHarnessTrendsResponse {
  schema: string;
  window: string;
  schedule: CuratedScheduleMetadata;
  active_trend: string | null;
  telemetry_sources: HarnessTrendTelemetrySources;
  trends: HarnessTrendSummary[];
  harnesses: MarketHarnessSummary[];
}

export interface MarketSnapshotResponse {
  schema: string;
  window: string;
  schedule: CuratedScheduleMetadata;
  global: MarketGlobalPulse;
  assets: CanonicalModelAsset[];
  venues: ModelVenueMarket[];
  exchanges: ProviderExchangeEntry[];
  categories?: MarketCategorySummary[];
  harnesses?: MarketHarnessSummary[];
}

export function canonicalModelSlugClient(rawModel: string): string {
  const trimmed = rawModel.trim();
  const tail = trimmed.includes('/') ? trimmed.split('/').pop() ?? trimmed : trimmed;
  let s = tail.toLowerCase();
  for (const prefix of [
    'us.anthropic.',
    'eu.anthropic.',
    'apac.anthropic.',
    'global.anthropic.',
    'us.amazon.',
    'eu.amazon.',
    'us.meta.',
    'eu.meta.',
    'us.deepseek.',
    'anthropic.',
    'amazon.',
    'meta.',
  ]) {
    if (s.startsWith(prefix)) {
      s = s.slice(prefix.length);
      break;
    }
  }
  s = s.replace(/-v[123]:0$/, '').replace(/:0$/, '');
  s = s.replace(/@\d{6,}$/, '');
  if (s.includes(':')) {
    const idx = s.lastIndexOf(':');
    const head = s.slice(0, idx);
    const tag = s.slice(idx + 1);
    if (['free', 'nitro', 'floor', 'thinking', 'extended', 'exacto', 'latest', 'beta'].includes(tag)) {
      s = head;
    } else if (head) {
      const sz = tag.split('-')[0];
      s = sz && !sz.startsWith('q') && sz !== 'fp16' && sz !== 'fp8' ? `${head}-${sz}` : head;
    }
  }
  s = s
    .replace(/\(codex\)/g, '')
    .replace(/ codex$/g, '')
    .replace(/[-_]codex$/g, '')
    .replace(/-(19|20)\d{6}$/, '')
    .replace(/-(19|20)\d{2}-\d{2}-\d{2}$/, '')
    .trim();
  const slug = s
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '');
  return slug || 'unknown-model';
}

export function buildEmptyMarketSnapshot(): MarketSnapshotResponse {
  const guides = rankingProviderFactory.catalogGuides();
  const harnessGuides = rankingHarnessFactory.catalogGuides();
  return {
    schema: 'meowacc.market/v1',
    window: 'all',
    schedule: buildInitialSchedule(),
    global: {
      observed_models: 0,
      observed_venues: 0,
      observed_providers: 0,
      factory_providers_count: guides.length,
      registered_providers_count: guides.length,
      total_verified_token_cap: 0,
      total_raw_token_volume: 0,
      total_prompt_tokens: 0,
      total_cached_prompt_tokens: 0,
      total_completion_tokens: 0,
      total_reasoning_tokens: 0,
      total_turns: 0,
      total_completed_turns: 0,
      total_verified_shipped_turns: 0,
      total_verified_lines: 0,
      blended_ship_rate_pct: 0,
      blended_cache_hit_pct: 0,
      exact_cache_hit_pct: null,
      exact_token_metering_rate_pct: 0,
      exact_token_volume_pct: 0,
      last_event_at_ms: null,
      observed_harnesses_count: 0,
      native_heav3ns_turns: 0,
      median_turn_ms: 0,
      p95_turn_ms: 0,
      total_metered_usd: 0,
      estimated_waste_usd: 0,
      top_dominance: [],
      cloud_ship_share_pct: 0,
      subscription_ship_share_pct: 0,
      local_ship_share_pct: 0,
      sentiment: {
        score: 50,
        label: 'Balanced',
        tone: 'amber',
        ship_component: 22,
        cache_component: 12,
        speed_component: 8,
        hygiene_component: 8,
      },
      season_index: null,
      meow_composite_index: 0,
      global_sparkline: [50, 50],
      global_sparkline_delta: 0,
      chart_series: [],
      efficiency_leaders_count: 0,
      spend_traps_count: 0,
    },
    assets: [],
    venues: [],
    categories: [],
    harnesses: harnessGuides.map((h) => ({
      id: h.id,
      display_name: h.displayName,
      monogram: h.monogram,
      color_hex: h.colorHex,
      category: h.category,
      category_slug: h.categorySlug,
      sync_transport: h.syncTransport,
      provider_strategy: h.providerStrategy,
      provider_strategy_label: h.providerStrategyLabel,
      native_providers: h.nativeProviders,
      supports_byok: h.supportsByok,
      supports_local_models: h.supportsLocalModels,
      config_path: h.configPath,
      summary: h.summary,
      observed_live: false,
      rank_harness: null,
      turns: 0,
      completed_turns: 0,
      verified_ship_rate: 0,
      verified_token_cap: 0,
      verified_cap_share_pct: 0,
      raw_token_volume: 0,
      raw_token_share_pct: 0,
      fresh_prompt_tokens: 0,
      cached_prompt_tokens: 0,
      completion_tokens: 0,
      reasoning_tokens: 0,
      avg_kv_cache_hit_rate: 0,
      median_p50_ms: 0,
      p95_ms: 0,
      verified_lines_changed: 0,
      tokens_per_turn: 0,
      velocity_score: 0,
      failure_waste_tax_pct: null,
      metered_usd_total: 0,
      unique_models_count: 0,
      unique_providers_count: 0,
      top_models: [],
      top_providers: [],
      provider_breakdown: [],
      provider_model_matrix: [],
      chart_series: [],
      first_seen_at_ms: null,
      last_seen_at_ms: null,
    })),
    exchanges: guides.map((g) => ({
      id: g.id,
      display_name: g.displayName,
      monogram: g.monogram,
      color_hex: g.accent.colorHex,
      tier: g.tier,
      wire_protocol: g.wireProtocol,
      billing_hint: g.billingHint,
      is_local: g.isLocal,
      observed_live: false,
      rank_exchange: null,
      exchange_score: 0,
      verified_ship_rate: 0,
      turns: 0,
      completed_turns: 0,
      active_models_count: 0,
      catalog_models_count: g.models.length,
      verified_token_cap: 0,
      verified_ship_share_pct: 0,
      raw_token_volume: 0,
      raw_token_share_pct: 0,
      share_illusion_delta_pct: 0,
      avg_kv_cache_hit_rate: 0,
      median_p50_ms: 0,
      median_ttft_ms: 0,
      metered_usd_total: 0,
      failure_waste_tax_pct: null,
      sparkline_7d: [],
      sparkline_tone: 'flat',
      chart_series: [],
      listed_models: [],
      catalog_model_ids: g.models.map((m) => m.id),
    })),
  };
}
