// [LAYER: UI]
'use client';

import { useEffect, useState } from 'react';
import Link from 'next/link';
import type { ConfidenceTier, RankingLens, RankingWindow } from '../../rankings/types';
import type { TurnKindFilter } from '../../rankings/curatedTypes';
import { rankingProviderFactory } from '../../rankings/factory';
import type { RankingProviderTier } from '../../rankings/providers/types';
import { useCuratedModels } from '../../rankings/useCuratedRankings';
import { RankingsShell } from './RankingsShell';
import { MarketShareBoard } from './MarketShareBoard';
import { ProviderFactoryDirectory } from './ProviderFactoryDirectory';
import { RankingLedger } from './RankingLedger';

const VALID_LENSES: RankingLens[] = [
  'zenith',
  'trending',
  'tokens',
  'ship_rate',
  'latency',
  'kv_cache',
  'friction',
  'efficiency',
];
const VALID_WINDOWS: RankingWindow[] = ['24h', '7d', '30d', 'all'];
const CATEGORY_TABS: Array<{ id: TurnKindFilter; label: string }> = [
  { id: 'all', label: 'All Coding' },
  { id: 'interactive', label: 'Interactive Coding' },
  { id: 'autonomous', label: 'Autonomous Agent' },
  { id: 'inspect', label: 'Codebase Inspect' },
  { id: 'repair', label: 'CI & Test Repair' },
  { id: 'pod_swarm', label: 'Pod Swarm' },
];
const VALID_CATEGORIES = new Set<string>(CATEGORY_TABS.map((c) => c.id));

export function RankingsModelsClient() {
  const [lens, setLens] = useState<RankingLens>('zenith');
  const [windowVal, setWindowVal] = useState<RankingWindow>('all');
  const [turnKind, setTurnKind] = useState<TurnKindFilter>('all');
  const [provider, setProvider] = useState<string>('all');
  const [providerTier, setProviderTier] = useState<RankingProviderTier | 'all'>('all');
  const [arch, setArch] = useState<string>('all');
  const [confidenceTier, setConfidenceTier] = useState<ConfidenceTier | 'all'>('all');
  const [search, setSearch] = useState<string>('');
  const [hydratedUrl, setHydratedUrl] = useState(false);

  useEffect(() => {
    if (typeof window === 'undefined') return;
    const params = new URLSearchParams(window.location.search);
    const qLens = params.get('lens') as RankingLens | null;
    const qWin = params.get('window') as RankingWindow | null;
    const qCat = params.get('category') ?? params.get('turn_kind');
    const qProv = params.get('provider');
    const qSearch = params.get('q');
    if (qLens && VALID_LENSES.includes(qLens)) setLens(qLens);
    if (qWin && VALID_WINDOWS.includes(qWin)) setWindowVal(qWin);
    if (qCat && VALID_CATEGORIES.has(qCat)) setTurnKind(qCat as TurnKindFilter);
    if (qProv) setProvider(qProv);
    if (qSearch) setSearch(qSearch);
    setHydratedUrl(true);
  }, []);

  useEffect(() => {
    if (!hydratedUrl || typeof window === 'undefined') return;
    const url = new URL(window.location.href);
    if (lens === 'zenith') url.searchParams.delete('lens');
    else url.searchParams.set('lens', lens);
    if (windowVal === 'all') url.searchParams.delete('window');
    else url.searchParams.set('window', windowVal);
    if (turnKind === 'all') url.searchParams.delete('category');
    else url.searchParams.set('category', turnKind);
    if (provider === 'all') url.searchParams.delete('provider');
    else url.searchParams.set('provider', provider);
    if (!search.trim()) url.searchParams.delete('q');
    else url.searchParams.set('q', search.trim());
    window.history.replaceState(null, '', `${url.pathname}${url.search}`);
  }, [lens, windowVal, turnKind, provider, search, hydratedUrl]);

  const {
    hasLiveData,
    usingPublishedSnapshot,
    activeTier,
    serverEnforced,
    rankings,
    marketShare,
    availableProviders,
    availableArches,
    totalUnfilteredModels,
    watchlist,
    schedule,
    syncing,
    setPreviewTier,
    toggleWatch,
    syncHeav3ns,
    reload,
  } = useCuratedModels({
    lens,
    window: windowVal,
    turnKind,
    provider,
    providerTier,
    arch,
    confidenceTier,
    search,
  });

  const hasFilters =
    turnKind !== 'all' ||
    provider !== 'all' ||
    providerTier !== 'all' ||
    arch !== 'all' ||
    confidenceTier !== 'all' ||
    search.trim().length > 0;

  return (
    <main id="main">
      <RankingsShell
        current="models"
        schemaId="meowacc.rankings.models/v1"
        schedule={schedule}
        usingPublishedSnapshot={usingPublishedSnapshot}
        hasLiveData={hasLiveData}
        tier={activeTier}
        serverEnforced={serverEnforced}
        syncing={syncing}
        onTierPreviewChange={setPreviewTier}
        onSyncHeav3ns={() => void syncHeav3ns(reload)}
        onRefreshNow={() => void reload()}
      />

      <header className="rk-subpage-hero">
        <div className="rk-subpage-hero__inner">
          <div>
            <h1>Model Velocity Leaderboard</h1>
            <p>
              Confidence-weighted 6-pillar rankings across every real provider, coding workflow
              category, and architecture observed by <code>HEAV3NS-MICRO</code>. Flip between
              Verified Velocity, Trending momentum, and Raw Token Volume.
            </p>
          </div>
          <div className="rk-subpage-hero__meta">
            <Link href="/analytics/economics" className="btn btn--ghost-plum">
              Inspect Run Economics
            </Link>
            <Link href="/analytics/compare" className="btn btn--pink">
              Compare Two Models
            </Link>
          </div>
        </div>
      </header>

      <div className="section-inner" style={{ paddingTop: 22, paddingBottom: 0 }}>
        <div className="rk-category-tabs" role="tablist" aria-label="Coding workflow categories">
          {CATEGORY_TABS.map((cat) => (
            <button
              key={cat.id}
              type="button"
              role="tab"
              aria-selected={turnKind === cat.id}
              className={turnKind === cat.id ? 'is-active' : ''}
              onClick={() => setTurnKind(cat.id)}
            >
              {cat.label}
            </button>
          ))}
        </div>

        <div className="rk-filter-toolbar" role="search" aria-label="Filter ranked models">
          <div className="rk-filter-group">
            <input
              type="search"
              className="rk-search-input"
              placeholder="Search model, provider, or archetype…"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              aria-label="Search models"
            />
            <select
              className="rk-select"
              value={provider}
              onChange={(e) => setProvider(e.target.value)}
              aria-label="Filter by provider"
            >
              <option value="all">All providers</option>
              {availableProviders.map((p) => {
                const guide = rankingProviderFactory.getGuide(p);
                return (
                  <option key={p} value={p}>
                    {guide.displayName} ({p})
                  </option>
                );
              })}
            </select>
            <select
              className="rk-select"
              value={providerTier}
              onChange={(e) => setProviderTier(e.target.value as RankingProviderTier | 'all')}
              aria-label="Filter by provider tier"
            >
              <option value="all">All provider tiers</option>
              {rankingProviderFactory.allTiers().map((t) => (
                <option key={t.id} value={t.id}>
                  {t.title}
                </option>
              ))}
            </select>
            <select
              className="rk-select"
              value={arch}
              onChange={(e) => setArch(e.target.value)}
              aria-label="Filter by host architecture"
            >
              <option value="all">All arches</option>
              {availableArches.map((a) => (
                <option key={a} value={a}>
                  {a}
                </option>
              ))}
            </select>
            <select
              className="rk-select"
              value={confidenceTier}
              onChange={(e) => setConfidenceTier(e.target.value as ConfidenceTier | 'all')}
              aria-label="Filter by sample confidence"
            >
              <option value="all">All confidence tiers</option>
              <option value="established">Established (25+ turns)</option>
              <option value="emerging">Emerging (5–24 turns)</option>
              <option value="preliminary">Preliminary (&lt;5 turns)</option>
            </select>
            {hasFilters && (
              <button
                type="button"
                className="rk-refresh-btn"
                onClick={() => {
                  setTurnKind('all');
                  setProvider('all');
                  setProviderTier('all');
                  setArch('all');
                  setConfidenceTier('all');
                  setSearch('');
                }}
              >
                Clear filters
              </button>
            )}
          </div>
          <span className="rk-filter-count">
            Showing {rankings.length} of {totalUnfilteredModels} models
          </span>
        </div>
      </div>

      <RankingLedger
        rankings={rankings}
        lens={lens}
        window={windowVal}
        onLensChange={setLens}
        onWindowChange={setWindowVal}
        mode="live"
        tier={activeTier}
        serverEnforced={serverEnforced}
        onTierPreviewChange={setPreviewTier}
        watchlist={watchlist}
        onToggleWatch={toggleWatch}
        compact
      />

      <MarketShareBoard
        marketShare={marketShare}
        selectedProvider={provider}
        selectedCategory={turnKind}
        onSelectProvider={setProvider}
        onSelectCategory={setTurnKind}
      />

      <ProviderFactoryDirectory
        observedProviders={marketShare.providers}
        selectedProvider={provider}
        onSelectProvider={setProvider}
      />
    </main>
  );
}
