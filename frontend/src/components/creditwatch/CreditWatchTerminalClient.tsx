// [LAYER: UI]
'use client';

import { Fragment, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import Link from 'next/link';
import { useSearchParams } from 'next/navigation';
import { useAuthSession } from '@/auth/useAuthSession';
import { useMarketData } from '@/rankings/useMarketData';
import { MarketOmnibox } from '@/components/rankings/MarketOmnibox';
import { MarketSubNav } from '@/components/rankings/MarketSubNav';
import { useCreditWatchData } from '@/creditwatch/useCreditWatchData';
import { ratingRank } from '@/creditwatch/fallbackEngine';
import { gradeCharacterForRating } from '@/creditwatch/pedagogy';
import type {
  CreditPublication,
  CreditRatingCode,
  PillarId,
  ProviderCreditProfileResponse,
  SurveillanceTrigger,
} from '@/creditwatch/types';
import {
  AuthorityBadge,
  CreditRatingBadge,
  CreditWatchPill,
  OriginTag,
  OutlookBadge,
  formatUtcTimestamp,
} from './CreditWatchBadges';
import { CreditPublicationViewer } from './CreditPublicationViewer';
import { ProviderOpinionView } from './ProviderOpinionView';
import { AnalystDeskView } from './AnalystDeskView';
import { CreditWatchCommandPalette } from './CreditWatchCommandPalette';

export type CreditWatchTab =
  | 'registry'
  | 'creditwatch'
  | 'actions'
  | 'opinions'
  | 'methodology'
  | 'desk'
  | 'surveillance';

type RegistryFilter = 'all' | 'rated' | 'ig' | 'speculative' | 'watch' | 'nr';
type RegistrySortKey = 'rating' | 'name' | 'turns' | 'volatility' | 'decided';
type OpinionsSubMode = 'provider' | 'publications' | 'comparative';

const ORDERED_TABS: CreditWatchTab[] = [
  'registry',
  'creditwatch',
  'actions',
  'opinions',
  'methodology',
  'desk',
  'surveillance',
];

const PILLAR_SHORT: Record<PillarId, string> = {
  operational_reliability: 'I',
  execution_consistency: 'II',
  infrastructure_resilience: 'III',
  commercial_integrity: 'IV',
  platform_governance: 'V',
  behavioral_risk: 'VI',
};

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
  }, [effectiveProviderId, liveReachable, fetchProviderProfile, getProfileSync, overview.generated_at_ms]);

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

  const peerList = overview.comparative.peers;
  const effCompareA =
    compareA && peerList.some((p) => p.provider_id === compareA)
      ? compareA
      : peerList[0]?.provider_id ?? '';
  const effCompareB =
    compareB && peerList.some((p) => p.provider_id === compareB)
      ? compareB
      : peerList[1]?.provider_id ?? peerList[0]?.provider_id ?? '';
  const peerA = peerList.find((p) => p.provider_id === effCompareA) ?? null;
  const peerB = peerList.find((p) => p.provider_id === effCompareB) ?? null;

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

  const sortIndicator = (key: RegistrySortKey) =>
    sortKey === key ? (sortDir === 'asc' ? '▲' : '▼') : '↕';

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
              <span className="cw-kbd">1</span>–<span className="cw-kbd">{visibleTabs.length}</span> switch sections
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
          <section className="cw-plate">
            <div className="cw-plate__head">
              <div>
                <h2 className="cw-plate__title">
                  Official Institutional Ratings Registry
                  {gradeFilter ? ` — Filtered: ${gradeFilter}` : ''}
                </h2>
                <p className="cw-plate__sub">
                  Independent credit standings across all {overview.stats.total_providers} Factory AI
                  inference providers. Unobserved venues remain strictly NR rather than receiving
                  unearned grades.
                </p>
              </div>
              {isAdmin && (
                <button
                  type="button"
                  className="cw-btn cw-btn--primary"
                  onClick={() => setTab('desk')}
                >
                  Open Analyst Desk
                </button>
              )}
            </div>

            <div className="cw-toolbar">
              <div className="cw-filter-group">
                {(
                  [
                    ['all', `All (${overview.registry.length})`],
                    ['rated', `Rated (${overview.stats.rated_providers})`],
                    ['ig', `Investment Grade (${overview.stats.investment_grade_count})`],
                    [
                      'speculative',
                      `Speculative / D (${overview.stats.speculative_grade_count + overview.stats.default_count})`,
                    ],
                    ['watch', `On CreditWatch (${overview.stats.active_creditwatch_count})`],
                    ['nr', `NR (${overview.stats.not_rated_count})`],
                  ] as Array<[RegistryFilter, string]>
                ).map(([id, label]) => (
                  <button
                    key={id}
                    type="button"
                    className={`cw-filter-btn ${registryFilter === id ? 'is-active' : ''}`}
                    onClick={() => setRegistryFilter(id)}
                  >
                    {label}
                  </button>
                ))}
              </div>
              <input
                ref={searchInputRef}
                id="cw-registry-search"
                name="cw-registry-search"
                type="search"
                className="cw-input"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="Press / to filter by provider, rating (AAA, BBB, NR)..."
                aria-label="Filter ratings registry"
                style={{ minWidth: 280 }}
              />
            </div>

            <div className="cw-table-wrap">
              <table className="cw-table">
                <thead>
                  <tr>
                    <th>
                      <button
                        type="button"
                        className="cw-th-sort"
                        onClick={() => handleSort('name')}
                      >
                        Provider <span>{sortIndicator('name')}</span>
                      </button>
                    </th>
                    <th>
                      <button
                        type="button"
                        className="cw-th-sort"
                        onClick={() => handleSort('rating')}
                      >
                        Rating <span>{sortIndicator('rating')}</span>
                      </button>
                    </th>
                    <th>Outlook</th>
                    <th>CreditWatch</th>
                    <th>Authority</th>
                    <th>Six Pillars (I–VI)</th>
                    <th>
                      <button
                        type="button"
                        className="cw-th-sort"
                        onClick={() => handleSort('volatility')}
                      >
                        Volatility <span>{sortIndicator('volatility')}</span>
                      </button>
                    </th>
                    <th>
                      <button
                        type="button"
                        className="cw-th-sort"
                        onClick={() => handleSort('turns')}
                      >
                        Evidence <span>{sortIndicator('turns')}</span>
                      </button>
                    </th>
                    <th>Dossier</th>
                  </tr>
                </thead>
                <tbody>
                  {filteredRegistry.map((row) => {
                    const isExpanded = expandedRowId === row.provider_id;
                    const tf = row.transport_forensics;
                    return (
                      <Fragment key={row.provider_id}>
                        <tr>
                          <td>
                            <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
                              <button
                                type="button"
                                className={`cw-expand-btn ${isExpanded ? 'is-open' : ''}`}
                                onClick={() =>
                                  setExpandedRowId((cur) =>
                                    cur === row.provider_id ? null : row.provider_id,
                                  )
                                }
                                aria-expanded={isExpanded}
                                aria-label={`Inspect ${row.display_name} credit summary`}
                                title="Expand inline credit dissection"
                              >
                                {isExpanded ? '▾' : '▸'}
                              </button>
                              <span
                                className="cmc-monogram"
                                style={{
                                  background: row.color_hex,
                                  width: 30,
                                  height: 30,
                                  fontSize: '0.7rem',
                                  flexShrink: 0,
                                }}
                              >
                                {row.monogram}
                              </span>
                              <div>
                                <button
                                  type="button"
                                  onClick={() => openProviderOpinion(row.provider_id)}
                                  style={{
                                    background: 'none',
                                    border: 0,
                                    padding: 0,
                                    color: '#ffffff',
                                    fontWeight: 800,
                                    fontSize: '0.88rem',
                                    cursor: 'pointer',
                                    textAlign: 'left',
                                  }}
                                >
                                  {row.display_name}
                                </button>
                                <div style={{ fontSize: '0.74rem', color: '#9ba8cb' }}>
                                  {row.tier_label} · {row.wire_protocol}
                                </div>
                              </div>
                            </div>
                          </td>
                          <td>
                            <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                              <img
                                src={gradeCharacterForRating(row.current_rating).src}
                                alt={gradeCharacterForRating(row.current_rating).title}
                                width={34}
                                height={34}
                                loading="lazy"
                                className="cw-chibi-mini"
                              />
                              <CreditRatingBadge rating={row.current_rating} />
                              <div>
                                <div style={{ fontSize: '0.75rem', fontWeight: 700, color: '#dfe7ff' }}>
                                  {row.rating_classification}
                                </div>
                                {row.status !== 'active' && row.status !== 'not_rated' && (
                                  <div className="cw-mono" style={{ fontSize: '0.68rem', color: '#ffc4d1' }}>
                                    {row.status.toUpperCase()}
                                  </div>
                                )}
                              </div>
                            </div>
                          </td>
                          <td>
                            <OutlookBadge outlook={row.outlook} />
                          </td>
                          <td>
                            <CreditWatchPill direction={row.creditwatch} />
                          </td>
                          <td>
                            <AuthorityBadge authority={row.authority} />
                          </td>
                          <td>
                            <div className="cw-pillar-dots" title="Pillars I–VI assessment bands">
                              {row.pillar_bands.map(([pid, band]) => (
                                <span
                                  key={pid}
                                  className={`cw-pillar-dot cw-band--${band}`}
                                  title={`${pid.replace(/_/g, ' ')}: ${band}`}
                                >
                                  {PILLAR_SHORT[pid]}
                                </span>
                              ))}
                            </div>
                          </td>
                          <td className="cw-mono">
                            {row.behavioral_notch_penalty > 0 ? (
                              <span style={{ color: '#ffb340', fontWeight: 700 }}>
                                -{row.behavioral_notch_penalty} notch
                              </span>
                            ) : (
                              <span style={{ color: '#95a3c6' }}>0</span>
                            )}
                          </td>
                          <td>
                            <div className="cw-mono" style={{ fontSize: '0.76rem' }}>
                              {row.observed_turns.toLocaleString()} turns
                            </div>
                            <div style={{ fontSize: '0.72rem', color: '#9ba8cb' }}>
                              {row.evidence_sufficiency}
                              {row.external_evidence_count > 0
                                ? ` · ${row.external_evidence_count} ext`
                                : ''}
                            </div>
                          </td>
                          <td>
                            <div style={{ display: 'flex', gap: 6 }}>
                              <button
                                type="button"
                                className="cw-btn cw-btn--sm"
                                onClick={() => openProviderOpinion(row.provider_id)}
                              >
                                Opinion
                              </button>
                              {isAdmin && (
                                <button
                                  type="button"
                                  className="cw-btn cw-btn--sm"
                                  onClick={() => openDeskForProvider(row.provider_id)}
                                >
                                  Desk
                                </button>
                              )}
                            </div>
                          </td>
                        </tr>
                        {isExpanded && (
                          <tr className="cw-inspector-row">
                            <td colSpan={9}>
                              <div className="cw-inspector-box">
                                <div className="cw-inspector-box__head">
                                  <div>
                                    <strong>{row.display_name}</strong> ·{' '}
                                    <span className="cw-mono" style={{ color: '#a9b9ff' }}>
                                      Model Indicated: {row.algorithmic_indicated_rating}
                                      {row.committee_override ? ' (Committee Override Active)' : ''}
                                    </span>
                                  </div>
                                  <div style={{ display: 'flex', gap: 8 }}>
                                    <button
                                      type="button"
                                      className="cw-btn cw-btn--sm cw-btn--primary"
                                      onClick={() => openProviderOpinion(row.provider_id)}
                                    >
                                      View Rating Breakdown
                                    </button>
                                    {isAdmin && (
                                      <button
                                        type="button"
                                        className="cw-btn cw-btn--sm"
                                        onClick={() => openDeskForProvider(row.provider_id)}
                                      >
                                        Convene Committee
                                      </button>
                                    )}
                                    <Link
                                      href={`/providers/${row.provider_id}`}
                                      className="cw-btn cw-btn--sm"
                                    >
                                      Exchange Telemetry
                                    </Link>
                                  </div>
                                </div>
                                <p className="cw-inspector-box__rationale">
                                  {row.headline_rationale}
                                </p>
                                <div className="cw-inspector-box__meta">
                                  <span>
                                    Models: <strong>{row.active_models_count}</strong>/
                                    {row.catalog_models_count} active
                                  </span>
                                  <span>
                                    Triggers: <strong>{row.active_triggers_count}</strong> active
                                  </span>
                                  {tf && (
                                    <>
                                      <span>
                                        429s: <strong className="cw-mono">{tf.rate_limit_hits}</strong>
                                      </span>
                                      <span>
                                        5xx/Timeouts:{' '}
                                        <strong className="cw-mono">
                                          {tf.server_error_hits + tf.timeout_hits}
                                        </strong>
                                      </span>
                                      <span>
                                        Contract Faults:{' '}
                                        <strong className="cw-mono">{tf.contract_error_hits}</strong>
                                      </span>
                                      <span>
                                        Failovers:{' '}
                                        <strong className="cw-mono">
                                          {tf.provider_failover_turns}
                                        </strong>
                                        {tf.rescue_failover_turns > 0
                                          ? ` (${tf.rescue_failover_turns} rescued)`
                                          : ''}
                                      </span>
                                    </>
                                  )}
                                </div>
                              </div>
                            </td>
                          </tr>
                        )}
                      </Fragment>
                    );
                  })}
                  {filteredRegistry.length === 0 && (
                    <tr>
                      <td colSpan={9} style={{ textAlign: 'center', padding: 28, color: '#9ba8cb' }}>
                        No providers match the active filter.
                      </td>
                    </tr>
                  )}
                </tbody>
              </table>
            </div>
          </section>
        )}

        {/* SECTION 2: CREDITWATCH SURVEILLANCE */}
        {tab === 'creditwatch' && (
          <div>
            <section className="cw-plate">
              <div className="cw-plate__head">
                <div>
                  <h2 className="cw-plate__title">Active CreditWatch Surveillance Docket</h2>
                  <p className="cw-plate__sub">
                    CreditWatch indicates an active near-term review triggered by material operational,
                    behavioral, commercial, or governance developments. Placement never automatically
                    mutates the standing rating.
                  </p>
                </div>
                {isAdmin && (
                  <button
                    type="button"
                    className="cw-btn cw-btn--primary"
                    onClick={() => setTab('desk')}
                  >
                    Place Provider on CreditWatch
                  </button>
                )}
              </div>

              {overview.active_creditwatch.length === 0 ? (
                <div className="cw-alert" style={{ marginBottom: 0 }}>
                  No providers are currently placed on active CreditWatch. Inspect Market
                  Surveillance triggers or open the Analyst Desk to place a provider on CreditWatch
                  Positive, Negative, or Developing.
                </div>
              ) : (
                <div className="cw-table-wrap">
                  <table className="cw-table">
                    <thead>
                      <tr>
                        <th>Provider</th>
                        <th>Standing Rating</th>
                        <th>Designation</th>
                        <th>Placed (UTC)</th>
                        <th>Resolution Window</th>
                        <th>Analytical Basis</th>
                        <th>Actions</th>
                      </tr>
                    </thead>
                    <tbody>
                      {overview.active_creditwatch.map((cw) => {
                        const bulletin = overview.publications.find(
                          (p) => p.publication_id === cw.placement_bulletin_id,
                        );
                        return (
                          <tr key={cw.case_id}>
                            <td>
                              <strong>{cw.provider_display_name}</strong>
                              <div className="cw-mono" style={{ fontSize: '0.7rem', color: '#9ba8cb' }}>
                                {cw.case_id}
                              </div>
                            </td>
                            <td>
                              <CreditRatingBadge rating={cw.rating_at_placement} />
                            </td>
                            <td>
                              <CreditWatchPill direction={cw.direction} />
                            </td>
                            <td className="cw-mono">{formatUtcTimestamp(cw.placed_at_ms)}</td>
                            <td className="cw-mono">{cw.expected_resolution_window}</td>
                            <td style={{ maxWidth: 340, color: '#d5dff7' }}>{cw.analytical_basis}</td>
                            <td>
                              <div style={{ display: 'flex', gap: 6 }}>
                                {isAdmin && bulletin && (
                                  <button
                                    type="button"
                                    className="cw-btn cw-btn--sm"
                                    onClick={() => openPublication(bulletin)}
                                  >
                                    Bulletin
                                  </button>
                                )}
                                {isAdmin ? (
                                  <button
                                    type="button"
                                    className="cw-btn cw-btn--sm cw-btn--primary"
                                    onClick={() => openDeskForProvider(cw.provider_id)}
                                  >
                                    Resolve
                                  </button>
                                ) : (
                                  <button
                                    type="button"
                                    className="cw-btn cw-btn--sm"
                                    onClick={() => openProviderOpinion(cw.provider_id)}
                                  >
                                    View Breakdown
                                  </button>
                                )}
                              </div>
                            </td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                </div>
              )}
            </section>

            {overview.resolved_creditwatch.length > 0 && (
              <section className="cw-plate">
                <h3 className="cw-plate__title">Resolved CreditWatch History</h3>
                <div className="cw-table-wrap" style={{ marginTop: 12 }}>
                  <table className="cw-table">
                    <thead>
                      <tr>
                        <th>Provider</th>
                        <th>Prior Watch</th>
                        <th>Resolved (UTC)</th>
                        <th>Resolution Summary</th>
                        <th>Bulletin</th>
                      </tr>
                    </thead>
                    <tbody>
                      {overview.resolved_creditwatch.map((cw) => {
                        const resPub = overview.publications.find(
                          (p) => p.publication_id === cw.resolution_bulletin_id,
                        );
                        return (
                          <tr key={cw.case_id}>
                            <td>{cw.provider_display_name}</td>
                            <td>
                              <CreditWatchPill direction={cw.direction} />
                            </td>
                            <td className="cw-mono">{formatUtcTimestamp(cw.resolved_at_ms)}</td>
                            <td style={{ color: '#cbd6f3' }}>{cw.resolution_summary ?? 'Resolved'}</td>
                            <td>
                              {isAdmin && resPub ? (
                                <button
                                  type="button"
                                  className="cw-btn cw-btn--sm"
                                  onClick={() => openPublication(resPub)}
                                >
                                  Read Bulletin
                                </button>
                              ) : (
                                <button
                                  type="button"
                                  className="cw-btn cw-btn--sm"
                                  onClick={() => openProviderOpinion(cw.provider_id)}
                                >
                                  View Breakdown
                                </button>
                              )}
                            </td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                </div>
              </section>
            )}
          </div>
        )}

        {/* SECTION 3: RATING ACTIONS ARCHIVE */}
        {tab === 'actions' && (
          <section className="cw-plate">
            <div className="cw-plate__head">
              <div>
                <h2 className="cw-plate__title">Historical Rating Actions Archive</h2>
                <p className="cw-plate__sub">
                  Immutable institutional record of every assignment, affirmation, upgrade,
                  downgrade, suspension, and withdrawal. Every action is bound to a reproducible
                  SHA-256 digest and an eight-paragraph Rating Action Report.
                </p>
              </div>
              {isAdmin && (
                <button
                  type="button"
                  className="cw-btn cw-btn--primary"
                  onClick={() => setTab('desk')}
                >
                  Convene Rating Action
                </button>
              )}
            </div>

            {overview.recent_actions.length === 0 ? (
              <div className="cw-alert" style={{ marginBottom: 0 }}>
                No rating actions recorded yet. Once providers satisfy the minimum evidence
                sufficiency gate or the Rating Committee convenes an action, full auditable records
                will appear here.
              </div>
            ) : (
              <div className="cw-table-wrap">
                <table className="cw-table">
                  <thead>
                    <tr>
                      <th>Timestamp (UTC)</th>
                      <th>Provider</th>
                      <th>Action</th>
                      <th>Transition</th>
                      <th>Outlook</th>
                      <th>Authority</th>
                      <th>Evidence</th>
                      <th>Publication</th>
                    </tr>
                  </thead>
                  <tbody>
                    {overview.recent_actions.map((act) => {
                      const pub = overview.publications.find(
                        (p) => p.publication_id === act.publication_id,
                      );
                      return (
                        <tr key={act.action_id}>
                          <td className="cw-mono">{formatUtcTimestamp(act.decided_at_ms)}</td>
                          <td>
                            <button
                              type="button"
                              onClick={() => openProviderOpinion(act.provider_id)}
                              style={{
                                background: 'none',
                                border: 0,
                                padding: 0,
                                color: '#ffffff',
                                fontWeight: 700,
                                cursor: 'pointer',
                              }}
                            >
                              {act.provider_display_name}
                            </button>
                            <div className="cw-mono" style={{ fontSize: '0.68rem', color: '#9ba8cb' }}>
                              SHA {act.record_sha256.slice(0, 12)}
                            </div>
                          </td>
                          <td>
                            <strong>{act.action_type.replace(/_/g, ' ').toUpperCase()}</strong>
                          </td>
                          <td>
                            <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                              <CreditRatingBadge rating={act.previous_rating} size="sm" />
                              <span className="cw-mono" style={{ color: '#9ba8cb' }}>
                                →
                              </span>
                              <CreditRatingBadge rating={act.new_rating} size="sm" />
                            </span>
                          </td>
                          <td>
                            <OutlookBadge outlook={act.new_outlook} />
                          </td>
                          <td>
                            <AuthorityBadge authority={act.authority} />
                          </td>
                          <td className="cw-mono" style={{ fontSize: '0.75rem' }}>
                            {act.observed_turns} turns ({act.evidence_sufficiency})
                          </td>
                          <td>
                            {isAdmin && pub ? (
                              <button
                                type="button"
                                className="cw-btn cw-btn--sm cw-btn--primary"
                                onClick={() => openPublication(pub)}
                              >
                                8-Para Report
                              </button>
                            ) : (
                              <button
                                type="button"
                                className="cw-btn cw-btn--sm"
                                onClick={() => openProviderOpinion(act.provider_id)}
                              >
                                View Breakdown
                              </button>
                            )}
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            )}
          </section>
        )}

        {/* SECTION 4: CREDIT OPINIONS & INSTITUTIONAL PUBLICATIONS */}
        {tab === 'opinions' && (
          <div>
            <div className="cw-toolbar" style={{ marginBottom: 14 }}>
              <div className="cw-filter-group">
                <button
                  type="button"
                  className={`cw-filter-btn ${opinionsMode === 'provider' ? 'is-active' : ''}`}
                  onClick={() => setOpinionsMode('provider')}
                >
                  Provider Breakdown
                </button>
                <button
                  type="button"
                  className={`cw-filter-btn ${opinionsMode === 'comparative' ? 'is-active' : ''}`}
                  onClick={() => setOpinionsMode('comparative')}
                >
                  Compare Providers
                </button>
                {isAdmin && (
                  <button
                    type="button"
                    className={`cw-filter-btn ${opinionsMode === 'publications' ? 'is-active' : ''}`}
                    onClick={() => setOpinionsMode('publications')}
                  >
                    Admin: 8-Paragraph Reports ({overview.publications.length})
                  </button>
                )}
              </div>

              {opinionsMode === 'provider' && (
                <select
                  className="cw-select"
                  aria-label="Select provider credit opinion"
                  value={effectiveProviderId}
                  onChange={(e) => setSelectedProviderId(e.target.value)}
                >
                  {overview.registry.map((r) => (
                    <option key={r.provider_id} value={r.provider_id}>
                      {r.display_name} [{r.current_rating}] ({r.observed_turns} runs)
                    </option>
                  ))}
                </select>
              )}
            </div>

            {opinionsMode === 'provider' && activeProfile && (
              <ProviderOpinionView
                profile={activeProfile}
                isAdmin={isAdmin}
                mutating={mutating}
                onOpenDesk={openDeskForProvider}
                onOpenPublication={openPublication}
                onResolveEvidence={resolveExternalEvidence}
              />
            )}

            {isAdmin && opinionsMode === 'publications' && (
              <div className="cw-split">
                <aside className="cw-plate" style={{ marginBottom: 0 }}>
                  <h3 className="cw-plate__title">Institutional Wire Archive</h3>
                  <p className="cw-plate__sub">
                    Rating Action Reports, CreditWatch Bulletins, Periodic Reviews, and Comparative
                    Studies.
                  </p>
                  <div style={{ display: 'flex', flexDirection: 'column', gap: 8, marginTop: 12 }}>
                    {overview.publications.map((pub) => {
                      const isSel = displayedPublication?.publication_id === pub.publication_id;
                      return (
                        <button
                          key={pub.publication_id}
                          type="button"
                          onClick={() => setActivePublicationId(pub.publication_id)}
                          style={{
                            textAlign: 'left',
                            padding: 12,
                            borderRadius: 12,
                            border: isSel
                              ? '1px solid #6b8cff'
                              : '1px solid rgba(169, 185, 255, 0.14)',
                            background: isSel ? 'rgba(40, 73, 188, 0.25)' : '#0d1221',
                            color: '#eef3ff',
                            cursor: 'pointer',
                          }}
                        >
                          <div
                            style={{
                              display: 'flex',
                              justifyContent: 'space-between',
                              gap: 6,
                              marginBottom: 4,
                            }}
                          >
                            <span className="cw-origin-tag">
                              {pub.kind.replace(/_/g, ' ').toUpperCase()}
                            </span>
                            {pub.rating_at_publication && (
                              <CreditRatingBadge rating={pub.rating_at_publication} size="sm" />
                            )}
                          </div>
                          <div style={{ fontSize: '0.84rem', fontWeight: 700, lineHeight: 1.35 }}>
                            {pub.title}
                          </div>
                          <div
                            className="cw-mono"
                            style={{ fontSize: '0.7rem', color: '#9ba8cb', marginTop: 4 }}
                          >
                            {formatUtcTimestamp(pub.published_at_ms)} · {pub.paragraphs.length} para
                          </div>
                        </button>
                      );
                    })}
                    {overview.publications.length === 0 && (
                      <div style={{ color: '#9ba8cb', fontSize: '0.84rem' }}>
                        No publications archived yet. Issue a Rating Action or Periodic Review in
                        the Analyst Desk.
                      </div>
                    )}
                  </div>
                </aside>

                <div>
                  {displayedPublication ? (
                    <CreditPublicationViewer
                      publication={displayedPublication}
                      onSelectProvider={openProviderOpinion}
                    />
                  ) : (
                    <div className="cw-plate">Select a publication from the wire archive.</div>
                  )}
                </div>
              </div>
            )}

            {opinionsMode === 'comparative' && (
              <div>
                <section className="cw-plate">
                  <div className="cw-plate__head">
                    <div>
                      <h2 className="cw-plate__title">{overview.comparative.title}</h2>
                      <p className="cw-plate__sub">{overview.comparative.executive_summary}</p>
                    </div>
                    <button
                      type="button"
                      className="cw-btn cw-btn--primary"
                      disabled={mutating}
                      onClick={() => void handlePublishComparative()}
                    >
                      Publish Comparative Study to Wire
                    </button>
                  </div>

                  {compBanner && <div className="cw-alert cw-alert--success">{compBanner}</div>}

                  <ul className="cw-list" style={{ marginTop: 8, marginBottom: 18 }}>
                    {overview.comparative.key_findings.map((f, i) => (
                      <li key={i}>{f}</li>
                    ))}
                  </ul>

                  {/* Head-to-Head Peer Credit Comparison */}
                  {peerList.length >= 2 && peerA && peerB && (
                    <div
                      style={{
                        marginBottom: 18,
                        paddingBottom: 18,
                        borderBottom: '1px solid rgba(169, 185, 255, 0.14)',
                      }}
                    >
                      <div className="cw-toolbar">
                        <strong style={{ color: '#ffffff', fontSize: '0.95rem' }}>
                          Head-to-Head Credit Comparison
                        </strong>
                        <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8, alignItems: 'center' }}>
                          <select
                            className="cw-select"
                            aria-label="Select first peer provider"
                            value={effCompareA}
                            onChange={(e) => setCompareA(e.target.value)}
                          >
                            {peerList.map((p) => (
                              <option key={p.provider_id} value={p.provider_id}>
                                {p.display_name} [{p.current_rating}]
                              </option>
                            ))}
                          </select>
                          <span className="cw-mono" style={{ color: '#9ba8cb' }}>
                            vs
                          </span>
                          <select
                            className="cw-select"
                            aria-label="Select second peer provider"
                            value={effCompareB}
                            onChange={(e) => setCompareB(e.target.value)}
                          >
                            {peerList.map((p) => (
                              <option key={p.provider_id} value={p.provider_id}>
                                {p.display_name} [{p.current_rating}]
                              </option>
                            ))}
                          </select>
                        </div>
                      </div>

                      <div className="cw-h2h-grid">
                        {[peerA, peerB].map((peer, idx) => (
                          <div key={`${peer.provider_id}-${idx}`} className="cw-h2h-card">
                            <div
                              style={{
                                display: 'flex',
                                alignItems: 'center',
                                justifyContent: 'space-between',
                                gap: 10,
                                marginBottom: 10,
                              }}
                            >
                              <div>
                                <strong style={{ fontSize: '1.02rem', color: '#ffffff' }}>
                                  {peer.display_name}
                                </strong>
                                <div style={{ fontSize: '0.75rem', color: '#9ba8cb' }}>
                                  {peer.tier_label} · {peer.observed_turns.toLocaleString()} turns
                                </div>
                              </div>
                              <CreditRatingBadge rating={peer.current_rating} />
                            </div>
                            <div style={{ display: 'flex', flexWrap: 'wrap', gap: 6, marginBottom: 10 }}>
                              <OutlookBadge outlook={peer.outlook} />
                              <CreditWatchPill direction={peer.creditwatch} />
                            </div>
                            <div className="cw-mono" style={{ fontSize: '0.8rem', color: '#dce4fa', lineHeight: 1.7 }}>
                              <div>Verified Ship Rate: {(peer.verified_ship_rate * 100).toFixed(1)}%</div>
                              <div>
                                Latency: p50 {peer.p50_ms}ms / p95 {peer.p95_ms}ms (
                                {peer.tail_ratio != null ? `${peer.tail_ratio.toFixed(2)}x` : 'N/A'})
                              </div>
                              <div>Behavioral Penalty: -{peer.behavioral_notch_penalty} notch(es)</div>
                              <div>Strongest Pillar: {peer.strongest_pillar.replace(/_/g, ' ')}</div>
                              <div>Weakest Pillar: {peer.weakest_pillar.replace(/_/g, ' ')}</div>
                            </div>
                            <p style={{ margin: '10px 0 0', fontSize: '0.8rem', color: '#b4c2e3' }}>
                              {peer.differentiating_driver}
                            </p>
                          </div>
                        ))}
                      </div>
                    </div>
                  )}

                  <div className="cw-table-wrap">
                    <table className="cw-table">
                      <thead>
                        <tr>
                          <th>Provider</th>
                          <th>Rating</th>
                          <th>Outlook</th>
                          <th>Turns</th>
                          <th>Ship %</th>
                          <th>p50 / p95</th>
                          <th>Tail Ratio</th>
                          <th>Behavioral Drag</th>
                          <th>Primary Credit Differentiator</th>
                        </tr>
                      </thead>
                      <tbody>
                        {overview.comparative.peers.map((peer) => (
                          <tr key={peer.provider_id}>
                            <td>
                              <button
                                type="button"
                                onClick={() => openProviderOpinion(peer.provider_id)}
                                style={{
                                  background: 'none',
                                  border: 0,
                                  padding: 0,
                                  color: '#ffffff',
                                  fontWeight: 700,
                                  cursor: 'pointer',
                                }}
                              >
                                {peer.display_name}
                              </button>
                              <div style={{ fontSize: '0.72rem', color: '#9ba8cb' }}>
                                {peer.tier_label}
                              </div>
                            </td>
                            <td>
                              <CreditRatingBadge rating={peer.current_rating} />
                            </td>
                            <td>
                              <OutlookBadge outlook={peer.outlook} />
                            </td>
                            <td className="cw-mono">{peer.observed_turns.toLocaleString()}</td>
                            <td className="cw-mono">{(peer.verified_ship_rate * 100).toFixed(1)}%</td>
                            <td className="cw-mono">
                              {peer.p50_ms}ms / {peer.p95_ms}ms
                            </td>
                            <td className="cw-mono">
                              {peer.tail_ratio != null ? `${peer.tail_ratio.toFixed(2)}x` : 'N/A'}
                            </td>
                            <td className="cw-mono">
                              {peer.behavioral_notch_penalty > 0
                                ? `-${peer.behavioral_notch_penalty} notch`
                                : '0'}
                            </td>
                            <td style={{ color: '#d0daf4', maxWidth: 280 }}>
                              {peer.differentiating_driver}
                            </td>
                          </tr>
                        ))}
                        {overview.comparative.peers.length === 0 && (
                          <tr>
                            <td colSpan={9} style={{ textAlign: 'center', padding: 24, color: '#9ba8cb' }}>
                              No rated peers meet the 5-turn sufficiency gate yet.
                            </td>
                          </tr>
                        )}
                      </tbody>
                    </table>
                  </div>
                </section>
              </div>
            )}
          </div>
        )}

        {/* SECTION 5: RATING METHODOLOGY */}
        {tab === 'methodology' && (
          <div>
            <section className="cw-plate">
              <h2 className="cw-plate__title">
                Official Rating Methodology — {overview.methodology.version}
              </h2>
              <p className="cw-plate__sub" style={{ maxWidth: '78ch' }}>
                {overview.methodology.thesis}
              </p>
              <p
                style={{
                  marginTop: 12,
                  fontSize: '0.9rem',
                  lineHeight: 1.65,
                  color: '#dce4fa',
                  maxWidth: '78ch',
                }}
              >
                {overview.methodology.governance_statement}
              </p>
            </section>

            <section className="cw-plate">
              <h3 className="cw-plate__title">Institutional Rating Scale Definitions (AAA – D, NR)</h3>
              <div className="cw-table-wrap" style={{ marginTop: 12 }}>
                <table className="cw-table">
                  <thead>
                    <tr>
                      <th>Rating</th>
                      <th>Classification</th>
                      <th>Category</th>
                      <th>Institutional Creditworthiness Definition</th>
                    </tr>
                  </thead>
                  <tbody>
                    {overview.methodology.rating_scale.map((item) => (
                      <tr key={item.code}>
                        <td>
                          <CreditRatingBadge rating={item.code} />
                        </td>
                        <td>
                          <strong>{item.classification}</strong>
                        </td>
                        <td>{item.grade_category}</td>
                        <td style={{ color: '#d5dff7', lineHeight: 1.5 }}>{item.definition}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </section>

            <section className="cw-plate">
              <h3 className="cw-plate__title">
                Six Analytical Pillars &amp; Non-Linear Interaction Rules
              </h3>
              <div className="cw-pillar-grid" style={{ marginTop: 14 }}>
                {overview.methodology.pillars.map((p) => (
                  <div key={p.pillar} className="cw-pillar-box">
                    <h4>
                      {p.numeral}. {p.title}
                    </h4>
                    <p
                      style={{
                        margin: '8px 0',
                        fontSize: '0.84rem',
                        color: '#dce4fa',
                        lineHeight: 1.55,
                      }}
                    >
                      {p.mandate}
                    </p>
                    <ul className="cw-list">
                      {p.indicators.map((ind, i) => (
                        <li key={i}>{ind}</li>
                      ))}
                    </ul>
                    <div
                      style={{
                        marginTop: 10,
                        paddingTop: 8,
                        borderTop: '1px solid rgba(169, 185, 255, 0.14)',
                        fontSize: '0.78rem',
                        color: '#a9b9ff',
                      }}
                    >
                      <strong>Interaction Rule:</strong> {p.interaction_rule}
                    </div>
                  </div>
                ))}
              </div>
            </section>

            <div className="cw-two-col">
              <section className="cw-plate">
                <h3 className="cw-plate__title">Non-Linear Synthesis &amp; Behavioral Volatility</h3>
                <ul className="cw-list">
                  {overview.methodology.non_linear_rules.map((r, i) => (
                    <li key={`nl-${i}`}>{r}</li>
                  ))}
                  {overview.methodology.behavioral_penalty_rules.map((r, i) => (
                    <li key={`bp-${i}`}>{r}</li>
                  ))}
                </ul>
              </section>

              <section className="cw-plate">
                <h3 className="cw-plate__title">Evidence Integrity &amp; Separation of Concepts</h3>
                <ul className="cw-list">
                  {overview.methodology.evidence_integrity_rules.map((r, i) => (
                    <li key={`ei-${i}`}>{r}</li>
                  ))}
                </ul>
                <div
                  style={{
                    marginTop: 14,
                    paddingTop: 12,
                    borderTop: '1px solid rgba(169, 185, 255, 0.14)',
                    fontSize: '0.84rem',
                    color: '#d4ddf6',
                    lineHeight: 1.55,
                  }}
                >
                  <div>
                    <strong>Creditworthiness:</strong>{' '}
                    {overview.methodology.separation_of_concepts.creditworthiness}
                  </div>
                  <div style={{ marginTop: 6 }}>
                    <strong>Operational Performance:</strong>{' '}
                    {overview.methodology.separation_of_concepts.operational_performance}
                  </div>
                  <div style={{ marginTop: 6 }}>
                    <strong>Market Sentiment:</strong>{' '}
                    {overview.methodology.separation_of_concepts.market_sentiment}
                  </div>
                  <div style={{ marginTop: 6 }}>
                    <strong>Economic Productivity:</strong>{' '}
                    {overview.methodology.separation_of_concepts.economic_productivity}
                  </div>
                </div>
              </section>
            </div>
          </div>
        )}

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
          <div>
            <section className="cw-plate">
              <div className="cw-plate__head">
                <div>
                  <h2 className="cw-plate__title">
                    Market Surveillance — Material Credit Standing Triggers
                  </h2>
                  <p className="cw-plate__sub">
                    Continuous surveillance detecting persistent service deterioration, latency
                    volatility regimes, commercial waste tax anomalies, and external governance
                    filings.
                  </p>
                </div>
                <Link href="/signals" className="cw-btn">
                  View Market Quant Signals
                </Link>
              </div>

              {overview.surveillance_triggers.length === 0 ? (
                <div className="cw-alert" style={{ marginBottom: 0 }}>
                  No active surveillance triggers tripped in the current telemetry observation
                  window. Filing external commercial or governance evidence in the Analyst Desk will
                  immediately surface material triggers here.
                </div>
              ) : (
                <div className="cw-table-wrap">
                  <table className="cw-table">
                    <thead>
                      <tr>
                        <th>Severity</th>
                        <th>Provider</th>
                        <th>Trigger Category</th>
                        <th>Provenance</th>
                        <th>Signal</th>
                        <th>Recommended Watch</th>
                        <th>Action</th>
                      </tr>
                    </thead>
                    <tbody>
                      {overview.surveillance_triggers.map((tr) => (
                        <tr key={tr.trigger_id}>
                          <td>
                            <span
                              className={`cw-pill ${tr.severity === 'critical' || tr.severity === 'high' ? 'cw-pill--negative' : tr.severity === 'medium' ? 'cw-pill--developing' : 'cw-pill--positive'}`}
                            >
                              {tr.severity.toUpperCase()}
                            </span>
                          </td>
                          <td>
                            <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                              <CreditRatingBadge rating={tr.current_rating} size="sm" />
                              <strong>{tr.provider_display_name}</strong>
                            </div>
                          </td>
                          <td>
                            <strong>{tr.category}</strong>
                            <div style={{ fontSize: '0.78rem', color: '#b7c4e4' }}>{tr.headline}</div>
                          </td>
                          <td>
                            <OriginTag origin={tr.origin} />
                          </td>
                          <td className="cw-mono">{tr.metric_badge}</td>
                          <td>
                            <CreditWatchPill direction={tr.suggested_creditwatch} />
                          </td>
                          <td>
                            {isAdmin ? (
                              <button
                                type="button"
                                className="cw-btn cw-btn--sm cw-btn--primary"
                                onClick={() => initiateWatchFromTrigger(tr)}
                              >
                                {tr.already_on_creditwatch ? 'Review Case' : 'Initiate Watch'}
                              </button>
                            ) : (
                              <button
                                type="button"
                                className="cw-btn cw-btn--sm"
                                onClick={() => openProviderOpinion(tr.provider_id)}
                              >
                                View Breakdown
                              </button>
                            )}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </section>

            {/* External Evidence Docket */}
            <section className="cw-plate">
              <div className="cw-plate__head">
                <div>
                  <h3 className="cw-plate__title">External Evidence Docket</h3>
                  <p className="cw-plate__sub">
                    Verifiable commercial, governance, and outage filings explicitly separated from
                    directly observed telemetry receipts.
                  </p>
                </div>
                {isAdmin && (
                  <button type="button" className="cw-btn" onClick={() => setTab('desk')}>
                    File External Evidence
                  </button>
                )}
              </div>
              {overview.external_evidence.length === 0 ? (
                <div style={{ color: '#9ba8cb', fontSize: '0.86rem' }}>
                  No external evidence filings currently recorded on the docket.
                </div>
              ) : (
                <div className="cw-table-wrap">
                  <table className="cw-table">
                    <thead>
                      <tr>
                        <th>Status</th>
                        <th>Provider</th>
                        <th>Pillar</th>
                        <th>Severity</th>
                        <th>Filing</th>
                        <th>Reference</th>
                        <th>Remediation</th>
                      </tr>
                    </thead>
                    <tbody>
                      {overview.external_evidence.map((ev) => (
                        <tr key={ev.evidence_id}>
                          <td>
                            <span
                              className={`cw-pill ${ev.active ? 'cw-pill--negative' : 'cw-pill--positive'}`}
                            >
                              {ev.active ? 'ACTIVE' : 'REMEDIATED'}
                            </span>
                          </td>
                          <td>{ev.provider_id}</td>
                          <td>{ev.pillar.replace(/_/g, ' ')}</td>
                          <td>
                            <span
                              className={`cw-pill ${ev.severity === 'critical' || ev.severity === 'high' ? 'cw-pill--negative' : 'cw-pill--developing'}`}
                            >
                              {ev.severity.toUpperCase()}
                            </span>
                          </td>
                          <td>
                            <strong>{ev.headline}</strong>
                            <div style={{ fontSize: '0.78rem', color: '#b4c2e3' }}>{ev.detail}</div>
                            {ev.resolution_note && (
                              <div style={{ fontSize: '0.74rem', color: '#9dffb7', marginTop: 4 }}>
                                Resolution: {ev.resolution_note}
                              </div>
                            )}
                          </td>
                          <td className="cw-mono" style={{ fontSize: '0.75rem' }}>
                            {ev.source_reference}
                          </td>
                          <td>
                            {ev.active ? (
                              <button
                                type="button"
                                className="cw-btn cw-btn--sm"
                                disabled={mutating}
                                onClick={() =>
                                  void resolveExternalEvidence(ev.evidence_id, ev.provider_id, {
                                    resolution_note:
                                      'Remediation confirmed via surveillance docket audit.',
                                    resolved_by: 'MEOW/ACC Surveillance Desk',
                                  })
                                }
                              >
                                Mark Remediated
                              </button>
                            ) : (
                              <span className="cw-mono" style={{ fontSize: '0.72rem', color: '#95a3c6' }}>
                                {formatUtcTimestamp(ev.resolved_at_ms)}
                              </span>
                            )}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </section>
          </div>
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
