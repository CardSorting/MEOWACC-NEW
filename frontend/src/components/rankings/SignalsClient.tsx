// [LAYER: UI]
'use client';

import { startTransition, useMemo, useState } from 'react';
import Link from 'next/link';
import { Icon } from '@/components/Icon';
import {
  useMarketData,
  useMarketSignals,
  type MarketSignalRecord,
} from '@/rankings/useMarketData';
import { MarketOmnibox } from './MarketOmnibox';
import { MarketSubNav } from './MarketSubNav';

type SignalFilter =
  | 'ALL'
  | 'ARBITRAGE_SPREAD'
  | 'CAP_INVERSION'
  | 'CACHE_CHAMPION'
  | 'SPEED_BREAKOUT'
  | 'SPEND_TRAP_RISK';

export function SignalsClient() {
  const { data, hasLiveData } = useMarketData('all');
  const liveSignals = useMarketSignals();
  const [filter, setFilter] = useState<SignalFilter>('ALL');

  // Client-side deterministic fallback when static shard is loaded offline
  const signals = useMemo<MarketSignalRecord[]>(() => {
    if (liveSignals && liveSignals.length > 0) return liveSignals;
    const out: MarketSignalRecord[] = [];
    for (const a of data.assets) {
      if (a.arbitrage.venue_count >= 2) {
        out.push({
          id: `arb:${a.slug}`,
          kind: 'ARBITRAGE_SPREAD',
          severity: 'positive',
          title: `${a.display_name} multi-venue arbitrage active`,
          detail: `Observed across ${a.arbitrage.venue_count} provider exchanges. Fastest venue: ${a.arbitrage.fastest_provider ?? a.primary_provider_display_name}.`,
          model_slug: a.slug,
          ticker: a.ticker,
          provider_id: a.primary_provider,
          metric_label: `${a.arbitrage.venue_count} venues`,
        });
      }
      if (a.cap_inversion_delta !== 0) {
        out.push({
          id: `inv:${a.slug}`,
          kind: 'CAP_INVERSION',
          severity: a.cap_inversion_delta > 0 ? 'positive' : 'warning',
          title: `${a.display_name} shifts ${a.cap_inversion_delta > 0 ? '+' : ''}${a.cap_inversion_delta} ranks under Verified Cap`,
          detail: `Ranked #${a.rank_verified_cap} by Verified Cap vs #${a.rank_raw_cap} by Raw Volume (${(a.verified_ship_rate * 100).toFixed(1)}% ship).`,
          model_slug: a.slug,
          ticker: a.ticker,
          provider_id: a.primary_provider,
          metric_label: `${a.cap_inversion_delta > 0 ? '+' : ''}${a.cap_inversion_delta} rank`,
        });
      }
      if (a.kv_cache_hit_rate >= 0.5) {
        out.push({
          id: `cache:${a.slug}`,
          kind: 'CACHE_CHAMPION',
          severity: 'positive',
          title: `${a.display_name} sustaining high KV-cache prefix reuse`,
          detail: `${Math.round(a.kv_cache_hit_rate * 100)}% of prompt tokens served from warm provider prefix cache.`,
          model_slug: a.slug,
          ticker: a.ticker,
          provider_id: a.primary_provider,
          metric_label: `${Math.round(a.kv_cache_hit_rate * 100)}% cache`,
        });
      }
      if (a.verified_ship_rate < 0.55) {
        out.push({
          id: `risk:${a.slug}`,
          kind: 'SPEND_TRAP_RISK',
          severity: 'warning',
          title: `${a.display_name} flagged for elevated failure waste risk`,
          detail: `Verified ship rate is ${(a.verified_ship_rate * 100).toFixed(1)}% across ${a.turns} turns.`,
          model_slug: a.slug,
          ticker: a.ticker,
          provider_id: a.primary_provider,
          metric_label: `${(a.verified_ship_rate * 100).toFixed(1)}% ship`,
        });
      }
    }
    return out;
  }, [liveSignals, data.assets]);

  const filtered = useMemo(
    () => (filter === 'ALL' ? signals : signals.filter((s) => s.kind === filter)),
    [signals, filter],
  );

  return (
    <main id="main" className="cmc-page">
      <div className="cmc-ribbon" role="region" aria-label="Quantitative signals ribbon">
        <div className="cmc-ribbon__inner">
          <div className="cmc-ribbon__metrics">
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Active Signals:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--accent">{signals.length}</span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Sentiment:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--up">
                {data.global.sentiment.score}/100 · {data.global.sentiment.label}
              </span>
            </span>
            {data.global.season_index && (
              <span className="cmc-ribbon__stat">
                <span className="cmc-ribbon__k">Season:</span>
                <span className="cmc-ribbon__v">
                  {data.global.season_index.score}/100 · {data.global.season_index.label}
                </span>
              </span>
            )}
          </div>
          <div className="cmc-ribbon__right">
            <MarketOmnibox assets={data.assets} exchanges={data.exchanges} />
            <span className="cmc-live-pill">
              <span
                className={`cmc-live-dot ${hasLiveData ? '' : 'cmc-live-dot--shard'}`}
                aria-hidden="true"
              />
              SSE Live · Rev #{data.schedule.revision}
            </span>
          </div>
        </div>
      </div>

      <MarketSubNav
        active="signals"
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
              <h1 className="cmc-head__title">Quantitative Market Signals &amp; Risk Audits</h1>
              <p className="cmc-head__lede">
                Real-time execution signals computed from <code>HEAV3NS-MICRO</code> telemetry—surfacing
                cross-provider arbitrage spreads, Verified-vs-Raw Cap inversions, KV-cache breakouts,
                and spend-trap risk warnings.
              </p>
            </div>
            <div className="cmc-head__controls">
              <Link href="/screener" className="cmc-action-btn">
                Pair Screener
              </Link>
              <Link href="/heatmap" className="cmc-action-btn cmc-action-btn--pink">
                Market Heatmap <Icon name="arrow-right" />
              </Link>
            </div>
          </div>
        </header>

        <div className="cmc-toolbar" style={{ marginBottom: 16 }}>
          <div className="cmc-cat-pills" role="tablist" aria-label="Signal category filter">
            {(
              [
                ['ALL', `All Signals (${signals.length})`],
                ['ARBITRAGE_SPREAD', 'Arbitrage'],
                ['CAP_INVERSION', 'Cap Inversions'],
                ['CACHE_CHAMPION', 'KV-Cache'],
                ['SPEED_BREAKOUT', 'Speed'],
                ['SPEND_TRAP_RISK', 'Risk Audit'],
              ] as const
            ).map(([id, label]) => (
              <button
                key={id}
                type="button"
                role="tab"
                aria-selected={filter === id}
                className={`cmc-pill ${filter === id ? 'is-active' : ''}`}
                onClick={() => startTransition(() => setFilter(id))}
              >
                {label}
              </button>
            ))}
          </div>
        </div>

        <div className="cmc-charts-grid">
          {filtered.map((sig) => (
            <article key={sig.id} className="cmc-plate">
              <div className="cmc-plate__head">
                <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                  <span className="cmc-tag">{sig.kind.replace(/_/g, ' ')}</span>
                  <span className="cmc-asset__ticker">{sig.ticker}</span>
                </div>
                <span
                  className={`cmc-plate__badge ${
                    sig.severity === 'positive'
                      ? 'cmc-plate__badge--up'
                      : sig.severity === 'warning'
                        ? 'cmc-plate__badge--down'
                        : 'cmc-plate__badge--neutral'
                  }`}
                >
                  {sig.metric_label}
                </span>
              </div>
              <h2 className="cmc-plate__title" style={{ fontSize: '0.98rem', color: '#ffffff' }}>
                {sig.title}
              </h2>
              <p className="cmc-drawer__takehome">{sig.detail}</p>
              <div className="cmc-plate__foot" style={{ marginTop: 4 }}>
                <Link
                  href={`/models/${sig.model_slug}`}
                  style={{ color: '#ff8bc3', textDecoration: 'none', fontWeight: 700 }}
                >
                  Inspect Asset →
                </Link>
                <Link
                  href={`/providers/${sig.provider_id}`}
                  style={{ color: '#a9b9ff', textDecoration: 'none', fontWeight: 700 }}
                >
                  Exchange Profile →
                </Link>
              </div>
            </article>
          ))}
        </div>
      </div>
    </main>
  );
}
