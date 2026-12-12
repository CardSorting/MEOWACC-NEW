// [LAYER: UI]
'use client';

import { useMemo, useState } from 'react';
import Link from 'next/link';
import { Icon } from '@/components/Icon';
import { useMarketData } from '@/rankings/useMarketData';
import { listCanonicalCatalogModels } from '@/rankings/marketCatalog';
import {
  formatCompactTokens,
  formatLatencyMs,
  formatUsdPrice,
} from '@/rankings/tokenomics';
import { MarketOmnibox } from './MarketOmnibox';
import { MarketSubNav } from './MarketSubNav';
import { MiniSparkline } from './TokenomicsPrimitives';

function fmtRelativeTs(ms: number | null | undefined): string {
  if (!ms) return '—';
  const d = new Date(ms);
  if (Number.isNaN(d.getTime())) return '—';
  return d.toISOString().replace('T', ' ').slice(0, 16) + ' UTC';
}

export function NewListingsClient() {
  const { data, hasLiveData } = useMarketData('all');
  const [search, setSearch] = useState('');
  const catalog = useMemo(() => listCanonicalCatalogModels(), []);

  const recentlyObserved = useMemo(() => {
    return [...data.assets].sort(
      (a, b) =>
        (b.first_seen_at_ms ?? b.last_seen_at_ms ?? 0) -
          (a.first_seen_at_ms ?? a.last_seen_at_ms ?? 0) ||
        b.turns - a.turns,
    );
  }, [data.assets]);

  const observedSlugs = useMemo(
    () => new Set(data.assets.map((a) => a.slug)),
    [data.assets],
  );

  const filteredCatalog = useMemo(() => {
    const q = search.trim().toLowerCase();
    return catalog.filter((m) => {
      if (!q) return true;
      return (
        m.label.toLowerCase().includes(q) ||
        m.slug.toLowerCase().includes(q) ||
        m.role.toLowerCase().includes(q) ||
        m.providers.some((p) => p.displayName.toLowerCase().includes(q))
      );
    });
  }, [catalog, search]);

  return (
    <main id="main" className="cmc-page">
      <div className="cmc-ribbon" role="region" aria-label="Newly observed models ribbon">
        <div className="cmc-ribbon__inner">
          <div className="cmc-ribbon__metrics">
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Observed Live Models:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--up">{data.assets.length}</span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Canonical Factory Registry:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--accent">{catalog.length} models</span>
            </span>
          </div>
          <div className="cmc-ribbon__right">
            <MarketOmnibox assets={data.assets} exchanges={data.exchanges} />
            <span className="cmc-live-pill">
              <span
                className={`cmc-live-dot ${hasLiveData ? '' : 'cmc-live-dot--shard'}`}
                aria-hidden="true"
              />
              Rev #{data.schedule.revision}
            </span>
          </div>
        </div>
      </div>

      <MarketSubNav
        active="new"
        counts={{
          models: data.assets.length,
          exchanges: data.exchanges.length,
          categories: data.categories?.length ?? 0,
        }}
      />

      <div className="cmc-wrap" style={{ paddingBottom: 56 }}>
        <header className="cmc-head">
          <div className="cmc-head__row">
            <div>
              <h1 className="cmc-head__title">Newly Observed Models &amp; Canonical Listings</h1>
              <p className="cmc-head__lede">
                Latest models detected in real <code>HEAV3NS-MICRO</code> telemetry ranked by
                first-seen timestamp, plus the full {catalog.length}-model canonical registry ready
                to ingest live coding turns across {data.exchanges.length} provider exchanges.
              </p>
            </div>
            <div className="cmc-head__controls">
              <Link href="/movers" className="cmc-action-btn">
                Gainers &amp; Inversions
              </Link>
              <Link href="/providers" className="cmc-action-btn cmc-action-btn--pink">
                65 Exchanges <Icon name="arrow-right" />
              </Link>
            </div>
          </div>
        </header>

        {/* Newly Observed Live Feed */}
        <section className="cmc-table-plate" style={{ marginBottom: 20 }}>
          <div
            style={{
              padding: '14px 16px',
              borderBottom: '1px solid rgba(169, 185, 255, 0.14)',
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'space-between',
              gap: 10,
            }}
          >
            <h2 className="cmc-plate__title" style={{ fontSize: '0.96rem' }}>
              Recently Observed in Live Telemetry ({recentlyObserved.length})
            </h2>
            <span className="cmc-plate__badge cmc-plate__badge--up">Verified Receipts</span>
          </div>
          <div className="cmc-table-scroll">
            <table className="cmc-table" style={{ minWidth: 920 }}>
              <thead>
                <tr>
                  <th className="is-left">Model</th>
                  <th className="is-left">First Seen</th>
                  <th className="is-left">Last Active</th>
                  <th>Confidence</th>
                  <th>Ship %</th>
                  <th>Verified Cap</th>
                  <th>p50 / Cost</th>
                  <th>7d</th>
                </tr>
              </thead>
              <tbody>
                {recentlyObserved.map((a) => (
                  <tr key={a.slug} className="cmc-row">
                    <td className="is-left">
                      <div className="cmc-asset" style={{ minWidth: 215 }}>
                        <span
                          className="cmc-monogram"
                          style={{ background: a.primary_provider_color }}
                        >
                          {a.primary_provider_monogram}
                        </span>
                        <div className="cmc-asset__meta">
                          <div className="cmc-asset__top">
                            <Link
                              href={`/models/${a.slug}`}
                              className="cmc-asset__name cmc-asset__name-link"
                            >
                              {a.display_name}
                            </Link>
                            <span className="cmc-asset__ticker">{a.ticker}</span>
                          </div>
                          <div className="cmc-asset__sub">
                            <span>{a.primary_provider_display_name}</span>
                            {a.venue_count > 1 && (
                              <span className="cmc-tag cmc-tag--venues">{a.venue_count} venues</span>
                            )}
                          </div>
                        </div>
                      </div>
                    </td>
                    <td className="is-left">
                      <span className="cmc-cell-sub">{fmtRelativeTs(a.first_seen_at_ms)}</span>
                    </td>
                    <td className="is-left">
                      <span className="cmc-cell-sub">{fmtRelativeTs(a.last_seen_at_ms)}</span>
                    </td>
                    <td>
                      <span className="cmc-tag">{a.confidence_tier}</span>
                    </td>
                    <td>
                      <span
                        className={`cmc-ship-badge ${
                          a.verified_ship_rate >= 0.8
                            ? 'cmc-ship-badge--high'
                            : a.verified_ship_rate >= 0.55
                              ? 'cmc-ship-badge--mid'
                              : 'cmc-ship-badge--low'
                        }`}
                      >
                        {(a.verified_ship_rate * 100).toFixed(1)}%
                      </span>
                    </td>
                    <td>
                      <div className="cmc-cell-stack">
                        <span className="cmc-cell-primary">
                          {formatCompactTokens(a.verified_token_cap)} vTOK
                        </span>
                        <span className="cmc-cell-sub">{a.turns.toLocaleString()} turns</span>
                      </div>
                    </td>
                    <td>
                      <div className="cmc-cell-stack">
                        <span className="cmc-cell-primary">{formatLatencyMs(a.p50_ms)}</span>
                        <span className="cmc-cell-sub">
                          {a.best_unit_ship_cost_usd != null && a.best_unit_ship_cost_usd > 0
                            ? formatUsdPrice(a.best_unit_ship_cost_usd, 'metered')
                            : a.billing_badge}
                        </span>
                      </div>
                    </td>
                    <td>
                      <MiniSparkline
                        values={a.sparkline_7d}
                        tone={
                          a.sparkline_tone === 'up' || a.sparkline_tone === 'down'
                            ? a.sparkline_tone
                            : 'flat'
                        }
                        width={82}
                        height={24}
                        label={`${a.display_name} trend`}
                      />
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>

        {/* Full 35-Model Canonical Registry */}
        <section className="cmc-table-plate">
          <div
            style={{
              padding: '14px 16px',
              borderBottom: '1px solid rgba(169, 185, 255, 0.14)',
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'space-between',
              gap: 10,
              flexWrap: 'wrap',
            }}
          >
            <h2 className="cmc-plate__title" style={{ fontSize: '0.96rem' }}>
              Tracked Canonical Model Listings ({filteredCatalog.length} / {catalog.length})
            </h2>
            <input
              type="search"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Filter models or labs…"
              aria-label="Filter canonical model registry"
              className="cmc-converter__input"
              style={{
                width: 240,
                textAlign: 'left',
                padding: '6px 10px',
                borderRadius: 8,
                background: '#04060c',
                border: '1px solid rgba(169, 185, 255, 0.22)',
                fontSize: '0.8rem',
              }}
            />
          </div>
          <div className="cmc-table-scroll">
            <table className="cmc-table" style={{ minWidth: 820 }}>
              <thead>
                <tr>
                  <th className="is-left">Canonical Model</th>
                  <th className="is-left">Role</th>
                  <th className="is-left">Tracked Venues</th>
                  <th>Context</th>
                  <th>Status</th>
                </tr>
              </thead>
              <tbody>
                {filteredCatalog.map((m) => {
                  const isLive = observedSlugs.has(m.slug);
                  return (
                    <tr key={m.slug} className="cmc-row">
                      <td className="is-left">
                        <Link
                          href={`/models/${m.slug}`}
                          className="cmc-asset__name cmc-asset__name-link"
                        >
                          {m.label}
                        </Link>
                      </td>
                      <td className="is-left">
                        <span className="cmc-tag">{m.role}</span>
                      </td>
                      <td className="is-left">
                        <div className="cmc-cat-top-models">
                          {m.providers.slice(0, 4).map((p) => (
                            <Link
                              key={`${m.slug}-${p.id}`}
                              href={`/providers/${p.id}`}
                              className="cmc-cat-pill"
                            >
                              {p.displayName}
                            </Link>
                          ))}
                        </div>
                      </td>
                      <td>
                        <span className="cmc-cell-primary">
                          {Math.round(m.contextWindowTokens / 1000)}K
                        </span>
                      </td>
                      <td>
                        <span className={`cmc-tag ${isLive ? 'cmc-tag--local' : ''}`}>
                          {isLive ? 'Observed Live' : 'Awaiting Turns'}
                        </span>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        </section>
      </div>
    </main>
  );
}
