// [LAYER: UI]
'use client';

import { useMemo, useState } from 'react';
import Link from 'next/link';
import { Icon } from '@/components/Icon';
import { useMarketData } from '@/rankings/useMarketData';
import {
  formatCompactTokens,
  formatLatencyMs,
  formatUsdPrice,
} from '@/rankings/tokenomics';
import { MarketOmnibox } from './MarketOmnibox';
import { MarketSubNav } from './MarketSubNav';
import { MiniSparkline } from './TokenomicsPrimitives';

type BillingScreen = 'all' | 'metered' | 'subscription' | 'local_no_bill';

export function ScreenerClient() {
  const { data, hasLiveData } = useMarketData('all');
  const [nlQuery, setNlQuery] = useState('');
  const [minShipPct, setMinShipPct] = useState(0);
  const [maxLatencySec, setMaxLatencySec] = useState(60);
  const [minCachePct, setMinCachePct] = useState(0);
  const [billing, setBilling] = useState<BillingScreen>('all');
  const [exactOnly, setExactOnly] = useState(false);

  // Plain-English CMC AI Screener parser (e.g., "ship > 80 latency < 10s local cache > 40")
  const applyNlScreen = (raw: string) => {
    setNlQuery(raw);
    const q = raw.toLowerCase();
    const shipMatch = q.match(/ship\s*(?:>=|>|above|over)?\s*(\d{1,3})/);
    if (shipMatch) setMinShipPct(Math.min(100, Number(shipMatch[1])));
    const latMatch = q.match(/(?:latency|p50|under|fast)\s*(?:<=|<)?\s*(\d{1,2})\s*s?/);
    if (latMatch) setMaxLatencySec(Math.max(1, Math.min(60, Number(latMatch[1]))));
    const cacheMatch = q.match(/cache\s*(?:>=|>|above|over)?\s*(\d{1,3})/);
    if (cacheMatch) setMinCachePct(Math.min(100, Number(cacheMatch[1])));
    if (q.includes('local') || q.includes('$0')) setBilling('local_no_bill');
    else if (q.includes('sub') || q.includes('codex')) setBilling('subscription');
    else if (q.includes('metered') || q.includes('cloud')) setBilling('metered');
  };

  const resetFilters = () => {
    setNlQuery('');
    setMinShipPct(0);
    setMaxLatencySec(60);
    setMinCachePct(0);
    setBilling('all');
    setExactOnly(false);
  };

  const matched = useMemo(() => {
    const tokens = nlQuery
      .toLowerCase()
      .replace(/(?:ship|latency|p50|cache|under|above|over|fast)\s*(?:>=|<=|>|<)?\s*\d+\s*s?%?/g, '')
      .replace(/\b(local|sub|subscription|metered|cloud|\$0|and|with|models?|venues?)\b/g, '')
      .trim();

    return data.venues.filter((v) => {
      if (v.verified_ship_rate * 100 < minShipPct) return false;
      if (maxLatencySec < 60 && v.p50_ms > maxLatencySec * 1000) return false;
      if (v.kv_cache_hit_rate * 100 < minCachePct) return false;
      if (billing !== 'all') {
        if (billing === 'local_no_bill' && !v.is_local && v.billing_mode !== 'local_no_bill') {
          return false;
        }
        if (billing !== 'local_no_bill' && v.billing_mode !== billing) return false;
      }
      if (exactOnly && v.exact_token_metering_rate < 0.9) return false;
      if (tokens) {
        const hay =
          `${v.display_name} ${v.model} ${v.ticker} ${v.provider} ${v.provider_display_name} ${v.model_role}`.toLowerCase();
        if (!hay.includes(tokens)) return false;
      }
      return true;
    });
  }, [data.venues, nlQuery, minShipPct, maxLatencySec, minCachePct, billing, exactOnly]);

  const compareHref = useMemo(() => {
    const slugs = Array.from(new Set(matched.map((m) => m.canonical_slug))).slice(0, 4);
    if (slugs.length === 0) return '/compare';
    const qs = new URLSearchParams();
    const keys = ['a', 'b', 'c', 'd'];
    slugs.forEach((s, i) => qs.set(keys[i], s));
    return `/compare?${qs.toString()}`;
  }, [matched]);

  return (
    <main id="main" className="cmc-page">
      <div className="cmc-ribbon" role="region" aria-label="Execution pair screener ribbon">
        <div className="cmc-ribbon__inner">
          <div className="cmc-ribbon__metrics">
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Matched Pairs:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--accent">
                {matched.length} / {data.venues.length}
              </span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Provider Factory:</span>
              <span className="cmc-ribbon__v">{data.exchanges.length} exchanges</span>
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
        active="screener"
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
              <h1 className="cmc-head__title">AI Execution Pair Screener</h1>
              <p className="cmc-head__lede">
                Multi-facet and natural-language screener across every observed{' '}
                <code>Model @ Provider</code> execution pair—filter by verified ship rate, p50
                latency ceiling, KV-cache reuse, billing rail, and exact token metering.
              </p>
            </div>
            <div className="cmc-head__controls">
              <button type="button" className="cmc-action-btn" onClick={resetFilters}>
                Reset Filters
              </button>
              <Link href={compareHref} className="cmc-action-btn cmc-action-btn--pink">
                Compare Matched ({Math.min(4, matched.length)}) <Icon name="arrow-right" />
              </Link>
            </div>
          </div>
        </header>

        {/* Screener Control Deck */}
        <section className="cmc-plate" style={{ marginBottom: 16 }}>
          <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            <div className="cmc-converter__input-row">
              <label htmlFor="cmc-nl-screen" className="cmc-converter__label">
                Quick Screen
              </label>
              <input
                id="cmc-nl-screen"
                type="search"
                value={nlQuery}
                onChange={(e) => applyNlScreen(e.target.value)}
                placeholder="Try: ship > 80 latency < 10s · or · cache > 50 · or · local $0"
                className="cmc-converter__input"
                style={{ width: '100%', textAlign: 'left', marginLeft: 12, fontSize: '0.84rem' }}
              />
            </div>

            <div className="cmc-converter__presets">
              <button
                type="button"
                className="cmc-converter__preset"
                onClick={() => {
                  resetFilters();
                  setMinShipPct(80);
                  setMaxLatencySec(15);
                }}
              >
                High Ship ≥80% &amp; Fast ≤15s
              </button>
              <button
                type="button"
                className="cmc-converter__preset"
                onClick={() => {
                  resetFilters();
                  setMinCachePct(50);
                }}
              >
                KV-Cache Champions ≥50%
              </button>
              <button
                type="button"
                className="cmc-converter__preset"
                onClick={() => {
                  resetFilters();
                  setBilling('subscription');
                }}
              >
                Subscription Seat Rails
              </button>
              <button
                type="button"
                className="cmc-converter__preset"
                onClick={() => {
                  resetFilters();
                  setBilling('local_no_bill');
                }}
              >
                Zero-Dollar Local ($0)
              </button>
            </div>

            <div
              style={{
                display: 'grid',
                gridTemplateColumns: 'repeat(auto-fit, minmax(190px, 1fr))',
                gap: 14,
                paddingTop: 6,
                borderTop: '1px solid rgba(169, 185, 255, 0.14)',
              }}
            >
              <label style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                <span className="cmc-converter__label">Min Verified Ship %: {minShipPct}%</span>
                <input
                  type="range"
                  min={0}
                  max={100}
                  value={minShipPct}
                  onChange={(e) => setMinShipPct(Number(e.target.value))}
                  style={{ accentColor: '#30d158' }}
                />
              </label>

              <label style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                <span className="cmc-converter__label">
                  Max p50 Latency: {maxLatencySec >= 60 ? 'Any' : `${maxLatencySec}s`}
                </span>
                <input
                  type="range"
                  min={1}
                  max={60}
                  value={maxLatencySec}
                  onChange={(e) => setMaxLatencySec(Number(e.target.value))}
                  style={{ accentColor: '#ffb340' }}
                />
              </label>

              <label style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                <span className="cmc-converter__label">Min KV-Cache %: {minCachePct}%</span>
                <input
                  type="range"
                  min={0}
                  max={100}
                  value={minCachePct}
                  onChange={(e) => setMinCachePct(Number(e.target.value))}
                  style={{ accentColor: '#ff4fa3' }}
                />
              </label>

              <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                <span className="cmc-converter__label">Billing Rail</span>
                <div className="cmc-mini-tabs">
                  {(
                    [
                      ['all', 'All'],
                      ['metered', 'Metered'],
                      ['subscription', 'Sub'],
                      ['local_no_bill', 'Local'],
                    ] as const
                  ).map(([id, label]) => (
                    <button
                      key={id}
                      type="button"
                      className={billing === id ? 'is-active' : ''}
                      onClick={() => setBilling(id)}
                    >
                      {label}
                    </button>
                  ))}
                </div>
              </div>

              <label
                style={{
                  display: 'inline-flex',
                  alignItems: 'center',
                  gap: 8,
                  fontSize: '0.78rem',
                  fontWeight: 700,
                  color: '#eef2ff',
                  cursor: 'pointer',
                }}
              >
                <input
                  type="checkbox"
                  checked={exactOnly}
                  onChange={(e) => setExactOnly(e.target.checked)}
                />
                <span>Exact Token Metering Only (≥90%)</span>
              </label>
            </div>
          </div>
        </section>

        {/* Screener Results */}
        <section className="cmc-table-plate" aria-label="Screened execution pairs">
          {matched.length === 0 ? (
            <div className="cmc-empty">
              <h3>No execution pairs match these thresholds</h3>
              <p>Loosen the latency ceiling, KV-cache floor, or billing filter to see active venues.</p>
              <button
                type="button"
                className="cmc-action-btn cmc-action-btn--pink"
                onClick={resetFilters}
              >
                Reset Screener
              </button>
            </div>
          ) : (
            <div className="cmc-table-scroll">
              <table className="cmc-table" style={{ minWidth: 960 }}>
                <thead>
                  <tr>
                    <th className="is-left">Execution Pair (Model @ Provider)</th>
                    <th>Velocity</th>
                    <th>Ship %</th>
                    <th>Unit Cost</th>
                    <th>Verified Cap</th>
                    <th>KV-Cache</th>
                    <th>p50 / TTFT</th>
                    <th>Metering</th>
                    <th>7d</th>
                  </tr>
                </thead>
                <tbody>
                  {matched.map((v) => (
                    <tr key={v.key} className="cmc-row">
                      <td className="is-left">
                        <div className="cmc-asset" style={{ minWidth: 235 }}>
                          <span
                            className="cmc-monogram"
                            style={{ background: v.provider_color }}
                          >
                            {v.provider_monogram}
                          </span>
                          <div className="cmc-asset__meta">
                            <div className="cmc-asset__top">
                              <Link
                                href={`/models/${v.canonical_slug}`}
                                className="cmc-asset__name cmc-asset__name-link"
                              >
                                {v.display_name}
                              </Link>
                              <span className="cmc-asset__ticker">{v.ticker}</span>
                            </div>
                            <div className="cmc-asset__sub">
                              <Link
                                href={`/providers/${v.provider}`}
                                style={{ color: 'inherit', textDecoration: 'none' }}
                              >
                                {v.provider_display_name}
                              </Link>
                              <span className="cmc-tag">{v.billing_badge}</span>
                            </div>
                          </div>
                        </div>
                      </td>
                      <td>
                        <span className="cmc-cell-primary">{v.zenith_velocity_score.toFixed(1)}</span>
                      </td>
                      <td>
                        <span
                          className={`cmc-ship-badge ${
                            v.verified_ship_rate >= 0.8
                              ? 'cmc-ship-badge--high'
                              : v.verified_ship_rate >= 0.55
                                ? 'cmc-ship-badge--mid'
                                : 'cmc-ship-badge--low'
                          }`}
                        >
                          {(v.verified_ship_rate * 100).toFixed(1)}%
                        </span>
                      </td>
                      <td>
                        <span className="cmc-cell-primary">
                          {v.billing_mode === 'subscription' && v.unit_ship_cost_usd == null
                            ? 'Sub seat'
                            : formatUsdPrice(v.unit_ship_cost_usd, v.billing_mode)}
                        </span>
                      </td>
                      <td>
                        <span className="cmc-cell-primary">
                          {formatCompactTokens(v.verified_token_cap)} vTOK
                        </span>
                      </td>
                      <td>
                        <span className="cmc-cell-primary">{Math.round(v.kv_cache_hit_rate * 100)}%</span>
                      </td>
                      <td>
                        <div className="cmc-cell-stack">
                          <span className="cmc-cell-primary">{formatLatencyMs(v.p50_ms)}</span>
                          <span className="cmc-cell-sub">
                            {v.ttft_p50_ms > 0 ? `TTFT ${formatLatencyMs(v.ttft_p50_ms)}` : 'e2e'}
                          </span>
                        </div>
                      </td>
                      <td>
                        <span className="cmc-tag cmc-tag--local">
                          {Math.round(v.exact_token_metering_rate * 100)}% exact
                        </span>
                      </td>
                      <td>
                        <MiniSparkline
                          values={v.sparkline_7d}
                          tone={
                            v.sparkline_tone === 'up' || v.sparkline_tone === 'down'
                              ? v.sparkline_tone
                              : 'flat'
                          }
                          width={82}
                          height={24}
                          label={`${v.display_name} trend`}
                        />
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </section>
      </div>
    </main>
  );
}
