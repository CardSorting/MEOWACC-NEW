// [LAYER: UI]
'use client';

import { startTransition, useMemo, useState } from 'react';
import Link from 'next/link';
import { Icon } from '../Icon';
import { useMarketData } from '../../rankings/useMarketData';
import type { CanonicalModelAsset } from '../../rankings/marketTypes';
import type { RankingWindow } from '../../rankings/types';
import {
  formatCompactTokens,
  formatLatencyMs,
  formatUsdPrice,
} from '../../rankings/tokenomics';
import { MarketOmnibox } from './MarketOmnibox';
import { MarketSubNav } from './MarketSubNav';
import { MiniSparkline, TrendTriangle } from './TokenomicsPrimitives';

type MoverLens = 'all' | 'gainers' | 'inversions' | 'fastest' | 'cache' | 'laggards';

const WINDOWS: Array<{ id: RankingWindow; label: string }> = [
  { id: '24h', label: '24h' },
  { id: '7d', label: '7d' },
  { id: '30d', label: '30d' },
  { id: 'all', label: 'All' },
];

function MoverSectionTable({
  title,
  badge,
  badgeTone,
  rows,
  highlightMetric,
}: {
  title: string;
  badge: string;
  badgeTone: 'up' | 'down' | 'neutral';
  rows: CanonicalModelAsset[];
  highlightMetric: 'momentum' | 'inversion' | 'latency' | 'cache';
}) {
  return (
    <section className="cmc-table-plate" style={{ marginBottom: 0 }}>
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
          {title}
        </h2>
        <span className={`cmc-plate__badge cmc-plate__badge--${badgeTone}`}>{badge}</span>
      </div>
      <div className="cmc-table-scroll">
        <table className="cmc-table" style={{ minWidth: 620 }}>
          <thead>
            <tr>
              <th style={{ width: 42 }}>#</th>
              <th className="is-left">Model</th>
              <th>Velocity / Cost</th>
              <th>Ship %</th>
              <th>
                {highlightMetric === 'inversion'
                  ? 'Cap Shift'
                  : highlightMetric === 'latency'
                    ? 'p50 / TTFT'
                    : highlightMetric === 'cache'
                      ? 'KV-Cache'
                      : 'Momentum'}
              </th>
              <th>Verified Cap</th>
              <th>7d</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((a, i) => (
              <tr key={`${title}-${a.slug}`} className="cmc-row">
                <td>
                  <span className="cmc-rank-num">{i + 1}</span>
                </td>
                <td className="is-left">
                  <div className="cmc-asset" style={{ minWidth: 200 }}>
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
                <td>
                  <div className="cmc-cell-stack">
                    <span className="cmc-cell-primary">{a.zenith_velocity_score.toFixed(1)}</span>
                    <span className="cmc-cell-sub">
                      {a.best_unit_ship_cost_usd != null && a.best_unit_ship_cost_usd > 0
                        ? formatUsdPrice(a.best_unit_ship_cost_usd, 'metered')
                        : a.billing_mode === 'subscription'
                          ? 'Sub seat'
                          : a.is_local
                            ? '$0 local'
                            : '—'}
                    </span>
                  </div>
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
                  {highlightMetric === 'inversion' ? (
                    <span
                      className={`cmc-rank-delta ${
                        a.cap_inversion_delta > 0
                          ? 'cmc-rank-delta--up'
                          : a.cap_inversion_delta < 0
                            ? 'cmc-rank-delta--down'
                            : ''
                      }`}
                    >
                      {a.cap_inversion_delta > 0
                        ? `+${a.cap_inversion_delta} vs Raw`
                        : a.cap_inversion_delta < 0
                          ? `${a.cap_inversion_delta} vs Raw`
                          : 'Aligned'}
                    </span>
                  ) : highlightMetric === 'latency' ? (
                    <div className="cmc-cell-stack">
                      <span className="cmc-cell-primary">{formatLatencyMs(a.p50_ms)}</span>
                      <span className="cmc-cell-sub">
                        {a.ttft_p50_ms > 0 ? `TTFT ${formatLatencyMs(a.ttft_p50_ms)}` : 'e2e'}
                      </span>
                    </div>
                  ) : highlightMetric === 'cache' ? (
                    <span className="cmc-cell-primary">
                      {Math.round(a.kv_cache_hit_rate * 100)}%
                    </span>
                  ) : (
                    <span
                      className={`cmc-delta ${
                        a.momentum_delta > 0.25
                          ? 'cmc-delta--up'
                          : a.momentum_delta < -0.25
                            ? 'cmc-delta--down'
                            : 'cmc-delta--flat'
                      }`}
                    >
                      <TrendTriangle
                        dir={
                          a.momentum_delta > 0.25
                            ? 'up'
                            : a.momentum_delta < -0.25
                              ? 'down'
                              : 'flat'
                        }
                      />
                      {a.momentum_delta >= 0 ? '+' : ''}
                      {a.momentum_delta.toFixed(1)}
                    </span>
                  )}
                </td>
                <td>
                  <span className="cmc-cell-primary">
                    {formatCompactTokens(a.verified_token_cap)} vTOK
                  </span>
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
                    label={`${a.display_name} trajectory`}
                  />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}

export function MoversClient() {
  const [windowKey, setWindowKey] = useState<RankingWindow>('all');
  const [lens, setLens] = useState<MoverLens>('all');
  const { data, hasLiveData } = useMarketData(windowKey);

  const lists = useMemo(() => {
    const assets = data.assets;
    const gainers = [...assets].sort(
      (a, b) =>
        b.momentum_delta - a.momentum_delta ||
        b.zenith_velocity_score - a.zenith_velocity_score,
    );
    const laggards = [...assets].sort(
      (a, b) =>
        a.momentum_delta - b.momentum_delta ||
        a.verified_ship_rate - b.verified_ship_rate,
    );
    const inversions = [...assets].sort(
      (a, b) =>
        Math.abs(b.cap_inversion_delta) - Math.abs(a.cap_inversion_delta) ||
        b.cap_inversion_delta - a.cap_inversion_delta ||
        b.verified_token_cap - a.verified_token_cap,
    );
    const fastest = [...assets]
      .filter((a) => a.p50_ms > 0)
      .sort((a, b) => a.p50_ms - b.p50_ms || a.ttft_p50_ms - b.ttft_p50_ms);
    const cacheLeaders = [...assets].sort(
      (a, b) =>
        b.kv_cache_hit_rate - a.kv_cache_hit_rate ||
        b.cached_prompt_tokens - a.cached_prompt_tokens,
    );
    return { gainers, laggards, inversions, fastest, cacheLeaders };
  }, [data.assets]);

  const season = data.global.season_index;

  return (
    <main id="main" className="cmc-page">
      <div className="cmc-ribbon" role="region" aria-label="Market movers ribbon">
        <div className="cmc-ribbon__inner">
          <div className="cmc-ribbon__metrics">
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">MEOW Composite Index:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--accent">
                {(data.global.meow_composite_index ?? 0).toFixed(1)} / 100
              </span>
            </span>
            {season && (
              <span className="cmc-ribbon__stat">
                <span className="cmc-ribbon__k">Routing Season:</span>
                <span className="cmc-ribbon__v cmc-ribbon__v--up">
                  {season.score}/100 · {season.label}
                </span>
              </span>
            )}
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Efficiency Leaders:</span>
              <span className="cmc-ribbon__v">{data.global.efficiency_leaders_count}</span>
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
        active="movers"
        counts={{
          models: data.assets.length,
          exchanges: data.exchanges.length,
          categories: data.categories?.length ?? 0,
        }}
      />

      <div className="cmc-wrap" style={{ paddingBottom: 52 }}>
        <header className="cmc-head">
          <div className="cmc-head__row">
            <div>
              <h1 className="cmc-head__title">Top Velocity Gainers, Laggards &amp; Cap Inversions</h1>
              <p className="cmc-head__lede">
                Live signal tape across observed <code>HEAV3NS-MICRO</code> models—tracking
                velocity breakouts, Verified-vs-Raw Cap rank shifts, fastest wall-clock venues, and
                prompt-cache champions.
              </p>
            </div>
            <div className="cmc-head__controls">
              <div className="cmc-segmented" role="tablist" aria-label="Time window">
                {WINDOWS.map((w) => (
                  <button
                    key={w.id}
                    type="button"
                    role="tab"
                    aria-selected={windowKey === w.id}
                    className={windowKey === w.id ? 'is-active' : ''}
                    onClick={() => startTransition(() => setWindowKey(w.id))}
                  >
                    {w.label}
                  </button>
                ))}
              </div>
              <Link href="/heatmap" className="cmc-action-btn cmc-action-btn--pink">
                Market Heatmap <Icon name="arrow-right" />
              </Link>
            </div>
          </div>
        </header>

        {/* Lens Filter Bar */}
        <div className="cmc-toolbar" style={{ marginBottom: 18 }}>
          <div className="cmc-cat-pills" role="tablist" aria-label="Mover board lens">
            {(
              [
                ['all', 'All Boards'],
                ['gainers', 'Velocity Gainers'],
                ['inversions', 'Cap Inversions'],
                ['fastest', 'Fastest p50'],
                ['cache', 'KV-Cache Champions'],
                ['laggards', 'Friction Watch'],
              ] as const
            ).map(([id, label]) => (
              <button
                key={id}
                type="button"
                role="tab"
                aria-selected={lens === id}
                className={`cmc-pill ${lens === id ? 'is-active' : ''}`}
                onClick={() => startTransition(() => setLens(id))}
              >
                {label}
              </button>
            ))}
          </div>
        </div>

        <div className="cmc-charts-grid">
          {(lens === 'all' || lens === 'gainers') && (
            <div className={lens === 'gainers' ? 'cmc-charts-grid__full' : ''}>
              <MoverSectionTable
                title="Top Velocity Gainers"
                badge="Breakout Signal"
                badgeTone="up"
                rows={lists.gainers}
                highlightMetric="momentum"
              />
            </div>
          )}

          {(lens === 'all' || lens === 'laggards') && (
            <div className={lens === 'laggards' ? 'cmc-charts-grid__full' : ''}>
              <MoverSectionTable
                title="Friction & Spend-Trap Watch"
                badge="Risk Audit"
                badgeTone="down"
                rows={lists.laggards}
                highlightMetric="momentum"
              />
            </div>
          )}

          {(lens === 'all' || lens === 'inversions') && (
            <div className={lens === 'inversions' ? 'cmc-charts-grid__full' : ''}>
              <MoverSectionTable
                title="Verified Cap vs Raw Volume Inversions"
                badge="Efficiency Shift"
                badgeTone="up"
                rows={lists.inversions}
                highlightMetric="inversion"
              />
            </div>
          )}

          {(lens === 'all' || lens === 'fastest') && (
            <div className={lens === 'fastest' ? 'cmc-charts-grid__full' : ''}>
              <MoverSectionTable
                title="Fastest Execution Models (p50)"
                badge="Low Latency"
                badgeTone="neutral"
                rows={lists.fastest}
                highlightMetric="latency"
              />
            </div>
          )}

          {(lens === 'all' || lens === 'cache') && (
            <div className="cmc-charts-grid__full">
              <MoverSectionTable
                title="KV-Cache Prefix Reuse Champions"
                badge="Discount Capture"
                badgeTone="up"
                rows={lists.cacheLeaders}
                highlightMetric="cache"
              />
            </div>
          )}
        </div>
      </div>
    </main>
  );
}
