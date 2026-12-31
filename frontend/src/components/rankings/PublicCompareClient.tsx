// [LAYER: UI]
'use client';

import { useEffect, useMemo, useState } from 'react';
import Link from 'next/link';
import { Icon } from '../Icon';
import { useMarketData } from '../../rankings/useMarketData';
import type {
  CanonicalModelAsset,
  ProviderExchangeEntry,
} from '../../rankings/marketTypes';
import {
  formatCompactTokens,
  formatLatencyMs,
  formatUsdPrice,
} from '../../rankings/tokenomics';
import { MarketOmnibox } from './MarketOmnibox';
import { MarketSubNav } from './MarketSubNav';
import { HorizontalRankBarChart } from './MarketChartsPrimitives';
import { MiniSparkline } from './TokenomicsPrimitives';

type CompareMode = 'models' | 'providers';

function bestIndex(values: Array<number | null>, higherIsBetter: boolean): number | null {
  let bestIdx: number | null = null;
  let bestVal: number | null = null;
  for (let i = 0; i < values.length; i++) {
    const v = values[i];
    if (v == null || !Number.isFinite(v)) continue;
    if (bestVal == null || (higherIsBetter ? v > bestVal : v < bestVal)) {
      bestVal = v;
      bestIdx = i;
    }
  }
  return bestIdx;
}

export function PublicCompareClient() {
  const { data, hasLiveData } = useMarketData('all');
  const [mode, setMode] = useState<CompareMode>('models');
  const [selectedSlugs, setSelectedSlugs] = useState<string[]>([]);
  const [selectedProviders, setSelectedProviders] = useState<string[]>([]);
  const [copiedLink, setCopiedLink] = useState(false);

  // Hydrate initial selections from URL query (?mode=providers&a=...&b=...&c=...)
  useEffect(() => {
    if (typeof window === 'undefined') return;
    const params = new URLSearchParams(window.location.search);
    const urlMode = params.get('mode');
    if (urlMode === 'providers') setMode('providers');
    const picks = [params.get('a'), params.get('b'), params.get('c'), params.get('d')].filter(
      (x): x is string => Boolean(x && x.trim()),
    );
    if (picks.length > 0) {
      if (urlMode === 'providers') {
        setSelectedProviders(picks);
      } else {
        setSelectedSlugs(picks);
      }
    }
  }, []);

  // Default selections once market snapshot loads
  useEffect(() => {
    if (data.assets.length > 0 && selectedSlugs.length === 0) {
      setSelectedSlugs(data.assets.slice(0, Math.min(3, data.assets.length)).map((a) => a.slug));
    }
  }, [data.assets, selectedSlugs.length]);

  useEffect(() => {
    if (data.exchanges.length > 0 && selectedProviders.length === 0) {
      const liveFirst = data.exchanges.filter((e) => e.observed_live);
      const defaults = (liveFirst.length >= 2 ? liveFirst : data.exchanges).slice(0, 3);
      setSelectedProviders(defaults.map((e) => e.id));
    }
  }, [data.exchanges, selectedProviders.length]);

  const activeModels = useMemo<CanonicalModelAsset[]>(() => {
    const map = new Map(data.assets.map((a) => [a.slug, a]));
    const resolved = selectedSlugs
      .map((s) => map.get(s))
      .filter((a): a is CanonicalModelAsset => Boolean(a));
    return resolved.length > 0 ? resolved : data.assets.slice(0, 2);
  }, [data.assets, selectedSlugs]);

  const activeProviders = useMemo<ProviderExchangeEntry[]>(() => {
    const map = new Map(data.exchanges.map((e) => [e.id, e]));
    const resolved = selectedProviders
      .map((id) => map.get(id))
      .filter((e): e is ProviderExchangeEntry => Boolean(e));
    return resolved.length > 0 ? resolved : data.exchanges.slice(0, 2);
  }, [data.exchanges, selectedProviders]);

  const toggleModel = (slug: string) => {
    setSelectedSlugs((prev) => {
      if (prev.includes(slug)) {
        return prev.length > 2 ? prev.filter((s) => s !== slug) : prev;
      }
      if (prev.length >= 4) return [...prev.slice(1), slug];
      return [...prev, slug];
    });
  };

  const toggleProvider = (id: string) => {
    setSelectedProviders((prev) => {
      if (prev.includes(id)) {
        return prev.length > 2 ? prev.filter((s) => s !== id) : prev;
      }
      if (prev.length >= 4) return [...prev.slice(1), id];
      return [...prev, id];
    });
  };

  const copyShareUrl = async () => {
    if (typeof window === 'undefined') return;
    const qs = new URLSearchParams();
    if (mode === 'providers') qs.set('mode', 'providers');
    const keys = mode === 'models' ? selectedSlugs : selectedProviders;
    const letters = ['a', 'b', 'c', 'd'];
    keys.slice(0, 4).forEach((k, idx) => qs.set(letters[idx], k));
    const url = `${window.location.origin}/compare?${qs.toString()}`;
    try {
      await navigator.clipboard.writeText(url);
      setCopiedLink(true);
      setTimeout(() => setCopiedLink(false), 1800);
    } catch {
      // Ignore clipboard failure
    }
  };

  const modelRows = useMemo(() => {
    const list = activeModels;
    return [
      {
        label: 'Verified Token Cap',
        winner: bestIndex(list.map((m) => m.verified_token_cap), true),
        cells: list.map((m) => `${formatCompactTokens(m.verified_token_cap)} vTOK`),
      },
      {
        label: 'Velocity Score',
        winner: bestIndex(list.map((m) => m.zenith_velocity_score), true),
        cells: list.map((m) => `${m.zenith_velocity_score.toFixed(1)} / 100`),
      },
      {
        label: 'Verified Ship %',
        winner: bestIndex(list.map((m) => m.verified_ship_rate), true),
        cells: list.map((m) => `${(m.verified_ship_rate * 100).toFixed(1)}%`),
      },
      {
        label: 'Best Unit Cost / Ship',
        winner: bestIndex(
          list.map((m) =>
            m.is_local ? 0 : m.best_unit_ship_cost_usd != null ? m.best_unit_ship_cost_usd : null,
          ),
          false,
        ),
        cells: list.map((m) =>
          m.best_unit_ship_cost_usd != null && m.best_unit_ship_cost_usd > 0
            ? formatUsdPrice(m.best_unit_ship_cost_usd, 'metered')
            : m.billing_mode === 'subscription'
              ? 'Sub seat'
              : m.is_local
                ? '$0.000 local'
                : '—',
        ),
      },
      {
        label: 'KV-Cache Supply Reuse',
        winner: bestIndex(list.map((m) => m.kv_cache_hit_rate), true),
        cells: list.map((m) => `${Math.round(m.kv_cache_hit_rate * 100)}%`),
      },
      {
        label: 'Median Latency (p50)',
        winner: bestIndex(list.map((m) => (m.p50_ms > 0 ? m.p50_ms : null)), false),
        cells: list.map((m) => formatLatencyMs(m.p50_ms)),
      },
      {
        label: 'Observed Token Volume',
        winner: null,
        cells: list.map(
          (m) => `${formatCompactTokens(m.raw_token_volume)} tok (${m.turns.toLocaleString()}t)`,
        ),
      },
      {
        label: 'Active Venues',
        winner: bestIndex(list.map((m) => m.venue_count), true),
        cells: list.map((m) => `${m.venue_count} ${m.venue_count === 1 ? 'venue' : 'venues'}`),
      },
      {
        label: '40-Turn Workday Wait',
        winner: bestIndex(
          list.map((m) =>
            m.workday_40_turns.total_wait_minutes > 0
              ? m.workday_40_turns.total_wait_minutes
              : null,
          ),
          false,
        ),
        cells: list.map((m) => `${m.workday_40_turns.total_wait_minutes.toFixed(1)}m`),
      },
      {
        label: 'Expected Ships / 40 Turns',
        winner: bestIndex(list.map((m) => m.workday_40_turns.expected_shipped_turns), true),
        cells: list.map((m) => `${Math.round(m.workday_40_turns.expected_shipped_turns)} / 40`),
      },
    ];
  }, [activeModels]);

  const providerRows = useMemo(() => {
    const list = activeProviders;
    return [
      {
        label: 'Exchange Trust Score',
        winner: bestIndex(list.map((p) => (p.observed_live ? p.exchange_score : null)), true),
        cells: list.map((p) => (p.observed_live ? `${p.exchange_score.toFixed(1)} / 100` : 'Catalog')),
      },
      {
        label: 'Verified Token Cap',
        winner: bestIndex(list.map((p) => (p.observed_live ? p.verified_token_cap : null)), true),
        cells: list.map((p) =>
          p.observed_live ? `${formatCompactTokens(p.verified_token_cap)} vTOK` : '—',
        ),
      },
      {
        label: 'Verified Ship %',
        winner: bestIndex(list.map((p) => (p.observed_live ? p.verified_ship_rate : null)), true),
        cells: list.map((p) =>
          p.observed_live ? `${(p.verified_ship_rate * 100).toFixed(1)}%` : '—',
        ),
      },
      {
        label: 'Avg KV-Cache Reuse',
        winner: bestIndex(
          list.map((p) => (p.observed_live ? p.avg_kv_cache_hit_rate : null)),
          true,
        ),
        cells: list.map((p) =>
          p.observed_live ? `${Math.round(p.avg_kv_cache_hit_rate * 100)}%` : '—',
        ),
      },
      {
        label: 'Median Latency (p50)',
        winner: bestIndex(list.map((p) => (p.median_p50_ms > 0 ? p.median_p50_ms : null)), false),
        cells: list.map((p) => (p.median_p50_ms > 0 ? formatLatencyMs(p.median_p50_ms) : '—')),
      },
      {
        label: 'Billing Rail',
        winner: null,
        cells: list.map((p) => p.billing_hint),
      },
      {
        label: 'Active / Catalog Models',
        winner: bestIndex(list.map((p) => p.catalog_models_count), true),
        cells: list.map((p) => `${p.active_models_count} live / ${p.catalog_models_count} cat`),
      },
    ];
  }, [activeProviders]);

  return (
    <main id="main" className="cmc-page">
      <div className="cmc-ribbon" role="region" aria-label="Tokenomics comparator ribbon">
        <div className="cmc-ribbon__inner">
          <div className="cmc-ribbon__metrics">
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Head-to-Head Comparator:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--accent">
                {data.assets.length} Models · {data.exchanges.length} Provider Exchanges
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
              {hasLiveData ? `Live · Rev #${data.schedule.revision}` : `GLXB · Rev #${data.schedule.revision}`}
            </span>
            <Link href="/" className="cmc-ribbon__analytics-link">
              <span>Market Cap</span>
              <Icon name="arrow-right" />
            </Link>
          </div>
        </div>
      </div>

      <MarketSubNav
        active="compare"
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
              <h1 className="cmc-head__title">Compare AI Models &amp; Provider Exchanges</h1>
              <p className="cmc-head__lede">
                Side-by-side verified tokenomics across 2 to 4 canonical models or provider
                exchanges—highlighting the real winner on Verified Token Cap, ship rate, KV-cache
                reuse, and wall-clock speed.
              </p>
            </div>
            <div className="cmc-head__controls">
              <div className="cmc-mode-seg" role="group" aria-label="Comparison target">
                <button
                  type="button"
                  className={mode === 'models' ? 'is-active' : ''}
                  aria-pressed={mode === 'models'}
                  onClick={() => setMode('models')}
                >
                  Compare Models
                </button>
                <button
                  type="button"
                  className={mode === 'providers' ? 'is-active' : ''}
                  aria-pressed={mode === 'providers'}
                  onClick={() => setMode('providers')}
                >
                  Compare Providers
                </button>
              </div>
              <button type="button" className="cmc-action-btn" onClick={() => void copyShareUrl()}>
                {copiedLink ? 'Link Copied' : 'Copy Share Link'}
              </button>
              <Link href="/" className="cmc-action-btn cmc-action-btn--pink">
                Rankings Table <Icon name="arrow-right" />
              </Link>
            </div>
          </div>
        </header>

        {/* Picker Pills */}
        <section className="cmc-toolbar" aria-label="Select items to compare">
          <div className="cmc-cats">
            {mode === 'models'
              ? data.assets.map((a) => {
                  const active = activeModels.some((m) => m.slug === a.slug);
                  return (
                    <button
                      key={a.slug}
                      type="button"
                      className={`cmc-cat-pill ${active ? 'is-active' : ''}`}
                      aria-pressed={active}
                      onClick={() => toggleModel(a.slug)}
                    >
                      <span>{a.display_name}</span>
                      <span className="cmc-cat-pill__count">{a.ticker}</span>
                    </button>
                  );
                })
              : data.exchanges.slice(0, 14).map((ex) => {
                  const active = activeProviders.some((p) => p.id === ex.id);
                  return (
                    <button
                      key={ex.id}
                      type="button"
                      className={`cmc-cat-pill ${active ? 'is-active' : ''}`}
                      aria-pressed={active}
                      onClick={() => toggleProvider(ex.id)}
                    >
                      <span>{ex.display_name}</span>
                      <span className="cmc-cat-pill__count">
                        {ex.observed_live ? `#${ex.rank_exchange}` : 'cat'}
                      </span>
                    </button>
                  );
                })}
          </div>
        </section>

        {/* Visual Side-by-Side Comparison Charts */}
        <section className="cmc-charts-grid" style={{ paddingBottom: 18 }} aria-label="Visual head-to-head comparison charts">
          <div className="cmc-plate">
            <HorizontalRankBarChart
              title={mode === 'models' ? 'Velocity Score Comparison' : 'Exchange Trust Score Comparison'}
              badge="0–100 Scale"
              items={
                mode === 'models'
                  ? activeModels.map((m) => ({
                      id: m.slug,
                      label: m.display_name,
                      sublabel: `${(m.verified_ship_rate * 100).toFixed(1)}% ship`,
                      value: m.zenith_velocity_score,
                      formattedValue: `${m.zenith_velocity_score.toFixed(1)} vel`,
                      color: m.primary_provider_color,
                      href: `/models/${m.slug}`,
                    }))
                  : activeProviders.map((p) => ({
                      id: p.id,
                      label: p.display_name,
                      sublabel: p.observed_live ? `${p.turns} turns` : 'Catalog',
                      value: p.exchange_score,
                      formattedValue: p.observed_live ? `${p.exchange_score.toFixed(1)}` : '—',
                      color: p.color_hex,
                      href: `/providers/${p.id}`,
                    }))
              }
            />
          </div>

          <div className="cmc-plate">
            <HorizontalRankBarChart
              title="Verified Token Cap Comparison"
              badge="vTOK Cap"
              items={
                mode === 'models'
                  ? activeModels.map((m) => ({
                      id: m.slug,
                      label: m.display_name,
                      sublabel: `${Math.round(m.kv_cache_hit_rate * 100)}% cache`,
                      value: m.verified_token_cap,
                      formattedValue: `${formatCompactTokens(m.verified_token_cap)} vTOK`,
                      color: m.primary_provider_color,
                      href: `/models/${m.slug}`,
                    }))
                  : activeProviders.map((p) => ({
                      id: p.id,
                      label: p.display_name,
                      sublabel: `${p.active_models_count} live models`,
                      value: p.verified_token_cap,
                      formattedValue: p.observed_live ? `${formatCompactTokens(p.verified_token_cap)} vTOK` : '—',
                      color: p.color_hex,
                      href: `/providers/${p.id}`,
                    }))
              }
            />
          </div>
        </section>

        {/* Side-by-Side Matrix Plate */}
        <section className="cmc-table-plate" aria-label="Side-by-side comparison matrix">
          <div className="cmc-table-scroll">
            <table className="cmc-table" style={{ minWidth: 720 }}>
              <thead>
                <tr>
                  <th className="is-left" style={{ width: 220 }}>Metric</th>
                  {mode === 'models'
                    ? activeModels.map((m) => (
                        <th key={m.slug} className="is-left">
                          <Link
                            href={`/models/${m.slug}`}
                            className="cmc-asset__name cmc-asset__name-link"
                            style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}
                          >
                            <span
                              className="cmc-monogram cmc-monogram--sm"
                              style={{ background: m.primary_provider_color }}
                            >
                              {m.primary_provider_monogram}
                            </span>
                            <span>{m.display_name}</span>
                            <span className="cmc-asset__ticker">{m.ticker}</span>
                          </Link>
                        </th>
                      ))
                    : activeProviders.map((p) => (
                        <th key={p.id} className="is-left">
                          <Link
                            href={`/providers/${p.id}`}
                            className="cmc-asset__name cmc-asset__name-link"
                            style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}
                          >
                            <span
                              className="cmc-monogram cmc-monogram--sm"
                              style={{ background: p.color_hex }}
                            >
                              {p.monogram}
                            </span>
                            <span>{p.display_name}</span>
                          </Link>
                        </th>
                      ))}
                </tr>
              </thead>
              <tbody>
                <tr className="cmc-row">
                  <td className="is-left">
                    <span className="cmc-cell-sub" style={{ fontWeight: 800 }}>
                      Last 7d Trajectory
                    </span>
                  </td>
                  {mode === 'models'
                    ? activeModels.map((m) => (
                        <td key={m.slug} className="is-left">
                          <MiniSparkline
                            values={m.sparkline_7d}
                            tone={
                              m.sparkline_tone === 'up' || m.sparkline_tone === 'down'
                                ? m.sparkline_tone
                                : 'flat'
                            }
                            width={140}
                            height={34}
                            showArea
                            label={`${m.display_name} 7d sparkline`}
                          />
                        </td>
                      ))
                    : activeProviders.map((p) => (
                        <td key={p.id} className="is-left">
                          {p.sparkline_7d.length >= 2 ? (
                            <MiniSparkline
                              values={p.sparkline_7d}
                              tone={
                                p.sparkline_tone === 'up' || p.sparkline_tone === 'down'
                                  ? p.sparkline_tone
                                  : 'flat'
                              }
                              width={140}
                              height={34}
                              showArea
                              label={`${p.display_name} 7d sparkline`}
                            />
                          ) : (
                            <span className="cmc-cell-sub">Awaiting live turns</span>
                          )}
                        </td>
                      ))}
                </tr>

                {(mode === 'models' ? modelRows : providerRows).map((r) => (
                  <tr key={r.label} className="cmc-row">
                    <td className="is-left">
                      <span className="cmc-cell-sub" style={{ fontWeight: 800 }}>
                        {r.label}
                      </span>
                    </td>
                    {r.cells.map((val, idx) => (
                      <td key={idx} className="is-left">
                        <span
                          className={`cmc-cell-primary ${
                            r.winner === idx ? 'cmc-ship-badge--high' : ''
                          }`}
                        >
                          {val}
                        </span>
                        {r.winner === idx && (
                          <span className="cmc-tag cmc-tag--local" style={{ marginLeft: 7 }}>
                            Lead
                          </span>
                        )}
                      </td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <div className="cmc-table-foot">
            <span>
              Comparing <strong>{mode === 'models' ? activeModels.length : activeProviders.length}</strong>{' '}
              {mode} directly from verified <code>HEAV3NS-MICRO</code> telemetry.
            </span>
            <span>
              Schema <code>{data.schema}</code>
            </span>
          </div>
        </section>
      </div>
    </main>
  );
}
