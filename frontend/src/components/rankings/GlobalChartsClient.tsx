// [LAYER: UI]
'use client';

import { startTransition, useState } from 'react';
import Link from 'next/link';
import { Icon } from '../Icon';
import { useMarketData } from '../../rankings/useMarketData';
import type { RankingWindow } from '../../rankings/types';
import type { VelocitySentimentGauge } from '../../rankings/tokenomics';
import { formatCompactTokens, formatLatencyMs } from '../../rankings/tokenomics';
import { MarketOmnibox } from './MarketOmnibox';
import { MarketSubNav } from './MarketSubNav';
import { InteractiveMarketChart } from './InteractiveMarketChart';
import {
  DualAxisCapVolumeChart,
  EfficiencyScatterChart,
  InteractiveDonutChart,
  StackedTokenSupplyChart,
} from './MarketChartsPrimitives';
import { SentimentArcGauge } from './TokenomicsPrimitives';

const WINDOWS: Array<{ id: RankingWindow; label: string }> = [
  { id: '24h', label: '24h' },
  { id: '7d', label: '7d' },
  { id: '30d', label: '30d' },
  { id: 'all', label: 'All' },
];

export function GlobalChartsClient() {
  const [windowKey, setWindowKey] = useState<RankingWindow>('all');
  const { data, hasLiveData } = useMarketData(windowKey);

  const g = data.global;
  const verifiedRatioPct =
    g.total_raw_token_volume > 0
      ? Math.min(100, (g.total_verified_token_cap / g.total_raw_token_volume) * 100)
      : 0;
  const unverifiedGapTokens = Math.max(0, g.total_raw_token_volume - g.total_verified_token_cap);

  return (
    <main id="main" className="cmc-page">
      <div className="cmc-ribbon" role="region" aria-label="Global charts ribbon">
        <div className="cmc-ribbon__inner">
          <div className="cmc-ribbon__metrics">
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Verified Token Cap:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--accent">
                {formatCompactTokens(g.total_verified_token_cap)} vTOK
              </span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Raw Volume:</span>
              <span className="cmc-ribbon__v">{formatCompactTokens(g.total_raw_token_volume)} tok</span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Sentiment:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--up">
                {g.sentiment.score}/100 · {g.sentiment.label}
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
        active="charts"
        counts={{
          models: data.assets.length,
          exchanges: data.exchanges.length,
          categories: data.categories?.length ?? 0,
        }}
      />

      <div className="cmc-wrap">
        <header className="cmc-head">
          <div className="cmc-head__row">
            <div>
              <h1 className="cmc-head__title">Global AI Tokenomics Charts &amp; Dominance</h1>
              <p className="cmc-head__lede">
                Macro health of the observed <code>HEAV3NS-MICRO</code> fleet: Verified Token Cap
                vs Raw Token Volume waste gap, exchange dominance, and the 4-factor Velocity
                Sentiment Index.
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
              <Link href="/compare" className="cmc-action-btn cmc-action-btn--pink">
                Compare Assets <Icon name="arrow-right" />
              </Link>
            </div>
          </div>
        </header>

        <div className="cmc-charts-grid">
          {/* 1. CoinMarketCap Total Market Cap (vTOK) + Volume Histogram Dual-Axis Chart */}
          <section className="cmc-plate cmc-charts-grid__full">
            <DualAxisCapVolumeChart
              title="Total Verified Token Cap (vTOK) vs Raw Token Volume Histogram"
              series={g.chart_series ?? []}
              height={265}
            />
          </section>

          {/* 2. Multi-Metric Fleet Trajectory */}
          <section className="cmc-plate cmc-charts-grid__full">
            <InteractiveMarketChart
              title="Global Fleet Velocity, KV-Cache & Latency Trajectory"
              series={g.chart_series ?? []}
              fallbackSparkline={g.global_sparkline}
              defaultMetric="velocity"
              height={240}
            />
          </section>

          {/* 3. Efficiency Quadrant 2D Bubble Scatter (CMC RSI / Risk-Return Matrix) */}
          <section className="cmc-plate">
            <EfficiencyScatterChart assets={data.assets} />
          </section>

          {/* 4. Token Supply Anatomy & KV-Cache Yield Stacked Flows */}
          <section className="cmc-plate">
            <StackedTokenSupplyChart assets={data.assets} />
          </section>

          {/* 5. Model Dominance Donut */}
          <section className="cmc-plate">
            <InteractiveDonutChart
              title="Canonical Model Cap Dominance"
              badge="Verified Cap Share"
              centerLabel="Models"
              slices={data.assets.map((a) => ({
                id: a.slug,
                label: a.display_name,
                value: a.verified_token_cap,
                color: a.primary_provider_color,
                href: `/models/${a.slug}`,
              }))}
              formatValue={(v) => `${formatCompactTokens(Math.round(v))} vTOK`}
            />
          </section>

          {/* 6. Provider Exchange Dominance Donut */}
          <section className="cmc-plate">
            <InteractiveDonutChart
              title="Provider Exchange Ship Dominance"
              badge="Observed Live"
              centerLabel="Exchanges"
              slices={g.top_dominance.map((d) => ({
                id: d.provider,
                label: d.display_name,
                value: d.turns,
                color: d.color_hex,
                href: `/providers/${d.provider}`,
              }))}
              formatValue={(v) => `${Math.round(v)} turns`}
            />
          </section>

          {/* Verified Token Cap vs Raw Token Volume Waste Gap */}
          <section className="cmc-plate">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">Verified Cap vs Raw Token Volume</h2>
              <span className="cmc-plate__badge cmc-plate__badge--up">
                {verifiedRatioPct.toFixed(1)}% Yield
              </span>
            </div>

            <div className="cmc-waste-bars">
              <div className="cmc-waste-bar__row">
                <div className="cmc-waste-bar__head">
                  <span>Raw Token Volume (All Prompt + Completion)</span>
                  <strong>{formatCompactTokens(g.total_raw_token_volume)} tok</strong>
                </div>
                <div className="cmc-waste-bar__track">
                  <div style={{ width: '100%', background: '#4c73ff' }} />
                </div>
              </div>

              <div className="cmc-waste-bar__row">
                <div className="cmc-waste-bar__head">
                  <span>Verified Token Cap (Ship-Weighted Effective Output)</span>
                  <strong>{formatCompactTokens(g.total_verified_token_cap)} vTOK</strong>
                </div>
                <div className="cmc-waste-bar__track">
                  <div style={{ width: `${verifiedRatioPct}%`, background: '#30d158' }} />
                </div>
              </div>

              <div className="cmc-waste-bar__row">
                <div className="cmc-waste-bar__head">
                  <span>Unverified / Friction Discount Gap</span>
                  <strong>{formatCompactTokens(unverifiedGapTokens)} tok</strong>
                </div>
                <div className="cmc-waste-bar__track">
                  <div
                    style={{
                      width: `${Math.max(0, 100 - verifiedRatioPct)}%`,
                      background: '#ff5c7c',
                    }}
                  />
                </div>
              </div>
            </div>

            <div className="cmc-drawer__kv-grid" style={{ marginTop: 10 }}>
              <div className="cmc-drawer__kv">
                <span>Observed Turns</span>
                <strong>{g.total_turns.toLocaleString()}</strong>
              </div>
              <div className="cmc-drawer__kv">
                <span>Verified Lines Shipped</span>
                <strong>{g.total_verified_lines.toLocaleString()}</strong>
              </div>
              <div className="cmc-drawer__kv">
                <span>Median Turn (p50)</span>
                <strong>{formatLatencyMs(g.median_turn_ms)}</strong>
              </div>
              <div className="cmc-drawer__kv">
                <span>Tail Latency (p95)</span>
                <strong>{formatLatencyMs(g.p95_turn_ms)}</strong>
              </div>
            </div>
          </section>

          {/* 4-Factor Velocity Sentiment Index */}
          <section className="cmc-plate">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">MEOW/ACC Velocity Sentiment Index</h2>
              <span className="cmc-plate__badge cmc-plate__badge--up">{g.sentiment.label}</span>
            </div>

            <div style={{ display: 'flex', alignItems: 'center', gap: 18, flexWrap: 'wrap' }}>
              <SentimentArcGauge
                sentiment={{
                  score: g.sentiment.score,
                  label: g.sentiment.label as VelocitySentimentGauge['label'],
                  tone: (g.sentiment.tone as VelocitySentimentGauge['tone']) || 'amber',
                  shipComponent: g.sentiment.ship_component,
                  cacheComponent: g.sentiment.cache_component,
                  speedComponent: g.sentiment.speed_component,
                  hygieneComponent: g.sentiment.hygiene_component,
                }}
              />
              <div className="cmc-pillar-list" style={{ flex: 1, minWidth: 210 }}>
                <div className="cmc-pillar-item">
                  <span>Ship Reliability</span>
                  <div className="cmc-pillar-track">
                    <div
                      className="cmc-pillar-fill cmc-pillar-fill--green"
                      style={{ width: `${(g.sentiment.ship_component / 45) * 100}%` }}
                    />
                  </div>
                  <span className="cmc-pillar-pts">{g.sentiment.ship_component}/45</span>
                </div>
                <div className="cmc-pillar-item">
                  <span>KV-Cache Reuse</span>
                  <div className="cmc-pillar-track">
                    <div
                      className="cmc-pillar-fill"
                      style={{ width: `${(g.sentiment.cache_component / 25) * 100}%` }}
                    />
                  </div>
                  <span className="cmc-pillar-pts">{g.sentiment.cache_component}/25</span>
                </div>
                <div className="cmc-pillar-item">
                  <span>Turn Speed</span>
                  <div className="cmc-pillar-track">
                    <div
                      className="cmc-pillar-fill"
                      style={{ width: `${(g.sentiment.speed_component / 15) * 100}%` }}
                    />
                  </div>
                  <span className="cmc-pillar-pts">{g.sentiment.speed_component}/15</span>
                </div>
                <div className="cmc-pillar-item">
                  <span>Low Friction</span>
                  <div className="cmc-pillar-track">
                    <div
                      className="cmc-pillar-fill cmc-pillar-fill--green"
                      style={{ width: `${(g.sentiment.hygiene_component / 15) * 100}%` }}
                    />
                  </div>
                  <span className="cmc-pillar-pts">{g.sentiment.hygiene_component}/15</span>
                </div>
              </div>
            </div>
          </section>

          {/* Provider Dominance & Billing Rail Breakdown */}
          <section className="cmc-plate cmc-charts-grid__full">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">
                Cloud vs Sovereign Local Season Index &amp; Provider Dominance
              </h2>
              <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
                {g.season_index && (
                  <span className="cmc-plate__badge cmc-plate__badge--up">
                    {g.season_index.score}/100 · {g.season_index.label}
                  </span>
                )}
                <span className="cmc-plate__badge cmc-plate__badge--neutral">
                  MEOW Index {(g.meow_composite_index ?? 0).toFixed(1)}
                </span>
                <Link
                  href="/providers"
                  style={{ color: '#ff8bc3', textDecoration: 'none', fontSize: '0.78rem', fontWeight: 700 }}
                >
                  All {g.factory_providers_count} exchanges
                </Link>
              </div>
            </div>

            {g.season_index && (
              <div className="cmc-season-meter" aria-label="Cloud vs Local Routing Season meter">
                <div className="cmc-season-meter__labels">
                  <span>0 · Frontier Cloud Season</span>
                  <strong>{g.season_index.label} ({g.season_index.score}/100)</strong>
                  <span>100 · Sovereign Local Season</span>
                </div>
                <div className="cmc-season-meter__track">
                  <div
                    className="cmc-season-meter__pin"
                    style={{ left: `${Math.min(98, Math.max(2, g.season_index.score))}%` }}
                  />
                </div>
              </div>
            )}

            <div className="cmc-dom-bar" style={{ height: 14 }} aria-label="Provider dominance distribution">
              {g.top_dominance.map((d) => (
                <div
                  key={d.provider}
                  style={{
                    width: `${Math.max(4, d.verified_share_pct)}%`,
                    background: d.color_hex,
                  }}
                  title={`${d.display_name}: ${d.verified_share_pct.toFixed(1)}% verified ship share`}
                />
              ))}
            </div>

            <div className="cmc-drawer__kv-grid" style={{ gridTemplateColumns: 'repeat(auto-fit, minmax(180px, 1fr))', marginTop: 12 }}>
              {g.top_dominance.map((d) => (
                <Link
                  key={d.provider}
                  href={`/providers/${d.provider}`}
                  className="cmc-drawer__kv"
                  style={{ textDecoration: 'none' }}
                >
                  <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                    <i
                      style={{
                        width: 8,
                        height: 8,
                        borderRadius: 99,
                        background: d.color_hex,
                        display: 'inline-block',
                      }}
                    />
                    {d.display_name}
                  </span>
                  <strong>
                    {d.verified_share_pct.toFixed(1)}% ship · {d.raw_token_share_pct.toFixed(1)}% raw
                  </strong>
                </Link>
              ))}
              <div className="cmc-drawer__kv">
                <span>Cloud Metered Share</span>
                <strong>{g.cloud_ship_share_pct.toFixed(1)}%</strong>
              </div>
              <div className="cmc-drawer__kv">
                <span>Subscription Seat Share</span>
                <strong>{g.subscription_ship_share_pct.toFixed(1)}%</strong>
              </div>
              <div className="cmc-drawer__kv">
                <span>Local $0 Sovereign Share</span>
                <strong>{g.local_ship_share_pct.toFixed(1)}%</strong>
              </div>
            </div>
          </section>
        </div>
      </div>
    </main>
  );
}
