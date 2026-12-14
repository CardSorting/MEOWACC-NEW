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

type WorkloadBasis = 'turns' | 'ships' | 'tokens' | 'engineers';

const BASIS_PRESETS: Record<WorkloadBasis, Array<{ label: string; val: number }>> = {
  turns: [
    { label: '40 turns (1 day)', val: 40 },
    { label: '200 turns (1 week)', val: 200 },
    { label: '1,000 turns', val: 1000 },
    { label: '10,000 turns', val: 10000 },
  ],
  ships: [
    { label: '50 ships', val: 50 },
    { label: '250 ships', val: 250 },
    { label: '1,000 ships', val: 1000 },
  ],
  tokens: [
    { label: '1M tokens', val: 1_000_000 },
    { label: '10M tokens', val: 10_000_000 },
    { label: '100M tokens', val: 100_000_000 },
  ],
  engineers: [
    { label: '1 eng / mo', val: 1 },
    { label: '5 eng / mo', val: 5 },
    { label: '25 eng / mo', val: 25 },
  ],
};

function fmtUsd(n: number): string {
  if (n === 0) return '$0.00';
  if (n < 1) return `$${n.toFixed(3)}`;
  return `$${n.toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
}

export function GlobalConverterClient() {
  const { data, hasLiveData } = useMarketData('all');
  const [basis, setBasis] = useState<WorkloadBasis>('turns');
  const [qty, setQty] = useState<number>(200);
  const [billingFilter, setBillingFilter] = useState<'all' | 'metered' | 'subscription' | 'local'>('all');

  const safeQty = Number.isFinite(qty) && qty > 0 ? Math.min(qty, 1_000_000_000) : 1;

  const rows = useMemo(() => {
    const filtered = data.venues.filter((v) => {
      if (billingFilter === 'local') return v.is_local || v.billing_mode === 'local_no_bill';
      if (billingFilter === 'subscription') return v.billing_mode === 'subscription';
      if (billingFilter === 'metered') return v.billing_mode === 'metered';
      return true;
    });

    return filtered.map((v) => {
      const shipRate = Math.min(1, Math.max(0, v.verified_ship_rate));
      const avgTokPerTurn = v.turns > 0 ? Math.max(100, v.raw_token_volume / v.turns) : 15_000;
      const avgCachedPerTurn = v.turns > 0 ? v.cached_prompt_tokens / v.turns : 0;
      const unachievableShips = basis === 'ships' && shipRate <= 0;
      const turnsNeeded = unachievableShips
        ? null
        : basis === 'turns'
          ? safeQty
          : basis === 'ships'
            ? Math.ceil(safeQty / shipRate)
            : basis === 'tokens'
              ? Math.max(1, Math.round(safeQty / avgTokPerTurn))
              : safeQty * 800;

      const expectedShips = turnsNeeded != null ? Math.round(turnsNeeded * shipRate) : 0;
      const totalTokens = turnsNeeded != null ? Math.round(turnsNeeded * avgTokPerTurn) : 0;
      const cachedTokens = turnsNeeded != null ? Math.round(turnsNeeded * avgCachedPerTurn) : 0;
      const waitHours = turnsNeeded != null ? (turnsNeeded * v.p50_ms) / 3_600_000 : null;

      let numericUsd: number | null = null;
      let costLabel = unachievableShips ? 'N/A (0% ship)' : 'Unpriced';
      if (!unachievableShips && turnsNeeded != null) {
        if (v.is_local || v.billing_mode === 'local_no_bill') {
          numericUsd = 0;
          costLabel = '$0.00 (Local)';
        } else if (v.billing_mode === 'subscription' && v.unit_ship_cost_usd == null) {
          costLabel = 'Included in Sub Seat';
        } else if (v.cost_per_run_usd != null && v.cost_per_run_usd > 0) {
          numericUsd = v.cost_per_run_usd * turnsNeeded;
          costLabel = fmtUsd(numericUsd);
        } else if (v.unit_ship_cost_usd != null && v.unit_ship_cost_usd > 0) {
          numericUsd = v.unit_ship_cost_usd * expectedShips;
          costLabel = fmtUsd(numericUsd);
        }
      }

      return {
        venue: v,
        unachievableShips,
        turnsNeeded,
        expectedShips,
        totalTokens,
        cachedTokens,
        waitHours,
        numericUsd,
        costLabel,
      };
    });
  }, [data.venues, basis, safeQty, billingFilter]);

  const maxMetered = useMemo(() => {
    const priced = rows.filter((r) => r.numericUsd != null && r.numericUsd > 0);
    if (priced.length === 0) return null;
    return priced.reduce((a, b) => ((b.numericUsd ?? 0) > (a.numericUsd ?? 0) ? b : a));
  }, [rows]);

  const fastestRow = useMemo(() => {
    const timed = rows.filter((r) => r.venue.p50_ms > 0 && r.waitHours != null);
    if (timed.length === 0) return null;
    return timed.reduce((a, b) => ((b.waitHours ?? Infinity) < (a.waitHours ?? Infinity) ? b : a));
  }, [rows]);

  return (
    <main id="main" className="cmc-page">
      <div className="cmc-ribbon" role="region" aria-label="Tokenomics converter ribbon">
        <div className="cmc-ribbon__inner">
          <div className="cmc-ribbon__metrics">
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Observed Venues:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--accent">{data.venues.length}</span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Fleet Ship %:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--up">
                {data.global.blended_ship_rate_pct.toFixed(1)}%
              </span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Fleet KV-Cache:</span>
              <span className="cmc-ribbon__v">
                {data.global.blended_cache_hit_pct.toFixed(1)}%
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
        active="converter"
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
              <h1 className="cmc-head__title">AI Tokenomics &amp; Workload Converter</h1>
              <p className="cmc-head__lede">
                Convert any real engineering workload—coding turns, verified ships, token budgets,
                or monthly team seats—across every observed <code>HEAV3NS-MICRO</code> venue using
                live ship rates, KV-cache reuse, and median latency.
              </p>
            </div>
            <div className="cmc-head__controls">
              <Link href="/watchlist" className="cmc-action-btn cmc-action-btn--pink">
                Fleet Simulator <Icon name="arrow-right" />
              </Link>
            </div>
          </div>
        </header>

        {/* Interactive Converter Control Plate */}
        <section className="cmc-plate" style={{ marginBottom: 16 }}>
          <div className="cmc-converter-controls">
            <div>
              <label htmlFor="global-converter-basis" className="cmc-converter__label">
                Workload Unit
              </label>
              <div
                id="global-converter-basis"
                className="cmc-mini-tabs"
                role="tablist"
                aria-label="Workload unit"
                style={{ marginTop: 6 }}
              >
                {(
                  [
                    ['turns', 'Coding Turns'],
                    ['ships', 'Verified Ships'],
                    ['tokens', 'Total Tokens'],
                    ['engineers', 'Engineers / Mo'],
                  ] as const
                ).map(([id, label]) => (
                  <button
                    key={id}
                    type="button"
                    role="tab"
                    aria-selected={basis === id}
                    className={basis === id ? 'is-active' : ''}
                    onClick={() => {
                      setBasis(id);
                      setQty(BASIS_PRESETS[id][0].val);
                    }}
                  >
                    {label}
                  </button>
                ))}
              </div>
            </div>

            <div className="cmc-converter__input-row" style={{ minWidth: 260 }}>
              <label htmlFor="global-converter-qty" className="cmc-converter__label">
                Quantity
              </label>
              <input
                id="global-converter-qty"
                type="number"
                min={1}
                max={1_000_000_000}
                value={qty}
                onChange={(e) => setQty(Math.max(1, Number(e.target.value) || 1))}
                className="cmc-converter__input"
                style={{ width: 140 }}
              />
            </div>

            <div>
              <span className="cmc-converter__label">Billing Filter</span>
              <div className="cmc-mini-tabs" style={{ marginTop: 6 }}>
                {(
                  [
                    ['all', 'All'],
                    ['metered', 'Metered'],
                    ['subscription', 'Sub Seat'],
                    ['local', 'Local $0'],
                  ] as const
                ).map(([id, label]) => (
                  <button
                    key={id}
                    type="button"
                    className={billingFilter === id ? 'is-active' : ''}
                    onClick={() => setBillingFilter(id)}
                  >
                    {label}
                  </button>
                ))}
              </div>
            </div>
          </div>

          <div className="cmc-converter__presets" style={{ marginTop: 10 }}>
            {BASIS_PRESETS[basis].map((p) => (
              <button
                key={p.label}
                type="button"
                className={`cmc-converter__preset ${qty === p.val ? 'is-active' : ''}`}
                onClick={() => setQty(p.val)}
              >
                {p.label}
              </button>
            ))}
          </div>

          {(fastestRow || maxMetered) && (
            <div className="cmc-plate__foot" style={{ marginTop: 10 }}>
              {fastestRow && fastestRow.waitHours != null && (
                <span>
                  Fastest Finish:{' '}
                  <strong>
                    {fastestRow.venue.display_name} ({fastestRow.venue.provider_display_name}) ·{' '}
                    {fastestRow.waitHours >= 1
                      ? `${fastestRow.waitHours.toFixed(1)}h`
                      : `${(fastestRow.waitHours * 60).toFixed(1)}m`}
                  </strong>
                </span>
              )}
              {maxMetered && (
                <span>
                  Peak Metered Spend:{' '}
                  <strong>
                    {maxMetered.venue.display_name} ({maxMetered.costLabel})
                  </strong>
                </span>
              )}
            </div>
          )}
        </section>

        {/* Conversion Matrix */}
        <section className="cmc-table-plate" aria-label="Converted venue economics table">
          <div className="cmc-table-scroll">
            <table className="cmc-table" style={{ minWidth: 920 }}>
              <thead>
                <tr>
                  <th className="is-left">Model &amp; Provider Venue</th>
                  <th>Est. Spend</th>
                  <th>Turns Req.</th>
                  <th>Verified Ships</th>
                  <th>Est. Token Budget</th>
                  <th>KV-Cache Saved</th>
                  <th>Total Wait</th>
                  <th>Unit Ship Cost</th>
                </tr>
              </thead>
              <tbody>
                {rows.map((r) => (
                  <tr key={r.venue.key} className="cmc-row">
                    <td className="is-left">
                      <div className="cmc-asset" style={{ minWidth: 230 }}>
                        <span
                          className="cmc-monogram"
                          style={{ background: r.venue.provider_color }}
                        >
                          {r.venue.provider_monogram}
                        </span>
                        <div className="cmc-asset__meta">
                          <div className="cmc-asset__top">
                            <Link
                              href={`/models/${r.venue.canonical_slug}`}
                              className="cmc-asset__name cmc-asset__name-link"
                            >
                              {r.venue.display_name}
                            </Link>
                            <span className="cmc-asset__ticker">{r.venue.ticker}</span>
                          </div>
                          <div className="cmc-asset__sub">
                            <Link
                              href={`/providers/${r.venue.provider}`}
                              style={{ color: 'inherit', textDecoration: 'none' }}
                            >
                              {r.venue.provider_display_name}
                            </Link>
                            <span className="cmc-tag">{r.venue.billing_badge}</span>
                          </div>
                        </div>
                      </div>
                    </td>
                    <td>
                      <span
                        className="cmc-cell-primary"
                        style={{
                          color: r.numericUsd === 0 ? '#5ce67e' : '#ffffff',
                        }}
                      >
                        {r.costLabel}
                      </span>
                    </td>
                    <td>
                      <span className="cmc-cell-primary">
                        {r.turnsNeeded != null ? r.turnsNeeded.toLocaleString() : '—'}
                      </span>
                    </td>
                    <td>
                      <div className="cmc-cell-stack">
                        <span className="cmc-cell-primary">
                          {r.unachievableShips ? '0 (N/A)' : r.expectedShips.toLocaleString()}
                        </span>
                        <span className="cmc-cell-sub">
                          {(r.venue.verified_ship_rate * 100).toFixed(1)}% rate
                        </span>
                      </div>
                    </td>
                    <td>
                      <span className="cmc-cell-primary">
                        {r.unachievableShips ? '—' : `${formatCompactTokens(r.totalTokens)} tok`}
                      </span>
                    </td>
                    <td>
                      <div className="cmc-cell-stack">
                        <span className="cmc-cell-primary">
                          {r.unachievableShips ? '—' : `${formatCompactTokens(r.cachedTokens)} tok`}
                        </span>
                        <span className="cmc-cell-sub">
                          {Math.round(r.venue.kv_cache_hit_rate * 100)}% hit
                        </span>
                      </div>
                    </td>
                    <td>
                      <div className="cmc-cell-stack">
                        <span className="cmc-cell-primary">
                          {r.waitHours == null
                            ? '—'
                            : r.waitHours >= 1
                              ? `${r.waitHours.toFixed(1)}h`
                              : `${(r.waitHours * 60).toFixed(1)}m`}
                        </span>
                        <span className="cmc-cell-sub">{formatLatencyMs(r.venue.p50_ms)} p50</span>
                      </div>
                    </td>
                    <td>
                      <span className="cmc-cell-primary">
                        {r.venue.billing_mode === 'subscription' && r.venue.unit_ship_cost_usd == null
                          ? 'Sub seat'
                          : formatUsdPrice(r.venue.unit_ship_cost_usd, r.venue.billing_mode)}
                      </span>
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
