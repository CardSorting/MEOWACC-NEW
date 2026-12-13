// [LAYER: UI]
'use client';

import { useMemo, useState } from 'react';
import Link from 'next/link';
import { Icon } from '@/components/Icon';
import { useMarketData } from '@/rankings/useMarketData';
import { useCreditWatchData } from '@/creditwatch/useCreditWatchData';
import { CreditRatingBadge } from '@/components/creditwatch/CreditWatchBadges';
import {
  formatCompactTokens,
  formatLatencyMs,
} from '@/rankings/tokenomics';
import { MarketOmnibox } from './MarketOmnibox';
import { MarketSubNav } from './MarketSubNav';
import {
  HorizontalRankBarChart,
  InteractiveDonutChart,
} from './MarketChartsPrimitives';
import {
  MiniSparkline,
  SearchIcon,
  SortCaret,
} from './TokenomicsPrimitives';

type ExchangeFilter =
  | 'all'
  | 'live'
  | 'flagship'
  | 'subscription_hub'
  | 'fast_router'
  | 'local_custom';

type ExchangeSortKey =
  | 'rank'
  | 'name'
  | 'score'
  | 'verified_cap'
  | 'volume'
  | 'models'
  | 'ship_rate'
  | 'cache'
  | 'latency';

function humanizeProtocol(proto: string): string {
  return proto
    .replace(/_/g, ' ')
    .replace(/\bopenai\b/gi, 'OpenAI')
    .replace(/\bopen ai\b/gi, 'OpenAI')
    .replace(/\banthropic\b/gi, 'Anthropic')
    .replace(/\bgemini\b/gi, 'Gemini');
}

export function ProviderExchangesClient() {
  const { data, hasLiveData } = useMarketData('all');
  const { overview: creditOverview } = useCreditWatchData();
  const [filter, setFilter] = useState<ExchangeFilter>('all');
  const [search, setSearch] = useState('');
  const [sortKey, setSortKey] = useState<ExchangeSortKey>('rank');
  const [sortDir, setSortDir] = useState<'asc' | 'desc'>('asc');

  const creditByProvider = useMemo(() => {
    const m = new Map<string, (typeof creditOverview.registry)[number]>();
    for (const r of creditOverview.registry) {
      m.set(r.provider_id.toLowerCase(), r);
    }
    return m;
  }, [creditOverview.registry]);

  const exchanges = data.exchanges;
  const pulse = data.global;
  const schedule = data.schedule;

  const counts = useMemo(() => {
    return {
      all: exchanges.length,
      live: exchanges.filter((e) => e.observed_live).length,
      flagship: exchanges.filter((e) => e.tier === 'flagship').length,
      subscription_hub: exchanges.filter((e) => e.tier === 'subscription_hub').length,
      fast_router: exchanges.filter((e) => e.tier === 'fast_router').length,
      local_custom: exchanges.filter((e) => e.tier === 'local_custom' || e.is_local).length,
    };
  }, [exchanges]);

  const topLiveExchange = useMemo(
    () => exchanges.find((e) => e.observed_live) ?? null,
    [exchanges],
  );

  const bestCacheExchange = useMemo(
    () =>
      [...exchanges]
        .filter((e) => e.observed_live)
        .sort((a, b) => b.avg_kv_cache_hit_rate - a.avg_kv_cache_hit_rate)[0] ?? null,
    [exchanges],
  );

  const rows = useMemo(() => {
    const q = search.trim().toLowerCase();
    const filtered = exchanges.filter((ex) => {
      if (filter === 'live' && !ex.observed_live) return false;
      if (filter === 'flagship' && ex.tier !== 'flagship') return false;
      if (filter === 'subscription_hub' && ex.tier !== 'subscription_hub') return false;
      if (filter === 'fast_router' && ex.tier !== 'fast_router') return false;
      if (filter === 'local_custom' && ex.tier !== 'local_custom' && !ex.is_local) return false;
      if (!q) return true;
      return (
        ex.display_name.toLowerCase().includes(q) ||
        ex.id.toLowerCase().includes(q) ||
        ex.monogram.toLowerCase().includes(q) ||
        ex.billing_hint.toLowerCase().includes(q) ||
        ex.wire_protocol.toLowerCase().includes(q) ||
        ex.catalog_model_ids.some((m) => m.toLowerCase().includes(q))
      );
    });

    const factor = sortDir === 'asc' ? 1 : -1;
    return [...filtered].sort((a, b) => {
      // Keep observed live venues cleanly grouped ahead of unobserved catalog when sorting by rank
      if (sortKey === 'rank') {
        if (a.observed_live !== b.observed_live) return a.observed_live ? -1 : 1;
        const ra = a.rank_exchange ?? 9999;
        const rb = b.rank_exchange ?? 9999;
        return (ra - rb) * factor || a.display_name.localeCompare(b.display_name);
      }
      switch (sortKey) {
        case 'name':
          return a.display_name.localeCompare(b.display_name) * factor;
        case 'score':
          return (a.exchange_score - b.exchange_score) * factor;
        case 'verified_cap':
          return (a.verified_token_cap - b.verified_token_cap) * factor;
        case 'volume':
          return (a.raw_token_volume - b.raw_token_volume) * factor;
        case 'models':
          return (a.catalog_models_count - b.catalog_models_count) * factor;
        case 'ship_rate':
          return (a.verified_ship_rate - b.verified_ship_rate) * factor;
        case 'cache':
          return (a.avg_kv_cache_hit_rate - b.avg_kv_cache_hit_rate) * factor;
        case 'latency': {
          const la = a.median_p50_ms || Number.MAX_SAFE_INTEGER;
          const lb = b.median_p50_ms || Number.MAX_SAFE_INTEGER;
          return (la - lb) * factor;
        }
      }
    });
  }, [exchanges, filter, search, sortKey, sortDir]);

  const handleSort = (key: ExchangeSortKey) => {
    if (sortKey === key) {
      setSortDir((d) => (d === 'asc' ? 'desc' : 'asc'));
    } else {
      setSortKey(key);
      setSortDir(key === 'rank' || key === 'name' || key === 'latency' ? 'asc' : 'desc');
    }
  };

  return (
    <main id="main" className="cmc-page">
      <div className="cmc-ribbon" role="region" aria-label="Global provider exchange metrics">
        <div className="cmc-ribbon__inner">
          <div className="cmc-ribbon__metrics">
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Provider Exchanges:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--accent">{counts.all}</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--up">{counts.live} observed live</span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Verified Cap:</span>
              <span className="cmc-ribbon__v">
                {formatCompactTokens(pulse.total_verified_token_cap)} vTOK
              </span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Turns Observed:</span>
              <span className="cmc-ribbon__v">{pulse.total_turns.toLocaleString()}</span>
            </span>
          </div>
          <div className="cmc-ribbon__right">
            <MarketOmnibox assets={data.assets} exchanges={exchanges} />
            <span className="cmc-live-pill">
              <span
                className={`cmc-live-dot ${hasLiveData ? '' : 'cmc-live-dot--shard'}`}
                aria-hidden="true"
              />
              {hasLiveData ? `Live · Rev #${schedule.revision}` : `GLXB · Rev #${schedule.revision}`}
            </span>
            <Link href="/" className="cmc-ribbon__analytics-link">
              <span>Model Rankings</span>
              <Icon name="arrow-right" />
            </Link>
          </div>
        </div>
      </div>

      <MarketSubNav
        active="providers"
        counts={{
          models: data.assets.length,
          exchanges: exchanges.length,
          categories: data.categories?.length ?? 0,
        }}
      />

      <div className="cmc-wrap">
        <header className="cmc-head">
          <div className="cmc-head__row">
            <div>
              <h1 className="cmc-head__title">Top AI Provider Exchanges &amp; Inference Venues</h1>
              <p className="cmc-head__lede">
                Every model lab, subscription transport, multi-model router, and local runtime in
                the <strong>{counts.all}-provider</strong> <code>HEAV3NS-MICRO</code> factory—ranked
                by Exchange Velocity Score, verified token throughput, prompt-cache reuse, and real
                wall-clock latency.
              </p>
            </div>
            <div className="cmc-head__controls">
              <Link href="/" className="cmc-action-btn">
                Model Tokenomics Cap
              </Link>
              <Link href="/compare?mode=providers" className="cmc-action-btn cmc-action-btn--pink">
                Compare Exchanges <Icon name="arrow-right" />
              </Link>
            </div>
          </div>
        </header>

        {/* 4-Plate Exchange Overview Strip */}
        <section className="cmc-bento" aria-label="Provider exchanges overview">
          <article className="cmc-plate">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">Exchange Coverage</h2>
              <span className="cmc-plate__badge cmc-plate__badge--up">65-Provider Factory</span>
            </div>
            <div className="cmc-plate__big">
              {counts.live}
              <span className="cmc-plate__unit">/ {counts.all} live</span>
            </div>
            <div className="cmc-plate__foot">
              <span>
                Direct Labs <strong>{counts.flagship}</strong>
              </span>
              <span>
                Local $0 <strong>{counts.local_custom}</strong>
              </span>
            </div>
          </article>

          <article className="cmc-plate">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">Top Exchange by Share</h2>
              <span className="cmc-plate__badge cmc-plate__badge--neutral">#1 Verified</span>
            </div>
            <div className="cmc-plate__big" style={{ fontSize: '1.22rem' }}>
              {topLiveExchange ? topLiveExchange.display_name : 'Awaiting Telemetry'}
            </div>
            <div className="cmc-plate__foot">
              <span>
                Ship Share{' '}
                <strong>
                  {topLiveExchange ? `${topLiveExchange.verified_ship_share_pct.toFixed(1)}%` : '—'}
                </strong>
              </span>
              <span>
                Turns <strong>{topLiveExchange ? topLiveExchange.turns.toLocaleString() : '0'}</strong>
              </span>
            </div>
          </article>

          <article className="cmc-plate">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">Best KV-Cache Venue</h2>
              <span className="cmc-plate__badge cmc-plate__badge--up">Context Reuse</span>
            </div>
            <div className="cmc-plate__big" style={{ fontSize: '1.22rem' }}>
              {bestCacheExchange ? bestCacheExchange.display_name : 'Awaiting Telemetry'}
            </div>
            <div className="cmc-plate__foot">
              <span>
                KV Hit{' '}
                <strong>
                  {bestCacheExchange
                    ? `${Math.round(bestCacheExchange.avg_kv_cache_hit_rate * 100)}%`
                    : '—'}
                </strong>
              </span>
              <span>
                p50{' '}
                <strong>
                  {bestCacheExchange ? formatLatencyMs(bestCacheExchange.median_p50_ms) : '—'}
                </strong>
              </span>
            </div>
          </article>

          <article className="cmc-plate">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">Billing Rail Mix</h2>
              <span className="cmc-plate__badge cmc-plate__badge--neutral">Honest Metering</span>
            </div>
            <div className="cmc-dom-bar">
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
            <div className="cmc-dom-legend">
              <span>Cloud {Math.round(pulse.cloud_ship_share_pct)}%</span>
              <span>Sub {Math.round(pulse.subscription_ship_share_pct)}%</span>
              <span>Local {Math.round(pulse.local_ship_share_pct)}%</span>
            </div>
          </article>
        </section>

        {/* 2-Panel Visual Exchange Analytics Deck */}
        <section className="cmc-charts-grid" style={{ paddingBottom: 18 }} aria-label="Provider exchange charts">
          <div className="cmc-plate">
            <InteractiveDonutChart
              title="65-Provider Factory Tier Distribution"
              badge={`${counts.all} Venues`}
              centerLabel="Exchanges"
              slices={[
                { id: 'flagship', label: 'Direct Labs', value: counts.flagship, color: '#4c73ff' },
                { id: 'subscription_hub', label: 'Subscription Rails', value: counts.subscription_hub, color: '#ff4fa3' },
                { id: 'fast_router', label: 'Fast Routers & Clouds', value: counts.fast_router, color: '#ffb340' },
                { id: 'local_custom', label: 'Local & Self-Hosted', value: counts.local_custom, color: '#30d158' },
              ]}
              formatValue={(v) => `${Math.round(v)} venues`}
            />
          </div>

          <div className="cmc-plate">
            <HorizontalRankBarChart
              title="Observed Exchange Trust & Velocity Leaders"
              badge={`${counts.live} Live`}
              items={exchanges
                .filter((e) => e.observed_live)
                .slice(0, 6)
                .map((e) => ({
                  id: e.id,
                  label: e.display_name,
                  sublabel: `${e.turns.toLocaleString()} turns · ${Math.round(e.verified_ship_rate * 100)}% ship`,
                  value: e.exchange_score,
                  formattedValue: `${e.exchange_score.toFixed(1)} / 100`,
                  color: e.color_hex,
                  href: `/providers/${e.id}`,
                }))}
            />
          </div>
        </section>

        {/* Filter & Search Toolbar */}
        <section className="cmc-toolbar" aria-label="Filter provider exchanges">
          <div className="cmc-cats" role="tablist" aria-label="Provider exchange categories">
            {(
              [
                { id: 'all', label: 'All Exchanges', count: counts.all },
                { id: 'live', label: 'Observed Live', count: counts.live },
                { id: 'flagship', label: 'Direct Labs', count: counts.flagship },
                { id: 'subscription_hub', label: 'Subscriptions', count: counts.subscription_hub },
                { id: 'fast_router', label: 'Fast & Hubs', count: counts.fast_router },
                { id: 'local_custom', label: 'Local & Self-Hosted', count: counts.local_custom },
              ] as Array<{ id: ExchangeFilter; label: string; count: number }>
            ).map((pill) => (
              <button
                key={pill.id}
                type="button"
                role="tab"
                aria-selected={filter === pill.id}
                className={`cmc-cat-pill ${filter === pill.id ? 'is-active' : ''}`}
                onClick={() => setFilter(pill.id)}
              >
                <span>{pill.label}</span>
                <span className="cmc-cat-pill__count">{pill.count}</span>
              </button>
            ))}
          </div>

          <div className="cmc-tools-right">
            <label className="cmc-search">
              <SearchIcon />
              <input
                id="providers-exchange-search"
                name="providers-exchange-search"
                type="search"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="Search 65 providers, protocols…"
                aria-label="Search provider exchanges"
              />
            </label>
          </div>
        </section>

        {/* Provider Exchanges Table */}
        <section className="cmc-table-plate" aria-label="Provider exchanges ranking table">
          <div className="cmc-table-scroll">
            <table className="cmc-table">
              <thead>
                <tr>
                  <th className="is-center cmc-col-rank" style={{ width: 56 }}>
                    <button type="button" className="cmc-th-btn" onClick={() => handleSort('rank')}>
                      #
                      <SortCaret active={sortKey === 'rank'} dir={sortDir} />
                    </button>
                  </th>
                  <th className="is-left">
                    <button type="button" className="cmc-th-btn" onClick={() => handleSort('name')}>
                      Exchange / Provider
                      <SortCaret active={sortKey === 'name'} dir={sortDir} />
                    </button>
                  </th>
                  <th>
                    <button type="button" className="cmc-th-btn" onClick={() => handleSort('score')}>
                      Exchange Score
                      <SortCaret active={sortKey === 'score'} dir={sortDir} />
                    </button>
                  </th>
                  <th>Credit Rating</th>
                  <th>
                    <button
                      type="button"
                      className="cmc-th-btn"
                      onClick={() => handleSort('verified_cap')}
                    >
                      Verified Cap
                      <SortCaret active={sortKey === 'verified_cap'} dir={sortDir} />
                    </button>
                  </th>
                  <th>
                    <button
                      type="button"
                      className="cmc-th-btn"
                      onClick={() => handleSort('volume')}
                    >
                      Token Volume
                      <SortCaret active={sortKey === 'volume'} dir={sortDir} />
                    </button>
                  </th>
                  <th>
                    <button
                      type="button"
                      className="cmc-th-btn"
                      onClick={() => handleSort('models')}
                    >
                      Models
                      <SortCaret active={sortKey === 'models'} dir={sortDir} />
                    </button>
                  </th>
                  <th>
                    <button
                      type="button"
                      className="cmc-th-btn"
                      onClick={() => handleSort('ship_rate')}
                    >
                      Ship %
                      <SortCaret active={sortKey === 'ship_rate'} dir={sortDir} />
                    </button>
                  </th>
                  <th>
                    <button type="button" className="cmc-th-btn" onClick={() => handleSort('cache')}>
                      KV-Cache
                      <SortCaret active={sortKey === 'cache'} dir={sortDir} />
                    </button>
                  </th>
                  <th>
                    <button
                      type="button"
                      className="cmc-th-btn"
                      onClick={() => handleSort('latency')}
                    >
                      p50 / TTFT
                      <SortCaret active={sortKey === 'latency'} dir={sortDir} />
                    </button>
                  </th>
                  <th>Last 7d</th>
                </tr>
              </thead>

              <tbody>
                {rows.map((ex) => {
                  const shipPct = ex.verified_ship_rate * 100;
                  const shipTone = shipPct >= 80 ? 'high' : shipPct >= 55 ? 'mid' : 'low';
                  return (
                    <tr key={ex.id} className="cmc-row">
                      <td className="is-center cmc-col-rank">
                        <span className="cmc-rank-num">
                          {ex.rank_exchange != null ? ex.rank_exchange : '—'}
                        </span>
                      </td>

                      <td className="is-left">
                        <Link
                          href={`/providers/${ex.id}`}
                          className="cmc-asset"
                          style={{ textDecoration: 'none' }}
                        >
                          <span
                            className="cmc-monogram"
                            style={{ background: ex.color_hex }}
                          >
                            {ex.monogram}
                          </span>
                          <div className="cmc-asset__meta">
                            <div className="cmc-asset__top">
                              <span className="cmc-asset__name cmc-asset__name-link">
                                {ex.display_name}
                              </span>
                              <span className="cmc-asset__ticker">{ex.id}</span>
                            </div>
                            <div className="cmc-asset__sub">
                              <span>{humanizeProtocol(ex.wire_protocol)}</span>
                              <span
                                className={`cmc-tag ${
                                  ex.observed_live
                                    ? 'cmc-tag--local'
                                    : ex.is_local
                                      ? 'cmc-tag--venues'
                                      : ''
                                }`}
                              >
                                {ex.observed_live ? 'PoT · GLXB Verified' : ex.billing_hint}
                              </span>
                            </div>
                          </div>
                        </Link>
                      </td>

                      <td>
                        <div className="cmc-cell-stack">
                          <span className="cmc-cell-primary">
                            {ex.observed_live ? ex.exchange_score.toFixed(1) : '—'}
                          </span>
                          <span className="cmc-cell-sub">
                            {ex.observed_live ? '/ 100 trust' : 'Tracked catalog'}
                          </span>
                        </div>
                      </td>

                      <td>
                        {(() => {
                          const cw = creditByProvider.get(ex.id.toLowerCase());
                          const rating = cw?.current_rating ?? 'NR';
                          return (
                            <Link
                              href={`/creditwatch?tab=opinions&provider=${encodeURIComponent(ex.id)}`}
                              style={{
                                display: 'inline-flex',
                                flexDirection: 'column',
                                gap: 3,
                                textDecoration: 'none',
                              }}
                              title="Open MEOW/ACC CreditWatch Opinion (separate from Exchange Score & vTOK)"
                            >
                              <CreditRatingBadge rating={rating} size="sm" />
                              <span className="cmc-cell-sub">
                                {cw?.creditwatch && cw.creditwatch !== 'none'
                                  ? `CW ${cw.creditwatch}`
                                  : cw?.outlook && cw.outlook !== 'not_meaningful'
                                    ? cw.outlook
                                    : 'Unrated'}
                              </span>
                            </Link>
                          );
                        })()}
                      </td>

                      <td>
                        <div className="cmc-cell-stack">
                          <span className="cmc-cell-primary">
                            {ex.observed_live ? formatCompactTokens(ex.verified_token_cap) : '—'}
                          </span>
                          <span className="cmc-cell-sub">
                            {ex.observed_live
                              ? `${ex.verified_ship_share_pct.toFixed(1)}% share`
                              : '0 turns'}
                          </span>
                        </div>
                      </td>

                      <td>
                        <div className="cmc-cell-stack">
                          <span className="cmc-cell-primary">
                            {ex.observed_live ? `${formatCompactTokens(ex.raw_token_volume)} tok` : '—'}
                          </span>
                          <span className="cmc-cell-sub">
                            {ex.observed_live ? `${ex.turns.toLocaleString()} turns` : 'Awaiting'}
                          </span>
                        </div>
                      </td>

                      <td>
                        <div className="cmc-cell-stack">
                          <span className="cmc-cell-primary">
                            {ex.active_models_count > 0
                              ? `${ex.active_models_count} live`
                              : `${ex.catalog_models_count} cat`}
                          </span>
                          <span className="cmc-cell-sub">
                            {ex.catalog_models_count} catalog
                          </span>
                        </div>
                      </td>

                      <td>
                        {ex.observed_live ? (
                          <div className="cmc-cell-stack">
                            <span className={`cmc-ship-badge cmc-ship-badge--${shipTone}`}>
                              {shipPct.toFixed(1)}%
                            </span>
                            <span className="cmc-cell-sub">
                              {ex.completed_turns}/{ex.turns} shipped
                            </span>
                          </div>
                        ) : (
                          <span className="cmc-cell-sub">—</span>
                        )}
                      </td>

                      <td>
                        <span className="cmc-cell-primary">
                          {ex.observed_live
                            ? `${Math.round(ex.avg_kv_cache_hit_rate * 100)}%`
                            : '—'}
                        </span>
                      </td>

                      <td>
                        <div className="cmc-cell-stack">
                          <span className="cmc-cell-primary">
                            {ex.observed_live ? formatLatencyMs(ex.median_p50_ms) : '—'}
                          </span>
                          <span className="cmc-cell-sub">
                            {ex.observed_live ? `TTFT ${formatLatencyMs(ex.median_ttft_ms)}` : '—'}
                          </span>
                        </div>
                      </td>

                      <td>
                        {ex.sparkline_7d.length >= 2 ? (
                          <MiniSparkline
                            values={ex.sparkline_7d}
                            tone={
                              ex.sparkline_tone === 'up' || ex.sparkline_tone === 'down'
                                ? ex.sparkline_tone
                                : 'flat'
                            }
                            width={96}
                            height={28}
                            label={`${ex.display_name} 7d trajectory`}
                          />
                        ) : (
                          <span className="cmc-cell-sub">Catalog</span>
                        )}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>

          <div className="cmc-table-foot">
            <span>
              Showing <strong>{rows.length}</strong> of <strong>{exchanges.length}</strong> tracked
              AI provider exchanges · Click any exchange for its full profile, listed models, and{' '}
              <code>HEAV3NS-MICRO</code> telemetry setup.
            </span>
            <span>
              Schema <code>{data.schema}</code> · <code>/api/market/v1/providers</code>
            </span>
          </div>
        </section>
      </div>
    </main>
  );
}
