// [LAYER: UI]
'use client';

import { startTransition, useEffect, useMemo, useRef, useState } from 'react';
import Link from 'next/link';
import { useRouter } from 'next/navigation';
import { Icon } from '../Icon';
import { useMarketData } from '../../rankings/useMarketData';
import {
  DEFAULT_VISIBLE_COLUMNS,
  formatCompactTokens,
  formatLatencyMs,
  type MarketCategoryFilter,
  type MarketColumnKey,
  type MarketSortKey,
  type ValuationMode,
} from '../../rankings/tokenomics';
import type { RankingWindow } from '../../rankings/types';
import { MarketOmnibox } from './MarketOmnibox';
import { MarketSubNav } from './MarketSubNav';
import { NasdaqFloorTickers } from './NasdaqFloorTickers';
import { HomeArenaShowcase } from './HomeArenaShowcase';
import { HomeEditorialFlow } from './HomeEditorialFlow';
import {
  RefreshIcon,
  SearchIcon,
  SlidersIcon,
  StarIcon,
} from './TokenomicsPrimitives';
import {
  COLUMNS_STORAGE_KEY,
  COLUMN_LABELS,
  WINDOW_TABS,
  assetToRow,
  formatTelemetryUtcStamp,
  readStoredColumns,
  venueToRow,
  type MoversTab,
  type TableGranularity,
  type UnifiedMarketRow,
  type WatchlistPortfolioSummary,
} from './tokenomicsMarketModel';
import {
  TokenomicsFormulaBridge,
  TokenomicsOverviewBento,
} from './TokenomicsOverviewBento';
import { TokenomicsMarketTable } from './TokenomicsMarketTable';

const HASH_VIEW_ROUTES: Record<string, string> = {
  '#economics': '/analytics/economics',
  '#ledger': '/analytics/models',
  '#chronicle': '/analytics/drift',
  '#desk-access': '/analytics/desk',
  '#methodology': '/analytics/compare',
};

export function TokenomicsMarketClient() {
  const router = useRouter();

  useEffect(() => {
    if (typeof window === 'undefined') return;
    const target = HASH_VIEW_ROUTES[window.location.hash.toLowerCase()];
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
  const [ledeExpanded, setLedeExpanded] = useState(false);
  const [visibleCols, setVisibleCols] = useState<Record<MarketColumnKey, boolean>>(
    DEFAULT_VISIBLE_COLUMNS,
  );
  const colsRef = useRef<HTMLDivElement | null>(null);
  const urlHydratedRef = useRef(false);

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
      efficiency_leader: baseRows.filter((a) => a.efficiencyQuadrant === 'efficiency_leader')
        .length,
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

  const watchlistPortfolio = useMemo<WatchlistPortfolioSummary | null>(() => {
    const watched = baseRows.filter((r) => watchlistSet.has(r.watchId));
    if (watched.length === 0) return null;
    const turns = watched.reduce((s, r) => s + r.turns, 0);
    const wSum = Math.max(1, turns);
    const totalCap = watched.reduce((s, r) => s + r.verifiedTokenCap, 0);
    const blendedShip = watched.reduce((s, r) => s + r.verifiedShipRatePct * r.turns, 0) / wSum;
    const weightedP50 = watched.reduce((s, r) => s + r.p50Ms * r.turns, 0) / wSum;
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
                · {initialLoading ? '—' : pulse.observed_providers}/{pulse.factory_providers_count}{' '}
                active providers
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
                  across <span className="cmc-mono">{pulse.total_turns.toLocaleString()}</span>{' '}
                  {isMultiHarness ? (
                    <>verified turns ({pulse.observed_harnesses_count} harnesses)</>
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

                <Link href="/arena" className="cmc-action-btn cmc-action-btn--arena">
                  Agent Arena <Icon name="arrow-right" />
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
        <TokenomicsOverviewBento
          pulse={pulse}
          initialLoading={initialLoading}
          moversTab={moversTab}
          moversList={moversList}
          onMoversTabChange={setMoversTab}
        />

        {/* 3B. Consolidated Single-Row Live Trading Floor Ticker */}
        <NasdaqFloorTickers data={data} hasLiveData={hasLiveData} sseFlashing={sseFlashing} />

        {/* 4. Category Pills, Assets/Venues Toggle, Window Selector, Search & Columns Toolbar */}
        <section className="cmc-toolbar" aria-label="Filter and customize tokenomics table">
          <div className="cmc-cats" role="tablist" aria-label="Model categories">
            {(
              [
                {
                  id: 'all',
                  label: granularity === 'assets' ? 'All Models' : 'All Venues',
                  count: categoryCounts.all,
                },
                {
                  id: 'watchlist',
                  label: 'Watchlist',
                  count: categoryCounts.watchlist,
                  star: true,
                },
                { id: 'flagship', label: 'Direct Labs', count: categoryCounts.flagship },
                {
                  id: 'subscription_hub',
                  label: 'Subscriptions',
                  count: categoryCounts.subscription_hub,
                },
                { id: 'fast_router', label: 'Fast & Hubs', count: categoryCounts.fast_router },
                { id: 'local_custom', label: 'Local $0', count: categoryCounts.local_custom },
                {
                  id: 'efficiency_leader',
                  label: 'Efficiency Leaders',
                  count: categoryCounts.efficiency_leader,
                },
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
        <TokenomicsMarketTable
          schema={data.schema}
          hasLiveData={hasLiveData}
          initialLoading={initialLoading}
          isWindowPending={isWindowPending}
          activeWindow={activeWindow}
          valuationMode={valuationMode}
          granularity={granularity}
          category={category}
          sortKey={sortKey}
          sortDir={sortDir}
          visibleCols={visibleCols}
          baseRowsCount={baseRows.length}
          filteredRows={filteredRows}
          watchlistSet={watchlistSet}
          watchlistPortfolio={watchlistPortfolio}
          topRawAsset={topRawAsset}
          expandedKey={expandedKey}
          onSort={handleSort}
          onInspectRow={inspectRow}
          onToggleWatch={toggleWatch}
          onRestoreVerifiedCap={() => setValuationMode('verified_cap')}
          onResetEmptyFilters={() => {
            if (baseRows.length === 0 && activeWindow !== 'all') {
              startTransition(() => setActiveWindow('all'));
            }
            setCategory('all');
            setSearchQuery('');
          }}
        />

        {/* 6. Tokenomics Valuation Formula & Hub Navigation */}
        <TokenomicsFormulaBridge />

        {/* 6B. MA-003 Agent Arena Release-World Portal Showcase */}
        <HomeArenaShowcase />

        {/* 7. GALXAI-Inspired Editorial Readiness, Interactive Spotlights, TCO, Plans, FAQ & Final CTA */}
        <HomeEditorialFlow data={data} />
      </div>
    </main>
  );
}
