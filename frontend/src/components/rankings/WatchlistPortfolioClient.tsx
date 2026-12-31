// [LAYER: UI]
'use client';

import { useEffect, useMemo, useState } from 'react';
import Link from 'next/link';
import { Icon } from '../Icon';
import { useMarketData } from '../../rankings/useMarketData';
import { useMarketAlerts } from '../../rankings/useMarketAlerts';
import type { CanonicalModelAsset } from '../../rankings/marketTypes';
import {
  formatCompactTokens,
  formatLatencyMs,
  formatUsdPrice,
} from '../../rankings/tokenomics';
import { MarketOmnibox } from './MarketOmnibox';
import { MarketSubNav } from './MarketSubNav';
import { MiniSparkline, StarIcon } from './TokenomicsPrimitives';

export function WatchlistPortfolioClient() {
  const { data, hasLiveData, watchlist, toggleWatch } = useMarketData('all');
  const { evaluated: activeAlerts, triggeredCount, removeAlert } = useMarketAlerts(data.assets);
  const [monthlyTurns, setMonthlyTurns] = useState<number>(2000);
  const [weights, setWeights] = useState<Record<string, number>>({});
  const [copiedShare, setCopiedShare] = useState(false);

  // Hydrate optional shareable ?mix=slug:weight,...&turns=N query params
  useEffect(() => {
    if (typeof window === 'undefined') return;
    const params = new URLSearchParams(window.location.search);
    const t = Number(params.get('turns'));
    if (Number.isFinite(t) && t >= 10 && t <= 1_000_000) setMonthlyTurns(Math.round(t));
    const mix = params.get('mix');
    if (mix) {
      const parsed: Record<string, number> = {};
      for (const pair of mix.split(',')) {
        const [slug, rawW] = pair.split(':');
        const w = Number(rawW);
        if (slug && Number.isFinite(w) && w >= 0) parsed[slug] = Math.min(100, Math.round(w));
      }
      if (Object.keys(parsed).length > 0) setWeights(parsed);
    }
  }, []);

  const watchedAssets = useMemo<CanonicalModelAsset[]>(() => {
    const matched = data.assets.filter(
      (a) =>
        watchlist.includes(a.slug) ||
        a.venues.some((v) => watchlist.includes(v.model)),
    );
    return matched;
  }, [data.assets, watchlist]);

  const fleetAssets = useMemo<CanonicalModelAsset[]>(() => {
    return watchedAssets.length > 0 ? watchedAssets : data.assets;
  }, [watchedAssets, data.assets]);

  const activeWeights = useMemo(() => {
    const out: Record<string, number> = {};
    const defaultW = fleetAssets.length > 0 ? Math.round(100 / fleetAssets.length) : 100;
    for (const a of fleetAssets) {
      out[a.slug] = weights[a.slug] ?? defaultW;
    }
    return out;
  }, [fleetAssets, weights]);

  const totalWeight = useMemo(
    () => Object.values(activeWeights).reduce((acc, w) => acc + w, 0) || 1,
    [activeWeights],
  );

  const portfolio = useMemo(() => {
    let blendedShip = 0;
    let blendedCache = 0;
    let blendedP50 = 0;
    let blendedVelocity = 0;
    let estMonthlyTokens = 0;
    let estMonthlyUsd = 0;
    let meteredWeight = 0;

    const breakdown = fleetAssets.map((a) => {
      const share = (activeWeights[a.slug] ?? 0) / totalWeight;
      const turnsAlloc = Math.round(monthlyTurns * share);
      const avgTok = a.turns > 0 ? a.raw_token_volume / a.turns : 15_000;
      const tokAlloc = Math.round(turnsAlloc * avgTok);
      const shipsAlloc = Math.round(turnsAlloc * a.verified_ship_rate);

      blendedShip += a.verified_ship_rate * share;
      blendedCache += a.kv_cache_hit_rate * share;
      blendedP50 += a.p50_ms * share;
      blendedVelocity += a.zenith_velocity_score * share;
      estMonthlyTokens += tokAlloc;

      let sliceUsd: number | null = null;
      if (a.is_local) {
        sliceUsd = 0;
      } else if (a.best_unit_ship_cost_usd != null && a.best_unit_ship_cost_usd > 0) {
        sliceUsd = a.best_unit_ship_cost_usd * shipsAlloc;
        estMonthlyUsd += sliceUsd;
        meteredWeight += share;
      }

      return {
        asset: a,
        sharePct: share * 100,
        turnsAlloc,
        shipsAlloc,
        tokAlloc,
        sliceUsd,
      };
    });

    const totalWaitHours = (monthlyTurns * blendedP50) / 3_600_000;
    return {
      blendedShipPct: blendedShip * 100,
      blendedCachePct: blendedCache * 100,
      blendedP50Ms: Math.round(blendedP50),
      blendedVelocity,
      estMonthlyTokens,
      estMonthlyUsd,
      hasMetered: meteredWeight > 0,
      totalWaitHours,
      breakdown,
    };
  }, [fleetAssets, activeWeights, totalWeight, monthlyTurns]);

  const copyPortfolioLink = async () => {
    if (typeof window === 'undefined') return;
    const mixStr = fleetAssets.map((a) => `${a.slug}:${activeWeights[a.slug] ?? 0}`).join(',');
    const url = `${window.location.origin}/watchlist?turns=${monthlyTurns}&mix=${encodeURIComponent(mixStr)}`;
    try {
      await navigator.clipboard.writeText(url);
      setCopiedShare(true);
      setTimeout(() => setCopiedShare(false), 1800);
    } catch {
      // Ignore clipboard failure
    }
  };

  return (
    <main id="main" className="cmc-page">
      <div className="cmc-ribbon" role="region" aria-label="Watchlist & Fleet simulator ribbon">
        <div className="cmc-ribbon__inner">
          <div className="cmc-ribbon__metrics">
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Starred Models:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--accent">{watchedAssets.length}</span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Simulated Fleet Ship %:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--up">
                {portfolio.blendedShipPct.toFixed(1)}%
              </span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Blended p50:</span>
              <span className="cmc-ribbon__v">{formatLatencyMs(portfolio.blendedP50Ms)}</span>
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
        active="watchlist"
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
              <h1 className="cmc-head__title">Watchlist &amp; AI Fleet Routing Simulator</h1>
              <p className="cmc-head__lede">
                {watchedAssets.length > 0
                  ? `Simulating your ${watchedAssets.length} starred models. Adjust routing weights and monthly turns to model blended ship rate, KV-cache reuse, and total wait time.`
                  : 'Star any model below (or from the main Rankings terminal) to build a custom watchlist—currently modeling an equal-weight fleet across all observed models.'}
              </p>
            </div>
            <div className="cmc-head__controls">
              <button
                type="button"
                className="cmc-action-btn"
                onClick={() => void copyPortfolioLink()}
              >
                {copiedShare ? 'Copied Fleet Link' : 'Share Fleet Mix'}
              </button>
              <Link href="/compare" className="cmc-action-btn cmc-action-btn--pink">
                Head-to-Head <Icon name="arrow-right" />
              </Link>
            </div>
          </div>
        </header>

        {/* 4-Plate Simulated Portfolio KPI Strip */}
        <section className="cmc-bento" aria-label="Simulated fleet metrics">
          <article className="cmc-plate">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">Blended Fleet Velocity</h2>
              <span className="cmc-plate__badge cmc-plate__badge--up">Weighted</span>
            </div>
            <div className="cmc-plate__big">
              {portfolio.blendedVelocity.toFixed(1)}
              <span className="cmc-plate__unit">/ 100</span>
            </div>
            <div className="cmc-plate__foot">
              <span>
                Ship Rate <strong>{portfolio.blendedShipPct.toFixed(1)}%</strong>
              </span>
              <span>
                KV-Cache <strong>{Math.round(portfolio.blendedCachePct)}%</strong>
              </span>
            </div>
          </article>

          <article className="cmc-plate">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">Monthly Token Budget</h2>
              <span className="cmc-plate__badge cmc-plate__badge--neutral">
                {monthlyTurns.toLocaleString()} turns
              </span>
            </div>
            <div className="cmc-plate__big">
              {formatCompactTokens(portfolio.estMonthlyTokens)}
              <span className="cmc-plate__unit">tok</span>
            </div>
            <div className="cmc-plate__foot">
              <span>
                Est. Ships <strong>{Math.round(monthlyTurns * (portfolio.blendedShipPct / 100)).toLocaleString()}</strong>
              </span>
              <span>
                Models <strong>{fleetAssets.length}</strong>
              </span>
            </div>
          </article>

          <article className="cmc-plate">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">Est. Monthly Metered Spend</h2>
              <span className="cmc-plate__badge cmc-plate__badge--up">Observed Rail</span>
            </div>
            <div className="cmc-plate__big">
              {portfolio.hasMetered
                ? `$${portfolio.estMonthlyUsd.toLocaleString('en-US', {
                    minimumFractionDigits: 2,
                    maximumFractionDigits: 2,
                  })}`
                : 'Sub / Local $0'}
            </div>
            <div className="cmc-plate__foot">
              <span>Includes $0 local + sub seats</span>
            </div>
          </article>

          <article className="cmc-plate">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">Monthly Developer Wait</h2>
              <span className="cmc-plate__badge cmc-plate__badge--neutral">p50 Latency</span>
            </div>
            <div className="cmc-plate__big">
              {portfolio.totalWaitHours.toFixed(1)}
              <span className="cmc-plate__unit">hrs</span>
            </div>
            <div className="cmc-plate__foot">
              <span>
                Blended p50 <strong>{formatLatencyMs(portfolio.blendedP50Ms)}</strong>
              </span>
            </div>
          </article>
        </section>

        {/* Monthly Volume Dial */}
        <section className="cmc-plate" style={{ marginBottom: 16 }}>
          <div className="cmc-converter-controls">
            <div className="cmc-converter__input-row" style={{ minWidth: 280 }}>
              <label htmlFor="fleet-monthly-turns" className="cmc-converter__label">
                Monthly Fleet Turns
              </label>
              <input
                id="fleet-monthly-turns"
                type="number"
                min={40}
                max={1_000_000}
                value={monthlyTurns}
                onChange={(e) => setMonthlyTurns(Math.max(40, Number(e.target.value) || 40))}
                className="cmc-converter__input"
              />
            </div>
            <div className="cmc-converter__presets">
              {[
                { label: '800 (1 eng)', val: 800 },
                { label: '2,000 (Small team)', val: 2000 },
                { label: '8,000 (10 eng)', val: 8000 },
                { label: '25,000 (Org)', val: 25000 },
              ].map((p) => (
                <button
                  key={p.label}
                  type="button"
                  className={`cmc-converter__preset ${monthlyTurns === p.val ? 'is-active' : ''}`}
                  onClick={() => setMonthlyTurns(p.val)}
                >
                  {p.label}
                </button>
              ))}
            </div>
          </div>
        </section>

        {/* Allocation & Watchlist Table */}
        <section className="cmc-table-plate" aria-label="Watchlist and routing allocation table">
          <div className="cmc-table-scroll">
            <table className="cmc-table" style={{ minWidth: 940 }}>
              <thead>
                <tr>
                  <th style={{ width: 42 }} aria-label="Watchlist star" />
                  <th className="is-left">Canonical Model</th>
                  <th>Traffic Weight</th>
                  <th>Alloc. Turns</th>
                  <th>Est. Ships</th>
                  <th>Ship %</th>
                  <th>KV-Cache</th>
                  <th>Est. Cost</th>
                  <th>7d</th>
                </tr>
              </thead>
              <tbody>
                {portfolio.breakdown.map((row) => {
                  const watchKey = row.asset.venues[0]?.model ?? row.asset.slug;
                  const starred =
                    watchlist.includes(row.asset.slug) ||
                    row.asset.venues.some((v) => watchlist.includes(v.model));
                  return (
                    <tr key={row.asset.slug} className="cmc-row">
                      <td>
                        <button
                          type="button"
                          className={`cmc-star-btn ${starred ? 'is-watched' : ''}`}
                          onClick={() => toggleWatch(watchKey)}
                          aria-label={starred ? 'Remove from watchlist' : 'Add to watchlist'}
                          aria-pressed={starred}
                        >
                          <StarIcon filled={starred} />
                        </button>
                      </td>
                      <td className="is-left">
                        <div className="cmc-asset" style={{ minWidth: 210 }}>
                          <span
                            className="cmc-monogram"
                            style={{ background: row.asset.primary_provider_color }}
                          >
                            {row.asset.primary_provider_monogram}
                          </span>
                          <div className="cmc-asset__meta">
                            <div className="cmc-asset__top">
                              <Link
                                href={`/models/${row.asset.slug}`}
                                className="cmc-asset__name cmc-asset__name-link"
                              >
                                {row.asset.display_name}
                              </Link>
                              <span className="cmc-asset__ticker">{row.asset.ticker}</span>
                            </div>
                            <div className="cmc-asset__sub">
                              <span>{row.asset.primary_provider_display_name}</span>
                              <span className="cmc-tag">{row.asset.billing_badge}</span>
                            </div>
                          </div>
                        </div>
                      </td>
                      <td>
                        <div style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
                          <input
                            type="range"
                            min={0}
                            max={100}
                            value={activeWeights[row.asset.slug] ?? 0}
                            onChange={(e) =>
                              setWeights((prev) => ({
                                ...prev,
                                [row.asset.slug]: Number(e.target.value),
                              }))
                            }
                            aria-label={`${row.asset.display_name} traffic weight`}
                            style={{ width: 88, accentColor: '#ff2d8d' }}
                          />
                          <span className="cmc-cell-primary" style={{ minWidth: 44 }}>
                            {row.sharePct.toFixed(0)}%
                          </span>
                        </div>
                      </td>
                      <td>
                        <span className="cmc-cell-primary">{row.turnsAlloc.toLocaleString()}</span>
                      </td>
                      <td>
                        <span className="cmc-cell-primary">{row.shipsAlloc.toLocaleString()}</span>
                      </td>
                      <td>
                        <span
                          className={`cmc-ship-badge ${
                            row.asset.verified_ship_rate >= 0.8
                              ? 'cmc-ship-badge--high'
                              : row.asset.verified_ship_rate >= 0.55
                                ? 'cmc-ship-badge--mid'
                                : 'cmc-ship-badge--low'
                          }`}
                        >
                          {(row.asset.verified_ship_rate * 100).toFixed(1)}%
                        </span>
                      </td>
                      <td>
                        <span className="cmc-cell-primary">
                          {Math.round(row.asset.kv_cache_hit_rate * 100)}%
                        </span>
                      </td>
                      <td>
                        <span className="cmc-cell-primary">
                          {row.sliceUsd != null
                            ? row.sliceUsd === 0
                              ? '$0.00'
                              : `$${row.sliceUsd.toFixed(2)}`
                            : row.asset.billing_mode === 'subscription'
                              ? 'Sub seat'
                              : formatUsdPrice(row.asset.best_unit_ship_cost_usd, row.asset.billing_mode)}
                        </span>
                      </td>
                      <td>
                        <MiniSparkline
                          values={row.asset.sparkline_7d}
                          tone={
                            row.asset.sparkline_tone === 'up' || row.asset.sparkline_tone === 'down'
                              ? row.asset.sparkline_tone
                              : 'flat'
                          }
                          width={82}
                          height={24}
                          label={`${row.asset.display_name} trajectory`}
                        />
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        </section>

        {/* Active Threshold Alerts Monitor */}
        <section className="cmc-plate" style={{ marginTop: 18 }} aria-label="Active telemetry threshold alerts">
          <div className="cmc-plate__head">
            <h2 className="cmc-plate__title">
              Active Telemetry Threshold Alerts ({activeAlerts.length})
            </h2>
            <span
              className={`cmc-plate__badge ${
                triggeredCount > 0 ? 'cmc-plate__badge--down' : 'cmc-plate__badge--up'
              }`}
            >
              {triggeredCount > 0 ? `${triggeredCount} Triggered` : 'All Clear'}
            </span>
          </div>
          {activeAlerts.length > 0 ? (
            <div className="cmc-converter__rows">
              {activeAlerts.map((al) => (
                <div key={al.id} className="cmc-converter__row">
                  <div>
                    <div className="cmc-converter__vname">
                      <Link
                        href={`/models/${al.slug}`}
                        className="cmc-asset__name cmc-asset__name-link"
                      >
                        {al.displayName}
                      </Link>{' '}
                      · {al.summary}
                    </div>
                    <div className="cmc-converter__vmeta">
                      Status:{' '}
                      <strong style={{ color: al.triggered ? '#ff5c7c' : '#5ce67e' }}>
                        {al.triggered ? 'TRIGGERED' : 'Normal'}
                      </strong>
                    </div>
                  </div>
                  <button
                    type="button"
                    className="cmc-cols-popover__reset"
                    onClick={() => removeAlert(al.id)}
                  >
                    Remove
                  </button>
                </div>
              ))}
            </div>
          ) : (
            <p className="cmc-drawer__takehome">
              No threshold alerts configured yet. Open any model page&rsquo;s{' '}
              <strong>Alerts</strong> tab to set live ship-rate, latency, or KV-cache triggers.
            </p>
          )}
        </section>
      </div>
    </main>
  );
}
