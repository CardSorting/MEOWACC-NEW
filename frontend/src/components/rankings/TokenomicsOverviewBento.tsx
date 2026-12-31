// [LAYER: UI]
'use client';

import { useRef, useState } from 'react';
import Link from 'next/link';
import { Icon } from '../Icon';
import type { MarketSnapshotResponse } from '../../rankings/marketTypes';
import {
  formatCompactTokens,
  formatLatencyMs,
  formatUsdPrice,
} from '../../rankings/tokenomics';
import {
  MiniSparkline,
  SentimentArcGauge,
  TrendTriangle,
} from './TokenomicsPrimitives';
import type { MoversTab, UnifiedMarketRow } from './tokenomicsMarketModel';

interface TokenomicsOverviewBentoProps {
  pulse: MarketSnapshotResponse['global'];
  initialLoading: boolean;
  moversTab: MoversTab;
  moversList: UnifiedMarketRow[];
  onMoversTabChange: (tab: MoversTab) => void;
}

export function TokenomicsOverviewBento({
  pulse,
  initialLoading,
  moversTab,
  moversList,
  onMoversTabChange,
}: TokenomicsOverviewBentoProps) {
  const [activeBentoIdx, setActiveBentoIdx] = useState(0);
  const bentoRef = useRef<HTMLElement | null>(null);

  const scrollToBentoPlate = (idx: number) => {
    const el = bentoRef.current;
    if (!el) return;
    const plate = el.children[idx] as HTMLElement | undefined;
    if (plate) {
      el.scrollTo({ left: plate.offsetLeft, behavior: 'smooth' });
    }
    setActiveBentoIdx(idx);
  };

  const sentimentForGauge = {
    score: pulse.sentiment.score,
    label:
      (pulse.sentiment.label as
        | 'Peak Velocity'
        | 'High Efficiency'
        | 'Balanced'
        | 'Cache Friction'
        | 'Token Thrashing') || 'Balanced',
    tone: (pulse.sentiment.tone as 'emerald' | 'lime' | 'amber' | 'coral' | 'crimson') || 'amber',
    shipComponent: pulse.sentiment.ship_component,
    cacheComponent: pulse.sentiment.cache_component,
    speedComponent: pulse.sentiment.speed_component,
    hygieneComponent: pulse.sentiment.hygiene_component,
  };

  return (
    <>
      <section
        ref={bentoRef}
        className="cmc-bento"
        aria-label="Tokenomics market overview"
        onScroll={() => {
          const el = bentoRef.current;
          if (!el || el.scrollWidth <= el.clientWidth) return;
          const plateW = (el.children[0] as HTMLElement | undefined)?.offsetWidth ?? el.clientWidth;
          const idx = Math.max(0, Math.min(3, Math.round(el.scrollLeft / Math.max(1, plateW + 10))));
          setActiveBentoIdx(idx);
        }}
      >
        {/* Plate 1: Verified Token Cap + Trajectory Sparkline */}
        <article className="cmc-plate">
          <div className="cmc-plate__head">
            <h2 className="cmc-plate__title">Verified Token Cap</h2>
            <span
              className={`cmc-plate__badge ${
                pulse.global_sparkline_delta > 0.4
                  ? 'cmc-plate__badge--up'
                  : pulse.global_sparkline_delta < -0.4
                    ? 'cmc-plate__badge--down'
                    : 'cmc-plate__badge--neutral'
              }`}
            >
              <TrendTriangle
                dir={
                  pulse.global_sparkline_delta > 0.4
                    ? 'up'
                    : pulse.global_sparkline_delta < -0.4
                      ? 'down'
                      : 'flat'
                }
              />
              Vel {pulse.global_sparkline_delta >= 0 ? '+' : ''}
              {pulse.global_sparkline_delta.toFixed(1)} pts
            </span>
          </div>

          <div className="cmc-plate__big">
            {initialLoading ? (
              <span className="cmc-skel cmc-skel--big" aria-label="Loading Verified Token Cap" />
            ) : (
              <>
                {formatCompactTokens(pulse.total_verified_token_cap)}
                <span className="cmc-plate__unit">vTOK</span>
              </>
            )}
          </div>

          <div className="cmc-plate__spark">
            <MiniSparkline
              values={pulse.global_sparkline}
              tone={
                pulse.global_sparkline_delta > 0.4
                  ? 'up'
                  : pulse.global_sparkline_delta < -0.4
                    ? 'down'
                    : 'up'
              }
              width={260}
              height={44}
              showArea
              label="Verified Token Cap trajectory"
            />
          </div>

          <div className="cmc-plate__foot">
            <span
              title={
                pulse.estimated_waste_usd > 0
                  ? `Exact observed non-shipped metered spend: ${formatUsdPrice(pulse.estimated_waste_usd, 'metered')}`
                  : 'Zero observed non-shipped metered spend'
              }
            >
              Metered <strong>${pulse.total_metered_usd.toFixed(2)}</strong>
              {pulse.estimated_waste_usd > 0 && (
                <> · {formatUsdPrice(pulse.estimated_waste_usd, 'metered')} waste</>
              )}
            </span>
            <span>
              Diff <strong>{pulse.total_verified_lines.toLocaleString()} ln</strong>
            </span>
          </div>
        </article>

        {/* Plate 2: Velocity Sentiment Index */}
        <article className="cmc-plate">
          <div className="cmc-plate__head">
            <h2 className="cmc-plate__title">Velocity Sentiment</h2>
            <span className="cmc-plate__badge cmc-plate__badge--neutral">0–100 Index</span>
          </div>

          <SentimentArcGauge sentiment={sentimentForGauge} />

          <div className="cmc-gauge-pills">
            <div className="cmc-gauge-pill">
              <span>Ship</span>
              <strong>{pulse.sentiment.ship_component}/45</strong>
            </div>
            <div className="cmc-gauge-pill">
              <span>Cache</span>
              <strong>{pulse.sentiment.cache_component}/25</strong>
            </div>
            <div className="cmc-gauge-pill">
              <span>Speed</span>
              <strong>{pulse.sentiment.speed_component}/15</strong>
            </div>
            <div className="cmc-gauge-pill">
              <span>Hygiene</span>
              <strong>{pulse.sentiment.hygiene_component}/15</strong>
            </div>
          </div>
        </article>

        {/* Plate 3: Dominance & Billing */}
        <article className="cmc-plate">
          <div className="cmc-plate__head">
            <h2 className="cmc-plate__title">Provider Dominance</h2>
            <Link
              href="/providers"
              className="cmc-plate__badge cmc-plate__badge--neutral cmc-plate__badge-link"
            >
              {pulse.observed_providers} / {pulse.factory_providers_count} live
            </Link>
          </div>

          <div>
            <div
              className="cmc-dom-bar"
              role="img"
              aria-label={`Deployment split: Cloud ${Math.round(pulse.cloud_ship_share_pct)}%, Subscription ${Math.round(pulse.subscription_ship_share_pct)}%, Local $0 ${Math.round(pulse.local_ship_share_pct)}%`}
            >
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
            <div className="cmc-dom-legend" style={{ marginTop: 7 }}>
              <span>
                <i className="cmc-dot" style={{ background: '#3b63f6' }} />
                Cloud {Math.round(pulse.cloud_ship_share_pct)}%
              </span>
              <span>
                <i className="cmc-dot" style={{ background: '#ff4fa3' }} />
                Sub {Math.round(pulse.subscription_ship_share_pct)}%
              </span>
              <span>
                <i className="cmc-dot" style={{ background: '#30d158' }} />
                Local {Math.round(pulse.local_ship_share_pct)}%
              </span>
            </div>
          </div>

          <div className="cmc-dom-providers">
            {pulse.top_dominance.slice(0, 3).map((d) => (
              <Link
                key={d.provider}
                href={`/providers/${d.provider}`}
                className="cmc-dom-prov cmc-dom-prov--link"
              >
                <span className="cmc-dom-prov__name">
                  <i className="cmc-dot" style={{ background: d.color_hex }} />
                  {d.display_name}
                </span>
                <span className="cmc-dom-prov__val">{d.verified_share_pct.toFixed(1)}%</span>
              </Link>
            ))}
          </div>
        </article>

        {/* Plate 4: Trending / Fastest / Cap Inversions */}
        <article className="cmc-plate">
          <div className="cmc-plate__head">
            <h2 className="cmc-plate__title">Market Movers</h2>
            <div className="cmc-mini-tabs" role="tablist" aria-label="Mover lens">
              {(
                [
                  { id: 'trending', label: 'Top' },
                  { id: 'fastest', label: 'Fast' },
                  { id: 'inversions', label: 'Flip' },
                ] as const
              ).map((t) => (
                <button
                  key={t.id}
                  type="button"
                  role="tab"
                  aria-selected={moversTab === t.id}
                  className={moversTab === t.id ? 'is-active' : ''}
                  onClick={() => onMoversTabChange(t.id)}
                >
                  {t.label}
                </button>
              ))}
            </div>
          </div>

          <div className="cmc-mover-list">
            {moversList.map((row, idx) => {
              let metricText = `${row.zenithScore.toFixed(1)} vel`;
              let metricTone = 'cmc-mover-metric--accent';
              if (moversTab === 'fastest') {
                metricText = formatLatencyMs(row.p50Ms);
                metricTone = 'cmc-mover-metric--up';
              } else if (moversTab === 'inversions') {
                metricText =
                  row.capInversionDelta > 0
                    ? `+${row.capInversionDelta} rank`
                    : row.capInversionDelta < 0
                      ? `${row.capInversionDelta} rank`
                      : '0 rank';
                metricTone =
                  row.capInversionDelta > 0
                    ? 'cmc-mover-metric--up'
                    : row.capInversionDelta < 0
                      ? 'cmc-mover-metric--down'
                      : 'cmc-mover-metric--accent';
              } else if (row.momentumDelta !== 0) {
                metricText = `${row.momentumDelta > 0 ? '+' : ''}${row.momentumDelta.toFixed(1)}`;
                metricTone =
                  row.momentumDelta > 0 ? 'cmc-mover-metric--up' : 'cmc-mover-metric--down';
              }

              return (
                <Link key={row.rowKey} href={`/models/${row.slug}`} className="cmc-mover-row">
                  <span className="cmc-mover-row__left">
                    <span className="cmc-mover-rank">{idx + 1}</span>
                    <span
                      className="cmc-monogram cmc-monogram--sm"
                      style={{ background: row.providerColor }}
                    >
                      {row.providerMonogram}
                    </span>
                    <span className="cmc-mover-name">{row.displayName}</span>
                  </span>
                  <span className={`cmc-mover-metric ${metricTone}`}>{metricText}</span>
                </Link>
              );
            })}
          </div>
        </article>
      </section>

      {/* Mobile Bento Carousel Indicator / Quick Switcher */}
      <div className="cmc-bento-nav" role="tablist" aria-label="Overview cards">
        {(['Verified Cap', 'Sentiment', 'Dominance', 'Movers'] as const).map((label, idx) => (
          <button
            key={label}
            type="button"
            role="tab"
            aria-selected={activeBentoIdx === idx}
            className={`cmc-bento-nav__btn ${activeBentoIdx === idx ? 'is-active' : ''}`}
            onClick={() => scrollToBentoPlate(idx)}
          >
            {label}
          </button>
        ))}
      </div>
    </>
  );
}

export function TokenomicsFormulaBridge() {
  return (
    <section className="cmc-bridge" aria-labelledby="cmc-formula-heading">
      <div className="cmc-bridge__box">
        <div className="cmc-bridge__head">
          <div>
            <h2 id="cmc-formula-heading">
              The Observability Hub for AI Model Tokenomics &amp; Providers
            </h2>
            <p>
              Every column translates real <code>HEAV3NS-MICRO</code> turn physics into market-cap
              discipline—paired with a 65-Provider Directory, cross-provider arbitrage tracking, and
              real-time tokenomics charts.
            </p>
          </div>
          <div className="cmc-bridge__actions">
            <Link href="/providers" className="cmc-action-btn">
              Explore 65 Providers
            </Link>
            <Link href="/methodology" className="cmc-action-btn cmc-action-btn--pink">
              Methodology &amp; Glossary <Icon name="arrow-right" />
            </Link>
          </div>
        </div>

        <div className="cmc-formula-grid">
          <div className="cmc-formula">
            <h3>Verified Token Cap</h3>
            <code>Vol × Ship% × (0.5 + 0.5·Vel)</code>
            <p>
              Replaces naive raw-token market cap. Unshipped retry loops collapse toward zero cap;
              verified diffs compound rank.
            </p>
          </div>
          <div className="cmc-formula">
            <h3>Cross-Provider Markets</h3>
            <code>Model @ Provider Spread</code>
            <p>
              Compares the same canonical model across Direct Labs, Codex Seats, Routers, and Local
              $0 runtimes by cost, speed, and cache reuse.
            </p>
          </div>
          <div className="cmc-formula">
            <h3>KV-Cache Supply Reuse</h3>
            <code>Cached / Total Supply</code>
            <p>
              Models prompt-cache hits like circulating vs. newly minted supply—showing whether a
              venue recycles context or burns fresh prompt tokens.
            </p>
          </div>
          <div className="cmc-formula">
            <h3>Velocity Sentiment (0–100)</h3>
            <code>Ship(45) + Cache(25) + Speed(15) + Hygiene(15)</code>
            <p>
              Tracks fleet engineering health from Token Thrashing (0) to Peak Velocity (100)
              directly from live turn receipts.
            </p>
          </div>
        </div>

        <div className="cmc-analytics-links" aria-label="Public hub and analytics surfaces">
          <span>Explore Hub:</span>
          <Link href="/providers" className="cmc-analytics-pill">
            Providers (65)
          </Link>
          <Link href="/widgets" className="cmc-analytics-pill">
            Embeddable SVG Widgets
          </Link>
          <Link href="/methodology" className="cmc-analytics-pill">
            Methodology &amp; Glossary
          </Link>
          <Link href="/harnesses" className="cmc-analytics-pill">
            Coding Harnesses
          </Link>
          <Link href="/analytics" className="cmc-analytics-pill">
            Deep Analytics (Session)
          </Link>
          <Link href="/analytics/economics" className="cmc-analytics-pill">
            Run Economics
          </Link>
          <Link href="/analytics/telemetry" className="cmc-analytics-pill">
            DAG Telemetry
          </Link>
        </div>
      </div>
    </section>
  );
}
