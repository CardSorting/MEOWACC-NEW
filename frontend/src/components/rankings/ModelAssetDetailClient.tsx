// [LAYER: UI]
'use client';

import { startTransition, useEffect, useMemo, useRef, useState } from 'react';
import Link from 'next/link';
import { useRouter } from 'next/navigation';
import { useMarketData } from '../../rankings/useMarketData';
import {
  useMarketAlerts,
  type AlertRuleKind,
} from '../../rankings/useMarketAlerts';
import type { StaticCatalogModelInfo } from '../../rankings/marketCatalog';
import {
  deriveModelTicker,
  formatCompactTokens,
  formatLatencyMs,
  formatUsdPrice,
} from '../../rankings/tokenomics';
import { TokenCompositionBar } from './TokenCompositionBar';
import { InteractiveMarketChart } from './InteractiveMarketChart';
import { DualAxisCapVolumeChart } from './MarketChartsPrimitives';
import {
  ModelVerdictBanner,
  TokenomicsValuationWaterfall,
  VelocityPillarDissection,
  WorkdayAndLatencyStory,
} from './ModelTokenomicsStory';
import {
  ModelPeerRadarCard,
  ModelWhatIfSimulator,
} from './ModelInteractiveLab';
import { HarnessAttributionStrip } from './HarnessAttributionStrip';
import { MarketOmnibox } from './MarketOmnibox';
import { MarketSubNav } from './MarketSubNav';
import { TokenomicsConverter } from './TokenomicsConverter';
import { StarIcon, TrendTriangle } from './TokenomicsPrimitives';

type BadgeMetricOption = 'summary' | 'cap' | 'cache' | 'latency';
type AssetStageTab = 'overview' | 'markets' | 'historical' | 'alerts';
type ChartViewMode = 'trajectory' | 'cap_volume';

function formatShortUtcDate(tsMs: number | null | undefined): string {
  if (!tsMs || !Number.isFinite(tsMs) || tsMs <= 0) return '—';
  return new Date(tsMs).toISOString().slice(0, 10);
}

export function ModelAssetDetailClient({
  slug,
  catalogFallback,
}: {
  slug: string;
  catalogFallback: StaticCatalogModelInfo | null;
}) {
  const router = useRouter();
  const { data, hasLiveData, watchlist, toggleWatch } = useMarketData('all');
  const { evaluated, addAlert, removeAlert } = useMarketAlerts(data.assets);
  const [stageTab, setStageTab] = useState<AssetStageTab>('overview');
  const tabHydratedRef = useRef(false);
  const [chartMode, setChartMode] = useState<ChartViewMode>('trajectory');
  const [alertKind, setAlertKind] = useState<AlertRuleKind>('ship_below');
  const [alertThreshold, setAlertThreshold] = useState<number>(80);
  const [badgeMetric, setBadgeMetric] = useState<BadgeMetricOption>('summary');
  const [copiedBadge, setCopiedBadge] = useState(false);

  // Hydrate ?tab= from URL without stripping before read
  useEffect(() => {
    if (typeof window === 'undefined') return;
    const params = new URLSearchParams(window.location.search);
    const t = params.get('tab');
    if (t === 'overview' || t === 'markets' || t === 'historical' || t === 'alerts') {
      setStageTab(t);
    }
    tabHydratedRef.current = true;
  }, [slug]);

  useEffect(() => {
    if (!tabHydratedRef.current || typeof window === 'undefined') return;
    const url = new URL(window.location.href);
    if (stageTab === 'overview') {
      url.searchParams.delete('tab');
    } else {
      url.searchParams.set('tab', stageTab);
    }
    window.history.replaceState(null, '', url.toString());
  }, [stageTab]);

  // Keyboard `[` and `]` quick cycling between observed sibling models
  useEffect(() => {
    if (data.assets.length < 2) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey || e.altKey) return;
      const target = e.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === 'INPUT' ||
          target.tagName === 'TEXTAREA' ||
          target.tagName === 'SELECT' ||
          target.isContentEditable)
      ) {
        return;
      }
      if (e.key !== '[' && e.key !== ']') return;
      const idx = data.assets.findIndex(
        (a) => a.slug === slug || a.canonical_model_id === slug,
      );
      if (idx < 0) return;
      e.preventDefault();
      const nextIdx =
        e.key === ']'
          ? (idx + 1) % data.assets.length
          : (idx - 1 + data.assets.length) % data.assets.length;
      router.push(`/models/${data.assets[nextIdx].slug}`);
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [data.assets, router, slug]);

  const assetAlerts = useMemo(
    () => evaluated.filter((a) => a.slug === slug),
    [evaluated, slug],
  );

  const asset = useMemo(
    () =>
      data.assets.find((a) => a.slug === slug || a.canonical_model_id === slug) ?? null,
    [data.assets, slug],
  );

  const fleetMedianP50Ms = useMemo(() => {
    const vals = data.assets
      .map((a) => a.p50_ms)
      .filter((v) => v > 0)
      .sort((a, b) => a - b);
    if (vals.length === 0) return 0;
    return vals[Math.floor(vals.length / 2)];
  }, [data.assets]);

  const displayName = asset?.display_name ?? catalogFallback?.label ?? slug;
  const ticker =
    asset?.ticker ??
    deriveModelTicker(catalogFallback?.providers[0]?.id ?? 'canonical', slug);
  const badgeQuery = badgeMetric === 'summary' ? '' : `?metric=${badgeMetric}`;
  const badgeUrl = `https://meowacc.com/api/market/v1/badge/canonical/${slug}.svg${badgeQuery}`;
  const badgeMarkdown = `[![MEOW/ACC Tokenomics](${badgeUrl})](https://meowacc.com/models/${slug})`;

  const watchId = asset?.venues[0]?.model ?? slug;
  const isWatched = watchlist.includes(watchId);

  const copyBadge = async () => {
    try {
      await navigator.clipboard.writeText(badgeMarkdown);
      setCopiedBadge(true);
      setTimeout(() => setCopiedBadge(false), 1800);
    } catch {
      // Ignore clipboard errors
    }
  };

  return (
    <main id="main" className="cmc-page">
      <div className="cmc-ribbon" role="region" aria-label="Asset tokenomics ribbon">
        <div className="cmc-ribbon__inner">
          <div className="cmc-ribbon__metrics">
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Asset:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--accent">
                {displayName} ({ticker})
              </span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Verified Cap:</span>
              <span className="cmc-ribbon__v">
                {asset ? `${formatCompactTokens(asset.verified_token_cap)} vTOK` : 'Tracked'}
              </span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Verified Ship:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--up">
                {asset ? `${(asset.verified_ship_rate * 100).toFixed(1)}%` : '—'}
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
        active="models"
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
          <span>Models</span>
          <span>/</span>
          <span>{displayName}</span>
        </nav>

        {data.assets.length > 1 && (
          <nav className="cmc-sibling-strip" aria-label="Switch observed model">
            <span className="cmc-sibling-strip__label">
              Observed Models <kbd>[</kbd>
              <kbd>]</kbd>
            </span>
            <div className="cmc-sibling-strip__list">
              {data.assets.map((m) => {
                const isCurrent = m.slug === slug || m.canonical_model_id === slug;
                return (
                  <Link
                    key={m.slug}
                    href={`/models/${m.slug}`}
                    className={`cmc-sibling-pill ${isCurrent ? 'is-active' : ''}`}
                    aria-current={isCurrent ? 'page' : undefined}
                  >
                    <span className="cmc-sibling-pill__rank">#{m.rank_verified_cap}</span>
                    <span className="cmc-sibling-pill__name">{m.display_name}</span>
                    <span className="cmc-sibling-pill__vel">
                      {m.zenith_velocity_score.toFixed(1)}
                    </span>
                  </Link>
                );
              })}
            </div>
            {asset && (
              <Link href={`/compare?a=${asset.slug}`} className="cmc-sibling-strip__cta">
                Compare Head-to-Head →
              </Link>
            )}
          </nav>
        )}

        <div className="cmc-detail-grid">
          {/* Left Rail: Canonical Asset Valuation & Supply */}
          <aside className="cmc-detail-col cmc-detail-col--sticky">
            <section className="cmc-plate">
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 10 }}>
                <div style={{ display: 'flex', alignItems: 'center', gap: 11 }}>
                  <span
                    className="cmc-monogram"
                    style={{
                      background:
                        asset?.primary_provider_color ??
                        catalogFallback?.providers[0]?.colorHex ??
                        '#2849bc',
                      width: 44,
                      height: 44,
                      fontSize: '0.9rem',
                    }}
                  >
                    {asset?.primary_provider_monogram ??
                      catalogFallback?.providers[0]?.monogram ??
                      'AI'}
                  </span>
                  <div>
                    <h1
                      style={{
                        margin: 0,
                        fontFamily: 'var(--font-studio-display, Fredoka, sans-serif)',
                        fontSize: '1.35rem',
                        color: '#ffffff',
                      }}
                    >
                      {displayName}
                    </h1>
                    <div style={{ display: 'flex', gap: 6, marginTop: 4, flexWrap: 'wrap' }}>
                      <span className="cmc-asset__ticker">{ticker}</span>
                      {asset && (
                        <span className="cmc-tag cmc-tag--venues">
                          Rank #{asset.rank_verified_cap}
                        </span>
                      )}
                      <span className="cmc-tag">
                        {asset?.model_role ?? catalogFallback?.role ?? 'Coding Model'}
                      </span>
                    </div>
                  </div>
                </div>

                <button
                  type="button"
                  className={`cmc-star-btn ${isWatched ? 'is-watched' : ''}`}
                  onClick={() => toggleWatch(watchId)}
                  aria-label={isWatched ? 'Remove from watchlist' : 'Add to watchlist'}
                  aria-pressed={isWatched}
                >
                  <StarIcon filled={isWatched} />
                </button>
              </div>

              {asset ? (
                <>
                  <div style={{ display: 'flex', alignItems: 'baseline', justifyContent: 'space-between', gap: 10 }}>
                    <div className="cmc-plate__big">
                      {asset.zenith_velocity_score.toFixed(1)}
                      <span className="cmc-plate__unit">vel</span>
                    </div>
                    <span
                      className={`cmc-plate__badge ${
                        asset.momentum_delta > 0.25
                          ? 'cmc-plate__badge--up'
                          : asset.momentum_delta < -0.25
                            ? 'cmc-plate__badge--down'
                            : 'cmc-plate__badge--neutral'
                      }`}
                    >
                      <TrendTriangle
                        dir={
                          asset.momentum_delta > 0.25
                            ? 'up'
                            : asset.momentum_delta < -0.25
                              ? 'down'
                              : 'flat'
                        }
                      />
                      {asset.momentum_delta >= 0 ? '+' : ''}
                      {asset.momentum_delta.toFixed(1)}
                    </span>
                  </div>

                  <div className="cmc-drawer__kv-grid">
                    <div className="cmc-drawer__kv">
                      <span>Verified Token Cap</span>
                      <strong>{formatCompactTokens(asset.verified_token_cap)} vTOK</strong>
                    </div>
                    <div className="cmc-drawer__kv">
                      <span>Raw Token Volume</span>
                      <strong>{formatCompactTokens(asset.raw_token_volume)} tok</strong>
                    </div>
                    <div className="cmc-drawer__kv">
                      <span>Verified Ship %</span>
                      <strong>{(asset.verified_ship_rate * 100).toFixed(1)}%</strong>
                    </div>
                    <div className="cmc-drawer__kv">
                      <span>Best Cost / Ship</span>
                      <strong>
                        {asset.best_unit_ship_cost_usd != null && asset.best_unit_ship_cost_usd > 0
                          ? formatUsdPrice(asset.best_unit_ship_cost_usd, 'metered')
                          : asset.billing_mode === 'subscription'
                            ? 'Sub seat'
                            : formatUsdPrice(asset.best_unit_ship_cost_usd, asset.billing_mode)}
                      </strong>
                    </div>
                    <div className="cmc-drawer__kv">
                      <span>Latency p50 / p95</span>
                      <strong>
                        {formatLatencyMs(asset.p50_ms)} / {formatLatencyMs(asset.p95_ms)}
                      </strong>
                    </div>
                    <div className="cmc-drawer__kv">
                      <span>Context Window</span>
                      <strong>{Math.round(asset.context_window_tokens / 1000)}K tok</strong>
                    </div>
                  </div>

                  <TokenCompositionBar
                    promptTokens={asset.fresh_prompt_tokens + asset.cached_prompt_tokens}
                    cachedPromptTokens={asset.cached_prompt_tokens}
                    completionTokens={asset.completion_tokens}
                    reasoningTokens={asset.reasoning_tokens}
                    turns={asset.turns}
                    tokensPerVerifiedShip={
                      asset.completed_turns > 0
                        ? Math.round(asset.raw_token_volume / asset.completed_turns)
                        : null
                    }
                    exactMeteringRate={asset.exact_token_metering_rate}
                  />
                </>
              ) : (
                <p className="cmc-drawer__takehome">
                  {catalogFallback?.summary ??
                    'Registered in the MEOW/ACC 65-provider Factory. Waiting for first verified HEAV3NS-MICRO turns.'}
                </p>
              )}
            </section>

            {/* CoinMarketCap-style Run-Cost & Ship Converter */}
            {asset && <TokenomicsConverter asset={asset} />}

            {/* Embeddable Live SVG Shield Badge */}
            <section className="cmc-plate">
              <div className="cmc-plate__head">
                <h2 className="cmc-plate__title">Embeddable Live Badge</h2>
                <button
                  type="button"
                  className="cmc-cols-popover__reset"
                  onClick={() => void copyBadge()}
                >
                  {copiedBadge ? 'Copied Markdown' : 'Copy Markdown'}
                </button>
              </div>
              <div className="cmc-mini-tabs" role="tablist" aria-label="Badge metric">
                {(
                  [
                    ['summary', 'Summary'],
                    ['cap', 'vTOK Cap'],
                    ['cache', 'KV-Cache'],
                    ['latency', 'p50'],
                  ] as const
                ).map(([id, label]) => (
                  <button
                    key={id}
                    type="button"
                    role="tab"
                    aria-selected={badgeMetric === id}
                    className={badgeMetric === id ? 'is-active' : ''}
                    onClick={() => setBadgeMetric(id)}
                  >
                    {label}
                  </button>
                ))}
              </div>
              <pre className="cmc-code-block">{badgeMarkdown}</pre>
            </section>
          </aside>

          {/* Right Main Stage: CoinMarketCap 4-Tab Currency Stage (Overview / Markets / Historical Data / Alerts) */}
          <div className="cmc-detail-col">
            <div className="cmc-toolbar" style={{ marginBottom: 0 }}>
              <div className="cmc-cat-pills" role="tablist" aria-label="Asset detail tabs">
                {(
                  [
                    ['overview', 'Overview'],
                    ['markets', `Markets (${asset?.venues.length ?? 0})`],
                    ['historical', `Historical Data (${asset?.chart_series?.length ?? 0})`],
                    ['alerts', `Alerts (${assetAlerts.length})`],
                  ] as const
                ).map(([id, label]) => (
                  <button
                    key={id}
                    type="button"
                    role="tab"
                    aria-selected={stageTab === id}
                    className={`cmc-pill ${stageTab === id ? 'is-active' : ''}`}
                    onClick={() => startTransition(() => setStageTab(id))}
                  >
                    {label}
                  </button>
                ))}
              </div>
            </div>

            {stageTab === 'overview' && (
              <>
                {asset ? (
                  <>
                    {/* Quick Chapter Jump Bar for effortless editorial scanning */}
                    <nav className="cmc-chapter-rail" aria-label="Jump to story chapter">
                      <a href="#chapter-thesis">1. Thesis</a>
                      <a href="#chapter-chart">2. Trajectory</a>
                      <a href="#chapter-waterfall">3. Cap Bridge</a>
                      <a href="#chapter-anatomy">4. 5-Pillar &amp; Radar</a>
                      <a href="#chapter-simulator">5. What-If Lab</a>
                      <a href="#chapter-workday">6. 40-Turn Day</a>
                      <a href="#chapter-venues">7. Venues</a>
                    </nav>

                    {/* Chapter 1: 10-Second Executive Model Thesis + One-Turn Anatomy */}
                    <ModelVerdictBanner
                      asset={asset}
                      totalObservedAssets={data.assets.length}
                      fleetMedianP50Ms={fleetMedianP50Ms}
                    />

                    {/* Chapter 2: Interactive Dual-Mode Telemetry Chart */}
                    <section id="chapter-chart" className="cmc-plate cmc-story-anchor">
                      <div className="cmc-story-chart-bar">
                        <div
                          className="cmc-segmented"
                          role="tablist"
                          aria-label="Chart perspective"
                        >
                          <button
                            type="button"
                            role="tab"
                            aria-selected={chartMode === 'trajectory'}
                            className={chartMode === 'trajectory' ? 'is-active' : ''}
                            onClick={() => startTransition(() => setChartMode('trajectory'))}
                          >
                            Multi-Metric Trajectory
                          </button>
                          <button
                            type="button"
                            role="tab"
                            aria-selected={chartMode === 'cap_volume'}
                            className={chartMode === 'cap_volume' ? 'is-active' : ''}
                            onClick={() => startTransition(() => setChartMode('cap_volume'))}
                          >
                            Cap vs Volume Yield
                          </button>
                        </div>
                        <span className="cmc-cell-sub">
                          Observed {formatShortUtcDate(asset.first_seen_at_ms)} →{' '}
                          {formatShortUtcDate(asset.last_seen_at_ms)} UTC
                        </span>
                      </div>

                      {chartMode === 'trajectory' ? (
                        <InteractiveMarketChart
                          title={`${displayName} Tokenomics Trajectory`}
                          series={asset.chart_series ?? []}
                          fallbackSparkline={asset.sparkline_7d}
                          defaultMetric="velocity"
                          height={230}
                        />
                      ) : (
                        <DualAxisCapVolumeChart
                          title={`${displayName} Verified Cap vs Raw Token Volume`}
                          series={asset.chart_series ?? []}
                          height={230}
                        />
                      )}

                      <div className="cmc-plate__foot" style={{ marginTop: 8 }}>
                        <span>
                          Observed Window{' '}
                          <strong>
                            {asset.chart_series?.length ?? 0} UTC buckets · {asset.turns} turns
                          </strong>
                        </span>
                        <span>
                          Failure Waste Tax{' '}
                          <strong>
                            {asset.failure_waste_tax_pct != null
                              ? `${asset.failure_waste_tax_pct.toFixed(1)}%`
                              : '0.0%'}
                          </strong>
                        </span>
                        <Link
                          href={`/compare?a=${asset.slug}`}
                          style={{ color: '#ff8bc3', textDecoration: 'none', fontWeight: 700 }}
                        >
                          Compare head-to-head →
                        </Link>
                      </div>
                    </section>

                    {/* Chapter 3: Interactive Verified Token Cap Valuation Bridge */}
                    <TokenomicsValuationWaterfall asset={asset} />

                    {/* Chapter 4: 5-Pillar Velocity Anatomy & Fleet Peer Radar */}
                    <VelocityPillarDissection asset={asset} fleetAssets={data.assets} />
                    <ModelPeerRadarCard
                      key={`radar-${asset.slug}`}
                      asset={asset}
                      fleetAssets={data.assets}
                    />

                    {/* Chapter 5: Interactive What-If Optimization Sandbox */}
                    <ModelWhatIfSimulator key={`sim-${asset.slug}`} asset={asset} />

                    {/* Chapter 6: 40-Turn Engineering Workday & p50->p95 Latency Envelope */}
                    <WorkdayAndLatencyStory asset={asset} fleetAssets={data.assets} />

                    {/* Reverse Harness Attribution: Which coding harnesses drive this model */}
                    <HarnessAttributionStrip
                      mode="model"
                      targetId={asset.slug}
                      targetLabel={displayName}
                      harnesses={data.harnesses ?? []}
                    />
                  </>
                ) : (
                  <section className="cmc-plate">
                    <div className="cmc-empty" style={{ padding: '26px 12px' }}>
                      <h3>Awaiting live HEAV3NS-MICRO turns</h3>
                      <p>
                        Route coding turns through {displayName} in MEOWACC to populate live
                        hourly and daily velocity buckets, valuation bridge, and 5-pillar anatomy.
                      </p>
                    </div>
                  </section>
                )}
              </>
            )}

            {(stageTab === 'overview' || stageTab === 'markets') && (
              <section
                id="chapter-venues"
                className="cmc-table-plate cmc-story-anchor"
                style={{ marginBottom: 0 }}
              >
              <div
                style={{
                  padding: '14px 16px',
                  borderBottom: '1px solid rgba(169, 185, 255, 0.14)',
                  display: 'flex',
                  justifyContent: 'space-between',
                  alignItems: 'center',
                  gap: 10,
                  flexWrap: 'wrap',
                }}
              >
                <h2 className="cmc-plate__title" style={{ fontSize: '0.95rem' }}>
                  Cross-Provider Markets &amp; Arbitrage ({asset?.venues.length ?? 0} Observed Venues)
                </h2>
                {asset?.arbitrage.fastest_provider && (
                  <span className="cmc-plate__badge cmc-plate__badge--up">
                    Fastest: {asset.arbitrage.fastest_provider} (
                    {formatLatencyMs(asset.arbitrage.fastest_p50_ms)})
                  </span>
                )}
              </div>

              {asset && asset.venues.length > 0 ? (
                <div className="cmc-table-scroll">
                  <table className="cmc-table" style={{ minWidth: 720 }}>
                    <thead>
                      <tr>
                        <th className="is-left">Provider Exchange</th>
                        <th>Billing Rail</th>
                        <th>Unit Cost / Ship</th>
                        <th>Ship %</th>
                        <th>KV-Cache</th>
                        <th>p50 / TTFT</th>
                        <th>Volume</th>
                      </tr>
                    </thead>
                    <tbody>
                      {asset.venues.map((v) => (
                        <tr key={v.key} className="cmc-row">
                          <td className="is-left">
                            <Link
                              href={`/providers/${v.provider}`}
                              className="cmc-asset"
                              style={{ textDecoration: 'none', minWidth: 160 }}
                            >
                              <span
                                className="cmc-monogram cmc-monogram--sm"
                                style={{ background: v.provider_color }}
                              >
                                {v.provider_monogram}
                              </span>
                              <span className="cmc-asset__name cmc-asset__name-link">
                                {v.provider_display_name}
                              </span>
                            </Link>
                          </td>
                          <td>
                            <span className="cmc-tag">{v.billing_badge}</span>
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
                              {(v.verified_ship_rate * 100).toFixed(1)}%
                            </span>
                          </td>
                          <td>
                            <span className="cmc-cell-primary">
                              {Math.round(v.kv_cache_hit_rate * 100)}%
                            </span>
                          </td>
                          <td>
                            <div className="cmc-cell-stack">
                              <span className="cmc-cell-primary">{formatLatencyMs(v.p50_ms)}</span>
                              <span className="cmc-cell-sub">
                                TTFT {formatLatencyMs(v.ttft_p50_ms)}
                              </span>
                            </div>
                          </td>
                          <td>
                            <div className="cmc-cell-stack">
                              <span className="cmc-cell-primary">
                                {formatCompactTokens(v.raw_token_volume)} tok
                              </span>
                              <span className="cmc-cell-sub">{v.turns} turns</span>
                            </div>
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              ) : (
                <div className="cmc-empty">
                  <h3>Supported across {catalogFallback?.providers.length ?? 1} Factory providers</h3>
                  <p>
                    Click any provider below to inspect its exchange profile and telemetry setup.
                  </p>
                  <div className="cmc-catalog-chips" style={{ justifyContent: 'center' }}>
                    {(catalogFallback?.providers ?? []).map((p) => (
                      <Link key={p.id} href={`/providers/${p.id}`} className="cmc-catalog-chip">
                        <span>{p.displayName}</span>
                      </Link>
                    ))}
                  </div>
                </div>
              )}
            </section>
            )}

            {stageTab === 'historical' && (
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
                    Historical Bucketed Telemetry ({asset?.chart_series?.length ?? 0} Buckets)
                  </h2>
                  <span className="cmc-cell-sub">UTC Time-Bucket Ledger</span>
                </div>
                {asset?.chart_series && asset.chart_series.length > 0 ? (
                  <div className="cmc-table-scroll">
                    <table className="cmc-table" style={{ minWidth: 720 }}>
                      <thead>
                        <tr>
                          <th className="is-left">Bucket (UTC)</th>
                          <th>Turns</th>
                          <th>Verified Ships</th>
                          <th>Ship %</th>
                          <th>Velocity</th>
                          <th>Verified Cap</th>
                          <th>Cap Yield</th>
                          <th>KV-Cache</th>
                          <th>p50</th>
                        </tr>
                      </thead>
                      <tbody>
                        {[...asset.chart_series].reverse().map((pt) => {
                          const bucketYield =
                            pt.raw_token_volume > 0
                              ? (pt.verified_token_cap / pt.raw_token_volume) * 100
                              : 0;
                          return (
                            <tr key={pt.ts_ms} className="cmc-row">
                              <td className="is-left">
                                <span className="cmc-cell-sub">
                                  {new Date(pt.ts_ms).toISOString().replace('T', ' ').slice(0, 16)}{' '}
                                  UTC
                                </span>
                              </td>
                              <td>
                                <span className="cmc-cell-primary">{pt.turns}</span>
                              </td>
                              <td>
                                <span className="cmc-cell-primary">{pt.verified_ships}</span>
                              </td>
                              <td>
                                <span className="cmc-cell-primary">
                                  {(pt.ship_rate * 100).toFixed(1)}%
                                </span>
                              </td>
                              <td>
                                <span className="cmc-cell-primary">{pt.velocity.toFixed(1)}</span>
                              </td>
                              <td>
                                <span className="cmc-cell-primary">
                                  {formatCompactTokens(pt.verified_token_cap)} vTOK
                                </span>
                              </td>
                              <td>
                                <span className="cmc-cell-primary">{bucketYield.toFixed(1)}%</span>
                              </td>
                              <td>
                                <span className="cmc-cell-primary">
                                  {Math.round(pt.kv_cache_hit_rate * 100)}%
                                </span>
                              </td>
                              <td>
                                <span className="cmc-cell-primary">
                                  {formatLatencyMs(pt.p50_ms)}
                                </span>
                              </td>
                            </tr>
                          );
                        })}
                      </tbody>
                    </table>
                  </div>
                ) : (
                  <div className="cmc-empty">
                    <h3>No historical buckets yet</h3>
                    <p>Time-bucketed OHLC-equivalent telemetry populates as verified turns arrive.</p>
                  </div>
                )}
              </section>
            )}

            {stageTab === 'alerts' && (
              <section className="cmc-plate">
                <div className="cmc-plate__head">
                  <h2 className="cmc-plate__title">Live Telemetry Threshold Alerts for {displayName}</h2>
                  <span className="cmc-plate__badge cmc-plate__badge--up">Evaluated on SSE</span>
                </div>
                <p className="cmc-drawer__takehome">
                  Configure client-persisted threshold rules for {displayName}. Every time live{' '}
                  <code>HEAV3NS-MICRO</code> telemetry refreshes, triggered alerts highlight here
                  instantly.
                </p>

                <div className="cmc-converter-controls" style={{ marginTop: 6 }}>
                  <div className="cmc-mini-tabs" role="tablist" aria-label="Alert rule condition">
                    {(
                      [
                        ['ship_below', 'Ship % <', 80],
                        ['p50_above', 'p50 ms >', 10000],
                        ['cache_below', 'Cache % <', 40],
                        ['velocity_above', 'Velocity >=', 85],
                      ] as const
                    ).map(([id, label, defVal]) => (
                      <button
                        key={id}
                        type="button"
                        role="tab"
                        aria-selected={alertKind === id}
                        className={alertKind === id ? 'is-active' : ''}
                        onClick={() => {
                          setAlertKind(id);
                          setAlertThreshold(defVal);
                        }}
                      >
                        {label}
                      </button>
                    ))}
                  </div>

                  <div className="cmc-converter__input-row" style={{ minWidth: 180 }}>
                    <label htmlFor="cmc-alert-threshold" className="cmc-converter__label">
                      Threshold
                    </label>
                    <input
                      id="cmc-alert-threshold"
                      type="number"
                      min={1}
                      value={alertThreshold}
                      onChange={(e) => setAlertThreshold(Math.max(1, Number(e.target.value) || 1))}
                      className="cmc-converter__input"
                      style={{ width: 92 }}
                    />
                  </div>

                  <button
                    type="button"
                    className="cmc-action-btn cmc-action-btn--pink"
                    onClick={() => addAlert(slug, displayName, alertKind, alertThreshold)}
                  >
                    Create Alert
                  </button>
                </div>

                {assetAlerts.length > 0 ? (
                  <div className="cmc-converter__rows" style={{ marginTop: 12 }}>
                    {assetAlerts.map((al) => (
                      <div key={al.id} className="cmc-converter__row">
                        <div>
                          <div className="cmc-converter__vname">{al.summary}</div>
                          <div className="cmc-converter__vmeta">
                            Status:{' '}
                            <strong style={{ color: al.triggered ? '#ff5c7c' : '#5ce67e' }}>
                              {al.triggered ? 'TRIGGERED' : 'Normal'}
                            </strong>
                            {al.currentValue != null
                              ? ` · Current: ${
                                  al.kind === 'p50_above'
                                    ? formatLatencyMs(Math.round(al.currentValue))
                                    : al.kind === 'velocity_above'
                                      ? `${al.currentValue.toFixed(1)} vel`
                                      : `${al.currentValue.toFixed(1)}%`
                                }`
                              : ''}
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
                  <p className="cmc-cell-sub" style={{ marginTop: 10 }}>
                    No active threshold alerts for {displayName} yet.
                  </p>
                )}
              </section>
            )}

          </div>
        </div>
      </div>
    </main>
  );
}
