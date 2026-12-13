// [LAYER: UI]
'use client';

import { useMemo } from 'react';
import Link from 'next/link';
import { Icon } from '@/components/Icon';
import { useMarketData } from '@/rankings/useMarketData';
import { useCreditWatchData } from '@/creditwatch/useCreditWatchData';
import {
  CREDIT_SPECTRUM_RUNGS,
  buildCompactStandingSummary,
  gradeCharacterForRating,
} from '@/creditwatch/pedagogy';
import { CreditRatingBadge } from '@/components/creditwatch/CreditWatchBadges';
import { rankingProviderFactory } from '@/rankings/factory';
import { canonicalModelSlugClient } from '@/rankings/marketTypes';
import {
  formatCompactTokens,
  formatLatencyMs,
  formatUsdPrice,
} from '@/rankings/tokenomics';
import { InteractiveMarketChart } from './InteractiveMarketChart';
import { MarketOmnibox } from './MarketOmnibox';
import { MarketSubNav } from './MarketSubNav';
import { HarnessAttributionStrip } from './HarnessAttributionStrip';
import { MiniSparkline } from './TokenomicsPrimitives';

export function ProviderDetailClient({ providerId }: { providerId: string }) {
  const { data, hasLiveData } = useMarketData('all');
  const { overview: creditOverview } = useCreditWatchData();
  const guide = useMemo(() => rankingProviderFactory.getGuide(providerId), [providerId]);
  const exchange = useMemo(
    () =>
      data.exchanges.find((e) => e.id.toLowerCase() === guide.id.toLowerCase()) ?? null,
    [data.exchanges, guide.id],
  );
  const creditEntry = useMemo(
    () =>
      creditOverview.registry.find(
        (r) => r.provider_id.toLowerCase() === guide.id.toLowerCase(),
      ) ?? null,
    [creditOverview.registry, guide.id],
  );
  const standing = useMemo(
    () => buildCompactStandingSummary(creditEntry, guide.displayName),
    [creditEntry, guide.displayName],
  );
  const chibiGrade = gradeCharacterForRating(standing.rating);

  const observed = exchange?.observed_live ?? false;
  const listed = exchange?.listed_models ?? [];

  return (
    <main id="main" className="cmc-page">
      <div className="cmc-ribbon" role="region" aria-label="Provider exchange ribbon">
        <div className="cmc-ribbon__inner">
          <div className="cmc-ribbon__metrics">
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Exchange:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--accent">{guide.displayName}</span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Status:</span>
              <span className={`cmc-ribbon__v ${observed ? 'cmc-ribbon__v--up' : ''}`}>
                {observed ? `PoT · GLXB Verified (#${exchange?.rank_exchange})` : 'Tracked Catalog'}
              </span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Models:</span>
              <span className="cmc-ribbon__v">
                {listed.length} live / {guide.models.length} catalog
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
        active="providers"
        counts={{
          models: data.assets.length,
          exchanges: data.exchanges.length,
          categories: data.categories?.length ?? 0,
        }}
      />
      <div className="cmc-wrap">
        <nav className="cmc-breadcrumb" aria-label="Breadcrumb">
          <Link href="/">Rankings</Link>
          <span>/</span>
          <Link href="/providers">Provider Exchanges</Link>
          <span>/</span>
          <span>{guide.displayName}</span>
        </nav>

        <div className="cmc-detail-grid">
          {/* Left Rail: Exchange Identity & Stats */}
          <aside className="cmc-detail-col">
            <section className="cmc-plate">
              <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
                <span
                  className="cmc-monogram"
                  style={{
                    background: guide.accent.colorHex,
                    width: 44,
                    height: 44,
                    fontSize: '0.92rem',
                  }}
                >
                  {guide.monogram}
                </span>
                <div>
                  <h1
                    style={{
                      margin: 0,
                      fontFamily: 'var(--font-studio-display, Fredoka, sans-serif)',
                      fontSize: '1.4rem',
                      color: '#ffffff',
                    }}
                  >
                    {guide.displayName}
                  </h1>
                  <div style={{ display: 'flex', gap: 6, marginTop: 4, flexWrap: 'wrap' }}>
                    <span className={`cmc-tag ${observed ? 'cmc-tag--local' : ''}`}>
                      {observed ? `Observed Live · #${exchange?.rank_exchange}` : 'Tracked Catalog'}
                    </span>
                    <span className="cmc-tag">{guide.billingHint}</span>
                  </div>
                </div>
              </div>

              <p className="cmc-drawer__takehome">{guide.bestFor}</p>

              <div className="cmc-drawer__kv-grid">
                <div className="cmc-drawer__kv">
                  <span>Exchange Score</span>
                  <strong>{observed ? `${exchange!.exchange_score.toFixed(1)} / 100` : 'Awaiting'}</strong>
                </div>
                <div className="cmc-drawer__kv">
                  <span>Verified Cap</span>
                  <strong>
                    {observed ? `${formatCompactTokens(exchange!.verified_token_cap)} vTOK` : '—'}
                  </strong>
                </div>
                <div className="cmc-drawer__kv">
                  <span>Verified Ship %</span>
                  <strong>
                    {observed ? `${(exchange!.verified_ship_rate * 100).toFixed(1)}%` : '—'}
                  </strong>
                </div>
                <div className="cmc-drawer__kv">
                  <span>Avg KV-Cache</span>
                  <strong>
                    {observed ? `${Math.round(exchange!.avg_kv_cache_hit_rate * 100)}%` : '—'}
                  </strong>
                </div>
                <div className="cmc-drawer__kv">
                  <span>Median Latency</span>
                  <strong>{observed ? formatLatencyMs(exchange!.median_p50_ms) : '—'}</strong>
                </div>
                <div className="cmc-drawer__kv">
                  <span>Wire Protocol</span>
                  <strong>{guide.wireProtocol}</strong>
                </div>
              </div>

              <div className="cmc-drawer__links" style={{ marginTop: 6 }}>
                <a
                  href={guide.docsUrl}
                  target="_blank"
                  rel="noopener noreferrer"
                  className="cmc-drawer__link"
                >
                  <span>Provider Docs</span>
                  <Icon name="arrow-up-right" />
                </a>
                <Link href={`/compare?mode=providers&a=${guide.id}`} className="cmc-drawer__link">
                  <span>Compare Exchange</span>
                  <Icon name="arrow-right" />
                </Link>
              </div>
            </section>

            <section className="cmc-plate cw-standing-card" aria-label="MEOW/ACC CreditWatch Standing">
              <div className="cw-standing-card__top">
                <div className={`cw-standing-card__chibi cw-chibi-portrait--${chibiGrade.tone}`}>
                  <img
                    src={chibiGrade.src}
                    alt={chibiGrade.alt}
                    width={84}
                    height={84}
                    className="cw-standing-card__img"
                  />
                </div>
                <div className="cw-standing-card__head">
                  <div className="cw-standing-card__title-row">
                    <h2 className="cmc-plate__title" style={{ margin: 0 }}>
                      CreditWatch Grade
                    </h2>
                    <CreditRatingBadge rating={standing.rating} />
                  </div>
                  <div className="cw-standing-card__pills">
                    <span className={`cw-ped-verdict cw-ped-verdict--${standing.verdictTone}`}>
                      {standing.verdictBadge}
                    </span>
                    <span className="cw-standing-card__trend">{standing.trendLabel}</span>
                  </div>
                  <div className="cw-standing-card__runs">{standing.runsCaption}</div>
                </div>
              </div>

              {/* Mini visual AAA -> D credit spectrum bar */}
              <div
                className="cw-mini-spectrum"
                aria-label={`Credit scale position: ${standing.rating}`}
              >
                {CREDIT_SPECTRUM_RUNGS.map((rung) => {
                  const active = standing.rating === rung.code;
                  return (
                    <span
                      key={rung.code}
                      className={`cw-mini-spectrum__rung cw-mini-spectrum__rung--${rung.zone} ${active ? 'is-current' : ''}`}
                      title={`${rung.code}: ${rung.shortLabel}`}
                    >
                      {rung.code}
                    </span>
                  );
                })}
              </div>

              <p className="cw-standing-card__summary">{standing.plainSummary}</p>

              {standing.checks.length > 0 && standing.rating !== 'NR' && (
                <div className="cw-standing-card__checks" aria-label="Six reliability checks">
                  {standing.checks.map((chk) => (
                    <div key={chk.pillar} className="cw-standing-check">
                      <span className="cw-standing-check__name">{chk.shortLabel}</span>
                      <span className={`cw-dim-grade cw-dim-grade--${chk.tone}`}>
                        {chk.plainGrade}
                      </span>
                    </div>
                  ))}
                </div>
              )}

              <div className="cmc-drawer__links" style={{ marginTop: 10 }}>
                <Link
                  href={`/creditwatch?tab=opinions&provider=${encodeURIComponent(guide.id)}`}
                  className="cmc-drawer__link"
                >
                  <span>See Full Rating Breakdown</span>
                  <Icon name="arrow-right" />
                </Link>
              </div>
            </section>

            <section className="cmc-plate">
              <h2 className="cmc-plate__title">Contribute Telemetry for {guide.displayName}</h2>
              <p className="cmc-drawer__takehome">
                Run coding turns through <code>{guide.id}</code> in <code>HEAV3NS-CODE</code> or{' '}
                <code>HEAV3NS-MICRO</code> to publish zero-PII verified ship rates, latency
                percentiles, and KV-cache metrics to this exchange profile.
              </p>
              <div className="cmc-drawer__links" style={{ marginTop: 4 }}>
                <Link href="/methodology" className="cmc-drawer__link">
                  <span>Proof of Telemetry</span>
                  <Icon name="arrow-right" />
                </Link>
              </div>
            </section>
          </aside>

          {/* Right Main Stage: Exchange Trajectory Chart + Listed Models + Catalog */}
          <div className="cmc-detail-col">
            {observed && exchange && (
              <section className="cmc-plate">
                <InteractiveMarketChart
                  title={`${guide.displayName} Exchange Velocity & Cap Trajectory`}
                  series={exchange.chart_series ?? []}
                  fallbackSparkline={exchange.sparkline_7d}
                  defaultMetric="velocity"
                  height={210}
                />
              </section>
            )}

            <section className="cmc-table-plate" style={{ marginBottom: 0 }}>
              <div
                style={{
                  padding: '14px 16px',
                  borderBottom: '1px solid rgba(169, 185, 255, 0.14)',
                  display: 'flex',
                  justifyContent: 'space-between',
                  alignItems: 'center',
                  gap: 10,
                }}
              >
                <h2 className="cmc-plate__title" style={{ fontSize: '0.95rem' }}>
                  Observed Models on {guide.displayName} ({listed.length})
                </h2>
                <span className="cmc-cell-sub">
                  {observed ? `${exchange!.turns.toLocaleString()} real turns` : 'Awaiting first verified turns'}
                </span>
              </div>

              {listed.length === 0 ? (
                <div className="cmc-empty">
                  <h3>No live turns recorded for {guide.displayName} yet</h3>
                  <p>
                    {guide.displayName} is registered in the 65-provider Factory with{' '}
                    {guide.models.length} catalog models. As soon as verified{' '}
                    <code>HEAV3NS-MICRO</code> receipts arrive, live ship rates, costs, and
                    sparklines populate here automatically.
                  </p>
                  <Link href="/providers" className="cmc-action-btn cmc-action-btn--pink">
                    Browse Observed Exchanges
                  </Link>
                </div>
              ) : (
                <div className="cmc-table-scroll">
                  <table className="cmc-table" style={{ minWidth: 720 }}>
                    <thead>
                      <tr>
                        <th className="is-left">Model</th>
                        <th>Velocity / Cost</th>
                        <th>Ship %</th>
                        <th>Verified Cap</th>
                        <th>KV-Cache</th>
                        <th>p50</th>
                        <th>7d</th>
                      </tr>
                    </thead>
                    <tbody>
                      {listed.map((v) => (
                        <tr key={v.key} className="cmc-row">
                          <td className="is-left">
                            <Link
                              href={`/models/${v.canonical_slug}`}
                              className="cmc-asset__name cmc-asset__name-link"
                            >
                              {v.display_name}{' '}
                              <span className="cmc-asset__ticker">{v.ticker}</span>
                            </Link>
                          </td>
                          <td>
                            <div className="cmc-cell-stack">
                              <span className="cmc-cell-primary">
                                {v.zenith_velocity_score.toFixed(1)}
                              </span>
                              <span className="cmc-cell-sub">
                                {v.billing_mode === 'subscription' && v.unit_ship_cost_usd == null
                                  ? 'Sub seat'
                                  : formatUsdPrice(v.unit_ship_cost_usd, v.billing_mode)}
                              </span>
                            </div>
                          </td>
                          <td>
                            <span className="cmc-cell-primary">
                              {(v.verified_ship_rate * 100).toFixed(1)}%
                            </span>
                          </td>
                          <td>
                            <span className="cmc-cell-primary">
                              {formatCompactTokens(v.verified_token_cap)}
                            </span>
                          </td>
                          <td>
                            <span className="cmc-cell-primary">
                              {Math.round(v.kv_cache_hit_rate * 100)}%
                            </span>
                          </td>
                          <td>
                            <span className="cmc-cell-primary">{formatLatencyMs(v.p50_ms)}</span>
                          </td>
                          <td>
                            <MiniSparkline
                              values={v.sparkline_7d}
                              tone={
                                v.sparkline_tone === 'up' || v.sparkline_tone === 'down'
                                  ? v.sparkline_tone
                                  : 'flat'
                              }
                              width={88}
                              height={26}
                              label={`${v.display_name} trajectory`}
                            />
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </section>

            {/* Reverse Harness Attribution: Which coding harnesses route through this provider */}
            <HarnessAttributionStrip
              mode="provider"
              targetId={guide.id}
              targetLabel={guide.displayName}
              harnesses={data.harnesses ?? []}
            />

            <section className="cmc-plate">
              <div className="cmc-plate__head">
                <h2 className="cmc-plate__title">
                  Factory Catalog Models ({guide.models.length})
                </h2>
                <span className="cmc-plate__badge cmc-plate__badge--neutral">
                  Canonical Registry
                </span>
              </div>
              <div className="cmc-catalog-chips">
                {guide.models.map((m) => (
                  <Link
                    key={m.id}
                    href={`/models/${canonicalModelSlugClient(m.id)}`}
                    className="cmc-catalog-chip"
                  >
                    <span>{m.label}</span>
                    <span style={{ opacity: 0.65 }}>{Math.round(m.contextWindowTokens / 1000)}K</span>
                  </Link>
                ))}
              </div>
            </section>
          </div>
        </div>
      </div>
    </main>
  );
}
