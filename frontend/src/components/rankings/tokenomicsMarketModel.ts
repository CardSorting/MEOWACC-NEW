// [LAYER: UI]
/**
 * Shared row model, adapters, and table column configuration for `TokenomicsMarketClient`
 * and its split overview/table subcomponents.
 */

import type { CanonicalModelAsset, ModelVenueMarket } from '../../rankings/marketTypes';
import {
  DEFAULT_VISIBLE_COLUMNS,
  type MarketColumnKey,
  type ValuationMode,
} from '../../rankings/tokenomics';
import type { RankingWindow } from '../../rankings/types';

const UTC_MONTHS = [
  'Jan',
  'Feb',
  'Mar',
  'Apr',
  'May',
  'Jun',
  'Jul',
  'Aug',
  'Sep',
  'Oct',
  'Nov',
  'Dec',
];

export const COLUMNS_STORAGE_KEY = 'meowacc.rankings.cmcColumns.v1';

export const WINDOW_TABS: Array<{ id: RankingWindow; label: string }> = [
  { id: '24h', label: '24h' },
  { id: '7d', label: '7d' },
  { id: '30d', label: '30d' },
  { id: 'all', label: 'All' },
];

export const COLUMN_LABELS: Array<{ key: MarketColumnKey; label: string }> = [
  { key: 'velocity', label: 'Velocity / Unit Cost' },
  { key: 'ship_rate', label: 'Verified Ship %' },
  { key: 'momentum', label: 'Momentum %' },
  { key: 'verified_cap', label: 'Tokenomics Cap' },
  { key: 'volume', label: 'Volume (Tokens)' },
  { key: 'cache_supply', label: 'KV-Cache Supply' },
  { key: 'latency', label: 'Latency (p50 / TTFT)' },
  { key: 'sparkline', label: 'Last 7d Trajectory' },
];

export type MoversTab = 'trending' | 'fastest' | 'inversions';
export type TableGranularity = 'assets' | 'venues';

export interface WatchlistPortfolioSummary {
  count: number;
  turns: number;
  totalCap: number;
  blendedShip: number;
  weightedP50: number;
  compareHref: string;
}

export interface UnifiedMarketRow {
  rowKey: string;
  watchId: string;
  slug: string;
  providerId: string;
  providerDisplayName: string;
  providerMonogram: string;
  providerColor: string;
  providerTier: string;
  displayName: string;
  ticker: string;
  modelRole: string;
  isLocal: boolean;
  venueCount: number;
  rankVerifiedCap: number;
  rankRawCap: number;
  rankActive: number;
  capInversionDelta: number;
  zenithScore: number;
  verifiedShipRatePct: number;
  momentumDelta: number;
  verifiedTokenCap: number;
  verifiedCapSharePct: number;
  rawTokenVolume: number;
  rawCapSharePct: number;
  turns: number;
  completedTurns: number;
  freshPromptTokens: number;
  cachedPromptTokens: number;
  completionTokens: number;
  reasoningTokens: number;
  cacheSupplyReusePct: number;
  cachePrefixStabilityPct: number;
  exactMeteringRate: number;
  unitShipCostUsd: number | null;
  failureWasteTaxPct: number | null;
  billingMode: string;
  billingBadge: string;
  efficiencyQuadrant: string;
  p50Ms: number;
  ttftP50Ms: number;
  tokensPerVerifiedLine: number | null;
  sparkline: number[];
  sparklineTone: 'up' | 'down' | 'flat';
  sparklineSource: string;
  scoreBreakdown: CanonicalModelAsset['score_breakdown'];
  workday40: CanonicalModelAsset['workday_40_turns'];
  takeHome: string;
  canonicalAsset?: CanonicalModelAsset;
  venues?: ModelVenueMarket[];
}

export function formatTelemetryUtcStamp(ms: number | null | undefined): string | null {
  if (typeof ms !== 'number' || !Number.isFinite(ms) || ms <= 0) return null;
  const d = new Date(ms);
  if (Number.isNaN(d.getTime())) return null;
  const mon = UTC_MONTHS[d.getUTCMonth()] ?? 'UTC';
  const day = String(d.getUTCDate()).padStart(2, '0');
  const hh = String(d.getUTCHours()).padStart(2, '0');
  const mm = String(d.getUTCMinutes()).padStart(2, '0');
  return `${mon} ${day}, ${hh}:${mm} UTC`;
}

export function readStoredColumns(): Record<MarketColumnKey, boolean> {
  if (typeof window === 'undefined') return { ...DEFAULT_VISIBLE_COLUMNS };
  try {
    const raw = window.localStorage.getItem(COLUMNS_STORAGE_KEY);
    if (!raw) return { ...DEFAULT_VISIBLE_COLUMNS };
    const parsed = JSON.parse(raw) as Partial<Record<MarketColumnKey, boolean>>;
    return { ...DEFAULT_VISIBLE_COLUMNS, ...parsed };
  } catch {
    return { ...DEFAULT_VISIBLE_COLUMNS };
  }
}

function normalizeTone(raw: string): 'up' | 'down' | 'flat' {
  if (raw === 'up' || raw === 'down') return raw;
  return 'flat';
}

export function assetToRow(asset: CanonicalModelAsset, mode: ValuationMode): UnifiedMarketRow {
  return {
    rowKey: `asset:${asset.slug}`,
    watchId: asset.venues[0]?.model ?? asset.slug,
    slug: asset.slug,
    providerId: asset.primary_provider,
    providerDisplayName:
      asset.venue_count > 1
        ? `${asset.venue_count} venues · ${asset.primary_provider_display_name}`
        : asset.primary_provider_display_name,
    providerMonogram: asset.primary_provider_monogram,
    providerColor: asset.primary_provider_color,
    providerTier: asset.primary_provider_tier,
    displayName: asset.display_name,
    ticker: asset.ticker,
    modelRole: asset.model_role,
    isLocal: asset.is_local,
    venueCount: asset.venue_count,
    rankVerifiedCap: asset.rank_verified_cap,
    rankRawCap: asset.rank_raw_cap,
    rankActive: mode === 'verified_cap' ? asset.rank_verified_cap : asset.rank_raw_cap,
    capInversionDelta: asset.cap_inversion_delta,
    zenithScore: asset.zenith_velocity_score,
    verifiedShipRatePct: asset.verified_ship_rate * 100,
    momentumDelta: asset.momentum_delta,
    verifiedTokenCap: asset.verified_token_cap,
    verifiedCapSharePct: asset.verified_cap_share_pct,
    rawTokenVolume: asset.raw_token_volume,
    rawCapSharePct: asset.raw_cap_share_pct,
    turns: asset.turns,
    completedTurns: asset.completed_turns,
    freshPromptTokens: asset.fresh_prompt_tokens,
    cachedPromptTokens: asset.cached_prompt_tokens,
    completionTokens: asset.completion_tokens,
    reasoningTokens: asset.reasoning_tokens,
    cacheSupplyReusePct: asset.kv_cache_hit_rate * 100,
    cachePrefixStabilityPct: asset.kv_prefix_stability_rate * 100,
    exactMeteringRate: asset.exact_token_metering_rate,
    unitShipCostUsd: asset.best_unit_ship_cost_usd,
    failureWasteTaxPct: asset.failure_waste_tax_pct,
    billingMode: asset.billing_mode,
    billingBadge: asset.billing_badge,
    efficiencyQuadrant: asset.efficiency_quadrant,
    p50Ms: asset.p50_ms,
    ttftP50Ms: asset.ttft_p50_ms,
    tokensPerVerifiedLine: asset.tokens_per_verified_line,
    sparkline: asset.sparkline_7d,
    sparklineTone: normalizeTone(asset.sparkline_tone),
    sparklineSource: asset.sparkline_source,
    scoreBreakdown: asset.score_breakdown,
    workday40: asset.workday_40_turns,
    takeHome: asset.take_home,
    canonicalAsset: asset,
    venues: asset.venues,
  };
}

export function venueToRow(venue: ModelVenueMarket, mode: ValuationMode): UnifiedMarketRow {
  return {
    rowKey: `venue:${venue.key}`,
    watchId: venue.model,
    slug: venue.canonical_slug,
    providerId: venue.provider,
    providerDisplayName: venue.provider_display_name,
    providerMonogram: venue.provider_monogram,
    providerColor: venue.provider_color,
    providerTier: venue.provider_tier,
    displayName: venue.display_name,
    ticker: venue.ticker,
    modelRole: venue.model_role,
    isLocal: venue.is_local,
    venueCount: 1,
    rankVerifiedCap: venue.rank_verified_cap,
    rankRawCap: venue.rank_raw_cap,
    rankActive: mode === 'verified_cap' ? venue.rank_verified_cap : venue.rank_raw_cap,
    capInversionDelta: venue.cap_inversion_delta,
    zenithScore: venue.zenith_velocity_score,
    verifiedShipRatePct: venue.verified_ship_rate * 100,
    momentumDelta: venue.momentum_delta,
    verifiedTokenCap: venue.verified_token_cap,
    verifiedCapSharePct: venue.verified_cap_share_pct,
    rawTokenVolume: venue.raw_token_volume,
    rawCapSharePct: venue.raw_cap_share_pct,
    turns: venue.turns,
    completedTurns: venue.completed_turns,
    freshPromptTokens: venue.fresh_prompt_tokens,
    cachedPromptTokens: venue.cached_prompt_tokens,
    completionTokens: venue.completion_tokens,
    reasoningTokens: venue.reasoning_tokens,
    cacheSupplyReusePct: venue.kv_cache_hit_rate * 100,
    cachePrefixStabilityPct: venue.kv_prefix_stability_rate * 100,
    exactMeteringRate: venue.exact_token_metering_rate,
    unitShipCostUsd: venue.unit_ship_cost_usd,
    failureWasteTaxPct: venue.failure_waste_tax_pct,
    billingMode: venue.billing_mode,
    billingBadge: venue.billing_badge,
    efficiencyQuadrant: venue.efficiency_quadrant,
    p50Ms: venue.p50_ms,
    ttftP50Ms: venue.ttft_p50_ms,
    tokensPerVerifiedLine: venue.tokens_per_verified_line,
    sparkline: venue.sparkline_7d,
    sparklineTone: normalizeTone(venue.sparkline_tone),
    sparklineSource: venue.sparkline_source,
    scoreBreakdown: venue.score_breakdown,
    workday40: venue.workday_40_turns,
    takeHome: venue.take_home,
    venues: [venue],
  };
}
