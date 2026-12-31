// [LAYER: UI]
'use client';

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useSearchParams } from 'next/navigation';
import { useAuthSession } from '../../auth/useAuthSession';
import { useMarketData } from '../../rankings/useMarketData';
import { MarketOmnibox } from '../rankings/MarketOmnibox';
import { MarketSubNav } from '../rankings/MarketSubNav';
import { useCreditWatchData } from '../../creditwatch/useCreditWatchData';
import { ratingRank } from '../../creditwatch/fallbackEngine';
import type {
  CreditPublication,
  CreditRatingCode,
  ProviderCreditProfileResponse,
  SurveillanceTrigger,
} from '../../creditwatch/types';
import { AnalystDeskView } from './AnalystDeskView';
import { CreditWatchCommandPalette } from './CreditWatchCommandPalette';
import {
  RatingsRegistryPanel,
  type RegistryFilter,
  type RegistrySortKey,
} from './RatingsRegistryPanel';
import {
  CreditWatchDocketPanel,
  MarketSurveillancePanel,
  RatingActionsPanel,
} from './SurveillanceAndActionsPanels';
import {
  CreditOpinionsPanel,
  RatingMethodologyPanel,
  type OpinionsSubMode,
} from './OpinionsAndMethodologyPanels';

export type CreditWatchTab =
  | 'registry'
  | 'creditwatch'
  | 'actions'
  | 'opinions'
  | 'methodology'
  | 'desk'
  | 'surveillance';

const ORDERED_TABS: CreditWatchTab[] = [
  'registry',
  'creditwatch',
  'actions',
  'opinions',
  'methodology',
  'desk',
  'surveillance',
];

export function CreditWatchTerminalClient() {
  const searchParams = useSearchParams();
  const auth = useAuthSession();
  const isAdmin =
    auth.mode === 'live' &&
    auth.session.authenticated &&
    (auth.session.role === 'owner' ||
      auth.session.permissions.includes('ops:write') ||
      auth.session.permissions.includes('seats:manage'));
  const { data: marketData, hasLiveData } = useMarketData('all');
  const {
    overview,
    liveReachable,
    mutating,
    fetchProviderProfile,
    getProfileSync,
    submitCommitteeAction,
    placeOnCreditWatch,
    resolveCreditWatchCase,
    submitExternalEvidence,
    resolveExternalEvidence,
    releaseCommitteeOverride,
    publishComparativeAnalysis,
    runPeriodicReview,
  } = useCreditWatchData();

  const initialTab = (searchParams.get('tab') as CreditWatchTab | null) ?? 'registry';
  const initialProvider = searchParams.get('provider') ?? '';
  const initialPubId = searchParams.get('pub') ?? '';

  const [tab, setTab] = useState<CreditWatchTab>(
    ORDERED_TABS.includes(initialTab) && initialTab !== 'desk' ? initialTab : 'registry',
  );
  const [registryFilter, setRegistryFilter] = useState<RegistryFilter>('all');
  const [gradeFilter, setGradeFilter] = useState<CreditRatingCode | null>(null);
  const [sortKey, setSortKey] = useState<RegistrySortKey>('rating');
  const [sortDir, setSortDir] = useState<'asc' | 'desc'>('desc');
  const [search, setSearch] = useState('');
  const [selectedProviderId, setSelectedProviderId] = useState<string>(initialProvider);
  const [activeProfile, setActiveProfile] = useState<ProviderCreditProfileResponse | null>(null);
  const [opinionsMode, setOpinionsMode] = useState<OpinionsSubMode>('provider');
  const [activePublicationId, setActivePublicationId] = useState<string>(initialPubId);
  const [compareA, setCompareA] = useState<string>('');
  const [compareB, setCompareB] = useState<string>('');
  const [compBanner, setCompBanner] = useState<string | null>(null);
  const [expandedRowId, setExpandedRowId] = useState<string | null>(null);
  const [prefillTrigger, setPrefillTrigger] = useState<SurveillanceTrigger | null>(null);
  const [paletteOpen, setPaletteOpen] = useState(false);

  const searchInputRef = useRef<HTMLInputElement | null>(null);
  const lastFetchedProfileKeyRef = useRef<string>('');

  const visibleTabs = useMemo<CreditWatchTab[]>(
    () => (isAdmin ? ORDERED_TABS : ORDERED_TABS.filter((t) => t !== 'desk')),
    [isAdmin],
  );

  const effectiveProviderId = useMemo(() => {
    if (
      selectedProviderId &&
      overview.registry.some((r) => r.provider_id === selectedProviderId)
    ) {
      return selectedProviderId;
    }
    return (
      overview.registry.find((r) => r.current_rating !== 'NR')?.provider_id ??
      overview.registry[0]?.provider_id ??
      'openai'
    );
  }, [selectedProviderId, overview.registry]);

  // Restore admin-only URL targets (?tab=desk or ?pub=...) only after live admin session confirms
  useEffect(() => {
    if (!isAdmin) {
      if (tab === 'desk') setTab('registry');
      if (opinionsMode === 'publications') setOpinionsMode('provider');
      return;
    }
    if (initialTab === 'desk') {
      setTab('desk');
    } else if (initialPubId) {
      setOpinionsMode('publications');
    }
  }, [isAdmin, initialTab, initialPubId, tab, opinionsMode]);

  // Sync URL query params cleanly without full page reloads (shareable deep links)
  useEffect(() => {
    if (typeof window === 'undefined') return;
    const qs = new URLSearchParams();
    if (tab !== 'registry') qs.set('tab', tab);
    if (effectiveProviderId && (tab === 'opinions' || tab === 'desk')) {
      qs.set('provider', effectiveProviderId);
    }
    if (activePublicationId && tab === 'opinions' && opinionsMode === 'publications') {
      qs.set('pub', activePublicationId);
    }
    const queryStr = qs.toString();
    const targetUrl = queryStr ? `${window.location.pathname}?${queryStr}` : window.location.pathname;
    if (`${window.location.pathname}${window.location.search}` !== targetUrl) {
      window.history.replaceState(null, '', targetUrl);
    }
  }, [tab, effectiveProviderId, activePublicationId, opinionsMode]);

  // Bloomberg-style terminal keyboard navigation: Cmd/Ctrl+K quick jump, 1-7 jump sections, / focuses search, Esc clears filter
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setPaletteOpen((cur) => !cur);
        return;
      }

      const target = e.target as HTMLElement | null;
      const isEditing =
        target != null &&
        (target.tagName === 'INPUT' ||
          target.tagName === 'TEXTAREA' ||
          target.tagName === 'SELECT' ||
          target.isContentEditable);

      if (e.key === 'Escape') {
        if (paletteOpen) {
          setPaletteOpen(false);
          return;
        }
        setGradeFilter(null);
        if (isEditing && target instanceof HTMLElement) {
          target.blur();
        }
        return;
      }
      if (paletteOpen || isEditing || e.metaKey || e.ctrlKey || e.altKey) return;

      if (e.key === '/') {
        e.preventDefault();
        setTab('registry');
        setTimeout(() => searchInputRef.current?.focus(), 0);
        return;
      }
      const digit = Number(e.key);
      if (digit >= 1 && digit <= visibleTabs.length) {
        const nextTab = visibleTabs[digit - 1];
        if (nextTab) {
          e.preventDefault();
          setTab(nextTab);
        }
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [paletteOpen, visibleTabs]);

  useEffect(() => {
    if (!effectiveProviderId) return;
    let cancelled = false;
    const syncProf = getProfileSync(effectiveProviderId);
    if (syncProf) setActiveProfile(syncProf);

    const fetchKey = `${effectiveProviderId}|${liveReachable ? 1 : 0}|${overview.generated_at_ms}`;
    if (lastFetchedProfileKeyRef.current === fetchKey) return;
    lastFetchedProfileKeyRef.current = fetchKey;

    void fetchProviderProfile(effectiveProviderId).then((prof) => {
      if (!cancelled && prof) setActiveProfile(prof);
    });
    return () => {
      cancelled = true;
    };
  }, [
    effectiveProviderId,
    liveReachable,
    fetchProviderProfile,
    getProfileSync,
    overview.generated_at_ms,
  ]);

  const handleSort = useCallback(
    (key: RegistrySortKey) => {
      if (sortKey === key) {
        setSortDir((d) => (d === 'asc' ? 'desc' : 'asc'));
      } else {
        setSortKey(key);
        setSortDir(key === 'name' ? 'asc' : 'desc');
      }
    },
    [sortKey],
  );

  const filteredRegistry = useMemo(() => {
    const q = search.trim().toLowerCase();
    const filtered = overview.registry.filter((row) => {
      if (gradeFilter && row.current_rating !== gradeFilter) return false;
      if (registryFilter === 'rated' && row.current_rating === 'NR') return false;
      if (registryFilter === 'ig' && row.grade_category !== 'Investment Grade') return false;
      if (
        registryFilter === 'speculative' &&
        row.grade_category !== 'Speculative Grade' &&
        row.grade_category !== 'Default'
      ) {
        return false;
      }
      if (registryFilter === 'watch' && row.creditwatch === 'none') return false;
      if (registryFilter === 'nr' && row.current_rating !== 'NR') return false;
      if (!q) return true;
      return (
        row.display_name.toLowerCase().includes(q) ||
        row.provider_id.toLowerCase().includes(q) ||
        row.current_rating.toLowerCase().includes(q) ||
        row.tier_label.toLowerCase().includes(q) ||
        row.wire_protocol.toLowerCase().includes(q)
      );
    });

    const factor = sortDir === 'asc' ? 1 : -1;
    return [...filtered].sort((a, b) => {
      switch (sortKey) {
        case 'name':
          return a.display_name.localeCompare(b.display_name) * factor;
        case 'turns':
          return (a.observed_turns - b.observed_turns) * factor;
        case 'volatility':
          return (a.behavioral_notch_penalty - b.behavioral_notch_penalty) * factor;
        case 'decided':
          return (a.last_decided_at_ms - b.last_decided_at_ms) * factor;
        case 'rating':
        default: {
          const rDiff = (ratingRank(a.current_rating) - ratingRank(b.current_rating)) * factor;
          if (rDiff !== 0) return rDiff;
          return b.observed_turns - a.observed_turns || a.display_name.localeCompare(b.display_name);
        }
      }
    });
  }, [overview.registry, registryFilter, gradeFilter, search, sortKey, sortDir]);

  const openProviderOpinion = (providerId: string) => {
    setSelectedProviderId(providerId);
    setOpinionsMode('provider');
    setTab('opinions');
  };

  const openDeskForProvider = (providerId: string) => {
    setPrefillTrigger(null);
    setSelectedProviderId(providerId);
    setTab('desk');
  };

  const initiateWatchFromTrigger = (trigger: SurveillanceTrigger) => {
    setSelectedProviderId(trigger.provider_id);
    setPrefillTrigger(trigger);
    setTab('desk');
  };

  const openPublication = (pub: CreditPublication) => {
    setActivePublicationId(pub.publication_id);
    setOpinionsMode('publications');
    setTab('opinions');
  };

  const displayedPublication = useMemo(() => {
    if (activePublicationId) {
      const hit = overview.publications.find((p) => p.publication_id === activePublicationId);
      if (hit) return hit;
    }
    return overview.publications[0] ?? null;
  }, [activePublicationId, overview.publications]);

  const transitions = overview.stats.transitions;

  const handlePublishComparative = async () => {
    setCompBanner(null);
    const res = await publishComparativeAnalysis('EGG, Chief Cat Economist');
    if (res.ok && res.publication) {
      setCompBanner('Comparative Credit Analysis archived to Institutional Wire with SHA-256 stamp.');
      openPublication(res.publication);
    } else {
      setCompBanner(res.message || 'Unable to publish comparative study.');
    }
  };

  return (
    <main id="main" className="cmc-page">
      {/* Top Institutional Ribbon */}
      <div className="cmc-ribbon" role="region" aria-label="MEOW/ACC CreditWatch agency tape">
        <div className="cmc-ribbon__inner">
          <div className="cmc-ribbon__metrics">
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Agency:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--accent">MEOW/ACC CreditWatch</span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Rated Venues:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--up">
                {overview.stats.rated_providers} / {overview.stats.total_providers}
              </span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Active CreditWatch:</span>
              <span className="cmc-ribbon__v">{overview.stats.active_creditwatch_count}</span>
            </span>
            {transitions && (
              <span className="cmc-ribbon__stat">
                <span className="cmc-ribbon__k">Net Drift:</span>
                <span className="cmc-ribbon__v">
                  {transitions.net_drift_notches > 0
                    ? `+${transitions.net_drift_notches}`
                    : transitions.net_drift_notches}{' '}
                  notches ({transitions.total_upgrades}↑ / {transitions.total_downgrades}↓)
                </span>
              </span>
            )}
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Methodology:</span>
              <span className="cmc-ribbon__v">{overview.methodology_version}</span>
            </span>
          </div>
          <div className="cmc-ribbon__right">
            <MarketOmnibox assets={marketData.assets} exchanges={marketData.exchanges} />
            <span className="cmc-live-pill">
              <span
                className={`cmc-live-dot ${liveReachable || hasLiveData ? '' : 'cmc-live-dot--shard'}`}
                aria-hidden="true"
              />
              {liveReachable
                ? 'Authoritative Ledger'
                : `GLXB Evidence · Rev #${marketData.schedule.revision}`}
            </span>
          </div>
        </div>
      </div>

      <MarketSubNav
        active="creditwatch"
        counts={{
          models: marketData.assets.length,
          exchanges: marketData.exchanges.length,
          categories: marketData.categories?.length ?? 0,
        }}
      />

      <div className="cmc-wrap cw-terminal">
        {/* Institutional Masthead */}
        <section className="cw-masthead" aria-label="MEOW/ACC CreditWatch institutional masthead">
          <div className="cw-masthead__top">
            <div>
              <h1 className="cw-masthead__title">
                MEOW/ACC CreditWatch — Independent Provider Ratings Agency
              </h1>
              <p className="cw-masthead__motto">
                <em>{overview.motto}</em> Formal operational, behavioral, commercial, and governance
                credit opinions over AI inference providers under methodology{' '}
                <span className="cw-mono">{overview.methodology_version}</span>.
              </p>
            </div>
            <div className="cw-masthead__meta">
              <button
                type="button"
                className="cw-btn cw-btn--sm"
                onClick={() => setPaletteOpen(true)}
                title="Open Quick-Jump Command Palette (Cmd+K / Ctrl+K)"
              >
                Quick Jump <span className="cw-kbd">⌘K</span>
              </button>
              <span
                className={`cw-meta-chip ${liveReachable ? 'cw-meta-chip--live' : 'cw-meta-chip--warn'}`}
              >
                {liveReachable ? 'LIVE COMMITTEE LEDGER' : 'GLXB EVIDENCE MIRROR'}
              </span>
              <span className="cw-meta-chip">{overview.methodology_version}</span>
              <span className="cw-meta-chip">
                {overview.observed_turns_total.toLocaleString()} VERIFIED TURNS
              </span>
            </div>
          </div>

          <div className="cw-stats-strip">
            <div className="cw-stat-cell">
              <span className="cw-stat-cell__label">Investment Grade (AAA–BBB)</span>
              <span className="cw-stat-cell__value">{overview.stats.investment_grade_count}</span>
              <span className="cw-stat-cell__sub">
                of {overview.stats.rated_providers} formally rated
              </span>
            </div>
            <div className="cw-stat-cell">
              <span className="cw-stat-cell__label">Speculative &amp; Default (BB–D)</span>
              <span className="cw-stat-cell__value">
                {overview.stats.speculative_grade_count + overview.stats.default_count}
              </span>
              <span className="cw-stat-cell__sub">
                {overview.stats.default_count} in Default (D)
              </span>
            </div>
            <div className="cw-stat-cell">
              <span className="cw-stat-cell__label">Not Rated (NR Gate)</span>
              <span className="cw-stat-cell__value">{overview.stats.not_rated_count}</span>
              <span className="cw-stat-cell__sub">Strict insufficient-evidence floor</span>
            </div>
            <div className="cw-stat-cell">
              <span className="cw-stat-cell__label">Active CreditWatch</span>
              <span className="cw-stat-cell__value">{overview.stats.active_creditwatch_count}</span>
              <span className="cw-stat-cell__sub">
                {overview.stats.surveillance_triggers_count} surveillance trigger(s)
              </span>
            </div>
            <div className="cw-stat-cell">
              <span className="cw-stat-cell__label">Credit Migration</span>
              <span className="cw-stat-cell__value">
                {transitions
                  ? `${transitions.total_upgrades}↑ / ${transitions.total_downgrades}↓`
                  : `${overview.stats.total_rating_actions} acts`}
              </span>
              <span className="cw-stat-cell__sub">
                {transitions
                  ? `${transitions.rising_stars_count} Rising Stars · ${transitions.fallen_angels_count} Fallen Angels`
                  : `${overview.stats.total_publications} publication(s)`}
              </span>
            </div>
          </div>

          {/* Interactive Rating Scale Filter Strip */}
          <div className="cw-distribution-bar" role="group" aria-label="Filter registry by rating grade">
            {overview.stats.rating_counts.map(([code, count]) => {
              const typedCode = code as CreditRatingCode;
              const isSelected = gradeFilter === typedCode;
              return (
                <button
                  key={code}
                  type="button"
                  className={`cw-dist-chip ${isSelected ? 'is-active' : ''}`}
                  onClick={() => {
                    setGradeFilter((cur) => (cur === typedCode ? null : typedCode));
                    setTab('registry');
                  }}
                  title={`Filter Ratings Registry to ${code} (${count} providers)`}
                >
                  <strong>{code}</strong>
                  <span>{count}</span>
                </button>
              );
            })}
            {gradeFilter && (
              <button
                type="button"
                className="cw-dist-chip"
                onClick={() => setGradeFilter(null)}
              >
                Clear {gradeFilter} ×
              </button>
            )}
          </div>

          <div className="cw-shortcut-hint" aria-label="Terminal keyboard shortcuts">
            <span>
              <span className="cw-kbd">⌘K</span> quick jump
            </span>
            <span>
              <span className="cw-kbd">1</span>–<span className="cw-kbd">{visibleTabs.length}</span>{' '}
              switch sections
            </span>
            <span>
              <span className="cw-kbd">/</span> search registry
            </span>
            <span>
              <span className="cw-kbd">Esc</span> clear grade filter
            </span>
            <span>Click any rating chip above to filter by exact credit grade</span>
          </div>
        </section>

        {/* 7 Required Institutional Terminal Sections */}
        <nav className="cw-tabs" aria-label="CreditWatch institutional sections">
          <button
            type="button"
            className={`cw-tab ${tab === 'registry' ? 'is-active' : ''}`}
            onClick={() => setTab('registry')}
          >
            <span className="cw-kbd">1</span>
            <span>Ratings Registry</span>
            <span className="cw-tab__count">{overview.stats.total_providers}</span>
          </button>
          <button
            type="button"
            className={`cw-tab ${tab === 'creditwatch' ? 'is-active' : ''}`}
            onClick={() => setTab('creditwatch')}
          >
            <span className="cw-kbd">2</span>
            <span>CreditWatch</span>
            <span
              className={`cw-tab__count ${overview.stats.active_creditwatch_count > 0 ? 'cw-tab__count--alert' : ''}`}
            >
              {overview.stats.active_creditwatch_count}
            </span>
          </button>
          <button
            type="button"
            className={`cw-tab ${tab === 'actions' ? 'is-active' : ''}`}
            onClick={() => setTab('actions')}
          >
            <span className="cw-kbd">3</span>
            <span>Rating Actions</span>
            <span className="cw-tab__count">{overview.recent_actions.length}</span>
          </button>
          <button
            type="button"
            className={`cw-tab ${tab === 'opinions' ? 'is-active' : ''}`}
            onClick={() => setTab('opinions')}
          >
            <span className="cw-kbd">4</span>
            <span>Credit Opinions</span>
            {isAdmin && <span className="cw-tab__count">{overview.publications.length}</span>}
          </button>
          <button
            type="button"
            className={`cw-tab ${tab === 'methodology' ? 'is-active' : ''}`}
            onClick={() => setTab('methodology')}
          >
            <span className="cw-kbd">5</span>
            <span>Rating Methodology</span>
          </button>
          {isAdmin && (
            <button
              type="button"
              className={`cw-tab ${tab === 'desk' ? 'is-active' : ''}`}
              onClick={() => setTab('desk')}
            >
              <span className="cw-kbd">6</span>
              <span>Analyst Desk</span>
            </button>
          )}
          <button
            type="button"
            className={`cw-tab ${tab === 'surveillance' ? 'is-active' : ''}`}
            onClick={() => setTab('surveillance')}
          >
            <span className="cw-kbd">{isAdmin ? '7' : '6'}</span>
            <span>Market Surveillance</span>
            <span
              className={`cw-tab__count ${overview.surveillance_triggers.length > 0 ? 'cw-tab__count--alert' : ''}`}
            >
              {overview.surveillance_triggers.length}
            </span>
          </button>
        </nav>

        {/* SECTION 1: RATINGS REGISTRY */}
        {tab === 'registry' && (
          <RatingsRegistryPanel
            overview={overview}
            filteredRegistry={filteredRegistry}
            isAdmin={isAdmin}
            gradeFilter={gradeFilter}
            registryFilter={registryFilter}
            search={search}
            searchInputRef={searchInputRef}
            sortKey={sortKey}
            sortDir={sortDir}
            expandedRowId={expandedRowId}
            onRegistryFilterChange={setRegistryFilter}
            onSearchChange={setSearch}
            onSort={handleSort}
            onToggleExpand={(providerId) =>
              setExpandedRowId((cur) => (cur === providerId ? null : providerId))
            }
            onOpenProviderOpinion={openProviderOpinion}
            onOpenDesk={() => setTab('desk')}
            onOpenDeskForProvider={openDeskForProvider}
          />
        )}

        {/* SECTION 2: CREDITWATCH SURVEILLANCE */}
        {tab === 'creditwatch' && (
          <CreditWatchDocketPanel
            overview={overview}
            isAdmin={isAdmin}
            onOpenDesk={() => setTab('desk')}
            onOpenDeskForProvider={openDeskForProvider}
            onOpenProviderOpinion={openProviderOpinion}
            onOpenPublication={openPublication}
          />
        )}

        {/* SECTION 3: RATING ACTIONS ARCHIVE */}
        {tab === 'actions' && (
          <RatingActionsPanel
            overview={overview}
            isAdmin={isAdmin}
            onOpenDesk={() => setTab('desk')}
            onOpenProviderOpinion={openProviderOpinion}
            onOpenPublication={openPublication}
          />
        )}

        {/* SECTION 4: CREDIT OPINIONS & INSTITUTIONAL PUBLICATIONS */}
        {tab === 'opinions' && (
          <CreditOpinionsPanel
            overview={overview}
            isAdmin={isAdmin}
            mutating={mutating}
            opinionsMode={opinionsMode}
            effectiveProviderId={effectiveProviderId}
            activeProfile={activeProfile}
            displayedPublication={displayedPublication}
            compareA={compareA}
            compareB={compareB}
            compBanner={compBanner}
            onOpinionsModeChange={setOpinionsMode}
            onSelectProvider={setSelectedProviderId}
            onSelectPublicationId={setActivePublicationId}
            onCompareAChange={setCompareA}
            onCompareBChange={setCompareB}
            onPublishComparative={() => void handlePublishComparative()}
            onOpenProviderOpinion={openProviderOpinion}
            onOpenDeskForProvider={openDeskForProvider}
            onOpenPublication={openPublication}
            onResolveEvidence={resolveExternalEvidence}
          />
        )}

        {/* SECTION 5: RATING METHODOLOGY */}
        {tab === 'methodology' && <RatingMethodologyPanel methodology={overview.methodology} />}

        {/* SECTION 6: ANALYST DESK (ADMIN ONLY) */}
        {isAdmin && tab === 'desk' && (
          <AnalystDeskView
            overview={overview}
            selectedProviderId={effectiveProviderId}
            onSelectProvider={setSelectedProviderId}
            prefillTrigger={prefillTrigger}
            onClearPrefill={() => setPrefillTrigger(null)}
            mutating={mutating}
            liveReachable={liveReachable}
            onSubmitCommitteeAction={submitCommitteeAction}
            onPlaceCreditWatch={placeOnCreditWatch}
            onResolveCreditWatch={resolveCreditWatchCase}
            onSubmitExternalEvidence={submitExternalEvidence}
            onReleaseOverride={releaseCommitteeOverride}
            onRunPeriodicReview={runPeriodicReview}
            onOpenPublication={openPublication}
          />
        )}

        {/* SECTION 7: MARKET SURVEILLANCE */}
        {tab === 'surveillance' && (
          <MarketSurveillancePanel
            overview={overview}
            isAdmin={isAdmin}
            mutating={mutating}
            onOpenDesk={() => setTab('desk')}
            onOpenProviderOpinion={openProviderOpinion}
            onInitiateWatchFromTrigger={initiateWatchFromTrigger}
            onResolveExternalEvidence={resolveExternalEvidence}
          />
        )}
      </div>
      <CreditWatchCommandPalette
        open={paletteOpen}
        isAdmin={isAdmin}
        overview={overview}
        onClose={() => setPaletteOpen(false)}
        onSelectTab={setTab}
        onSelectProviderOpinion={openProviderOpinion}
        onSelectProviderDesk={openDeskForProvider}
        onSelectPublication={openPublication}
      />
    </main>
  );
}
