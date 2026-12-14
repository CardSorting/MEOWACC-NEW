// [LAYER: UI]
/**
 * Pure mathematical Pareto frontier solver, hardened log/linear axis scaling,
 * and 2D collision-avoidance label layout engine for MEOW/ACC Harness Trends.
 *
 * Zero React/DOM dependencies so every invariant can be verified directly under Node tests.
 */

import type { MarketHarnessSummary } from './marketTypes';

export type AxisScaleMode = 'log' | 'linear';
export type OptimalityDirection = 'higher' | 'lower';
export type ChartGranularity = 'harnesses' | 'pairs';

export type HarnessTrendSlug =
  | 'frontier'
  | 'latency'
  | 'cache'
  | 'volume'
  | 'ecosystem'
  | 'plumbing'
  | 'throughput';

export type HarnessMetricKey =
  | 'velocity_score'
  | 'plumbing_score'
  | 'verified_ship_rate_pct'
  | 'kv_cache_pct'
  | 'cost_per_turn_usd'
  | 'orchestration_p50_ms'
  | 'dispatch_p50_ms'
  | 'provider_wait_p50_ms'
  | 'median_p50_ms'
  | 'p95_ms'
  | 'qat_verified_ships_per_active_hour'
  | 'turns_per_active_hour'
  | 'plumbing_speedup_vs_fleet'
  | 'tokens_per_turn'
  | 'verified_token_cap'
  | 'raw_token_volume'
  | 'turns'
  | 'unique_models_count'
  | 'failure_waste_tax_pct';

export type MetricUnitKind =
  | 'score'
  | 'percent'
  | 'usd'
  | 'ms'
  | 'tokens'
  | 'count'
  | 'rate'
  | 'multiplier';

export interface HarnessMetricSpec {
  key: HarnessMetricKey;
  unit: MetricUnitKind;
  better: OptimalityDirection;
  defaultScale: AxisScaleMode;
  allowLog: boolean;
  /** Fixed domain bounds when sensible (e.g. 0..100 for percentages/scores). */
  clampMin?: number;
  clampMax?: number;
  /** True if zero indicates "unmetered / local $0" rather than missing when log-scaled. */
  zeroIsLocalFree?: boolean;
}

export interface HarnessTrendSpec {
  slug: HarnessTrendSlug;
  defaultY: HarnessMetricKey;
  defaultX: HarnessMetricKey;
  defaultXScale: AxisScaleMode;
  defaultYScale: AxisScaleMode;
  recommendedY: HarnessMetricKey[];
  recommendedX: HarnessMetricKey[];
  accentHex: string;
  /** Canonical order in the Trends navigation strip */
  order: number;
}

export const HARNESS_METRICS: Record<HarnessMetricKey, HarnessMetricSpec> = {
  velocity_score: {
    key: 'velocity_score',
    unit: 'score',
    better: 'higher',
    defaultScale: 'linear',
    allowLog: false,
    clampMin: 0,
    clampMax: 100,
  },
  plumbing_score: {
    key: 'plumbing_score',
    unit: 'score',
    better: 'higher',
    defaultScale: 'linear',
    allowLog: false,
    clampMin: 0,
    clampMax: 100,
  },
  verified_ship_rate_pct: {
    key: 'verified_ship_rate_pct',
    unit: 'percent',
    better: 'higher',
    defaultScale: 'linear',
    allowLog: false,
    clampMin: 0,
    clampMax: 100,
  },
  kv_cache_pct: {
    key: 'kv_cache_pct',
    unit: 'percent',
    better: 'higher',
    defaultScale: 'linear',
    allowLog: false,
    clampMin: 0,
    clampMax: 100,
  },
  cost_per_turn_usd: {
    key: 'cost_per_turn_usd',
    unit: 'usd',
    better: 'lower',
    defaultScale: 'log',
    allowLog: true,
    zeroIsLocalFree: true,
  },
  orchestration_p50_ms: {
    key: 'orchestration_p50_ms',
    unit: 'ms',
    better: 'lower',
    defaultScale: 'log',
    allowLog: true,
  },
  dispatch_p50_ms: {
    key: 'dispatch_p50_ms',
    unit: 'ms',
    better: 'lower',
    defaultScale: 'log',
    allowLog: true,
  },
  provider_wait_p50_ms: {
    key: 'provider_wait_p50_ms',
    unit: 'ms',
    better: 'lower',
    defaultScale: 'log',
    allowLog: true,
  },
  median_p50_ms: {
    key: 'median_p50_ms',
    unit: 'ms',
    better: 'lower',
    defaultScale: 'log',
    allowLog: true,
  },
  p95_ms: {
    key: 'p95_ms',
    unit: 'ms',
    better: 'lower',
    defaultScale: 'log',
    allowLog: true,
  },
  qat_verified_ships_per_active_hour: {
    key: 'qat_verified_ships_per_active_hour',
    unit: 'rate',
    better: 'higher',
    defaultScale: 'linear',
    allowLog: true,
    clampMin: 0,
  },
  turns_per_active_hour: {
    key: 'turns_per_active_hour',
    unit: 'rate',
    better: 'higher',
    defaultScale: 'linear',
    allowLog: true,
    clampMin: 0,
  },
  plumbing_speedup_vs_fleet: {
    key: 'plumbing_speedup_vs_fleet',
    unit: 'multiplier',
    better: 'higher',
    defaultScale: 'log',
    allowLog: true,
  },
  tokens_per_turn: {
    key: 'tokens_per_turn',
    unit: 'tokens',
    better: 'lower',
    defaultScale: 'log',
    allowLog: true,
  },
  verified_token_cap: {
    key: 'verified_token_cap',
    unit: 'tokens',
    better: 'higher',
    defaultScale: 'log',
    allowLog: true,
  },
  raw_token_volume: {
    key: 'raw_token_volume',
    unit: 'tokens',
    better: 'higher',
    defaultScale: 'log',
    allowLog: true,
  },
  turns: {
    key: 'turns',
    unit: 'count',
    better: 'higher',
    defaultScale: 'log',
    allowLog: true,
  },
  unique_models_count: {
    key: 'unique_models_count',
    unit: 'count',
    better: 'higher',
    defaultScale: 'linear',
    allowLog: false,
    clampMin: 0,
  },
  failure_waste_tax_pct: {
    key: 'failure_waste_tax_pct',
    unit: 'percent',
    better: 'lower',
    defaultScale: 'linear',
    allowLog: false,
    clampMin: 0,
    clampMax: 100,
  },
};

export const HARNESS_TREND_SLUGS: HarnessTrendSlug[] = [
  'frontier',
  'plumbing',
  'throughput',
  'latency',
  'cache',
  'volume',
  'ecosystem',
];

export const HARNESS_TREND_SPECS: Record<HarnessTrendSlug, HarnessTrendSpec> = {
  frontier: {
    slug: 'frontier',
    defaultY: 'velocity_score',
    defaultX: 'cost_per_turn_usd',
    defaultXScale: 'log',
    defaultYScale: 'linear',
    recommendedY: ['velocity_score', 'verified_ship_rate_pct', 'kv_cache_pct'],
    recommendedX: ['cost_per_turn_usd', 'tokens_per_turn', 'median_p50_ms'],
    accentHex: '#ff2d8d',
    order: 1,
  },
  latency: {
    slug: 'latency',
    defaultY: 'verified_ship_rate_pct',
    defaultX: 'median_p50_ms',
    defaultXScale: 'log',
    defaultYScale: 'linear',
    recommendedY: ['verified_ship_rate_pct', 'velocity_score', 'kv_cache_pct'],
    recommendedX: ['median_p50_ms', 'p95_ms', 'tokens_per_turn'],
    accentHex: '#3a5ee0',
    order: 2,
  },
  cache: {
    slug: 'cache',
    defaultY: 'kv_cache_pct',
    defaultX: 'tokens_per_turn',
    defaultXScale: 'log',
    defaultYScale: 'linear',
    recommendedY: ['kv_cache_pct', 'verified_ship_rate_pct', 'velocity_score'],
    recommendedX: ['tokens_per_turn', 'verified_token_cap', 'cost_per_turn_usd'],
    accentHex: '#0f9d58',
    order: 3,
  },
  volume: {
    slug: 'volume',
    defaultY: 'verified_token_cap',
    defaultX: 'raw_token_volume',
    defaultXScale: 'log',
    defaultYScale: 'log',
    recommendedY: ['verified_token_cap', 'verified_ship_rate_pct', 'velocity_score'],
    recommendedX: ['raw_token_volume', 'turns', 'tokens_per_turn'],
    accentHex: '#8b5cf6',
    order: 4,
  },
  ecosystem: {
    slug: 'ecosystem',
    defaultY: 'velocity_score',
    defaultX: 'unique_models_count',
    defaultXScale: 'linear',
    defaultYScale: 'linear',
    recommendedY: ['velocity_score', 'verified_ship_rate_pct', 'kv_cache_pct'],
    recommendedX: ['unique_models_count', 'failure_waste_tax_pct', 'turns'],
    accentHex: '#ea580c',
    order: 5,
  },
  plumbing: {
    slug: 'plumbing',
    defaultY: 'qat_verified_ships_per_active_hour',
    defaultX: 'orchestration_p50_ms',
    defaultXScale: 'log',
    defaultYScale: 'linear',
    recommendedY: [
      'qat_verified_ships_per_active_hour',
      'plumbing_score',
      'verified_ship_rate_pct',
      'plumbing_speedup_vs_fleet',
    ],
    recommendedX: ['orchestration_p50_ms', 'dispatch_p50_ms', 'provider_wait_p50_ms'],
    accentHex: '#0ea5e9',
    order: 2,
  },
  throughput: {
    slug: 'throughput',
    defaultY: 'qat_verified_ships_per_active_hour',
    defaultX: 'provider_wait_p50_ms',
    defaultXScale: 'log',
    defaultYScale: 'linear',
    recommendedY: [
      'qat_verified_ships_per_active_hour',
      'turns_per_active_hour',
      'plumbing_score',
    ],
    recommendedX: ['provider_wait_p50_ms', 'median_p50_ms', 'orchestration_p50_ms'],
    accentHex: '#10b981',
    order: 3,
  },
};

export function isHarnessTrendSlug(raw: string): raw is HarnessTrendSlug {
  return (HARNESS_TREND_SLUGS as string[]).includes(raw);
}

export function isHarnessMetricKey(raw: string): raw is HarnessMetricKey {
  return Object.prototype.hasOwnProperty.call(HARNESS_METRICS, raw);
}

export interface HarnessChartDatum {
  id: string;
  harnessId: string;
  label: string;
  sublabel: string;
  categorySlug: string;
  colorHex: string;
  href: string;
  secondaryHref?: string;
  isPair: boolean;
  /** Dot sizing driver (verified token cap or raw token volume). */
  volumeWeight: number;
  turns: number;
  metrics: Record<HarnessMetricKey, number | null>;
}

/**
 * Extracts normalized, NaN-safe telemetry datums from live `MarketHarnessSummary[]`.
 * Supports both top-level Harnesses and granular `Harness × Model` pairs.
 */
export function buildHarnessChartDatums(
  harnesses: MarketHarnessSummary[],
  granularity: ChartGranularity,
): HarnessChartDatum[] {
  const observed = harnesses.filter((h) => h.observed_live && h.turns > 0);
  const out: HarnessChartDatum[] = [];

  if (granularity === 'harnesses') {
    for (const h of observed) {
      // Prefer exact backend-computed cost_per_turn_usd (derived from live BillingKind & metered turns).
      const costPerTurn =
        h.cost_per_turn_usd !== undefined
          ? h.cost_per_turn_usd
          : h.metered_usd_total > 0 && (h.metered_turns ?? h.turns) > 0
            ? h.metered_usd_total / (h.metered_turns && h.metered_turns > 0 ? h.metered_turns : h.turns)
            : (h.local_turns ?? 0) > 0 || (h.subscription_turns ?? 0) > 0
              ? 0
              : null;
      const safeVelocity =
        Number.isFinite(h.velocity_score) && h.velocity_score > 0
          ? h.velocity_score
          : Math.min(100, Math.max(0, h.verified_ship_rate * 75 + h.avg_kv_cache_hit_rate * 25));

      const channelTag =
        h.telemetry_channels && h.telemetry_channels.length > 0
          ? ` · ${h.telemetry_channels
              .map((ch) =>
                ch === 'mcp_streamable_http'
                  ? 'MCP'
                  : ch === 'native_glxb'
                    ? 'HEAV3NS-MICRO'
                    : 'Ingest',
              )
              .join(' + ')}`
          : '';

      out.push({
        id: h.id,
        harnessId: h.id,
        label: h.display_name,
        sublabel: `${h.category} · ${h.turns.toLocaleString()} turns${channelTag}`,
        categorySlug: h.category_slug || 'custom_mcp',
        colorHex: h.color_hex || '#3a5ee0',
        href: `/harnesses/${h.id}`,
        isPair: false,
        volumeWeight: Math.max(1, h.verified_token_cap || h.raw_token_volume),
        turns: h.turns,
        metrics: {
          velocity_score: clampFinite(safeVelocity, 0, 100),
          plumbing_score:
            h.attribution && Number.isFinite(h.attribution.plumbing_score) && h.attribution.plumbing_score > 0
              ? clampFinite(h.attribution.plumbing_score, 0, 100)
              : clampFinite(safeVelocity, 0, 100),
          verified_ship_rate_pct: clampFinite(h.verified_ship_rate * 100, 0, 100),
          kv_cache_pct: clampFinite(h.avg_kv_cache_hit_rate * 100, 0, 100),
          cost_per_turn_usd: finiteOrNull(costPerTurn),
          orchestration_p50_ms: positiveFiniteOrNull(h.attribution?.orchestration_p50_ms),
          dispatch_p50_ms: positiveFiniteOrNull(h.attribution?.dispatch_p50_ms),
          provider_wait_p50_ms: positiveFiniteOrNull(h.attribution?.provider_wait_p50_ms),
          median_p50_ms: positiveFiniteOrNull(h.median_p50_ms),
          p95_ms: positiveFiniteOrNull(h.p95_ms || h.median_p50_ms),
          qat_verified_ships_per_active_hour: positiveFiniteOrNull(
            h.attribution?.qat_verified_ships_per_active_hour,
          ),
          turns_per_active_hour: positiveFiniteOrNull(h.attribution?.turns_per_active_hour),
          plumbing_speedup_vs_fleet: positiveFiniteOrNull(
            h.attribution?.plumbing_speedup_vs_fleet,
          ),
          tokens_per_turn: positiveFiniteOrNull(
            h.tokens_per_turn || (h.turns > 0 ? h.raw_token_volume / h.turns : 0),
          ),
          verified_token_cap: positiveFiniteOrNull(h.verified_token_cap),
          raw_token_volume: positiveFiniteOrNull(h.raw_token_volume),
          turns: positiveFiniteOrNull(h.turns),
          unique_models_count: finiteOrNull(h.unique_models_count),
          failure_waste_tax_pct:
            h.failure_waste_tax_pct != null && Number.isFinite(h.failure_waste_tax_pct)
              ? clampFinite(h.failure_waste_tax_pct, 0, 100)
              : clampFinite((1 - h.verified_ship_rate) * 100, 0, 100),
        },
      });
    }
    return out;
  }

  // Granularity = 'pairs': expand observed provider × model matrix per harness
  for (const h of observed) {
    const pairs = h.provider_model_matrix ?? [];
    const harnessCostPerToken =
      h.metered_usd_total > 0 && h.raw_token_volume > 0
        ? h.metered_usd_total / h.raw_token_volume
        : 0;

    for (const pm of pairs) {
      if (pm.turns <= 0) continue;
      const tokPerTurn =
        pm.tokens_per_turn && pm.tokens_per_turn > 0
          ? pm.tokens_per_turn
          : pm.turns > 0
            ? pm.raw_token_volume / pm.turns
            : 0;
      // Prefer exact backend-recorded per-pair cost_per_turn_usd; fall back only for older static shards.
      const pairCostPerTurn =
        pm.cost_per_turn_usd !== undefined
          ? pm.cost_per_turn_usd
          : pm.metered_usd_total && pm.metered_usd_total > 0 && (pm.metered_turns ?? pm.turns) > 0
            ? pm.metered_usd_total / (pm.metered_turns && pm.metered_turns > 0 ? pm.metered_turns : pm.turns)
            : harnessCostPerToken > 0
              ? harnessCostPerToken * tokPerTurn
              : null;
      const pairVelocity =
        pm.velocity_score !== undefined && Number.isFinite(pm.velocity_score) && pm.velocity_score > 0
          ? pm.velocity_score
          : Math.min(
              100,
              Math.max(
                0,
                pm.verified_ship_rate * 55 +
                  pm.avg_kv_cache_hit_rate * 25 +
                  (pm.median_p50_ms > 0
                    ? Math.max(1, (1 - Math.min(60_000, pm.median_p50_ms) / 60_000) * 20)
                    : 10),
              ),
            );
      const pairP95 =
        pm.p95_ms !== undefined && pm.p95_ms > 0
          ? pm.p95_ms
          : pm.median_p50_ms > 0
            ? pm.median_p50_ms
            : 0;
      const pairWaste =
        pm.failure_waste_tax_pct != null && Number.isFinite(pm.failure_waste_tax_pct)
          ? clampFinite(pm.failure_waste_tax_pct, 0, 100)
          : clampFinite((1 - pm.verified_ship_rate) * 100, 0, 100);

      out.push({
        id: `${h.id}::${pm.key}`,
        harnessId: h.id,
        label: `${pm.model_display_name} (${h.display_name})`,
        sublabel: `${h.display_name} via ${pm.provider_display_name} · ${pm.turns.toLocaleString()} turns`,
        categorySlug: h.category_slug || 'custom_mcp',
        colorHex: pm.provider_color || h.color_hex || '#3a5ee0',
        href: `/harnesses/${h.id}`,
        secondaryHref: `/models/${pm.model_slug}`,
        isPair: true,
        volumeWeight: Math.max(1, pm.verified_token_cap || pm.raw_token_volume),
        turns: pm.turns,
        metrics: {
          velocity_score: clampFinite(pairVelocity, 0, 100),
          plumbing_score:
            pm.attribution && Number.isFinite(pm.attribution.plumbing_score) && pm.attribution.plumbing_score > 0
              ? clampFinite(pm.attribution.plumbing_score, 0, 100)
              : clampFinite(pairVelocity, 0, 100),
          verified_ship_rate_pct: clampFinite(pm.verified_ship_rate * 100, 0, 100),
          kv_cache_pct: clampFinite(pm.avg_kv_cache_hit_rate * 100, 0, 100),
          cost_per_turn_usd: finiteOrNull(pairCostPerTurn),
          orchestration_p50_ms: positiveFiniteOrNull(pm.attribution?.orchestration_p50_ms),
          dispatch_p50_ms: positiveFiniteOrNull(pm.attribution?.dispatch_p50_ms),
          provider_wait_p50_ms: positiveFiniteOrNull(pm.attribution?.provider_wait_p50_ms),
          median_p50_ms: positiveFiniteOrNull(pm.median_p50_ms),
          p95_ms: positiveFiniteOrNull(pairP95),
          qat_verified_ships_per_active_hour: positiveFiniteOrNull(
            pm.attribution?.qat_verified_ships_per_active_hour,
          ),
          turns_per_active_hour: positiveFiniteOrNull(pm.attribution?.turns_per_active_hour),
          plumbing_speedup_vs_fleet: positiveFiniteOrNull(
            pm.attribution?.plumbing_speedup_vs_fleet,
          ),
          tokens_per_turn: positiveFiniteOrNull(tokPerTurn),
          verified_token_cap: positiveFiniteOrNull(pm.verified_token_cap),
          raw_token_volume: positiveFiniteOrNull(pm.raw_token_volume),
          turns: positiveFiniteOrNull(pm.turns),
          unique_models_count: 1,
          failure_waste_tax_pct: pairWaste,
        },
      });
    }
  }

  return out;
}

function finiteOrNull(v: number | null | undefined): number | null {
  if (v == null || !Number.isFinite(v)) return null;
  return v;
}

function positiveFiniteOrNull(v: number | null | undefined): number | null {
  if (v == null || !Number.isFinite(v) || v <= 0) return null;
  return v;
}

function clampFinite(v: number, min: number, max: number): number | null {
  if (!Number.isFinite(v)) return null;
  return Math.min(max, Math.max(min, v));
}

export interface ParetoCandidate {
  id: string;
  x: number;
  y: number;
}

/**
 * Exact O(n log n) non-dominated Pareto frontier solver supporting all 4 axis-optimality corners.
 * Returns frontier point IDs ordered monotonically along the visual X axis (left to right)
 * so the dashed frontier polyline renders cleanly without self-crossing.
 */
export function computeParetoFrontier(
  points: ParetoCandidate[],
  xBetter: OptimalityDirection,
  yBetter: OptimalityDirection,
): string[] {
  const valid = points.filter((p) => Number.isFinite(p.x) && Number.isFinite(p.y));
  if (valid.length === 0) return [];
  if (valid.length === 1) return [valid[0].id];

  // Sort from best X to worst X; break ties by best Y so dominated co-located points never enter.
  const sorted = [...valid].sort((a, b) => {
    const xDiff = xBetter === 'lower' ? a.x - b.x : b.x - a.x;
    if (Math.abs(xDiff) > 1e-12) return xDiff;
    return yBetter === 'higher' ? b.y - a.y : a.y - b.y;
  });

  const frontier: ParetoCandidate[] = [];
  let bestY = yBetter === 'higher' ? -Infinity : Infinity;

  for (const pt of sorted) {
    const improvesY =
      yBetter === 'higher' ? pt.y > bestY + 1e-12 : pt.y < bestY - 1e-12;
    if (improvesY) {
      frontier.push(pt);
      bestY = pt.y;
    }
  }

  // Always order frontier polyline left-to-right by ascending numeric X for clean SVG stroke rendering.
  frontier.sort((a, b) => a.x - b.x);
  return frontier.map((p) => p.id);
}

export interface AxisScaleDomain {
  scale: AxisScaleMode;
  min: number;
  max: number;
  ticks: number[];
  project: (value: number) => number;
}

const LOG_TICK_MULTIPLIERS = [1, 3];

/**
 * Computes clean domain bounds and human-friendly ticks for linear or logarithmic axes.
 * Hardened against single-value datasets, identical endpoints, and non-positive log inputs.
 */
export function buildAxisDomain(
  values: number[],
  scale: AxisScaleMode,
  opts?: { clampMin?: number; clampMax?: number },
): AxisScaleDomain {
  const finite = values.filter((v) => Number.isFinite(v) && (scale === 'linear' || v > 0));

  if (scale === 'log') {
    if (finite.length === 0) {
      const min = 1;
      const max = 100;
      return {
        scale: 'log',
        min,
        max,
        ticks: [1, 3, 10, 30, 100],
        project: (v) =>
          Math.min(1, Math.max(0, (Math.log10(Math.max(v, min)) - Math.log10(min)) / (Math.log10(max) - Math.log10(min)))),
      };
    }

    const rawMin = Math.min(...finite);
    const rawMax = Math.max(...finite);
    const logRawMin = Math.log10(rawMin);
    const logRawMax = Math.log10(rawMax);
    const span = Math.max(0.6, logRawMax - logRawMin);
    const pad = Math.max(0.16, span * 0.12);
    const min = Math.pow(10, logRawMin - pad);
    const max = Math.pow(10, logRawMax + pad);
    const logMin = Math.log10(min);
    const logMax = Math.log10(max);
    const denom = Math.max(1e-9, logMax - logMin);

    const startExp = Math.floor(logMin);
    const endExp = Math.ceil(logMax);
    const ticks: number[] = [];
    for (let exp = startExp; exp <= endExp; exp++) {
      for (const mult of LOG_TICK_MULTIPLIERS) {
        const t = mult * Math.pow(10, exp);
        if (t >= min * 0.999 && t <= max * 1.001) {
          ticks.push(Number(t.toPrecision(4)));
        }
      }
    }
    if (ticks.length < 2) {
      ticks.push(Number(rawMin.toPrecision(3)));
      if (rawMax > rawMin) ticks.push(Number(rawMax.toPrecision(3)));
    }

    return {
      scale: 'log',
      min,
      max,
      ticks,
      project: (v: number) => {
        if (!Number.isFinite(v) || v <= 0) return 0;
        const t = (Math.log10(v) - logMin) / denom;
        return Math.min(1, Math.max(0, t));
      },
    };
  }

  // Linear scale
  if (finite.length === 0) {
    const min = opts?.clampMin ?? 0;
    const max = opts?.clampMax ?? 100;
    return {
      scale: 'linear',
      min,
      max,
      ticks: computeLinearTicks(min, max, 5),
      project: (v) => Math.min(1, Math.max(0, (v - min) / Math.max(1e-9, max - min))),
    };
  }

  const rawMin = Math.min(...finite);
  const rawMax = Math.max(...finite);
  const rawSpan = rawMax - rawMin;
  const pad = rawSpan > 1e-9 ? rawSpan * 0.14 : Math.max(5, Math.abs(rawMax) * 0.2);

  let min = rawMin - pad;
  let max = rawMax + pad;
  if (opts?.clampMin != null) min = Math.max(opts.clampMin, min);
  if (opts?.clampMax != null) max = Math.min(opts.clampMax, max);

  // Ensure non-degenerate interval
  if (max - min < 1e-6) {
    min = opts?.clampMin != null ? Math.max(opts.clampMin, min - 5) : min - 5;
    max = opts?.clampMax != null ? Math.min(opts.clampMax, max + 5) : max + 5;
    if (max <= min) max = min + 10;
  }

  const ticks = computeLinearTicks(min, max, 5);
  const finalMin = Math.min(min, ticks[0] ?? min);
  const finalMax = Math.max(max, ticks[ticks.length - 1] ?? max);
  const denom = Math.max(1e-9, finalMax - finalMin);

  return {
    scale: 'linear',
    min: finalMin,
    max: finalMax,
    ticks,
    project: (v: number) => {
      if (!Number.isFinite(v)) return 0;
      return Math.min(1, Math.max(0, (v - finalMin) / denom));
    },
  };
}

function computeLinearTicks(min: number, max: number, targetCount: number): number[] {
  const span = Math.max(1e-9, max - min);
  const roughStep = span / Math.max(2, targetCount);
  const pow10 = Math.pow(10, Math.floor(Math.log10(roughStep)));
  const norm = roughStep / pow10;
  const niceNorm = norm <= 1 ? 1 : norm <= 2 ? 2 : norm <= 5 ? 5 : 10;
  const step = niceNorm * pow10;

  const first = Math.ceil(min / step) * step;
  const ticks: number[] = [];
  for (let v = first; v <= max + step * 0.001 && ticks.length < 10; v += step) {
    ticks.push(Number(v.toPrecision(6)));
  }
  return ticks.length >= 2 ? ticks : [Number(min.toPrecision(4)), Number(max.toPrecision(4))];
}

export interface LabelPlacementInput {
  id: string;
  text: string;
  x: number;
  y: number;
  r: number;
  priority: number;
}

export interface LabelPlacementResult {
  id: string;
  text: string;
  x: number;
  y: number;
  anchor: 'start' | 'end' | 'middle';
  showLeader: boolean;
  leaderX1: number;
  leaderY1: number;
  leaderX2: number;
  leaderY2: number;
  visible: boolean;
}

interface Box2D {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
}

function boxesOverlap(a: Box2D, b: Box2D, pad = 3): boolean {
  return !(
    a.x2 + pad < b.x1 ||
    a.x1 - pad > b.x2 ||
    a.y2 + pad < b.y1 ||
    a.y1 - pad > b.y2
  );
}

/**
 * Deterministic 2D collision-avoidance label placer with leader-line fallback.
 * Prioritizes frontier points, active/searched points, and highest-volume harnesses so
 * direct labels stay crisp and never collapse into overlapping text soup.
 */
export function layoutPointLabels(
  inputs: LabelPlacementInput[],
  bounds: { left: number; right: number; top: number; bottom: number },
  maxLabels = 26,
): LabelPlacementResult[] {
  const ordered = [...inputs].sort((a, b) => b.priority - a.priority);
  const placedBoxes: Box2D[] = [];
  // Also reserve each dot's bounding box so labels never stamp over neighboring dots
  const dotBoxes: Box2D[] = inputs.map((pt) => ({
    x1: pt.x - pt.r - 2,
    y1: pt.y - pt.r - 2,
    x2: pt.x + pt.r + 2,
    y2: pt.y + pt.r + 2,
  }));

  const results = new Map<string, LabelPlacementResult>();
  let visibleCount = 0;

  for (const pt of ordered) {
    const cleanText = pt.text.length > 26 ? `${pt.text.slice(0, 24)}…` : pt.text;
    const approxWidth = Math.max(40, cleanText.length * 6.5);
    const labelH = 14;

    if (visibleCount >= maxLabels) {
      results.set(pt.id, {
        id: pt.id,
        text: cleanText,
        x: pt.x + pt.r + 6,
        y: pt.y + 4,
        anchor: 'start',
        showLeader: false,
        leaderX1: pt.x,
        leaderY1: pt.y,
        leaderX2: pt.x,
        leaderY2: pt.y,
        visible: false,
      });
      continue;
    }

    const r = pt.r;
    const candidates: Array<{
      dx: number;
      dy: number;
      anchor: 'start' | 'end' | 'middle';
      leader: boolean;
    }> = [
      // Ring 1: direct adjacent (no leader line needed)
      { dx: r + 7, dy: 4, anchor: 'start', leader: false },
      { dx: -(r + 7), dy: 4, anchor: 'end', leader: false },
      { dx: 0, dy: -(r + 7), anchor: 'middle', leader: false },
      { dx: 0, dy: r + 15, anchor: 'middle', leader: false },
      { dx: r + 7, dy: -(r + 4), anchor: 'start', leader: false },
      { dx: -(r + 7), dy: -(r + 4), anchor: 'end', leader: false },
      { dx: r + 7, dy: r + 12, anchor: 'start', leader: false },
      { dx: -(r + 7), dy: r + 12, anchor: 'end', leader: false },
      // Ring 2: offset with subtle hairline leader line (matching Pydantic AI reference)
      { dx: -(r + 22), dy: -(r + 22), anchor: 'end', leader: true },
      { dx: r + 22, dy: -(r + 22), anchor: 'start', leader: true },
      { dx: 0, dy: -(r + 26), anchor: 'middle', leader: true },
      { dx: 0, dy: r + 32, anchor: 'middle', leader: true },
      { dx: -(r + 24), dy: r + 24, anchor: 'end', leader: true },
      { dx: r + 24, dy: r + 24, anchor: 'start', leader: true },
      // Ring 3: wider leader line fallback for high-priority points
      { dx: -(r + 36), dy: -(r + 34), anchor: 'end', leader: true },
      { dx: r + 36, dy: -(r + 34), anchor: 'start', leader: true },
    ];

    let chosen: LabelPlacementResult | null = null;

    for (const c of candidates) {
      const lx = pt.x + c.dx;
      const ly = pt.y + c.dy;
      const box: Box2D =
        c.anchor === 'start'
          ? { x1: lx, y1: ly - labelH + 3, x2: lx + approxWidth, y2: ly + 3 }
          : c.anchor === 'end'
            ? { x1: lx - approxWidth, y1: ly - labelH + 3, x2: lx, y2: ly + 3 }
            : {
                x1: lx - approxWidth / 2,
                y1: ly - labelH + 3,
                x2: lx + approxWidth / 2,
                y2: ly + 3,
              };

      if (
        box.x1 < bounds.left + 4 ||
        box.x2 > bounds.right - 4 ||
        box.y1 < bounds.top + 4 ||
        box.y2 > bounds.bottom - 4
      ) {
        continue;
      }

      const hitsLabel = placedBoxes.some((b) => boxesOverlap(box, b, 3));
      const hitsDot = dotBoxes.some((b) => boxesOverlap(box, b, 1));
      if (!hitsLabel && !hitsDot) {
        placedBoxes.push(box);
        visibleCount += 1;
        chosen = {
          id: pt.id,
          text: cleanText,
          x: lx,
          y: ly,
          anchor: c.anchor,
          showLeader: c.leader,
          leaderX1: pt.x,
          leaderY1: pt.y,
          leaderX2:
            c.anchor === 'start'
              ? lx - 3
              : c.anchor === 'end'
                ? lx + 3
                : lx,
          leaderY2: ly > pt.y ? ly - labelH + 4 : ly + 3,
          visible: true,
        };
        break;
      }
    }

    if (!chosen) {
      results.set(pt.id, {
        id: pt.id,
        text: cleanText,
        x: pt.x + r + 6,
        y: pt.y + 4,
        anchor: 'start',
        showLeader: false,
        leaderX1: pt.x,
        leaderY1: pt.y,
        leaderX2: pt.x,
        leaderY2: pt.y,
        visible: false,
      });
    } else {
      results.set(pt.id, chosen);
    }
  }

  return inputs.map((pt) => results.get(pt.id)!);
}
