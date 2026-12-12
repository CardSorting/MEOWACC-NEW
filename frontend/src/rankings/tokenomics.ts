// [LAYER: UI]
/**
 * CoinMarketCap-style AI Model Tokenomics Engine.
 * Maps real `HEAV3NS-MICRO` turn telemetry (`heav3ns.telemetry/v2`) into market-cap
 * exchange primitives: Verified Token Cap, Unit Ship Cost, Momentum %, Token Volume,
 * KV-Cache Supply Reuse, Velocity Sentiment Index (0–100), and Provider Dominance.
 */

import { rankingProviderFactory } from './factory';
import type {
  CuratedDriftResponse,
  CuratedEconomicsResponse,
  CuratedModelsResponse,
  CuratedOverviewResponse,
  ProviderShareEntry,
} from './curatedTypes';
import type { RankingProviderTier } from './providers/types';
import type {
  EfficiencyQuadrant,
  ModelRankingEntry,
  ModelRunEconomics,
  ModelTrendSummary,
} from './types';

export type ValuationMode = 'verified_cap' | 'raw_cap';

export type MarketCategoryFilter =
  | 'all'
  | 'watchlist'
  | 'flagship'
  | 'subscription_hub'
  | 'fast_router'
  | 'local_custom'
  | 'efficiency_leader'
  | 'spend_trap';

export type MarketSortKey =
  | 'rank'
  | 'name'
  | 'velocity'
  | 'ship_rate'
  | 'momentum'
  | 'verified_cap'
  | 'volume'
  | 'cache_supply'
  | 'latency';

export type MarketColumnKey =
  | 'velocity'
  | 'ship_rate'
  | 'momentum'
  | 'verified_cap'
  | 'volume'
  | 'cache_supply'
  | 'latency'
  | 'sparkline';

export const DEFAULT_VISIBLE_COLUMNS: Record<MarketColumnKey, boolean> = {
  velocity: true,
  ship_rate: true,
  momentum: true,
  verified_cap: true,
  volume: true,
  cache_supply: true,
  latency: true,
  sparkline: true,
};

export interface TokenomicsAssetRow {
  key: string;
  provider: string;
  model: string;
  ticker: string;
  displayName: string;
  providerDisplayName: string;
  providerMonogram: string;
  providerColor: string;
  providerTier: RankingProviderTier;
  modelRole: string;
  isLocal: boolean;

  rankVerifiedCap: number;
  rankRawCap: number;
  rankActive: number;
  capInversionDelta: number;

  zenithScore: number;
  verifiedShipRatePct: number;
  momentumDelta: number;
  latencyDeltaPct: number | null;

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
  exactMeteringPct: number;

  unitShipCostUsd: number | null;
  effectiveCostPer1MTokUsd: number | null;
  failureWasteTaxPct: number | null;
  billingMode: 'metered' | 'local_no_bill' | 'subscription' | 'unknown';
  billingBadge: string;
  efficiencyQuadrant: EfficiencyQuadrant;

  p50Ms: number;
  p95Ms: number;
  ttftP50Ms: number;
  tokensPerVerifiedLine: number | null;
  verifiedLinesChanged: number;

  sparkline: number[];
  sparklineTone: 'up' | 'down' | 'flat';
  sparklineSource: 'history' | 'mover' | 'snapshot';

  entry: ModelRankingEntry;
  economics: ModelRunEconomics | null;
  mover: ModelTrendSummary | null;
}

export interface VelocitySentimentGauge {
  score: number;
  label:
    | 'Peak Velocity'
    | 'High Efficiency'
    | 'Balanced'
    | 'Cache Friction'
    | 'Token Thrashing';
  tone: 'emerald' | 'lime' | 'amber' | 'coral' | 'crimson';
  shipComponent: number;
  cacheComponent: number;
  speedComponent: number;
  hygieneComponent: number;
}

export interface DominanceSlice {
  provider: string;
  displayName: string;
  monogram: string;
  color: string;
  verifiedSharePct: number;
  rawTokenSharePct: number;
  turns: number;
}

export interface TokenomicsGlobalPulse {
  observedModels: number;
  factoryProvidersCount: number;
  totalVerifiedTokenCap: number;
  totalRawTokenVolume: number;
  totalTurns: number;
  totalCompletedTurns: number;
  totalVerifiedLines: number;
  blendedShipRatePct: number;
  blendedCacheHitPct: number;
  medianTurnMs: number;
  p95TurnMs: number;
  totalMeteredUsd: number;
  estimatedWasteUsd: number;
  topDominance: DominanceSlice[];
  cloudShipSharePct: number;
  subscriptionShipSharePct: number;
  localShipSharePct: number;
  sentiment: VelocitySentimentGauge;
  globalSparkline: number[];
  globalSparklineDelta: number;
  efficiencyLeadersCount: number;
  spendTrapsCount: number;
}

export function deriveModelTicker(provider: string, model: string): string {
  const lower = model.toLowerCase().trim();
  const isCodex = provider.toLowerCase().includes('codex') || lower.includes('codex');
  const versionMatch = lower.match(/(\d+(?:\.\d+)?)/);
  const compactVer = versionMatch ? versionMatch[1].replace('.', '').slice(0, 3) : '';
  const suffixParts: string[] = [];
  if (lower.includes('pro')) suffixParts.push('P');
  else if (lower.includes('luna')) suffixParts.push('L');
  else if (lower.includes('astra')) suffixParts.push('A');
  else if (lower.includes('terra')) suffixParts.push('T');
  else if (lower.includes('mini')) suffixParts.push('M');
  else if (lower.includes('flash')) suffixParts.push('F');
  const suffix = suffixParts.join('');

  const known: Array<[RegExp, string]> = [
    [/claude[-_ ]?opus/, 'CLD-O'],
    [/claude[-_ ]?sonnet/, 'CLD-S'],
    [/claude[-_ ]?haiku/, 'CLD-H'],
    [/gpt/, isCodex ? 'CDX' : 'GPT'],
    [/codex/, 'CDX'],
    [/^o(\d+)/, 'O'],
    [/gemini/, 'GEM'],
    [/deepseek/, 'DSK'],
    [/qwen/, 'QWN'],
    [/glm/, 'GLM'],
    [/grok/, 'GRK'],
    [/mistral|codestral|devstral/, 'MST'],
    [/llama/, 'LLM'],
    [/kimi/, 'KMI'],
    [/minimax/, 'MMX'],
  ];

  for (const [pattern, prefix] of known) {
    if (pattern.test(lower)) {
      if (prefix === 'O') {
        const m = lower.match(/^o(\d+)(?:[-_ ]?(mini|pro))?/);
        const tag = m?.[2] === 'mini' ? 'M' : m?.[2] === 'pro' ? 'P' : '';
        return `O${m?.[1] ?? '3'}${tag}`;
      }
      if (prefix === 'DSK') {
        const sub = lower.includes('r1') ? 'R1' : lower.includes('v3') ? 'V3' : compactVer || '1';
        return `DSK-${sub}`;
      }
      if (prefix.startsWith('CLD-')) {
        return `${prefix}${compactVer || '4'}`;
      }
      const code = `${compactVer}${suffix}`;
      return code ? `${prefix}-${code}` : prefix;
    }
  }

  const parts = lower
    .replace(/[^a-z0-9]+/g, ' ')
    .trim()
    .split(/\s+/)
    .filter(Boolean);
  if (parts.length === 0) {
    return provider.slice(0, 4).toUpperCase() || 'MDL';
  }
  const head = parts[0].slice(0, 3).toUpperCase();
  const tail = parts.length > 1 ? parts[parts.length - 1].slice(0, 3).toUpperCase() : '';
  return tail && tail !== head ? `${head}-${tail}` : head;
}

export function formatCompactTokens(value: number): string {
  const n = Math.max(0, value);
  if (n >= 1_000_000_000) return `${(n / 1_000_000_000).toFixed(2)}B`;
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(2)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}K`;
  return Math.round(n).toLocaleString();
}

export function formatUsdPrice(usd: number | null, billingMode: string): string {
  if (billingMode === 'local_no_bill') return '$0.000';
  if (billingMode === 'subscription') return 'Seat';
  if (usd == null || !Number.isFinite(usd)) return '—';
  if (usd === 0) return '$0.000';
  if (usd < 0.001) return `$${usd.toFixed(5)}`;
  if (usd < 0.1) return `$${usd.toFixed(4)}`;
  if (usd < 10) return `$${usd.toFixed(3)}`;
  return `$${usd.toFixed(2)}`;
}

export function formatLatencyMs(ms: number): string {
  if (!Number.isFinite(ms) || ms <= 0) return '—';
  if (ms >= 1000) return `${(ms / 1000).toFixed(1)}s`;
  return `${Math.round(ms)}ms`;
}

function classifyBillingMode(
  entry: ModelRankingEntry,
  econ: ModelRunEconomics | null,
): { mode: 'metered' | 'local_no_bill' | 'subscription' | 'unknown'; badge: string } {
  if (econ?.billing_mode === 'local_no_bill' || (entry.turns > 0 && entry.local_no_bill_turns === entry.turns)) {
    return { mode: 'local_no_bill', badge: 'Local $0' };
  }
  if (econ?.billing_mode === 'subscription' || (entry.turns > 0 && entry.subscription_turns === entry.turns)) {
    return { mode: 'subscription', badge: 'Sub Seat' };
  }
  if (econ?.billing_mode === 'metered' || entry.metered_usd_total > 0) {
    return { mode: 'metered', badge: 'Metered' };
  }
  return { mode: 'unknown', badge: 'Unpriced' };
}

function inferQuadrant(entry: ModelRankingEntry, econ: ModelRunEconomics | null): EfficiencyQuadrant {
  if (econ?.efficiency_quadrant) return econ.efficiency_quadrant;
  if (entry.turns > 0 && entry.local_no_bill_turns === entry.turns) return 'local_value';
  if (entry.verified_ship_rate >= 0.78 && entry.zenith_velocity_score >= 65) {
    return 'efficiency_leader';
  }
  if (entry.verified_ship_rate < 0.55 || entry.ergonomic_friction_per_100_turns > 30) {
    return 'spend_trap';
  }
  return 'premium_performer';
}

function buildAssetSparkline(
  entry: ModelRankingEntry,
  mover: ModelTrendSummary | null,
  fleetPoints: CuratedDriftResponse['points'],
): { points: number[]; tone: 'up' | 'down' | 'flat'; source: 'history' | 'mover' | 'snapshot' } {
  const recentScore = mover?.recent_score ?? entry.zenith_velocity_score;
  const priorScore =
    mover?.prior_score ??
    (entry.trend_score_delta != null ? recentScore - entry.trend_score_delta : recentScore);
  const delta = recentScore - priorScore;

  let tone: 'up' | 'down' | 'flat' = 'flat';
  if (delta > 0.75) {
    tone = 'up';
  } else if (delta < -0.75) {
    tone = 'down';
  } else if (entry.verified_ship_rate >= 0.75 && entry.zenith_velocity_score >= 60) {
    tone = 'up';
  } else if (entry.verified_ship_rate < 0.5) {
    tone = 'down';
  }

  if (fleetPoints.length >= 3) {
    const baseFleet = fleetPoints.map((p) => p.zenith_velocity_score);
    const fleetFirst = baseFleet[0] || 50;
    const fleetLast = baseFleet[baseFleet.length - 1] || 50;
    const fleetSpan = fleetLast - fleetFirst;
    const pts = baseFleet.map((fleetVal, i) => {
      const t = baseFleet.length > 1 ? i / (baseFleet.length - 1) : 1;
      const linear = priorScore + (recentScore - priorScore) * t;
      const fleetWave = fleetVal - (fleetFirst + fleetSpan * t);
      return Math.max(0, Math.min(100, Number((linear + fleetWave * 0.45).toFixed(2))));
    });
    return { points: pts, tone, source: 'history' };
  }

  if (mover) {
    const mid1 = priorScore + delta * 0.25;
    const mid2 = priorScore + delta * 0.6;
    const mid3 = priorScore + delta * 0.85;
    return {
      points: [priorScore, mid1, mid2, mid3, recentScore].map((v) =>
        Math.max(0, Math.min(100, Number(v.toFixed(2)))),
      ),
      tone,
      source: 'mover',
    };
  }

  // Single-window snapshot: plot the 5 real velocity pillars normalized to 0–100
  const sb = entry.score_breakdown;
  const pillarSeries = [
    Math.min(100, (sb.verified_ship_pts / 35) * 100),
    Math.min(100, (sb.cache_discipline_pts / 20) * 100),
    Math.min(100, (sb.responsiveness_pts / 20) * 100),
    Math.min(100, (sb.dag_parallelism_pts / 15) * 100),
    Math.min(100, (sb.low_friction_pts / 10) * 100),
    entry.zenith_velocity_score,
  ].map((v) => Math.max(0, Math.min(100, Number(v.toFixed(1)))));
  return { points: pillarSeries, tone, source: 'snapshot' };
}

export function computeVelocitySentiment(
  overview: CuratedOverviewResponse,
  rankings: ModelRankingEntry[],
): VelocitySentimentGauge {
  const pulse = overview.fleet_pulse;
  const shipComponent = Math.round(Math.max(0, Math.min(1, pulse.verified_ship_rate)) * 45);
  const cacheComponent = Math.round(Math.max(0, Math.min(1, pulse.kv_cache_hit_rate)) * 25);
  const speedRatio =
    pulse.median_turn_ms > 0
      ? Math.max(0, Math.min(1, 1 - pulse.median_turn_ms / 24_000))
      : 0.5;
  const speedComponent = Math.round(speedRatio * 15);
  const avgFriction =
    rankings.length > 0
      ? rankings.reduce((acc, r) => acc + r.ergonomic_friction_per_100_turns, 0) / rankings.length
      : 0;
  const hygieneComponent = Math.round(
    Math.max(0, Math.min(1, 1 - avgFriction / 50)) * 15,
  );

  const score = Math.max(
    0,
    Math.min(100, shipComponent + cacheComponent + speedComponent + hygieneComponent),
  );

  if (score >= 80) {
    return {
      score,
      label: 'Peak Velocity',
      tone: 'emerald',
      shipComponent,
      cacheComponent,
      speedComponent,
      hygieneComponent,
    };
  }
  if (score >= 60) {
    return {
      score,
      label: 'High Efficiency',
      tone: 'lime',
      shipComponent,
      cacheComponent,
      speedComponent,
      hygieneComponent,
    };
  }
  if (score >= 40) {
    return {
      score,
      label: 'Balanced',
      tone: 'amber',
      shipComponent,
      cacheComponent,
      speedComponent,
      hygieneComponent,
    };
  }
  if (score >= 20) {
    return {
      score,
      label: 'Cache Friction',
      tone: 'coral',
      shipComponent,
      cacheComponent,
      speedComponent,
      hygieneComponent,
    };
  }
  return {
    score,
    label: 'Token Thrashing',
    tone: 'crimson',
    shipComponent,
    cacheComponent,
    speedComponent,
    hygieneComponent,
  };
}

export function buildTokenomicsMarket(args: {
  overview: CuratedOverviewResponse;
  rankings: ModelRankingEntry[];
  marketShare?: CuratedModelsResponse['market_share'] | null;
  economicsModels: ModelRunEconomics[];
  fleetEconomics?: CuratedEconomicsResponse['fleet_economics'] | null;
  driftPoints: CuratedDriftResponse['points'];
  driftMovers: ModelTrendSummary[];
  valuationMode: ValuationMode;
}): {
  assets: TokenomicsAssetRow[];
  pulse: TokenomicsGlobalPulse;
} {
  const {
    overview,
    rankings,
    marketShare,
    economicsModels,
    fleetEconomics,
    driftPoints,
    driftMovers,
    valuationMode,
  } = args;
  const rawRows = rankings.length > 0 ? rankings : overview.podium;

  const econMap = new Map<string, ModelRunEconomics>();
  for (const e of economicsModels) {
    econMap.set(`${e.provider.toLowerCase()}:${e.model.toLowerCase()}`, e);
  }
  const moverMap = new Map<string, ModelTrendSummary>();
  for (const m of driftMovers) {
    moverMap.set(`${m.provider.toLowerCase()}:${m.model.toLowerCase()}`, m);
  }

  // First pass: compute raw & verified caps across all assets
  const preliminary = rawRows.map((entry) => {
    const mapKey = `${entry.provider.toLowerCase()}:${entry.model.toLowerCase()}`;
    const econ = econMap.get(mapKey) ?? null;
    const mover = moverMap.get(mapKey) ?? null;
    const resolved = rankingProviderFactory.resolveModel(entry.provider, entry.model);

    const rawTokenVolume = Math.max(
      0,
      entry.total_prompt_tokens + entry.total_completion_tokens,
    );
    const cachedPromptTokens = Math.max(0, entry.total_cached_prompt_tokens);
    const freshPromptTokens =
      entry.total_uncached_prompt_tokens != null
        ? Math.max(0, entry.total_uncached_prompt_tokens)
        : Math.max(0, entry.total_prompt_tokens - cachedPromptTokens);
    const completionTokens = Math.max(0, entry.total_completion_tokens);
    const reasoningTokens = Math.max(0, entry.total_reasoning_tokens ?? 0);

    // Verified Tokenomics Cap = observed token volume scaled by real verified ship rate & velocity quality
    const velocityMultiplier = 0.5 + 0.5 * Math.max(0, Math.min(1, entry.zenith_velocity_score / 100));
    const verifiedTokenCap = Math.round(
      rawTokenVolume * Math.max(0, Math.min(1, entry.verified_ship_rate)) * velocityMultiplier,
    );

    const billing = classifyBillingMode(entry, econ);
    const unitShipCostUsd =
      econ?.cost_per_shipped_run_usd != null
        ? econ.cost_per_shipped_run_usd
        : entry.metered_usd_total > 0 && entry.completed_turns > 0
          ? entry.metered_usd_total / entry.completed_turns
          : entry.metered_usd_total > 0 && entry.turns > 0
            ? entry.metered_usd_total / entry.turns
            : null;
    const effectiveCostPer1MTokUsd =
      entry.metered_usd_total > 0 && rawTokenVolume > 0
        ? (entry.metered_usd_total / rawTokenVolume) * 1_000_000
        : null;

    const momentumDelta =
      mover?.score_delta ?? econ?.trend_score_delta ?? entry.trend_score_delta ?? 0;
    const latencyDeltaPct =
      mover && mover.prior_p50_ms > 0
        ? ((mover.recent_p50_ms - mover.prior_p50_ms) / mover.prior_p50_ms) * 100
        : null;

    const spark = buildAssetSparkline(entry, mover, driftPoints);

    return {
      key: `${entry.provider}:${entry.model}`,
      provider: entry.provider,
      model: entry.model,
      ticker: deriveModelTicker(entry.provider, entry.model),
      displayName: entry.model_display_name ?? resolved.modelLabel,
      providerDisplayName: entry.provider_display_name ?? resolved.providerDisplayName,
      providerMonogram: entry.provider_monogram ?? resolved.providerMonogram,
      providerColor: entry.provider_color ?? resolved.providerAccent.colorHex,
      providerTier: (entry.provider_tier as RankingProviderTier | undefined) ?? resolved.providerTier,
      modelRole: entry.model_role ?? resolved.modelRole,
      isLocal: resolved.isLocal || billing.mode === 'local_no_bill',
      zenithScore: entry.zenith_velocity_score,
      verifiedShipRatePct: entry.verified_ship_rate * 100,
      momentumDelta,
      latencyDeltaPct,
      verifiedTokenCap,
      rawTokenVolume,
      turns: entry.turns,
      completedTurns: entry.completed_turns,
      freshPromptTokens,
      cachedPromptTokens,
      completionTokens,
      reasoningTokens,
      cacheSupplyReusePct: entry.kv_cache_hit_rate * 100,
      cachePrefixStabilityPct: entry.kv_prefix_stability_rate * 100,
      exactMeteringPct: (entry.exact_token_metering_rate ?? 0) * 100,
      unitShipCostUsd,
      effectiveCostPer1MTokUsd,
      failureWasteTaxPct: econ?.failure_waste_tax_pct ?? null,
      billingMode: billing.mode,
      billingBadge: billing.badge,
      efficiencyQuadrant: inferQuadrant(entry, econ),
      p50Ms: entry.turn_latency.p50_ms,
      p95Ms: entry.turn_latency.p95_ms,
      ttftP50Ms: entry.ttft_latency.p50_ms,
      tokensPerVerifiedLine: entry.tokens_per_verified_line,
      verifiedLinesChanged: entry.verified_lines_changed,
      sparkline: spark.points,
      sparklineTone: spark.tone,
      sparklineSource: spark.source,
      entry,
      economics: econ,
      mover,
    };
  });

  const totalVerifiedTokenCap = preliminary.reduce((s, r) => s + r.verifiedTokenCap, 0);
  const totalRawTokenVolume = preliminary.reduce((s, r) => s + r.rawTokenVolume, 0);

  // Rank by Verified Token Cap (tiebreak: zenithScore -> turns)
  const verifiedRankMap = new Map<string, number>();
  [...preliminary]
    .sort(
      (a, b) =>
        b.verifiedTokenCap - a.verifiedTokenCap ||
        b.zenithScore - a.zenithScore ||
        b.turns - a.turns,
    )
    .forEach((row, idx) => verifiedRankMap.set(row.key, idx + 1));

  // Rank by Raw Token Volume (tiebreak: turns -> zenithScore)
  const rawRankMap = new Map<string, number>();
  [...preliminary]
    .sort(
      (a, b) =>
        b.rawTokenVolume - a.rawTokenVolume ||
        b.turns - a.turns ||
        b.zenithScore - a.zenithScore,
    )
    .forEach((row, idx) => rawRankMap.set(row.key, idx + 1));

  const assets: TokenomicsAssetRow[] = preliminary.map((row) => {
    const rankVerifiedCap = verifiedRankMap.get(row.key) ?? 1;
    const rankRawCap = rawRankMap.get(row.key) ?? 1;
    const rankActive = valuationMode === 'verified_cap' ? rankVerifiedCap : rankRawCap;
    const capInversionDelta = rankRawCap - rankVerifiedCap;
    return {
      ...row,
      rankVerifiedCap,
      rankRawCap,
      rankActive,
      capInversionDelta,
      verifiedCapSharePct:
        totalVerifiedTokenCap > 0
          ? (row.verifiedTokenCap / totalVerifiedTokenCap) * 100
          : 0,
      rawCapSharePct:
        totalRawTokenVolume > 0
          ? (row.rawTokenVolume / totalRawTokenVolume) * 100
          : 0,
    };
  });

  // Provider Dominance from market_share or aggregated from assets
  const providerList: ProviderShareEntry[] =
    overview.market_share?.providers?.length > 0
      ? overview.market_share.providers
      : marketShare?.providers ?? [];

  const topDominance: DominanceSlice[] = [...providerList]
    .sort((a, b) => b.verified_ship_share - a.verified_ship_share || b.turns - a.turns)
    .slice(0, 4)
    .map((p) => {
      const guide = rankingProviderFactory.getGuide(p.provider);
      return {
        provider: p.provider,
        displayName: p.display_name ?? guide.displayName,
        monogram: p.monogram ?? guide.monogram,
        color: p.color_hex ?? guide.accent.colorHex,
        verifiedSharePct: p.verified_ship_share * 100,
        rawTokenSharePct: p.raw_token_share * 100,
        turns: p.turns,
      };
    });

  const split = overview.market_share?.deployment_split ?? marketShare?.deployment_split;
  const cloudShipSharePct = (split?.cloud_metered_ship_share ?? 0) * 100;
  const subscriptionShipSharePct = (split?.subscription_ship_share ?? 0) * 100;
  const localShipSharePct = (split?.local_zero_cost_ship_share ?? 0) * 100;

  const globalSparkline =
    driftPoints.length >= 2
      ? driftPoints.map((p) => p.zenith_velocity_score)
      : assets.length > 0
        ? assets.slice(0, 6).map((a) => a.zenithScore)
        : [50, 50];
  const globalSparklineDelta =
    globalSparkline.length >= 2
      ? globalSparkline[globalSparkline.length - 1] - globalSparkline[0]
      : 0;

  const pulse: TokenomicsGlobalPulse = {
    observedModels: assets.length || overview.schedule.observed_models,
    factoryProvidersCount: rankingProviderFactory.registeredCount(),
    totalVerifiedTokenCap,
    totalRawTokenVolume:
      totalRawTokenVolume ||
      (overview.fleet_pulse.total_prompt_tokens ?? 0) +
        (overview.fleet_pulse.total_completion_tokens ?? 0),
    totalTurns: overview.fleet_pulse.total_turns,
    totalCompletedTurns: overview.fleet_pulse.completed_turns,
    totalVerifiedLines: overview.fleet_pulse.total_verified_lines_changed,
    blendedShipRatePct: overview.fleet_pulse.verified_ship_rate * 100,
    blendedCacheHitPct: overview.fleet_pulse.kv_cache_hit_rate * 100,
    medianTurnMs: overview.fleet_pulse.median_turn_ms,
    p95TurnMs: overview.fleet_pulse.p95_turn_ms,
    totalMeteredUsd:
      fleetEconomics?.total_metered_usd ??
      assets.reduce((s, a) => s + a.entry.metered_usd_total, 0),
    estimatedWasteUsd: fleetEconomics?.estimated_failure_waste_usd ?? 0,
    topDominance,
    cloudShipSharePct,
    subscriptionShipSharePct,
    localShipSharePct,
    sentiment: computeVelocitySentiment(overview, rawRows),
    globalSparkline,
    globalSparklineDelta,
    efficiencyLeadersCount: assets.filter((a) => a.efficiencyQuadrant === 'efficiency_leader').length,
    spendTrapsCount: assets.filter((a) => a.efficiencyQuadrant === 'spend_trap').length,
  };

  return { assets, pulse };
}

export function sortTokenomicsAssets(
  rows: TokenomicsAssetRow[],
  sortKey: MarketSortKey,
  sortDir: 'asc' | 'desc',
  valuationMode: ValuationMode,
): TokenomicsAssetRow[] {
  const factor = sortDir === 'asc' ? 1 : -1;
  return [...rows].sort((a, b) => {
    switch (sortKey) {
      case 'rank':
        return (a.rankActive - b.rankActive) * factor;
      case 'name':
        return a.displayName.localeCompare(b.displayName) * factor;
      case 'velocity':
        return (a.zenithScore - b.zenithScore) * factor || a.rankActive - b.rankActive;
      case 'ship_rate':
        return (a.verifiedShipRatePct - b.verifiedShipRatePct) * factor;
      case 'momentum':
        return (a.momentumDelta - b.momentumDelta) * factor;
      case 'verified_cap': {
        const av = valuationMode === 'verified_cap' ? a.verifiedTokenCap : a.rawTokenVolume;
        const bv = valuationMode === 'verified_cap' ? b.verifiedTokenCap : b.rawTokenVolume;
        return (av - bv) * factor;
      }
      case 'volume':
        return (a.rawTokenVolume - b.rawTokenVolume) * factor;
      case 'cache_supply':
        return (a.cacheSupplyReusePct - b.cacheSupplyReusePct) * factor;
      case 'latency':
        return (a.p50Ms - b.p50Ms) * factor;
    }
  });
}
