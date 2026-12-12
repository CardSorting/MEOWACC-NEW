// [LAYER: UI]
'use client';

import { useMemo, useState } from 'react';
import Link from 'next/link';
import { Icon } from '@/components/Icon';
import { useMarketData } from '@/rankings/useMarketData';
import { formatCompactTokens } from '@/rankings/tokenomics';
import { MarketOmnibox } from './MarketOmnibox';
import { MarketSubNav } from './MarketSubNav';
import { InteractiveMarketChart } from './InteractiveMarketChart';

export function MeowIndexClient() {
  const { data, hasLiveData } = useMarketData('all');
  const [copiedBadge, setCopiedBadge] = useState(false);

  const constituents = useMemo(() => {
    const top10 = data.assets.slice(0, 10);
    const totalCap = top10.reduce((s, a) => s + a.verified_token_cap, 0);
    return top10.map((a, idx) => {
      const weightFrac =
        totalCap > 0 ? a.verified_token_cap / totalCap : top10.length > 0 ? 1 / top10.length : 0;
      return {
        rank: idx + 1,
        asset: a,
        weightPct: weightFrac * 100,
        velocityContribution: a.zenith_velocity_score * weightFrac,
      };
    });
  }, [data.assets]);

  const indexValue = useMemo(
    () => constituents.reduce((s, c) => s + c.velocityContribution, 0),
    [constituents],
  );
  const totalIndexCap = useMemo(
    () => constituents.reduce((s, c) => s + c.asset.verified_token_cap, 0),
    [constituents],
  );

  const badgeMd =
    '[![MEOW-10 Index](https://meowacc.com/api/market/v1/badge/index/meow10.svg)](https://meowacc.com/meow10)';

  const copyBadge = async () => {
    try {
      await navigator.clipboard.writeText(badgeMd);
      setCopiedBadge(true);
      setTimeout(() => setCopiedBadge(false), 1800);
    } catch {
      // Ignore clipboard failure
    }
  };

  return (
    <main id="main" className="cmc-page">
      <div className="cmc-ribbon" role="region" aria-label="MEOW-10 benchmark index ribbon">
        <div className="cmc-ribbon__inner">
          <div className="cmc-ribbon__metrics">
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">MEOW10 Benchmark:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--accent">
                {indexValue.toFixed(1)} / 100
              </span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Index Cap:</span>
              <span className="cmc-ribbon__v">{formatCompactTokens(totalIndexCap)} vTOK</span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Rebalance:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--up">Every 15m UTC</span>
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
        active="index"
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
              <h1 className="cmc-head__title">MEOW-10 Verified Tokenomics Benchmark Index</h1>
              <p className="cmc-head__lede">
                Verified-Token-Cap weighted benchmark index tracking the top observed canonical AI
                models in real <code>HEAV3NS-MICRO</code> telemetry—rebalanced automatically every
                15 minutes with zero synthetic placeholders.
              </p>
            </div>
            <div className="cmc-head__controls">
              <Link href="/methodology" className="cmc-action-btn">
                Index Methodology
              </Link>
              <Link href="/widgets" className="cmc-action-btn cmc-action-btn--pink">
                Embed Index Badge <Icon name="arrow-right" />
              </Link>
            </div>
          </div>
        </header>

        <div className="cmc-charts-grid">
          <section className="cmc-plate cmc-charts-grid__full">
            <InteractiveMarketChart
              title="MEOW-10 Composite Trajectory"
              series={data.global.chart_series ?? []}
              fallbackSparkline={data.global.global_sparkline}
              defaultMetric="velocity"
              height={240}
            />
          </section>

          <section className="cmc-table-plate cmc-charts-grid__full" style={{ marginBottom: 0 }}>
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
                MEOW-10 Constituents &amp; Cap Weights ({constituents.length})
              </h2>
              <span className="cmc-plate__badge cmc-plate__badge--up">
                Composite {indexValue.toFixed(1)} / 100
              </span>
            </div>
            <div className="cmc-table-scroll">
              <table className="cmc-table" style={{ minWidth: 820 }}>
                <thead>
                  <tr>
                    <th style={{ width: 46 }}>#</th>
                    <th className="is-left">Constituent Model</th>
                    <th>Index Weight</th>
                    <th>Verified Cap</th>
                    <th>Velocity</th>
                    <th>Ship %</th>
                    <th>Index Contribution</th>
                  </tr>
                </thead>
                <tbody>
                  {constituents.map((c) => (
                    <tr key={c.asset.slug} className="cmc-row">
                      <td>
                        <span className="cmc-rank-num">{c.rank}</span>
                      </td>
                      <td className="is-left">
                        <div className="cmc-asset" style={{ minWidth: 210 }}>
                          <span
                            className="cmc-monogram"
                            style={{ background: c.asset.primary_provider_color }}
                          >
                            {c.asset.primary_provider_monogram}
                          </span>
                          <div className="cmc-asset__meta">
                            <div className="cmc-asset__top">
                              <Link
                                href={`/models/${c.asset.slug}`}
                                className="cmc-asset__name cmc-asset__name-link"
                              >
                                {c.asset.display_name}
                              </Link>
                              <span className="cmc-asset__ticker">{c.asset.ticker}</span>
                            </div>
                          </div>
                        </div>
                      </td>
                      <td>
                        <div style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
                          <div className="cmc-supply-track" style={{ width: 88 }}>
                            <div
                              style={{
                                width: `${Math.min(100, c.weightPct)}%`,
                                background: '#ff2d8d',
                              }}
                            />
                          </div>
                          <span className="cmc-cell-primary">{c.weightPct.toFixed(1)}%</span>
                        </div>
                      </td>
                      <td>
                        <span className="cmc-cell-primary">
                          {formatCompactTokens(c.asset.verified_token_cap)} vTOK
                        </span>
                      </td>
                      <td>
                        <span className="cmc-cell-primary">
                          {c.asset.zenith_velocity_score.toFixed(1)}
                        </span>
                      </td>
                      <td>
                        <span className="cmc-ship-badge cmc-ship-badge--high">
                          {(c.asset.verified_ship_rate * 100).toFixed(1)}%
                        </span>
                      </td>
                      <td>
                        <span className="cmc-cell-primary">
                          +{c.velocityContribution.toFixed(2)} pts
                        </span>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </section>

          <section className="cmc-plate cmc-charts-grid__full">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">Live MEOW-10 Embeddable Shield</h2>
              <button
                type="button"
                className="cmc-cols-popover__reset"
                onClick={() => void copyBadge()}
              >
                {copiedBadge ? 'Copied Markdown' : 'Copy Markdown'}
              </button>
            </div>
            <div style={{ display: 'flex', alignItems: 'center', gap: 14, flexWrap: 'wrap' }}>
              {/* eslint-disable-next-line @next/next/no-img-element */}
              <img
                src="/api/market/v1/badge/index/meow10.svg"
                alt="MEOW-10 Verified Tokenomics Index live badge"
                style={{ height: 26, width: 'auto' }}
              />
            </div>
            <pre className="cmc-code-block">{badgeMd}</pre>
          </section>
        </div>
      </div>
    </main>
  );
}
