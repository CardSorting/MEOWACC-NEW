// [LAYER: UI]
'use client';

import { useMemo, useState } from 'react';
import Link from 'next/link';
import { Icon } from '../Icon';
import { useMarketData } from '../../rankings/useMarketData';
import type { MarketCategorySummary } from '../../rankings/marketTypes';
import { formatCompactTokens, formatLatencyMs } from '../../rankings/tokenomics';
import { MarketOmnibox } from './MarketOmnibox';
import { MarketSubNav } from './MarketSubNav';
import { HorizontalRankBarChart } from './MarketChartsPrimitives';
import { MiniSparkline, SortCaret } from './TokenomicsPrimitives';

type CatSortKey = 'cap' | 'share' | 'ship' | 'cache' | 'latency' | 'providers';

function categoryHomeHref(slug: string): string {
  switch (slug) {
    case 'frontier-labs':
      return '/?cat=flagship';
    case 'subscription-transports':
      return '/?cat=subscription_hub';
    case 'local-sovereign':
      return '/?cat=local_custom';
    case 'efficiency-leaders':
      return '/?cat=efficiency_leader';
    case 'fast-routers':
      return '/?cat=fast_router';
    default:
      return '/';
  }
}

export function CategoriesClient() {
  const { data, hasLiveData } = useMarketData('all');
  const [sortKey, setSortKey] = useState<CatSortKey>('cap');
  const [sortDir, setSortDir] = useState<'asc' | 'desc'>('desc');

  const categories = useMemo<MarketCategorySummary[]>(
    () => data.categories ?? [],
    [data.categories],
  );

  const sorted = useMemo(() => {
    const factor = sortDir === 'asc' ? 1 : -1;
    return [...categories].sort((a, b) => {
      switch (sortKey) {
        case 'cap':
          return (a.verified_token_cap - b.verified_token_cap) * factor;
        case 'share':
          return (a.verified_cap_share_pct - b.verified_cap_share_pct) * factor;
        case 'ship':
          return (a.verified_ship_rate - b.verified_ship_rate) * factor;
        case 'cache':
          return (a.avg_kv_cache_hit_rate - b.avg_kv_cache_hit_rate) * factor;
        case 'latency': {
          const la = a.median_p50_ms || Number.MAX_SAFE_INTEGER;
          const lb = b.median_p50_ms || Number.MAX_SAFE_INTEGER;
          return (la - lb) * factor;
        }
        case 'providers':
          return (a.catalog_providers_count - b.catalog_providers_count) * factor;
      }
    });
  }, [categories, sortKey, sortDir]);

  const handleSort = (key: CatSortKey) => {
    if (sortKey === key) {
      setSortDir((d) => (d === 'asc' ? 'desc' : 'asc'));
    } else {
      setSortKey(key);
      setSortDir(key === 'latency' ? 'asc' : 'desc');
    }
  };

  const leadSector = useMemo(
    () =>
      [...categories].sort(
        (a, b) =>
          b.verified_token_cap - a.verified_token_cap || b.turns - a.turns,
      )[0] ?? null,
    [categories],
  );
  const highestCacheSector = useMemo(
    () =>
      [...categories]
        .filter((c) => c.turns > 0)
        .sort((a, b) => b.avg_kv_cache_hit_rate - a.avg_kv_cache_hit_rate)[0] ?? null,
    [categories],
  );
  const fastestSector = useMemo(
    () =>
      [...categories]
        .filter((c) => c.median_p50_ms > 0)
        .sort((a, b) => a.median_p50_ms - b.median_p50_ms)[0] ?? null,
    [categories],
  );

  return (
    <main id="main" className="cmc-page">
      <div className="cmc-ribbon" role="region" aria-label="Tokenomics categories ribbon">
        <div className="cmc-ribbon__inner">
          <div className="cmc-ribbon__metrics">
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Tracked Sectors:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--accent">{categories.length}</span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Verified Cap:</span>
              <span className="cmc-ribbon__v">
                {formatCompactTokens(data.global.total_verified_token_cap)} vTOK
              </span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Blended Ship %:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--up">
                {data.global.blended_ship_rate_pct.toFixed(1)}%
              </span>
            </span>
          </div>
          <div className="cmc-ribbon__right">
            <MarketOmnibox assets={data.assets} exchanges={data.exchanges} />
            <span className="cmc-live-pill">
              <span
                className={`cmc-live-dot ${hasLiveData ? '' : 'cmc-live-dot--shard'}`}
                aria-hidden="true"
              />
              {hasLiveData
                ? `Live · Rev #${data.schedule.revision}`
                : `GLXB · Rev #${data.schedule.revision}`}
            </span>
          </div>
        </div>
      </div>

      <MarketSubNav
        active="categories"
        counts={{
          models: data.assets.length,
          exchanges: data.exchanges.length,
          categories: categories.length,
        }}
      />

      <div className="cmc-wrap">
        <header className="cmc-head">
          <div className="cmc-head__row">
            <div>
              <h1 className="cmc-head__title">Top AI Tokenomics Categories &amp; Sectors</h1>
              <p className="cmc-head__lede">
                Every inference rail, economic tier, and execution cohort in the{' '}
                <code>HEAV3NS-MICRO</code> ledger—ranked by Verified Token Cap, ship reliability,
                and KV-cache discipline.
              </p>
            </div>
            <div className="cmc-head__controls">
              <Link href="/charts" className="cmc-action-btn">
                Global Market Charts
              </Link>
              <Link href="/providers" className="cmc-action-btn cmc-action-btn--pink">
                65 Provider Exchanges <Icon name="arrow-right" />
              </Link>
            </div>
          </div>
        </header>

        <section className="cmc-bento" aria-label="Sector highlights">
          <article className="cmc-plate">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">Leading Sector by Cap</h2>
              <span className="cmc-plate__badge cmc-plate__badge--up">#1 Verified</span>
            </div>
            <div className="cmc-plate__big" style={{ fontSize: '1.16rem' }}>
              {leadSector ? leadSector.name : 'Awaiting Telemetry'}
            </div>
            <div className="cmc-plate__foot">
              <span>
                Cap{' '}
                <strong>
                  {leadSector ? `${formatCompactTokens(leadSector.verified_token_cap)} vTOK` : '—'}
                </strong>
              </span>
              <span>
                Share <strong>{leadSector ? `${leadSector.verified_cap_share_pct.toFixed(1)}%` : '—'}</strong>
              </span>
            </div>
          </article>

          <article className="cmc-plate">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">Top KV-Cache Sector</h2>
              <span className="cmc-plate__badge cmc-plate__badge--up">Prefix Reuse</span>
            </div>
            <div className="cmc-plate__big" style={{ fontSize: '1.16rem' }}>
              {highestCacheSector ? highestCacheSector.name : '—'}
            </div>
            <div className="cmc-plate__foot">
              <span>
                Avg Cache{' '}
                <strong>
                  {highestCacheSector
                    ? `${Math.round(highestCacheSector.avg_kv_cache_hit_rate * 100)}%`
                    : '—'}
                </strong>
              </span>
              <span>
                Assets <strong>{highestCacheSector?.asset_count ?? 0}</strong>
              </span>
            </div>
          </article>

          <article className="cmc-plate">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">Fastest Turnaround</h2>
              <span className="cmc-plate__badge cmc-plate__badge--neutral">p50 Latency</span>
            </div>
            <div className="cmc-plate__big" style={{ fontSize: '1.16rem' }}>
              {fastestSector ? fastestSector.name : '—'}
            </div>
            <div className="cmc-plate__foot">
              <span>
                Median p50{' '}
                <strong>{fastestSector ? formatLatencyMs(fastestSector.median_p50_ms) : '—'}</strong>
              </span>
              <span>
                Ship %{' '}
                <strong>
                  {fastestSector ? `${(fastestSector.verified_ship_rate * 100).toFixed(1)}%` : '—'}
                </strong>
              </span>
            </div>
          </article>

          <article className="cmc-plate">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">Wire Protocol Ecosystems</h2>
              <span className="cmc-plate__badge cmc-plate__badge--neutral">65 Exchanges</span>
            </div>
            <div className="cmc-plate__big">
              {data.global.observed_providers}
              <span className="cmc-plate__unit">/ {data.exchanges.length} live</span>
            </div>
            <div className="cmc-plate__foot">
              <span>Tracked Rails</span>
              <Link href="/protocols" style={{ color: '#ff8bc3', textDecoration: 'none', fontWeight: 700 }}>
                Explore Protocols
              </Link>
            </div>
          </article>
        </section>

        {/* 2-Panel Visual Category Charts */}
        <section className="cmc-charts-grid" style={{ paddingBottom: 18 }} aria-label="Sector distribution charts">
          <div className="cmc-plate">
            <HorizontalRankBarChart
              title="Sector Verified Cap (% of Fleet Cap · Non-Exclusive)"
              badge={`${categories.length} Sectors`}
              items={[...categories]
                .filter((c) => c.verified_token_cap > 0)
                .sort((a, b) => b.verified_token_cap - a.verified_token_cap)
                .map((cat, idx) => ({
                  id: cat.slug,
                  label: cat.name,
                  sublabel: `${formatCompactTokens(cat.verified_token_cap)} vTOK`,
                  value: cat.verified_cap_share_pct,
                  formattedValue: `${cat.verified_cap_share_pct.toFixed(1)}%`,
                  color: ['#30d158', '#4c73ff', '#ff4fa3', '#ffb340', '#38bdf8', '#a78bfa', '#f97316'][idx % 7],
                  href: categoryHomeHref(cat.slug),
                }))}
            />
          </div>

          <div className="cmc-plate">
            <HorizontalRankBarChart
              title="Sector Verified Ship Rate Comparison"
              badge="Quality Yield"
              items={sorted
                .filter((c) => c.turns > 0)
                .map((cat, idx) => ({
                  id: cat.slug,
                  label: cat.name,
                  sublabel: `${Math.round(cat.avg_kv_cache_hit_rate * 100)}% cache`,
                  value: cat.verified_ship_rate * 100,
                  formattedValue: `${(cat.verified_ship_rate * 100).toFixed(1)}%`,
                  color: ['#30d158', '#4c73ff', '#ff4fa3', '#ffb340', '#38bdf8', '#a78bfa', '#f97316'][idx % 7],
                  href: categoryHomeHref(cat.slug),
                }))}
            />
          </div>
        </section>

        <section className="cmc-table-plate" aria-label="AI tokenomics categories table">
          <div className="cmc-table-scroll">
            <table className="cmc-table" style={{ minWidth: 980 }}>
              <thead>
                <tr>
                  <th style={{ width: 46 }}>#</th>
                  <th className="is-left">Category / Sector</th>
                  <th className="is-left">Top Models</th>
                  <th>
                    <button
                      type="button"
                      className={`cmc-th-btn ${sortKey === 'cap' ? 'is-sorted' : ''}`}
                      onClick={() => handleSort('cap')}
                    >
                      Verified Cap <SortCaret active={sortKey === 'cap'} dir={sortDir} />
                    </button>
                  </th>
                  <th>
                    <button
                      type="button"
                      className={`cmc-th-btn ${sortKey === 'share' ? 'is-sorted' : ''}`}
                      onClick={() => handleSort('share')}
                    >
                      Cap Share <SortCaret active={sortKey === 'share'} dir={sortDir} />
                    </button>
                  </th>
                  <th>
                    <button
                      type="button"
                      className={`cmc-th-btn ${sortKey === 'ship' ? 'is-sorted' : ''}`}
                      onClick={() => handleSort('ship')}
                    >
                      Ship % <SortCaret active={sortKey === 'ship'} dir={sortDir} />
                    </button>
                  </th>
                  <th>
                    <button
                      type="button"
                      className={`cmc-th-btn ${sortKey === 'cache' ? 'is-sorted' : ''}`}
                      onClick={() => handleSort('cache')}
                    >
                      KV-Cache <SortCaret active={sortKey === 'cache'} dir={sortDir} />
                    </button>
                  </th>
                  <th>
                    <button
                      type="button"
                      className={`cmc-th-btn ${sortKey === 'latency' ? 'is-sorted' : ''}`}
                      onClick={() => handleSort('latency')}
                    >
                      p50 <SortCaret active={sortKey === 'latency'} dir={sortDir} />
                    </button>
                  </th>
                  <th>
                    <button
                      type="button"
                      className={`cmc-th-btn ${sortKey === 'providers' ? 'is-sorted' : ''}`}
                      onClick={() => handleSort('providers')}
                    >
                      Venues <SortCaret active={sortKey === 'providers'} dir={sortDir} />
                    </button>
                  </th>
                  <th>7d Trend</th>
                </tr>
              </thead>
              <tbody>
                {sorted.map((cat, idx) => (
                  <tr key={cat.slug} className="cmc-row">
                    <td>
                      <span className="cmc-rank-num">{idx + 1}</span>
                    </td>
                    <td className="is-left">
                      <div className="cmc-asset__meta">
                        <div className="cmc-asset__top">
                          <Link
                            href={categoryHomeHref(cat.slug)}
                            className="cmc-asset__name cmc-asset__name-link"
                          >
                            {cat.name}
                          </Link>
                          <span className="cmc-tag">{cat.kind}</span>
                        </div>
                        <div className="cmc-asset__sub" style={{ maxWidth: 320, whiteSpace: 'normal' }}>
                          {cat.tagline}
                        </div>
                      </div>
                    </td>
                    <td className="is-left">
                      {cat.top_assets.length > 0 ? (
                        <div className="cmc-cat-top-models">
                          {cat.top_assets.map((m) => (
                            <Link
                              key={m.slug}
                              href={`/models/${m.slug}`}
                              className="cmc-cat-pill"
                            >
                              <span
                                className="cmc-monogram cmc-monogram--sm"
                                style={{
                                  background: m.provider_color,
                                  width: 16,
                                  height: 16,
                                  fontSize: '0.52rem',
                                  borderRadius: 4,
                                }}
                              >
                                {m.provider_monogram}
                              </span>
                              <span>{m.ticker}</span>
                            </Link>
                          ))}
                        </div>
                      ) : (
                        <span className="cmc-cell-sub">Awaiting live turns</span>
                      )}
                    </td>
                    <td>
                      <div className="cmc-cell-stack">
                        <span className="cmc-cell-primary">
                          {cat.verified_token_cap > 0
                            ? `${formatCompactTokens(cat.verified_token_cap)} vTOK`
                            : '—'}
                        </span>
                        <span className="cmc-cell-sub">
                          {cat.turns > 0 ? `${cat.turns.toLocaleString()} turns` : 'Catalog tracked'}
                        </span>
                      </div>
                    </td>
                    <td>
                      <span className="cmc-cell-primary">
                        {cat.verified_cap_share_pct > 0
                          ? `${cat.verified_cap_share_pct.toFixed(1)}%`
                          : '—'}
                      </span>
                    </td>
                    <td>
                      <span
                        className={`cmc-ship-badge ${
                          cat.turns === 0
                            ? ''
                            : cat.verified_ship_rate >= 0.8
                              ? 'cmc-ship-badge--high'
                              : cat.verified_ship_rate >= 0.55
                                ? 'cmc-ship-badge--mid'
                                : 'cmc-ship-badge--low'
                        }`}
                      >
                        {cat.turns > 0 ? `${(cat.verified_ship_rate * 100).toFixed(1)}%` : '—'}
                      </span>
                    </td>
                    <td>
                      <span className="cmc-cell-primary">
                        {cat.turns > 0 ? `${Math.round(cat.avg_kv_cache_hit_rate * 100)}%` : '—'}
                      </span>
                    </td>
                    <td>
                      <span className="cmc-cell-primary">
                        {cat.median_p50_ms > 0 ? formatLatencyMs(cat.median_p50_ms) : '—'}
                      </span>
                    </td>
                    <td>
                      <span className="cmc-cell-primary">
                        {cat.live_providers_count}
                        <span className="cmc-cell-sub"> / {cat.catalog_providers_count}</span>
                      </span>
                    </td>
                    <td>
                      <MiniSparkline
                        values={cat.sparkline_7d}
                        tone={
                          cat.sparkline_tone === 'up' || cat.sparkline_tone === 'down'
                            ? cat.sparkline_tone
                            : 'flat'
                        }
                        width={88}
                        height={26}
                        label={`${cat.name} trajectory`}
                      />
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>
      </div>
    </main>
  );
}
