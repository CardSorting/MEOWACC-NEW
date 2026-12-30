// [LAYER: UI]
'use client';

import { Fragment, startTransition, useEffect, useMemo, useRef, useState } from 'react';
import Link from 'next/link';
import { useRouter } from 'next/navigation';
import { Icon } from '@/components/Icon';
import { useMarketData } from '@/rankings/useMarketData';
import type {
  CanonicalModelAsset,
  ModelVenueMarket,
} from '@/rankings/marketTypes';
import {
  DEFAULT_VISIBLE_COLUMNS,
  formatCompactTokens,
  formatLatencyMs,
  formatUsdPrice,
  type MarketCategoryFilter,
  type MarketColumnKey,
  type MarketSortKey,
  type ValuationMode,
} from '@/rankings/tokenomics';
import type { RankingWindow } from '@/rankings/types';
import { TokenCompositionBar } from './TokenCompositionBar';
import { MarketOmnibox } from './MarketOmnibox';
import { MarketSubNav } from './MarketSubNav';
import { NasdaqFloorTickers } from './NasdaqFloorTickers';
import { HomeEditorialFlow } from './HomeEditorialFlow';
import {
  MiniSparkline,
  RefreshIcon,
  SearchIcon,
  SentimentArcGauge,
  SlidersIcon,
  SortCaret,
  StarIcon,
  TrendTriangle,
} from './TokenomicsPrimitives';

const UTC_MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

function formatTelemetryUtcStamp(ms: number | null | undefined): string | null {
  if (typeof ms !== 'number' || !Number.isFinite(ms) || ms <= 0) return null;
  const d = new Date(ms);
  if (Number.isNaN(d.getTime())) return null;
  const mon = UTC_MONTHS[d.getUTCMonth()] ?? 'UTC';
  const day = String(d.getUTCDate()).padStart(2, '0');
  const hh = String(d.getUTCHours()).padStart(2, '0');
  const mm = String(d.getUTCMinutes()).padStart(2, '0');
  return `${mon} ${day}, ${hh}:${mm} UTC`;
}

const COLUMNS_STORAGE_KEY = 'meowacc.rankings.cmcColumns.v1';

const LEGACY_HASH_ROUTES: Record<string, string> = {
  '#economics': '/analytics/economics',
  '#ledger': '/analytics/models',
  '#chronicle': '/analytics/drift',
  '#desk-access': '/analytics/desk',
  '#methodology': '/analytics/compare',
};

const WINDOW_TABS: Array<{ id: RankingWindow; label: string }> = [
  { id: '24h', label: '24h' },
  { id: '7d', label: '7d' },
  { id: '30d', label: '30d' },
  { id: 'all', label: 'All' },
];

const COLUMN_LABELS: Array<{ key: MarketColumnKey; label: string }> = [
  { key: 'velocity', label: 'Velocity / Unit Cost' },
  { key: 'ship_rate', label: 'Verified Ship %' },
  { key: 'momentum', label: 'Momentum %' },
  { key: 'verified_cap', label: 'Tokenomics Cap' },
  { key: 'volume', label: 'Volume (Tokens)' },
  { key: 'cache_supply', label: 'KV-Cache Supply' },
  { key: 'latency', label: 'Latency (p50 / TTFT)' },
  { key: 'sparkline', label: 'Last 7d Trajectory' },
];

type MoversTab = 'trending' | 'fastest' | 'inversions';
type TableGranularity = 'assets' | 'venues';

interface UnifiedMarketRow {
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

function readStoredColumns(): Record<MarketColumnKey, boolean> {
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

function assetToRow(asset: CanonicalModelAsset, mode: ValuationMode): UnifiedMarketRow {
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

function venueToRow(venue: ModelVenueMarket, mode: ValuationMode): UnifiedMarketRow {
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

export function TokenomicsMarketClient() {
  const router = useRouter();

  useEffect(() => {
    if (typeof window === 'undefined') return;
    const target = LEGACY_HASH_ROUTES[window.location.hash.toLowerCase()];
    if (target) {
      router.replace(target);
    }
  }, [router]);

  const [activeWindow, setActiveWindow] = useState<RankingWindow>('all');
  const [valuationMode, setValuationMode] = useState<ValuationMode>('verified_cap');
  const [granularity, setGranularity] = useState<TableGranularity>('assets');
  const [category, setCategory] = useState<MarketCategoryFilter>('all');
  const [searchQuery, setSearchQuery] = useState('');
  const [sortKey, setSortKey] = useState<MarketSortKey>('rank');
  const [sortDir, setSortDir] = useState<'asc' | 'desc'>('asc');
  const [moversTab, setMoversTab] = useState<MoversTab>('trending');
  const [expandedKey, setExpandedKey] = useState<string | null>(null);
  const [kbdIdx, setKbdIdx] = useState<number>(-1);
  const [columnsOpen, setColumnsOpen] = useState(false);
  const [activeBentoIdx, setActiveBentoIdx] = useState(0);
  const [ledeExpanded, setLedeExpanded] = useState(false);
  const [visibleCols, setVisibleCols] = useState<Record<MarketColumnKey, boolean>>(
    DEFAULT_VISIBLE_COLUMNS,
  );
  const colsRef = useRef<HTMLDivElement | null>(null);
  const bentoRef = useRef<HTMLElement | null>(null);
  const urlHydratedRef = useRef(false);

  const scrollToBentoPlate = (idx: number) => {
    const el = bentoRef.current;
    if (!el) return;
    const plate = el.children[idx] as HTMLElement | undefined;
    if (plate) {
      el.scrollTo({ left: plate.offsetLeft, behavior: 'smooth' });
    }
    setActiveBentoIdx(idx);
  };

  const market = useMarketData(activeWindow);
  const {
    data,
    loading: initialLoading,
    isWindowPending,
    hasLiveData,
    syncing,
    feedback,
    lastLiveFlashMs,
    watchlist,
    toggleWatch,
    syncHeav3ns,
  } = market;
  const pulse = data.global;
  const schedule = data.schedule;
  const [sseFlashing, setSseFlashing] = useState(false);

  useEffect(() => {
    if (!lastLiveFlashMs) return;
    setSseFlashing(true);
    const id = setTimeout(() => setSseFlashing(false), 1600);
    return () => clearTimeout(id);
  }, [lastLiveFlashMs]);

  useEffect(() => {
    setVisibleCols(readStoredColumns());
    if (typeof window === 'undefined') return;
    const params = new URLSearchParams(window.location.search);
    const w = params.get('window');
    if (w === '24h' || w === '7d' || w === '30d' || w === 'all') setActiveWindow(w);
    const cap = params.get('cap');
    if (cap === 'raw' || cap === 'raw_cap') setValuationMode('raw_cap');
    const view = params.get('view');
    if (view === 'venues') setGranularity('venues');
    const cat = params.get('cat');
    if (
      cat === 'all' ||
      cat === 'watchlist' ||
      cat === 'flagship' ||
      cat === 'subscription_hub' ||
      cat === 'fast_router' ||
      cat === 'local_custom' ||
      cat === 'efficiency_leader' ||
      cat === 'spend_trap'
    ) {
      setCategory(cat);
    }
    const q = params.get('q');
    if (q) setSearchQuery(q);
    urlHydratedRef.current = true;
  }, []);

  useEffect(() => {
    if (typeof window === 'undefined' || !urlHydratedRef.current) return;
    const params = new URLSearchParams();
    if (activeWindow !== 'all') params.set('window', activeWindow);
    if (valuationMode === 'raw_cap') params.set('cap', 'raw');
    if (granularity === 'venues') params.set('view', 'venues');
    if (category !== 'all') params.set('cat', category);
    if (searchQuery.trim()) params.set('q', searchQuery.trim());
    const qs = params.toString();
    const targetUrl = qs ? `${window.location.pathname}?${qs}` : window.location.pathname;
    if (`${window.location.pathname}${window.location.search}` !== targetUrl) {
      window.history.replaceState(null, '', targetUrl);
    }
  }, [activeWindow, valuationMode, granularity, category, searchQuery]);

  useEffect(() => {
    if (!columnsOpen) return;
    const onPointerDown = (e: MouseEvent) => {
      if (colsRef.current && !colsRef.current.contains(e.target as Node)) {
        setColumnsOpen(false);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setColumnsOpen(false);
    };
    document.addEventListener('mousedown', onPointerDown);
    document.addEventListener('keydown', onKeyDown);
    return () => {
      document.removeEventListener('mousedown', onPointerDown);
      document.removeEventListener('keydown', onKeyDown);
    };
  }, [columnsOpen]);

  const toggleColumn = (key: MarketColumnKey) => {
    setVisibleCols((prev) => {
      const next = { ...prev, [key]: !prev[key] };
      try {
        window.localStorage.setItem(COLUMNS_STORAGE_KEY, JSON.stringify(next));
      } catch {
        // Ignore storage errors
      }
      return next;
    });
  };

  const applyPreset = (preset: 'classic' | 'economics' | 'latency' | 'cache') => {
    const next: Record<MarketColumnKey, boolean> =
      preset === 'classic'
        ? { ...DEFAULT_VISIBLE_COLUMNS }
        : preset === 'economics'
          ? {
              velocity: true,
              ship_rate: true,
              momentum: false,
              verified_cap: true,
              volume: true,
              cache_supply: true,
              latency: false,
              sparkline: true,
            }
          : preset === 'latency'
            ? {
                velocity: true,
                ship_rate: true,
                momentum: true,
                verified_cap: false,
                volume: false,
                cache_supply: false,
                latency: true,
                sparkline: true,
              }
            : {
                velocity: false,
                ship_rate: true,
                momentum: false,
                verified_cap: true,
                volume: true,
                cache_supply: true,
                latency: true,
                sparkline: false,
              };
    setVisibleCols(next);
    try {
      window.localStorage.setItem(COLUMNS_STORAGE_KEY, JSON.stringify(next));
    } catch {
      // Ignore storage errors
    }
  };

  const resetColumns = () => {
    setVisibleCols({ ...DEFAULT_VISIBLE_COLUMNS });
    try {
      window.localStorage.removeItem(COLUMNS_STORAGE_KEY);
    } catch {
      // Ignore storage errors
    }
  };

  const baseRows = useMemo<UnifiedMarketRow[]>(() => {
    if (granularity === 'assets') {
      return data.assets.map((a) => assetToRow(a, valuationMode));
    }
    return data.venues.map((v) => venueToRow(v, valuationMode));
  }, [data.assets, data.venues, granularity, valuationMode]);

  const watchlistSet = useMemo(() => new Set(watchlist), [watchlist]);

  const categoryCounts = useMemo(() => {
    return {
      all: baseRows.length,
      watchlist: baseRows.filter((a) => watchlistSet.has(a.watchId)).length,
      flagship: baseRows.filter((a) => a.providerTier === 'flagship').length,
      subscription_hub: baseRows.filter((a) => a.providerTier === 'subscription_hub').length,
      fast_router: baseRows.filter((a) => a.providerTier === 'fast_router').length,
      local_custom: baseRows.filter((a) => a.providerTier === 'local_custom' || a.isLocal).length,
      efficiency_leader: baseRows.filter((a) => a.efficiencyQuadrant === 'efficiency_leader').length,
      spend_trap: baseRows.filter((a) => a.efficiencyQuadrant === 'spend_trap').length,
    };
  }, [baseRows, watchlistSet]);

  const filteredRows = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    const list = baseRows.filter((row) => {
      if (category === 'watchlist' && !watchlistSet.has(row.watchId)) return false;
      if (category === 'flagship' && row.providerTier !== 'flagship') return false;
      if (category === 'subscription_hub' && row.providerTier !== 'subscription_hub') return false;
      if (category === 'fast_router' && row.providerTier !== 'fast_router') return false;
      if (category === 'local_custom' && row.providerTier !== 'local_custom' && !row.isLocal) {
        return false;
      }
      if (category === 'efficiency_leader' && row.efficiencyQuadrant !== 'efficiency_leader') {
        return false;
      }
      if (category === 'spend_trap' && row.efficiencyQuadrant !== 'spend_trap') return false;
      if (!q) return true;
      return (
        row.displayName.toLowerCase().includes(q) ||
        row.ticker.toLowerCase().includes(q) ||
        row.slug.toLowerCase().includes(q) ||
        row.providerDisplayName.toLowerCase().includes(q) ||
        row.providerId.toLowerCase().includes(q) ||
        row.modelRole.toLowerCase().includes(q)
      );
    });

    const factor = sortDir === 'asc' ? 1 : -1;
    return [...list].sort((a, b) => {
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
  }, [baseRows, category, searchQuery, sortKey, sortDir, valuationMode, watchlistSet]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey || e.altKey) return;
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || tag === 'BUTTON') return;
      if (document.querySelector('[role="dialog"]')) return;
      if (filteredRows.length === 0) return;

      if (e.key === 'j') {
        e.preventDefault();
        setKbdIdx((prev) => {
          const next = Math.min(filteredRows.length - 1, prev + 1);
          setExpandedKey(filteredRows[next].rowKey);
          return next;
        });
      } else if (e.key === 'k') {
        e.preventDefault();
        setKbdIdx((prev) => {
          const next = Math.max(0, prev <= 0 ? 0 : prev - 1);
          setExpandedKey(filteredRows[next].rowKey);
          return next;
        });
      } else if (e.key === 's' && kbdIdx >= 0 && kbdIdx < filteredRows.length) {
        e.preventDefault();
        toggleWatch(filteredRows[kbdIdx].watchId);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [filteredRows, kbdIdx, toggleWatch]);

  const moversList = useMemo(() => {
    const venueRows = data.venues.map((v) => venueToRow(v, valuationMode));
    if (moversTab === 'fastest') {
      return [...venueRows]
        .filter((a) => a.p50Ms > 0)
        .sort((a, b) => a.p50Ms - b.p50Ms)
        .slice(0, 3);
    }
    if (moversTab === 'inversions') {
      return [...venueRows]
        .sort(
          (a, b) =>
            Math.abs(b.capInversionDelta) - Math.abs(a.capInversionDelta) ||
            b.zenithScore - a.zenithScore,
        )
        .slice(0, 3);
    }
    return [...venueRows]
      .sort((a, b) => b.momentumDelta - a.momentumDelta || b.zenithScore - a.zenithScore)
      .slice(0, 3);
  }, [data.venues, moversTab, valuationMode]);

  const handleSort = (key: MarketSortKey) => {
    if (sortKey === key) {
      setSortDir((d) => (d === 'asc' ? 'desc' : 'asc'));
    } else {
      setSortKey(key);
      setSortDir(key === 'rank' || key === 'name' || key === 'latency' ? 'asc' : 'desc');
    }
  };

  const watchlistPortfolio = useMemo(() => {
    const watched = baseRows.filter((r) => watchlistSet.has(r.watchId));
    if (watched.length === 0) return null;
    const turns = watched.reduce((s, r) => s + r.turns, 0);
    const wSum = Math.max(1, turns);
    const totalCap = watched.reduce((s, r) => s + r.verifiedTokenCap, 0);
    const blendedShip =
      watched.reduce((s, r) => s + r.verifiedShipRatePct * r.turns, 0) / wSum;
    const weightedP50 =
      watched.reduce((s, r) => s + r.p50Ms * r.turns, 0) / wSum;
    const qs = new URLSearchParams();
    const letters = ['a', 'b', 'c', 'd'];
    watched.slice(0, 4).forEach((r, i) => qs.set(letters[i], r.slug));
    return {
      count: watched.length,
      turns,
      totalCap,
      blendedShip,
      weightedP50,
      compareHref: `/compare?${qs.toString()}`,
    };
  }, [baseRows, watchlistSet]);

  const topRawAsset = useMemo(
    () => [...baseRows].sort((a, b) => a.rankRawCap - b.rankRawCap)[0] ?? null,
    [baseRows],
  );

  const visibleColCount = 3 + Object.values(visibleCols).filter(Boolean).length;
  const verifiedShipsCount =
    typeof pulse.total_verified_shipped_turns === 'number' &&
    (pulse.total_verified_shipped_turns > 0 || pulse.blended_ship_rate_pct === 0)
      ? pulse.total_verified_shipped_turns
      : Math.round((pulse.blended_ship_rate_pct / 100) * pulse.total_turns);
  const latestTelemetryStamp = formatTelemetryUtcStamp(
    pulse.last_event_at_ms ?? schedule.last_ingest_at_ms,
  );
  const showExactCacheDelta =
    typeof pulse.exact_cache_hit_pct === 'number' &&
    Number.isFinite(pulse.exact_cache_hit_pct) &&
    Math.abs(pulse.exact_cache_hit_pct - pulse.blended_cache_hit_pct) >= 0.5;
  const exactVolumeMeteringPct =
    typeof pulse.exact_token_volume_pct === 'number' &&
    Number.isFinite(pulse.exact_token_volume_pct)
      ? pulse.exact_token_volume_pct
      : pulse.exact_token_metering_rate_pct;
  const showExactMeteringDisclosure =
    typeof exactVolumeMeteringPct === 'number' &&
    Number.isFinite(exactVolumeMeteringPct) &&
    pulse.total_raw_token_volume > 0 &&
    exactVolumeMeteringPct < 99.5;
  const isMultiHarness =
    typeof pulse.observed_harnesses_count === 'number' &&
    pulse.observed_harnesses_count > 1 &&
    typeof pulse.native_heav3ns_turns === 'number' &&
    pulse.native_heav3ns_turns < pulse.total_turns;

  const inspectRow = (rowKey: string) => {
    setExpandedKey((curr) => (curr === rowKey ? null : rowKey));
  };

  const sentimentForGauge = {
    score: pulse.sentiment.score,
    label: (pulse.sentiment.label as
      | 'Peak Velocity'
      | 'High Efficiency'
      | 'Balanced'
      | 'Cache Friction'
      | 'Token Thrashing') || 'Balanced',
    tone: (pulse.sentiment.tone as 'emerald' | 'lime' | 'amber' | 'coral' | 'crimson') || 'amber',
    shipComponent: pulse.sentiment.ship_component,
    cacheComponent: pulse.sentiment.cache_component,
    speedComponent: pulse.sentiment.speed_component,
    hygieneComponent: pulse.sentiment.hygiene_component,
  };

  return (
    <main id="main" className="cmc-page">
      {/* 1. CoinMarketCap-Style Global Tokenomics Ticker Ribbon */}
      <div className="cmc-ribbon" role="region" aria-label="Global AI model tokenomics metrics">
        <div className="cmc-ribbon__inner">
          <div className="cmc-ribbon__metrics">
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Models:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--accent">
                {initialLoading ? '—' : pulse.observed_models}
              </span>
              <Link href="/providers" className="cmc-ribbon__k cmc-ribbon__link-inline">
                · {initialLoading ? '—' : pulse.observed_providers}/{pulse.factory_providers_count} active providers
              </Link>
            </span>

            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Verified Cap:</span>
              <span className="cmc-ribbon__v">
                {initialLoading ? '—' : formatCompactTokens(pulse.total_verified_token_cap)}
              </span>
              {!initialLoading && (
                <span
                  className="cmc-ribbon__v cmc-ribbon__v--up"
                  title={`${verifiedShipsCount.toLocaleString()} verified ships / ${pulse.total_turns.toLocaleString()} turns`}
                >
                  {pulse.blended_ship_rate_pct.toFixed(1)}% ship
                </span>
              )}
            </span>

            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Token Vol:</span>
              <span className="cmc-ribbon__v">
                {initialLoading ? '—' : formatCompactTokens(pulse.total_raw_token_volume)}
              </span>
              {!initialLoading && (
                <span className="cmc-ribbon__k">({pulse.total_turns.toLocaleString()} turns)</span>
              )}
            </span>

            {pulse.top_dominance.length > 0 && (
              <span className="cmc-ribbon__stat">
                <span className="cmc-ribbon__k">Dominance:</span>
                <span className="cmc-ribbon__v cmc-ribbon__v--accent">
                  {pulse.top_dominance
                    .slice(0, 2)
                    .map((d) => `${d.monogram} ${d.verified_share_pct.toFixed(1)}%`)
                    .join(' · ')}
                </span>
              </span>
            )}

            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">KV Cache:</span>
              <span
                className="cmc-ribbon__v"
                title={
                  showExactCacheDelta && pulse.exact_cache_hit_pct != null
                    ? `Exact provider-metered KV cache hit rate: ${pulse.exact_cache_hit_pct.toFixed(1)}%`
                    : undefined
                }
              >
                {pulse.blended_cache_hit_pct.toFixed(1)}%
              </span>
              <span className="cmc-ribbon__k">· p50 {formatLatencyMs(pulse.median_turn_ms)}</span>
            </span>
          </div>

          <div className="cmc-ribbon__right">
            <MarketOmnibox assets={data.assets} exchanges={data.exchanges} />
            <span className={`cmc-live-pill ${sseFlashing ? 'is-flashing' : ''}`}>
              <span
                className={`cmc-live-dot ${hasLiveData ? '' : 'cmc-live-dot--shard'}`}
                aria-hidden="true"
              />
              {hasLiveData ? `Live · Rev #${schedule.revision}` : `GLXB · Rev #${schedule.revision}`}
            </span>
            <Link href="/providers" className="cmc-ribbon__analytics-link">
              <span>Providers</span>
              <Icon name="arrow-right" />
            </Link>
          </div>
        </div>
      </div>

      <MarketSubNav
        active="models"
        counts={{
          models: data.assets.length,
          exchanges: data.exchanges.length,
          categories: data.categories?.length ?? 0,
        }}
      />

      <div className="cmc-wrap">
        {/* 2. Compact Title Strip & Valuation Mode Switch */}
        <header className="cmc-head">
          <div className="cmc-head__row">
            <div>
              <h1 className="cmc-head__title">
                Today&rsquo;s AI Model Tokenomics by{' '}
                {valuationMode === 'verified_cap' ? 'Verified Cap' : 'Raw Token Cap'}
              </h1>
              {initialLoading ? (
                <p className="cmc-head__lede">
                  Syncing live <code>HEAV3NS-MICRO</code> tokenomics across{' '}
                  <Link href="/providers" className="cmc-inline-link">
                    {pulse.factory_providers_count} tracked providers
                  </Link>
                  …
                </p>
              ) : (
              <p className={`cmc-head__lede ${ledeExpanded ? 'is-expanded' : ''}`}>
                Global observed volume is{' '}
                <span className="cmc-mono">
                  {formatCompactTokens(pulse.total_raw_token_volume)} tok
                </span>
                {showExactMeteringDisclosure && (
                  <> ({exactVolumeMeteringPct?.toFixed(0)}% provider-metered)</>
                )}{' '}
                across{' '}
                <span className="cmc-mono">{pulse.total_turns.toLocaleString()}</span>{' '}
                {isMultiHarness ? (
                  <>
                    verified turns ({pulse.observed_harnesses_count} harnesses)
                  </>
                ) : (
                  <>
                    real <code>HEAV3NS-MICRO</code> turns
                  </>
                )}
                <span className="cmc-head__lede-extra">
                  {' '}
                  on{' '}
                  <Link href="/providers" className="cmc-inline-link">
                    {pulse.observed_providers} active of {pulse.factory_providers_count} tracked
                    providers
                  </Link>
                  , with{' '}
                  <strong
                    title={`${verifiedShipsCount.toLocaleString()} verified ships out of ${pulse.total_turns.toLocaleString()} observed turns`}
                  >
                    {pulse.blended_ship_rate_pct.toFixed(1)}%
                  </strong>{' '}
                  verified ship efficiency and{' '}
                  <strong
                    title={
                      showExactCacheDelta && pulse.exact_cache_hit_pct != null
                        ? `Exact provider-metered prompts: ${pulse.exact_cache_hit_pct.toFixed(1)}% KV-cache reuse`
                        : undefined
                    }
                  >
                    {pulse.blended_cache_hit_pct.toFixed(1)}%
                  </strong>{' '}
                  KV-cache supply reuse
                  {showExactCacheDelta && pulse.exact_cache_hit_pct != null && (
                    <> ({pulse.exact_cache_hit_pct.toFixed(1)}% exact-metered)</>
                  )}
                  {latestTelemetryStamp && (
                    <>
                      {' '}
                      · latest turn <span className="cmc-mono">{latestTelemetryStamp}</span>
                    </>
                  )}
                </span>
                .{' '}
                <button
                  type="button"
                  className="cmc-head__lede-toggle"
                  aria-expanded={ledeExpanded}
                  onClick={() => setLedeExpanded((v) => !v)}
                >
                  {ledeExpanded ? 'Less' : 'Read more'}
                </button>
              </p>
              )}
            </div>

            <div className="cmc-head__controls">
              <div className="cmc-mode-seg" role="group" aria-label="Tokenomics valuation model">
                <button
                  type="button"
                  className={valuationMode === 'verified_cap' ? 'is-active' : ''}
                  aria-pressed={valuationMode === 'verified_cap'}
                  onClick={() => {
                    startTransition(() => {
                      setValuationMode('verified_cap');
                      setSortKey('rank');
                      setSortDir('asc');
                    });
                  }}
                >
                  Verified Token Cap
                </button>
                <button
                  type="button"
                  className={valuationMode === 'raw_cap' ? 'is-active is-raw' : ''}
                  aria-pressed={valuationMode === 'raw_cap'}
                  onClick={() => {
                    startTransition(() => {
                      setValuationMode('raw_cap');
                      setSortKey('rank');
                      setSortDir('asc');
                    });
                  }}
                >
                  Raw Token Cap
                </button>
              </div>

              <div className="cmc-head__action-row">
                <button
                  type="button"
                  className="cmc-action-btn"
                  disabled={syncing}
                  onClick={() => void syncHeav3ns()}
                  title="Sync real HEAV3NS-MICRO receipts into the live telemetry kernel"
                >
                  <RefreshIcon spinning={syncing} />
                  {syncing ? 'Syncing…' : 'Sync'}
                </button>

                <Link href="/providers" className="cmc-action-btn cmc-action-btn--hide-sm">
                  Providers ({pulse.factory_providers_count})
                </Link>

                <Link href="/analytics" className="cmc-action-btn cmc-action-btn--pink">
                  Analytics Suite <Icon name="arrow-right" />
                </Link>
              </div>
            </div>
          </div>

          {feedback && (
            <p
              className={`cmc-feedback ${feedback.tone === 'ok' ? 'cmc-feedback--ok' : ''}`}
              role="status"
            >
              {feedback.message}
            </p>
          )}
        </header>

        {/* 3. 4-Plate CoinMarketCap Overview Bento Strip */}
        <section
          ref={bentoRef}
          className="cmc-bento"
          aria-label="Tokenomics market overview"
          onScroll={() => {
            const el = bentoRef.current;
            if (!el || el.scrollWidth <= el.clientWidth) return;
            const plateW = (el.children[0] as HTMLElement | undefined)?.offsetWidth ?? el.clientWidth;
            const idx = Math.max(0, Math.min(3, Math.round(el.scrollLeft / Math.max(1, plateW + 10))));
            setActiveBentoIdx(idx);
          }}
        >
          {/* Plate 1: Verified Token Cap + Trajectory Sparkline */}
          <article className="cmc-plate">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">Verified Token Cap</h2>
              <span
                className={`cmc-plate__badge ${
                  pulse.global_sparkline_delta > 0.4
                    ? 'cmc-plate__badge--up'
                    : pulse.global_sparkline_delta < -0.4
                      ? 'cmc-plate__badge--down'
                      : 'cmc-plate__badge--neutral'
                }`}
              >
                <TrendTriangle
                  dir={
                    pulse.global_sparkline_delta > 0.4
                      ? 'up'
                      : pulse.global_sparkline_delta < -0.4
                        ? 'down'
                        : 'flat'
                  }
                />
                Vel {pulse.global_sparkline_delta >= 0 ? '+' : ''}
                {pulse.global_sparkline_delta.toFixed(1)} pts
              </span>
            </div>

            <div className="cmc-plate__big">
              {initialLoading ? (
                <span className="cmc-skel cmc-skel--big" aria-label="Loading Verified Token Cap" />
              ) : (
                <>
                  {formatCompactTokens(pulse.total_verified_token_cap)}
                  <span className="cmc-plate__unit">vTOK</span>
                </>
              )}
            </div>

            <div className="cmc-plate__spark">
              <MiniSparkline
                values={pulse.global_sparkline}
                tone={
                  pulse.global_sparkline_delta > 0.4
                    ? 'up'
                    : pulse.global_sparkline_delta < -0.4
                      ? 'down'
                      : 'up'
                }
                width={260}
                height={44}
                showArea
                label="Verified Token Cap trajectory"
              />
            </div>

            <div className="cmc-plate__foot">
              <span
                title={
                  pulse.estimated_waste_usd > 0
                    ? `Exact observed non-shipped metered spend: ${formatUsdPrice(pulse.estimated_waste_usd, 'metered')}`
                    : 'Zero observed non-shipped metered spend'
                }
              >
                Metered <strong>${pulse.total_metered_usd.toFixed(2)}</strong>
                {pulse.estimated_waste_usd > 0 && (
                  <> · {formatUsdPrice(pulse.estimated_waste_usd, 'metered')} waste</>
                )}
              </span>
              <span>
                Diff <strong>{pulse.total_verified_lines.toLocaleString()} ln</strong>
              </span>
            </div>
          </article>

          {/* Plate 2: Velocity Sentiment Index */}
          <article className="cmc-plate">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">Velocity Sentiment</h2>
              <span className="cmc-plate__badge cmc-plate__badge--neutral">0–100 Index</span>
            </div>

            <SentimentArcGauge sentiment={sentimentForGauge} />

            <div className="cmc-gauge-pills">
              <div className="cmc-gauge-pill">
                <span>Ship</span>
                <strong>{pulse.sentiment.ship_component}/45</strong>
              </div>
              <div className="cmc-gauge-pill">
                <span>Cache</span>
                <strong>{pulse.sentiment.cache_component}/25</strong>
              </div>
              <div className="cmc-gauge-pill">
                <span>Speed</span>
                <strong>{pulse.sentiment.speed_component}/15</strong>
              </div>
              <div className="cmc-gauge-pill">
                <span>Hygiene</span>
                <strong>{pulse.sentiment.hygiene_component}/15</strong>
              </div>
            </div>
          </article>

          {/* Plate 3: Dominance & Billing */}
          <article className="cmc-plate">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">Provider Dominance</h2>
              <Link href="/providers" className="cmc-plate__badge cmc-plate__badge--neutral cmc-plate__badge-link">
                {pulse.observed_providers} / {pulse.factory_providers_count} live
              </Link>
            </div>

            <div>
              <div
                className="cmc-dom-bar"
                role="img"
                aria-label={`Deployment split: Cloud ${Math.round(pulse.cloud_ship_share_pct)}%, Subscription ${Math.round(pulse.subscription_ship_share_pct)}%, Local $0 ${Math.round(pulse.local_ship_share_pct)}%`}
              >
                <span
                  className="cmc-dom-bar__cloud"
                  style={{ width: `${Math.max(4, pulse.cloud_ship_share_pct)}%` }}
                />
                <span
                  className="cmc-dom-bar__sub"
                  style={{ width: `${Math.max(0, pulse.subscription_ship_share_pct)}%` }}
                />
                <span
                  className="cmc-dom-bar__local"
                  style={{ width: `${Math.max(0, pulse.local_ship_share_pct)}%` }}
                />
              </div>
              <div className="cmc-dom-legend" style={{ marginTop: 7 }}>
                <span>
                  <i className="cmc-dot" style={{ background: '#3b63f6' }} />
                  Cloud {Math.round(pulse.cloud_ship_share_pct)}%
                </span>
                <span>
                  <i className="cmc-dot" style={{ background: '#ff4fa3' }} />
                  Sub {Math.round(pulse.subscription_ship_share_pct)}%
                </span>
                <span>
                  <i className="cmc-dot" style={{ background: '#30d158' }} />
                  Local {Math.round(pulse.local_ship_share_pct)}%
                </span>
              </div>
            </div>

            <div className="cmc-dom-providers">
              {pulse.top_dominance.slice(0, 3).map((d) => (
                <Link
                  key={d.provider}
                  href={`/providers/${d.provider}`}
                  className="cmc-dom-prov cmc-dom-prov--link"
                >
                  <span className="cmc-dom-prov__name">
                    <i className="cmc-dot" style={{ background: d.color_hex }} />
                    {d.display_name}
                  </span>
                  <span className="cmc-dom-prov__val">{d.verified_share_pct.toFixed(1)}%</span>
                </Link>
              ))}
            </div>
          </article>

          {/* Plate 4: Trending / Fastest / Cap Inversions */}
          <article className="cmc-plate">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">Market Movers</h2>
              <div className="cmc-mini-tabs" role="tablist" aria-label="Mover lens">
                {(
                  [
                    { id: 'trending', label: 'Top' },
                    { id: 'fastest', label: 'Fast' },
                    { id: 'inversions', label: 'Flip' },
                  ] as const
                ).map((t) => (
                  <button
                    key={t.id}
                    type="button"
                    role="tab"
                    aria-selected={moversTab === t.id}
                    className={moversTab === t.id ? 'is-active' : ''}
                    onClick={() => setMoversTab(t.id)}
                  >
                    {t.label}
                  </button>
                ))}
              </div>
            </div>

            <div className="cmc-mover-list">
              {moversList.map((row, idx) => {
                let metricText = `${row.zenithScore.toFixed(1)} vel`;
                let metricTone = 'cmc-mover-metric--accent';
                if (moversTab === 'fastest') {
                  metricText = formatLatencyMs(row.p50Ms);
                  metricTone = 'cmc-mover-metric--up';
                } else if (moversTab === 'inversions') {
                  metricText =
                    row.capInversionDelta > 0
                      ? `+${row.capInversionDelta} rank`
                      : row.capInversionDelta < 0
                        ? `${row.capInversionDelta} rank`
                        : '0 rank';
                  metricTone =
                    row.capInversionDelta > 0
                      ? 'cmc-mover-metric--up'
                      : row.capInversionDelta < 0
                        ? 'cmc-mover-metric--down'
                        : 'cmc-mover-metric--accent';
                } else if (row.momentumDelta !== 0) {
                  metricText = `${row.momentumDelta > 0 ? '+' : ''}${row.momentumDelta.toFixed(1)}`;
                  metricTone =
                    row.momentumDelta > 0 ? 'cmc-mover-metric--up' : 'cmc-mover-metric--down';
                }

                return (
                  <Link
                    key={row.rowKey}
                    href={`/models/${row.slug}`}
                    className="cmc-mover-row"
                  >
                    <span className="cmc-mover-row__left">
                      <span className="cmc-mover-rank">{idx + 1}</span>
                      <span
                        className="cmc-monogram cmc-monogram--sm"
                        style={{ background: row.providerColor }}
                      >
                        {row.providerMonogram}
                      </span>
                      <span className="cmc-mover-name">{row.displayName}</span>
                    </span>
                    <span className={`cmc-mover-metric ${metricTone}`}>{metricText}</span>
                  </Link>
                );
              })}
            </div>
          </article>
        </section>

        {/* Mobile Bento Carousel Indicator / Quick Switcher */}
        <div className="cmc-bento-nav" role="tablist" aria-label="Overview cards">
          {(['Verified Cap', 'Sentiment', 'Dominance', 'Movers'] as const).map((label, idx) => (
            <button
              key={label}
              type="button"
              role="tab"
              aria-selected={activeBentoIdx === idx}
              className={`cmc-bento-nav__btn ${activeBentoIdx === idx ? 'is-active' : ''}`}
              onClick={() => scrollToBentoPlate(idx)}
            >
              {label}
            </button>
          ))}
        </div>

        {/* 3B. Consolidated Single-Row Live Trading Floor Ticker */}
        <NasdaqFloorTickers data={data} hasLiveData={hasLiveData} sseFlashing={sseFlashing} />

        {/* 4. Category Pills, Assets/Venues Toggle, Window Selector, Search & Columns Toolbar */}
        <section className="cmc-toolbar" aria-label="Filter and customize tokenomics table">
          <div className="cmc-cats" role="tablist" aria-label="Model categories">
            {(
              [
                { id: 'all', label: granularity === 'assets' ? 'All Models' : 'All Venues', count: categoryCounts.all },
                { id: 'watchlist', label: 'Watchlist', count: categoryCounts.watchlist, star: true },
                { id: 'flagship', label: 'Direct Labs', count: categoryCounts.flagship },
                { id: 'subscription_hub', label: 'Subscriptions', count: categoryCounts.subscription_hub },
                { id: 'fast_router', label: 'Fast & Hubs', count: categoryCounts.fast_router },
                { id: 'local_custom', label: 'Local $0', count: categoryCounts.local_custom },
                { id: 'efficiency_leader', label: 'Efficiency Leaders', count: categoryCounts.efficiency_leader },
                { id: 'spend_trap', label: 'Spend Traps', count: categoryCounts.spend_trap },
              ] as Array<{
                id: MarketCategoryFilter;
                label: string;
                count: number;
                star?: boolean;
              }>
            ).map((pill) => (
              <button
                key={pill.id}
                type="button"
                role="tab"
                aria-selected={category === pill.id}
                className={`cmc-cat-pill ${category === pill.id ? 'is-active' : ''}`}
                onClick={() => setCategory(pill.id)}
              >
                {pill.star && <StarIcon filled={category === 'watchlist' || pill.count > 0} />}
                <span>{pill.label}</span>
                <span className="cmc-cat-pill__count">{pill.count}</span>
              </button>
            ))}
          </div>

          <div className="cmc-tools-right">
            <div className="cmc-win-seg" role="group" aria-label="Row granularity">
              <button
                type="button"
                className={granularity === 'assets' ? 'is-active' : ''}
                aria-pressed={granularity === 'assets'}
                onClick={() => {
                  startTransition(() => {
                    setGranularity('assets');
                    setExpandedKey(null);
                  });
                }}
                title="Consolidate multi-provider models into canonical assets with cross-provider arbitrage"
              >
                Assets
              </button>
              <button
                type="button"
                className={granularity === 'venues' ? 'is-active' : ''}
                aria-pressed={granularity === 'venues'}
                onClick={() => {
                  startTransition(() => {
                    setGranularity('venues');
                    setExpandedKey(null);
                  });
                }}
                title="List every Model @ Provider execution pair separately"
              >
                Venues
              </button>
            </div>

            <div className="cmc-win-seg" role="group" aria-label="Observation window">
              {WINDOW_TABS.map((w) => (
                <button
                  key={w.id}
                  type="button"
                  className={activeWindow === w.id ? 'is-active' : ''}
                  aria-pressed={activeWindow === w.id}
                  onClick={() => startTransition(() => setActiveWindow(w.id))}
                >
                  {w.label}
                </button>
              ))}
            </div>

            <label className="cmc-search" htmlFor="cmc-table-search">
              <SearchIcon />
              <input
                id="cmc-table-search"
                name="q"
                type="search"
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                placeholder="Search models, tickers…"
                aria-label="Search models by name, ticker, or provider"
              />
            </label>

            <Link href="/compare" className="cmc-action-btn cmc-action-btn--hide-sm">
              Compare
            </Link>

            <div className="cmc-cols-wrap" ref={colsRef}>
              <button
                type="button"
                className="cmc-action-btn"
                aria-expanded={columnsOpen}
                onClick={() => setColumnsOpen((v) => !v)}
              >
                <SlidersIcon />
                Columns
              </button>
              {columnsOpen && (
                <div className="cmc-cols-popover" role="dialog" aria-label="Customize columns">
                  <div className="cmc-cols-popover__head">
                    <span>Customize Columns</span>
                    <button
                      type="button"
                      className="cmc-cols-popover__reset"
                      onClick={resetColumns}
                    >
                      Reset
                    </button>
                  </div>
                  <div className="cmc-converter__presets" style={{ marginBottom: 8 }}>
                    {(
                      [
                        ['classic', 'Classic'],
                        ['economics', 'Economics'],
                        ['latency', 'Latency'],
                        ['cache', 'Cache'],
                      ] as const
                    ).map(([id, label]) => (
                      <button
                        key={id}
                        type="button"
                        className="cmc-converter__preset"
                        onClick={() => applyPreset(id)}
                      >
                        {label}
                      </button>
                    ))}
                  </div>
                  <div className="cmc-cols-list">
                    {COLUMN_LABELS.map((col) => (
                      <label key={col.key} className="cmc-cols-item">
                        <input
                          type="checkbox"
                          checked={visibleCols[col.key]}
                          onChange={() => toggleColumn(col.key)}
                        />
                        <span>{col.label}</span>
                      </label>
                    ))}
                  </div>
                </div>
              )}
            </div>
          </div>
        </section>

        {/* 5. Main CoinMarketCap-Style Tokenomics Market Cap Table */}
        <section
          className={`cmc-table-plate ${isWindowPending ? 'is-updating' : ''}`}
          aria-label="Model tokenomics market cap table"
          aria-busy={isWindowPending}
        >
          {category === 'watchlist' && watchlistPortfolio && (
            <div className="cmc-watchlist-bar" role="region" aria-label="Watchlist portfolio summary">
              <div className="cmc-watchlist-bar__stats">
                <span>
                  Watchlist Portfolio: <strong>{watchlistPortfolio.count}</strong> pinned
                </span>
                <span>
                  Verified Cap{' '}
                  <strong>{formatCompactTokens(watchlistPortfolio.totalCap)} vTOK</strong>
                </span>
                <span>
                  Blended Ship <strong>{watchlistPortfolio.blendedShip.toFixed(1)}%</strong>
                </span>
                <span>
                  Weighted p50 <strong>{formatLatencyMs(watchlistPortfolio.weightedP50)}</strong>
                </span>
              </div>
              <Link href={watchlistPortfolio.compareHref} className="cmc-drawer__link cmc-drawer__link--primary">
                <span>Compare Watched</span>
                <Icon name="arrow-right" />
              </Link>
            </div>
          )}

          {valuationMode === 'raw_cap' && topRawAsset && (
            <div className="cmc-inversion-banner" role="status">
              <span>
                <strong>Raw Token Cap mode active:</strong>{' '}
                <code>{topRawAsset.displayName}</code> ({topRawAsset.ticker}) leads raw volume at{' '}
                <strong>{formatCompactTokens(topRawAsset.rawTokenVolume)} tok</strong> (
                {topRawAsset.verifiedShipRatePct.toFixed(0)}% verified ship rate). Flip back to
                Verified Token Cap to penalize unshipped token burn.
              </span>
              <button type="button" onClick={() => setValuationMode('verified_cap')}>
                Restore Verified Token Cap
              </button>
            </div>
          )}

          <div className="cmc-table-mobile-hint" aria-hidden="true">
            <span>Tap a row to inspect venues</span>
            <span>Swipe metrics →</span>
          </div>

          <div className="cmc-table-scroll">
            <table className="cmc-table">
              <thead>
                <tr>
                  <th className="is-center cmc-col-star" style={{ width: 40 }} aria-label="Watchlist" />
                  <th
                    className="is-center cmc-col-rank"
                    style={{ width: 58 }}
                    aria-sort={
                      sortKey === 'rank'
                        ? sortDir === 'asc'
                          ? 'ascending'
                          : 'descending'
                        : 'none'
                    }
                  >
                    <button
                      type="button"
                      className="cmc-th-btn"
                      onClick={() => handleSort('rank')}
                    >
                      #
                      <SortCaret active={sortKey === 'rank'} dir={sortDir} />
                    </button>
                  </th>
                  <th
                    className="is-left cmc-col-name"
                    aria-sort={
                      sortKey === 'name'
                        ? sortDir === 'asc'
                          ? 'ascending'
                          : 'descending'
                        : 'none'
                    }
                  >
                    <button
                      type="button"
                      className="cmc-th-btn"
                      onClick={() => handleSort('name')}
                    >
                      Name
                      <SortCaret active={sortKey === 'name'} dir={sortDir} />
                    </button>
                  </th>

                  {visibleCols.velocity && (
                    <th
                      aria-sort={
                        sortKey === 'velocity'
                          ? sortDir === 'asc'
                            ? 'ascending'
                            : 'descending'
                          : 'none'
                      }
                    >
                      <button
                        type="button"
                        className="cmc-th-btn"
                        onClick={() => handleSort('velocity')}
                      >
                        Velocity / Cost
                        <SortCaret active={sortKey === 'velocity'} dir={sortDir} />
                      </button>
                    </th>
                  )}

                  {visibleCols.ship_rate && (
                    <th
                      aria-sort={
                        sortKey === 'ship_rate'
                          ? sortDir === 'asc'
                            ? 'ascending'
                            : 'descending'
                          : 'none'
                      }
                    >
                      <button
                        type="button"
                        className="cmc-th-btn"
                        onClick={() => handleSort('ship_rate')}
                      >
                        Ship %
                        <SortCaret active={sortKey === 'ship_rate'} dir={sortDir} />
                      </button>
                    </th>
                  )}

                  {visibleCols.momentum && (
                    <th
                      aria-sort={
                        sortKey === 'momentum'
                          ? sortDir === 'asc'
                            ? 'ascending'
                            : 'descending'
                          : 'none'
                      }
                    >
                      <button
                        type="button"
                        className="cmc-th-btn"
                        onClick={() => handleSort('momentum')}
                      >
                        Momentum
                        <SortCaret active={sortKey === 'momentum'} dir={sortDir} />
                      </button>
                    </th>
                  )}

                  {visibleCols.verified_cap && (
                    <th
                      aria-sort={
                        sortKey === 'verified_cap'
                          ? sortDir === 'asc'
                            ? 'ascending'
                            : 'descending'
                          : 'none'
                      }
                    >
                      <button
                        type="button"
                        className="cmc-th-btn"
                        onClick={() => handleSort('verified_cap')}
                      >
                        {valuationMode === 'verified_cap' ? 'Verified Cap' : 'Raw Token Cap'}
                        <SortCaret active={sortKey === 'verified_cap'} dir={sortDir} />
                      </button>
                    </th>
                  )}

                  {visibleCols.volume && (
                    <th
                      aria-sort={
                        sortKey === 'volume'
                          ? sortDir === 'asc'
                            ? 'ascending'
                            : 'descending'
                          : 'none'
                      }
                    >
                      <button
                        type="button"
                        className="cmc-th-btn"
                        onClick={() => handleSort('volume')}
                      >
                        Volume (Tokens)
                        <SortCaret active={sortKey === 'volume'} dir={sortDir} />
                      </button>
                    </th>
                  )}

                  {visibleCols.cache_supply && (
                    <th
                      aria-sort={
                        sortKey === 'cache_supply'
                          ? sortDir === 'asc'
                            ? 'ascending'
                            : 'descending'
                          : 'none'
                      }
                    >
                      <button
                        type="button"
                        className="cmc-th-btn"
                        onClick={() => handleSort('cache_supply')}
                      >
                        Cache Supply
                        <SortCaret active={sortKey === 'cache_supply'} dir={sortDir} />
                      </button>
                    </th>
                  )}

                  {visibleCols.latency && (
                    <th
                      aria-sort={
                        sortKey === 'latency'
                          ? sortDir === 'asc'
                            ? 'ascending'
                            : 'descending'
                          : 'none'
                      }
                    >
                      <button
                        type="button"
                        className="cmc-th-btn"
                        onClick={() => handleSort('latency')}
                      >
                        p50 / TTFT
                        <SortCaret active={sortKey === 'latency'} dir={sortDir} />
                      </button>
                    </th>
                  )}

                  {visibleCols.sparkline && <th>Last 7d</th>}
                </tr>
              </thead>

              <tbody>
                {initialLoading ? (
                  [0, 1, 2, 3].map((i) => (
                    <tr key={`skel-${i}`} className="cmc-row cmc-row--skel" aria-hidden="true">
                      <td className="is-center cmc-col-star" />
                      <td className="is-center cmc-col-rank">
                        <span className="cmc-skel cmc-skel--num" />
                      </td>
                      <td className="is-left cmc-col-name">
                        <span className="cmc-skel cmc-skel--name" />
                      </td>
                      {visibleCols.velocity && (
                        <td><span className="cmc-skel cmc-skel--cell" /></td>
                      )}
                      {visibleCols.ship_rate && (
                        <td><span className="cmc-skel cmc-skel--cell" /></td>
                      )}
                      {visibleCols.momentum && (
                        <td><span className="cmc-skel cmc-skel--cell" /></td>
                      )}
                      {visibleCols.verified_cap && (
                        <td><span className="cmc-skel cmc-skel--cell" /></td>
                      )}
                      {visibleCols.volume && (
                        <td><span className="cmc-skel cmc-skel--cell" /></td>
                      )}
                      {visibleCols.cache_supply && (
                        <td><span className="cmc-skel cmc-skel--cell" /></td>
                      )}
                      {visibleCols.latency && (
                        <td><span className="cmc-skel cmc-skel--cell" /></td>
                      )}
                      {visibleCols.sparkline && (
                        <td><span className="cmc-skel cmc-skel--cell" /></td>
                      )}
                    </tr>
                  ))
                ) : filteredRows.length === 0 ? (
                  <tr>
                    <td colSpan={visibleColCount} className="cmc-empty">
                      <h3>
                        {baseRows.length === 0 && activeWindow !== 'all'
                          ? `No turns observed in the ${activeWindow} window`
                          : 'No models match this filter'}
                      </h3>
                      <p>
                        {baseRows.length === 0 && activeWindow !== 'all'
                          ? `No HEAV3NS-MICRO telemetry receipts were recorded within the last ${activeWindow}. Switch to All-Time to inspect the full verified ledger.`
                          : category === 'watchlist'
                            ? 'Star any model row to pin it to your personal tokenomics watchlist.'
                            : 'Clear your search or category filter to view all observed HEAV3NS-MICRO models.'}
                      </p>
                      <button
                        type="button"
                        className="cmc-action-btn cmc-action-btn--pink"
                        onClick={() => {
                          if (baseRows.length === 0 && activeWindow !== 'all') {
                            startTransition(() => setActiveWindow('all'));
                          }
                          setCategory('all');
                          setSearchQuery('');
                        }}
                      >
                        {baseRows.length === 0 && activeWindow !== 'all'
                          ? 'Switch to All-Time window'
                          : `Show all ${baseRows.length} ${granularity === 'assets' ? 'models' : 'venues'}`}
                      </button>
                    </td>
                  </tr>
                ) : (
                  filteredRows.map((row) => {
                    const isWatched = watchlistSet.has(row.watchId);
                    const isExpanded = expandedKey === row.rowKey;
                    const deltaDir =
                      row.momentumDelta > 0.25
                        ? 'up'
                        : row.momentumDelta < -0.25
                          ? 'down'
                          : 'flat';
                    const shipTone =
                      row.verifiedShipRatePct >= 80
                        ? 'high'
                        : row.verifiedShipRatePct >= 55
                          ? 'mid'
                          : 'low';
                    const supplyTotal = Math.max(
                      1,
                      row.cachedPromptTokens +
                        row.freshPromptTokens +
                        row.completionTokens +
                        row.reasoningTokens,
                    );
                    const cachedW = (row.cachedPromptTokens / supplyTotal) * 100;
                    const freshW = (row.freshPromptTokens / supplyTotal) * 100;
                    const compW = (row.completionTokens / supplyTotal) * 100;
                    const reasW = (row.reasoningTokens / supplyTotal) * 100;

                    return (
                      <Fragment key={row.rowKey}>
                        <tr
                          className={`cmc-row ${isExpanded ? 'is-expanded' : ''}`}
                          tabIndex={0}
                          onClick={() => inspectRow(row.rowKey)}
                          onKeyDown={(e) => {
                            if (e.key === 'Enter' || e.key === ' ') {
                              e.preventDefault();
                              inspectRow(row.rowKey);
                            }
                          }}
                          aria-expanded={isExpanded}
                        >
                          <td className="is-center cmc-col-star">
                            <button
                              type="button"
                              className={`cmc-star-btn ${isWatched ? 'is-watched' : ''}`}
                              onClick={(e) => {
                                e.stopPropagation();
                                toggleWatch(row.watchId);
                              }}
                              aria-label={
                                isWatched
                                  ? `Remove ${row.displayName} from watchlist`
                                  : `Add ${row.displayName} to watchlist`
                              }
                              aria-pressed={isWatched}
                            >
                              <StarIcon filled={isWatched} />
                            </button>
                          </td>

                          <td className="is-center cmc-col-rank">
                            <div className="cmc-rank-cell">
                              <span className="cmc-rank-num">{row.rankActive}</span>
                              {row.capInversionDelta !== 0 && (
                                <span
                                  className={`cmc-rank-delta ${
                                    row.capInversionDelta > 0
                                      ? 'cmc-rank-delta--up'
                                      : 'cmc-rank-delta--down'
                                  }`}
                                  title={`Rank delta vs Raw Token Cap (${row.capInversionDelta > 0 ? '+' : ''}${row.capInversionDelta})`}
                                >
                                  {row.capInversionDelta > 0
                                    ? `+${row.capInversionDelta}`
                                    : row.capInversionDelta}
                                </span>
                              )}
                            </div>
                          </td>

                          <td className="is-left cmc-col-name">
                            <div className="cmc-asset">
                              <span
                                className="cmc-monogram"
                                style={{ background: row.providerColor }}
                              >
                                {row.providerMonogram}
                              </span>
                              <div className="cmc-asset__meta">
                                <div className="cmc-asset__top">
                                  <Link
                                    href={`/models/${row.slug}`}
                                    className="cmc-asset__name cmc-asset__name-link"
                                    onClick={(e) => e.stopPropagation()}
                                  >
                                    {row.displayName}
                                  </Link>
                                  <span className="cmc-asset__ticker">{row.ticker}</span>
                                </div>
                                <div className="cmc-asset__sub">
                                  <span>{row.providerDisplayName}</span>
                                  <span
                                    className={`cmc-tag ${
                                      row.venueCount > 1
                                        ? 'cmc-tag--venues'
                                        : row.billingMode === 'local_no_bill'
                                          ? 'cmc-tag--local'
                                          : row.billingMode === 'subscription'
                                            ? 'cmc-tag--sub'
                                            : row.efficiencyQuadrant === 'spend_trap'
                                              ? 'cmc-tag--trap'
                                              : ''
                                    }`}
                                  >
                                    {row.venueCount > 1
                                      ? `${row.venueCount} Venues`
                                      : row.efficiencyQuadrant === 'spend_trap'
                                        ? 'Spend Trap'
                                        : row.billingBadge}
                                  </span>
                                </div>
                              </div>
                            </div>
                          </td>

                          {visibleCols.velocity && (
                            <td>
                              <div className="cmc-cell-stack">
                                <span className="cmc-cell-primary">
                                  {row.zenithScore.toFixed(1)}
                                </span>
                                <span className="cmc-cell-sub">
                                  {row.unitShipCostUsd != null && row.unitShipCostUsd > 0
                                    ? `${formatUsdPrice(row.unitShipCostUsd, 'metered')}/ship`
                                    : row.billingMode === 'subscription'
                                      ? 'Sub seat'
                                      : row.billingMode === 'local_no_bill'
                                        ? '$0.000 local'
                                        : '—'}
                                </span>
                              </div>
                            </td>
                          )}

                          {visibleCols.ship_rate && (
                            <td>
                              <div className="cmc-cell-stack">
                                <span className={`cmc-ship-badge cmc-ship-badge--${shipTone}`}>
                                  {row.verifiedShipRatePct.toFixed(1)}%
                                </span>
                                <span className="cmc-cell-sub">
                                  {row.completedTurns}/{row.turns} shipped
                                </span>
                              </div>
                            </td>
                          )}

                          {visibleCols.momentum && (
                            <td>
                              <span className={`cmc-delta cmc-delta--${deltaDir}`}>
                                <TrendTriangle dir={deltaDir} />
                                {row.momentumDelta > 0 ? '+' : ''}
                                {row.momentumDelta.toFixed(1)}
                              </span>
                            </td>
                          )}

                          {visibleCols.verified_cap && (
                            <td>
                              <div className="cmc-cell-stack">
                                <span className="cmc-cell-primary">
                                  {formatCompactTokens(
                                    valuationMode === 'verified_cap'
                                      ? row.verifiedTokenCap
                                      : row.rawTokenVolume,
                                  )}
                                </span>
                                <span className="cmc-cell-sub">
                                  {(valuationMode === 'verified_cap'
                                    ? row.verifiedCapSharePct
                                    : row.rawCapSharePct
                                  ).toFixed(1)}
                                  % share
                                </span>
                              </div>
                            </td>
                          )}

                          {visibleCols.volume && (
                            <td>
                              <div className="cmc-cell-stack">
                                <span className="cmc-cell-primary">
                                  {formatCompactTokens(row.rawTokenVolume)} tok
                                </span>
                                <span className="cmc-cell-sub">
                                  {row.turns.toLocaleString()} turns
                                </span>
                              </div>
                            </td>
                          )}

                          {visibleCols.cache_supply && (
                            <td>
                              <div
                                className="cmc-supply"
                                title={`KV Cached: ${formatCompactTokens(row.cachedPromptTokens)} · Fresh Prompt: ${formatCompactTokens(row.freshPromptTokens)} · Completion: ${formatCompactTokens(row.completionTokens)} · Reasoning: ${formatCompactTokens(row.reasoningTokens)}`}
                              >
                                <div className="cmc-supply__top">
                                  {Math.round(row.cacheSupplyReusePct)}%
                                  <span>reused</span>
                                </div>
                                <div className="cmc-supply-track">
                                  <span
                                    className="cmc-supply-fill--cached"
                                    style={{ width: `${cachedW}%` }}
                                  />
                                  <span
                                    className="cmc-supply-fill--fresh"
                                    style={{ width: `${freshW}%` }}
                                  />
                                  <span
                                    className="cmc-supply-fill--completion"
                                    style={{ width: `${compW}%` }}
                                  />
                                  <span
                                    className="cmc-supply-fill--reasoning"
                                    style={{ width: `${reasW}%` }}
                                  />
                                </div>
                              </div>
                            </td>
                          )}

                          {visibleCols.latency && (
                            <td>
                              <div className="cmc-cell-stack">
                                <span className="cmc-cell-primary">
                                  {formatLatencyMs(row.p50Ms)}
                                </span>
                                <span className="cmc-cell-sub">
                                  TTFT {formatLatencyMs(row.ttftP50Ms)}
                                </span>
                              </div>
                            </td>
                          )}

                          {visibleCols.sparkline && (
                            <td>
                              <MiniSparkline
                                values={row.sparkline}
                                tone={row.sparklineTone}
                                width={112}
                                height={32}
                                label={`${row.displayName} ${row.sparklineSource} trajectory`}
                              />
                            </td>
                          )}
                        </tr>

                        {isExpanded && (
                          <tr className="cmc-drawer-row">
                            <td colSpan={visibleColCount}>
                              <div className="cmc-drawer">
                                <div className="cmc-drawer__col">
                                  <h3 className="cmc-drawer__h">Tokenomics Supply Dissection</h3>
                                  <TokenCompositionBar
                                    promptTokens={row.freshPromptTokens + row.cachedPromptTokens}
                                    cachedPromptTokens={row.cachedPromptTokens}
                                    completionTokens={row.completionTokens}
                                    reasoningTokens={row.reasoningTokens}
                                    turns={row.turns}
                                    tokensPerVerifiedShip={
                                      row.completedTurns > 0
                                        ? Math.round(row.rawTokenVolume / row.completedTurns)
                                        : null
                                    }
                                    exactMeteringRate={row.exactMeteringRate}
                                  />
                                  <div className="cmc-drawer__kv-grid">
                                    <div className="cmc-drawer__kv">
                                      <span>Verified Token Cap</span>
                                      <strong>{formatCompactTokens(row.verifiedTokenCap)} vTOK</strong>
                                    </div>
                                    <div className="cmc-drawer__kv">
                                      <span>Raw Token Volume</span>
                                      <strong>{formatCompactTokens(row.rawTokenVolume)} tok</strong>
                                    </div>
                                    <div className="cmc-drawer__kv">
                                      <span>Tokens / Verified Line</span>
                                      <strong>
                                        {row.tokensPerVerifiedLine != null
                                          ? Math.round(row.tokensPerVerifiedLine).toLocaleString()
                                          : '—'}
                                      </strong>
                                    </div>
                                    <div className="cmc-drawer__kv">
                                      <span>Prefix Stability</span>
                                      <strong>{row.cachePrefixStabilityPct.toFixed(0)}%</strong>
                                    </div>
                                  </div>
                                </div>

                                <div className="cmc-drawer__col">
                                  <h3 className="cmc-drawer__h">
                                    {row.venues && row.venues.length > 1
                                      ? `Cross-Provider Markets (${row.venues.length} Venues)`
                                      : '5-Pillar Velocity Attribution'}
                                  </h3>
                                  {row.venues && row.venues.length > 1 ? (
                                    <div className="cmc-venue-table">
                                      {row.venues.map((v) => (
                                        <Link
                                          key={v.key}
                                          href={`/providers/${v.provider}`}
                                          className="cmc-venue-row"
                                        >
                                          <span className="cmc-venue-row__left">
                                            <span
                                              className="cmc-monogram cmc-monogram--sm"
                                              style={{ background: v.provider_color }}
                                            >
                                              {v.provider_monogram}
                                            </span>
                                            <span>
                                              <strong>{v.provider_display_name}</strong>
                                              <small>{v.billing_badge} · {v.turns} turns</small>
                                            </span>
                                          </span>
                                          <span className="cmc-venue-row__stats">
                                            <span>{Math.round(v.verified_ship_rate * 100)}% ship</span>
                                            <span>{formatLatencyMs(v.p50_ms)}</span>
                                            <span>{Math.round(v.kv_cache_hit_rate * 100)}% cache</span>
                                          </span>
                                        </Link>
                                      ))}
                                      {row.canonicalAsset?.arbitrage.latency_spread_ratio != null && (
                                        <p className="cmc-drawer__takehome">
                                          Fastest venue is{' '}
                                          <strong>
                                            {row.canonicalAsset.arbitrage.fastest_provider}
                                          </strong>{' '}
                                          ({formatLatencyMs(row.canonicalAsset.arbitrage.fastest_p50_ms)}
                                          {' · '}
                                          {row.canonicalAsset.arbitrage.latency_spread_ratio.toFixed(1)}×
                                          faster across venues).
                                        </p>
                                      )}
                                    </div>
                                  ) : (
                                    <>
                                      <div className="cmc-pillar-list">
                                        {[
                                          {
                                            label: 'Verified Ship',
                                            pts: row.scoreBreakdown.verified_ship_pts,
                                            max: 35,
                                            green: true,
                                          },
                                          {
                                            label: 'Cache Discipline',
                                            pts: row.scoreBreakdown.cache_discipline_pts,
                                            max: 20,
                                            green: true,
                                          },
                                          {
                                            label: 'Responsiveness',
                                            pts: row.scoreBreakdown.responsiveness_pts,
                                            max: 20,
                                            green: false,
                                          },
                                          {
                                            label: 'DAG Parallelism',
                                            pts: row.scoreBreakdown.dag_parallelism_pts,
                                            max: 15,
                                            green: false,
                                          },
                                          {
                                            label: 'Low Friction',
                                            pts: row.scoreBreakdown.low_friction_pts,
                                            max: 10,
                                            green: false,
                                          },
                                        ].map((p) => (
                                          <div key={p.label} className="cmc-pillar-item">
                                            <span>{p.label}</span>
                                            <div className="cmc-pillar-track">
                                              <div
                                                className={`cmc-pillar-fill ${
                                                  p.green ? 'cmc-pillar-fill--green' : ''
                                                }`}
                                                style={{
                                                  width: `${Math.min(100, (p.pts / p.max) * 100)}%`,
                                                }}
                                              />
                                            </div>
                                            <span className="cmc-pillar-pts">
                                              {p.pts.toFixed(1)}/{p.max}
                                            </span>
                                          </div>
                                        ))}
                                      </div>
                                      {row.takeHome && (
                                        <p className="cmc-drawer__takehome">{row.takeHome}</p>
                                      )}
                                    </>
                                  )}
                                </div>

                                <div className="cmc-drawer__col">
                                  <h3 className="cmc-drawer__h">Asset Page &amp; Unit Economics</h3>
                                  <div className="cmc-drawer__kv-grid">
                                    <div className="cmc-drawer__kv">
                                      <span>Cost / Shipped Run</span>
                                      <strong>
                                        {row.billingMode === 'subscription' && row.unitShipCostUsd == null
                                          ? 'Sub seat'
                                          : formatUsdPrice(row.unitShipCostUsd, row.billingMode)}
                                      </strong>
                                    </div>
                                    <div className="cmc-drawer__kv">
                                      <span>Failure Waste Tax</span>
                                      <strong>
                                        {row.failureWasteTaxPct != null
                                          ? `${row.failureWasteTaxPct.toFixed(1)}%`
                                          : '—'}
                                      </strong>
                                    </div>
                                    <div className="cmc-drawer__kv">
                                      <span>40-Turn Wait</span>
                                      <strong>{row.workday40.total_wait_minutes.toFixed(1)}m</strong>
                                    </div>
                                    <div className="cmc-drawer__kv">
                                      <span>Expected Ships / 40</span>
                                      <strong>
                                        {Math.round(row.workday40.expected_shipped_turns)}
                                      </strong>
                                    </div>
                                  </div>
                                  <div className="cmc-drawer__links">
                                    <Link href={`/models/${row.slug}`} className="cmc-drawer__link cmc-drawer__link--primary">
                                      <span>Full Asset Page</span>
                                      <Icon name="arrow-right" />
                                    </Link>
                                    <Link href={`/providers/${row.providerId}`} className="cmc-drawer__link">
                                      <span>Provider Profile</span>
                                      <Icon name="arrow-right" />
                                    </Link>
                                    <Link href="/analytics/economics" className="cmc-drawer__link">
                                      <span>Run Economics</span>
                                      <Icon name="arrow-right" />
                                    </Link>
                                  </div>
                                </div>
                              </div>
                            </td>
                          </tr>
                        )}
                      </Fragment>
                    );
                  })
                )}
              </tbody>
            </table>
          </div>

          <div className="cmc-table-foot">
            <span>
              Showing <strong>{filteredRows.length}</strong> of{' '}
              <strong>{baseRows.length}</strong>{' '}
              {granularity === 'assets' ? 'canonical models' : 'provider venues'} · Click any row
              for cross-provider arbitrage &amp; token supply, or click a model name for its full
              asset page.
            </span>
            <span>
              Schema <code>{data.schema}</code> ·{' '}
              <code>{hasLiveData ? 'Live SSE + KV' : 'GLXB v2 Market Shard'}</code>
            </span>
          </div>
        </section>

        {/* 6. Tokenomics Valuation Formula & Hub Navigation */}
        <section className="cmc-bridge" aria-labelledby="cmc-formula-heading">
          <div className="cmc-bridge__box">
            <div className="cmc-bridge__head">
              <div>
                <h2 id="cmc-formula-heading">
                  The Observability Hub for AI Model Tokenomics &amp; Providers
                </h2>
                <p>
                  Every column translates real <code>HEAV3NS-MICRO</code> turn physics into
                  market-cap discipline—paired with a 65-Provider Directory, cross-provider
                  arbitrage tracking, and real-time tokenomics charts.
                </p>
              </div>
              <div className="cmc-bridge__actions">
                <Link href="/providers" className="cmc-action-btn">
                  Explore 65 Providers
                </Link>
                <Link href="/methodology" className="cmc-action-btn cmc-action-btn--pink">
                  Methodology &amp; Glossary <Icon name="arrow-right" />
                </Link>
              </div>
            </div>

            <div className="cmc-formula-grid">
              <div className="cmc-formula">
                <h3>Verified Token Cap</h3>
                <code>Vol × Ship% × (0.5 + 0.5·Vel)</code>
                <p>
                  Replaces naive raw-token market cap. Unshipped retry loops collapse toward zero
                  cap; verified diffs compound rank.
                </p>
              </div>
              <div className="cmc-formula">
                <h3>Cross-Provider Markets</h3>
                <code>Model @ Provider Spread</code>
                <p>
                  Compares the same canonical model across Direct Labs, Codex Seats, Routers, and
                  Local $0 runtimes by cost, speed, and cache reuse.
                </p>
              </div>
              <div className="cmc-formula">
                <h3>KV-Cache Supply Reuse</h3>
                <code>Cached / Total Supply</code>
                <p>
                  Models prompt-cache hits like circulating vs. newly minted supply—showing whether
                  a venue recycles context or burns fresh prompt tokens.
                </p>
              </div>
              <div className="cmc-formula">
                <h3>Velocity Sentiment (0–100)</h3>
                <code>Ship(45) + Cache(25) + Speed(15) + Hygiene(15)</code>
                <p>
                  Tracks fleet engineering health from Token Thrashing (0) to Peak Velocity (100)
                  directly from live turn receipts.
                </p>
              </div>
            </div>

            <div className="cmc-analytics-links" aria-label="Public hub and analytics surfaces">
              <span>Explore Hub:</span>
              <Link href="/providers" className="cmc-analytics-pill">
                Providers (65)
              </Link>
              <Link href="/widgets" className="cmc-analytics-pill">
                Embeddable SVG Widgets
              </Link>
              <Link href="/methodology" className="cmc-analytics-pill">
                Methodology &amp; Glossary
              </Link>
              <Link href="/harnesses" className="cmc-analytics-pill">
                Coding Harnesses
              </Link>
              <Link href="/analytics" className="cmc-analytics-pill">
                Deep Analytics (Session)
              </Link>
              <Link href="/analytics/economics" className="cmc-analytics-pill">
                Run Economics
              </Link>
              <Link href="/analytics/telemetry" className="cmc-analytics-pill">
                DAG Telemetry
              </Link>
            </div>
          </div>
        </section>

        {/* 7. GALXAI-Inspired Editorial Readiness, Interactive Spotlights, TCO, Plans, FAQ & Final CTA */}
        <HomeEditorialFlow data={data} />
      </div>
    </main>
  );
}
