// [LAYER: UI]
'use client';

import { startTransition, useMemo, useState } from 'react';
import Link from 'next/link';
import { useMarketData } from '@/rankings/useMarketData';
import type { RankingWindow } from '@/rankings/types';
import { rankingHarnessFactory } from '@/rankings/harnesses';
import { rankingProviderFactory } from '@/rankings/factory';
import { formatCompactTokens, formatLatencyMs } from '@/rankings/tokenomics';
import { MarketOmnibox } from './MarketOmnibox';
import { MarketSubNav } from './MarketSubNav';
import { InteractiveMarketChart } from './InteractiveMarketChart';
import {
  DualAxisCapVolumeChart,
  HorizontalRankBarChart,
  InteractiveDonutChart,
} from './MarketChartsPrimitives';
import { TokenCompositionBar } from './TokenCompositionBar';

const MCP_ENDPOINT = 'https://meowacc.com/mcp';

const WINDOWS: Array<{ id: RankingWindow; label: string }> = [
  { id: '24h', label: '24h' },
  { id: '7d', label: '7d' },
  { id: '30d', label: '30d' },
  { id: 'all', label: 'All' },
];

export function HarnessDetailClient({ harnessId }: { harnessId: string }) {
  const [windowFilter, setWindowFilter] = useState<RankingWindow>('all');
  const [chartMode, setChartMode] = useState<'trajectory' | 'cap_volume'>('trajectory');
  const [copiedSnippet, setCopiedSnippet] = useState(false);
  const { data, hasLiveData } = useMarketData(windowFilter);

  const guide = useMemo(() => rankingHarnessFactory.getGuide(harnessId), [harnessId]);
  const harness = useMemo(
    () => (data.harnesses ?? []).find((h) => h.id === guide.id) ?? null,
    [data.harnesses, guide.id],
  );

  const observedHarnesses = useMemo(
    () => (data.harnesses ?? []).filter((h) => h.observed_live),
    [data.harnesses],
  );

  const providerBreakdown = useMemo(
    () => harness?.provider_breakdown ?? [],
    [harness],
  );
  const pairMatrix = useMemo(
    () => harness?.provider_model_matrix ?? [],
    [harness],
  );

  const providerDonutSlices = useMemo(
    () =>
      providerBreakdown.map((p) => ({
        id: p.provider,
        label: p.provider_display_name,
        sublabel: `${p.turns} turns · ${p.unique_models_count} models`,
        value: p.raw_token_volume,
        color: p.provider_color,
        href: `/providers/${p.provider}`,
      })),
    [providerBreakdown],
  );

  const modelBarItems = useMemo(
    () =>
      pairMatrix.slice(0, 7).map((pm) => ({
        id: pm.key,
        label: `${pm.model_display_name} via ${pm.provider_display_name}`,
        sublabel: `${pm.raw_token_share_pct.toFixed(1)}% share · ${(pm.verified_ship_rate * 100).toFixed(0)}% ship`,
        value: pm.raw_token_volume,
        formattedValue: `${formatCompactTokens(pm.raw_token_volume)} tok`,
        color: pm.provider_color,
        href: `/models/${pm.model_slug}`,
      })),
    [pairMatrix],
  );

  const nativeProviderGuides = useMemo(
    () =>
      guide.nativeProviders.map((pid) => {
        const pg = rankingProviderFactory.catalogGuides().find((g) => g.id === pid);
        return {
          id: pid,
          displayName: pg?.displayName ?? pid,
          monogram: pg?.monogram ?? pid.slice(0, 2).toUpperCase(),
          colorHex: pg?.accent.colorHex ?? '#4c73ff',
        };
      }),
    [guide.nativeProviders],
  );

  const snippet = useMemo(
    () =>
      rankingHarnessFactory.buildSetupSnippet(guide.id, {
        endpointUrl: MCP_ENDPOINT,
      }),
    [guide.id],
  );

  const copySnippet = async () => {
    try {
      await navigator.clipboard.writeText(snippet.code);
      setCopiedSnippet(true);
      setTimeout(() => setCopiedSnippet(false), 1800);
    } catch {
      // Ignore clipboard errors
    }
  };

  return (
    <main id="main" className="cmc-page">
      <div className="cmc-ribbon" role="region" aria-label="Harness telemetry ribbon">
        <div className="cmc-ribbon__inner">
          <div className="cmc-ribbon__metrics">
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Harness:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--accent">{guide.displayName}</span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Tokens:</span>
              <span className="cmc-ribbon__v">
                {harness?.observed_live
                  ? `${formatCompactTokens(harness.raw_token_volume)} tok`
                  : 'Ready to Sync'}
              </span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Providers / Models:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--up">
                {harness?.observed_live
                  ? `${harness.unique_providers_count} providers · ${harness.unique_models_count} models`
                  : `${guide.nativeProviders.length} native providers`}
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
        active="harnesses"
        counts={{
          models: data.assets.length,
          exchanges: data.exchanges.length,
          harnesses: observedHarnesses.length,
          categories: data.categories?.length ?? 0,
        }}
      />

      <div className="cmc-wrap">
        <nav className="cmc-breadcrumb" aria-label="Breadcrumb">
          <Link href="/">Rankings</Link>
          <span>/</span>
          <Link href="/harnesses">Harnesses</Link>
          <span>/</span>
          <span>{guide.displayName}</span>
        </nav>

        {/* Quick Switcher across flagship & observed harnesses */}
        <nav className="cmc-sibling-strip" aria-label="Switch coding harness">
          <span className="cmc-sibling-strip__label">Harnesses</span>
          <div className="cmc-sibling-strip__list">
            {rankingHarnessFactory
              .catalogGuides()
              .slice(0, 8)
              .map((h) => {
                const live = (data.harnesses ?? []).find((x) => x.id === h.id);
                const isCurrent = h.id === guide.id;
                return (
                  <Link
                    key={h.id}
                    href={`/harnesses/${h.id}`}
                    className={`cmc-sibling-pill ${isCurrent ? 'is-active' : ''}`}
                    aria-current={isCurrent ? 'page' : undefined}
                  >
                    <span className="cmc-sibling-pill__name">{h.displayName}</span>
                    {live?.observed_live && (
                      <span className="cmc-sibling-pill__vel">
                        {formatCompactTokens(live.raw_token_volume)}
                      </span>
                    )}
                  </Link>
                );
              })}
          </div>
          <div style={{ display: 'flex', gap: 10, alignItems: 'center', flexShrink: 0 }}>
            <Link
              href={`/harnesses/trends/frontier?q=${encodeURIComponent(guide.displayName)}`}
              className="cmc-sibling-strip__cta"
            >
              Plot on Pareto Frontier →
            </Link>
            <Link href="/harnesses" className="cmc-sibling-strip__cta">
              All {rankingHarnessFactory.catalogGuides().length} Harnesses →
            </Link>
          </div>
        </nav>

        <div className="cmc-detail-grid">
          {/* Left Sticky Rail: Harness Identity, Routing Profile & MCP Config */}
          <aside className="cmc-detail-col cmc-detail-col--sticky">
            <section className="cmc-plate">
              <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
                <span
                  className="cmc-monogram"
                  style={{
                    background: guide.colorHex,
                    width: 46,
                    height: 46,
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
                      fontSize: '1.35rem',
                      color: '#ffffff',
                    }}
                  >
                    {guide.displayName}
                  </h1>
                  <div style={{ display: 'flex', gap: 6, marginTop: 5, flexWrap: 'wrap' }}>
                    {harness?.rank_harness != null && (
                      <span className="cmc-tag cmc-tag--venues">Rank #{harness.rank_harness}</span>
                    )}
                    <span className="cmc-tag">{guide.category}</span>
                    <span className="cmc-tag">{guide.syncTransport}</span>
                  </div>
                </div>
              </div>

              <p className="cmc-story-sub" style={{ marginTop: 10 }}>
                {guide.summary}
              </p>

              <div className="cmc-drawer__kv-grid" style={{ marginTop: 10 }}>
                <div className="cmc-drawer__kv">
                  <span>Raw Token Volume</span>
                  <strong>
                    {harness?.observed_live
                      ? `${formatCompactTokens(harness.raw_token_volume)} tok`
                      : 'Awaiting Sync'}
                  </strong>
                </div>
                <div className="cmc-drawer__kv">
                  <span>Verified Cap</span>
                  <strong>
                    {harness?.observed_live
                      ? `${formatCompactTokens(harness.verified_token_cap)} vTOK`
                      : '—'}
                  </strong>
                </div>
                <div className="cmc-drawer__kv">
                  <span>Verified Ship %</span>
                  <strong>
                    {harness?.observed_live
                      ? `${(harness.verified_ship_rate * 100).toFixed(1)}%`
                      : '—'}
                  </strong>
                </div>
                <div className="cmc-drawer__kv">
                  <span>Latency p50 / p95</span>
                  <strong>
                    {harness?.observed_live && harness.median_p50_ms > 0
                      ? `${formatLatencyMs(harness.median_p50_ms)} / ${formatLatencyMs(harness.p95_ms)}`
                      : '—'}
                  </strong>
                </div>
                <div className="cmc-drawer__kv">
                  <span>Routing Strategy</span>
                  <strong>{guide.providerStrategyLabel}</strong>
                </div>
                <div className="cmc-drawer__kv">
                  <span>BYOK / Local</span>
                  <strong>
                    {guide.supportsByok ? 'BYOK' : 'Managed'} ·{' '}
                    {guide.supportsLocalModels ? 'Local Ready' : 'Cloud'}
                  </strong>
                </div>
              </div>

              {harness?.observed_live && (
                <TokenCompositionBar
                  promptTokens={harness.fresh_prompt_tokens + harness.cached_prompt_tokens}
                  cachedPromptTokens={harness.cached_prompt_tokens}
                  completionTokens={harness.completion_tokens}
                  reasoningTokens={harness.reasoning_tokens}
                  turns={harness.turns}
                  tokensPerVerifiedShip={
                    harness.completed_turns > 0
                      ? Math.round(harness.raw_token_volume / harness.completed_turns)
                      : null
                  }
                />
              )}
            </section>

            {/* Native Supported Providers Chips */}
            <section className="cmc-plate">
              <div className="cmc-plate__head">
                <h2 className="cmc-plate__title">Native Provider Ecosystem</h2>
                <span className="cmc-cell-sub">{nativeProviderGuides.length} default rails</span>
              </div>
              <div className="cmc-catalog-chips">
                {nativeProviderGuides.map((p) => (
                  <Link key={p.id} href={`/providers/${p.id}`} className="cmc-catalog-chip">
                    <span
                      className="cmc-mcp-dot"
                      style={{ background: p.colorHex }}
                      aria-hidden="true"
                    />
                    <span>{p.displayName}</span>
                  </Link>
                ))}
              </div>
            </section>

            {/* Factory Auto-Identification Fingerprint & Attribution Quality Card */}
            <section className="cmc-plate">
              <div className="cmc-plate__head">
                <h2 className="cmc-plate__title">Auto-Classifier Fingerprints</h2>
                <span className="cmc-tag">Priority {guide.matchPriority}</span>
              </div>
              <div className="cmc-drawer__kv-grid" style={{ marginTop: 6 }}>
                <div className="cmc-drawer__kv">
                  <span>Observed Versions</span>
                  <strong>
                    {harness?.observed_versions?.length
                      ? harness.observed_versions.slice(0, 3).join(', ')
                      : 'Awaiting live sync'}
                  </strong>
                </div>
                <div className="cmc-drawer__kv">
                  <span>Attribution Sources</span>
                  <strong>
                    {harness?.classification_sources?.length
                      ? harness.classification_sources.slice(0, 3).join(', ')
                      : '10-tier auto-detect'}
                  </strong>
                </div>
              </div>
              {guide.extensionIds.length > 0 && (
                <div style={{ marginTop: 8 }}>
                  <div className="cmc-cell-sub" style={{ marginBottom: 4 }}>
                    IDE Extension IDs
                  </div>
                  <div className="cmc-catalog-chips">
                    {guide.extensionIds.map((ext) => (
                      <code key={ext} className="cmc-tag">
                        {ext}
                      </code>
                    ))}
                  </div>
                </div>
              )}
              {guide.clientSignatures.length > 0 && (
                <div style={{ marginTop: 8 }}>
                  <div className="cmc-cell-sub" style={{ marginBottom: 4 }}>
                    MCP clientInfo / User-Agent Signatures
                  </div>
                  <div className="cmc-catalog-chips">
                    {guide.clientSignatures.slice(0, 6).map((sig) => (
                      <code key={sig} className="cmc-tag">
                        {sig}
                      </code>
                    ))}
                  </div>
                </div>
              )}
              {guide.toolFingerprints.length > 0 && (
                <div style={{ marginTop: 8 }}>
                  <div className="cmc-cell-sub" style={{ marginBottom: 4 }}>
                    Canonical Tool Fingerprints
                  </div>
                  <div className="cmc-catalog-chips">
                    {guide.toolFingerprints.slice(0, 5).map((tool) => (
                      <code key={tool} className="cmc-tag cmc-tag--venues">
                        {tool}
                      </code>
                    ))}
                  </div>
                </div>
              )}
              {guide.envMarkers.length > 0 && (
                <div style={{ marginTop: 8 }}>
                  <div className="cmc-cell-sub" style={{ marginBottom: 4 }}>
                    Safe Bridge Env Markers (presence only)
                  </div>
                  <div className="cmc-catalog-chips">
                    {guide.envMarkers.map((env) => (
                      <code key={env} className="cmc-tag">
                        {env}
                      </code>
                    ))}
                  </div>
                </div>
              )}
            </section>

            {/* Pre-selected Harness MCP Config */}
            <section className="cmc-plate">
              <div className="cmc-plate__head">
                <div>
                  <h2 className="cmc-plate__title">{snippet.title}</h2>
                  <div className="cmc-cell-sub">{snippet.fileHint}</div>
                </div>
                <button
                  type="button"
                  className="cmc-cols-popover__reset"
                  onClick={() => void copySnippet()}
                >
                  {copiedSnippet ? 'Copied' : 'Copy Config'}
                </button>
              </div>
              <pre className="cmc-code-block cmc-code-block--mcp">{snippet.code}</pre>
              <p className="cmc-story-sub">{snippet.postNote}</p>
            </section>
          </aside>

          {/* Right Main Stage: Provider Routing Breakdown & (Provider x Model) Matrix */}
          <div className="cmc-detail-col">
            <div className="cmc-toolbar" style={{ marginBottom: 0 }}>
              <div className="cmc-cell-sub" style={{ fontWeight: 700, color: '#2b091b' }}>
                Observed Provider &amp; Model Attribution for {guide.displayName}
              </div>
              <div className="cmc-segmented" role="tablist" aria-label="Time window">
                {WINDOWS.map((w) => (
                  <button
                    key={w.id}
                    type="button"
                    role="tab"
                    aria-selected={windowFilter === w.id}
                    className={windowFilter === w.id ? 'is-active' : ''}
                    onClick={() => startTransition(() => setWindowFilter(w.id))}
                  >
                    {w.label}
                  </button>
                ))}
              </div>
            </div>

            {harness?.observed_live ? (
              <>
                {/* Provider Routing Share Donut + Top (Provider, Model) Bars */}
                <section className="cmc-charts-grid" style={{ marginBottom: 0 }}>
                  <div className="cmc-plate">
                    <InteractiveDonutChart
                      title={`Providers Used by ${guide.displayName}`}
                      badge={`${providerBreakdown.length} Active`}
                      slices={providerDonutSlices}
                      centerLabel="Harness Tokens"
                      formatValue={(v) => `${formatCompactTokens(Math.round(v))} tok`}
                    />
                  </div>
                  <div className="cmc-plate">
                    <HorizontalRankBarChart
                      title="Top Provider × Model Pairings"
                      badge={`${pairMatrix.length} Pairs`}
                      items={modelBarItems}
                    />
                  </div>
                </section>

                {/* Granular Provider × Model Pairing Matrix Table */}
                <section className="cmc-table-plate" style={{ marginBottom: 0 }}>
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
                      Provider × Model Token Matrix ({pairMatrix.length} Observed Pairings)
                    </h2>
                    <span className="cmc-cell-sub">
                      Exact attribution of every model &amp; provider routed by {guide.displayName}
                    </span>
                  </div>
                  <div className="cmc-table-scroll">
                    <table className="cmc-table" style={{ minWidth: 780 }}>
                      <thead>
                        <tr>
                          <th className="is-left">Provider Exchange</th>
                          <th className="is-left">Model</th>
                          <th>Raw Tokens</th>
                          <th>Harness Share</th>
                          <th>Verified Cap</th>
                          <th>Ship %</th>
                          <th>KV-Cache</th>
                          <th>p50</th>
                        </tr>
                      </thead>
                      <tbody>
                        {pairMatrix.map((pm) => (
                          <tr key={pm.key} className="cmc-row">
                            <td className="is-left">
                              <Link
                                href={`/providers/${pm.provider}`}
                                className="cmc-asset"
                                style={{ textDecoration: 'none', minWidth: 155 }}
                              >
                                <span
                                  className="cmc-monogram cmc-monogram--sm"
                                  style={{ background: pm.provider_color }}
                                >
                                  {pm.provider_monogram}
                                </span>
                                <span className="cmc-asset__name cmc-asset__name-link">
                                  {pm.provider_display_name}
                                </span>
                              </Link>
                            </td>
                            <td className="is-left">
                              <Link
                                href={`/models/${pm.model_slug}`}
                                className="cmc-asset__name cmc-asset__name-link"
                              >
                                {pm.model_display_name}
                              </Link>
                              <div className="cmc-cell-sub">
                                {pm.model_ticker} · {pm.turns} turns
                              </div>
                            </td>
                            <td>
                              <span className="cmc-cell-primary">
                                {formatCompactTokens(pm.raw_token_volume)} tok
                              </span>
                            </td>
                            <td>
                              <span className="cmc-cell-primary">
                                {pm.raw_token_share_pct.toFixed(1)}%
                              </span>
                            </td>
                            <td>
                              <span className="cmc-cell-primary">
                                {formatCompactTokens(pm.verified_token_cap)} vTOK
                              </span>
                            </td>
                            <td>
                              <span
                                className="cmc-cell-primary"
                                style={{
                                  color:
                                    pm.verified_ship_rate >= 0.85
                                      ? '#5ce67e'
                                      : pm.verified_ship_rate >= 0.7
                                        ? '#ffb340'
                                        : '#ff6f8d',
                                }}
                              >
                                {(pm.verified_ship_rate * 100).toFixed(1)}%
                              </span>
                            </td>
                            <td>
                              <span className="cmc-cell-primary">
                                {Math.round(pm.avg_kv_cache_hit_rate * 100)}%
                              </span>
                            </td>
                            <td>
                              <span className="cmc-cell-primary">
                                {formatLatencyMs(pm.median_p50_ms)}
                              </span>
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </section>

                {/* Provider Routing Breakdown Table */}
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
                      Upstream Provider Exchanges Routed ({providerBreakdown.length})
                    </h2>
                    <span className="cmc-cell-sub">Aggregated across models per provider</span>
                  </div>
                  <div className="cmc-table-scroll">
                    <table className="cmc-table" style={{ minWidth: 700 }}>
                      <thead>
                        <tr>
                          <th className="is-left">Provider</th>
                          <th>Wire Protocol</th>
                          <th>Models</th>
                          <th>Raw Tokens</th>
                          <th>Share %</th>
                          <th>Ship %</th>
                          <th>KV-Cache</th>
                          <th>p50</th>
                        </tr>
                      </thead>
                      <tbody>
                        {providerBreakdown.map((p) => (
                          <tr key={p.provider} className="cmc-row">
                            <td className="is-left">
                              <Link
                                href={`/providers/${p.provider}`}
                                className="cmc-asset"
                                style={{ textDecoration: 'none', minWidth: 160 }}
                              >
                                <span
                                  className="cmc-monogram cmc-monogram--sm"
                                  style={{ background: p.provider_color }}
                                >
                                  {p.provider_monogram}
                                </span>
                                <span className="cmc-asset__name cmc-asset__name-link">
                                  {p.provider_display_name}
                                </span>
                              </Link>
                            </td>
                            <td>
                              <span className="cmc-tag">{p.wire_protocol}</span>
                            </td>
                            <td>
                              <span className="cmc-cell-primary">{p.unique_models_count}</span>
                            </td>
                            <td>
                              <span className="cmc-cell-primary">
                                {formatCompactTokens(p.raw_token_volume)} tok
                              </span>
                            </td>
                            <td>
                              <span className="cmc-cell-primary">
                                {p.raw_token_share_pct.toFixed(1)}%
                              </span>
                            </td>
                            <td>
                              <span className="cmc-cell-primary">
                                {(p.verified_ship_rate * 100).toFixed(1)}%
                              </span>
                            </td>
                            <td>
                              <span className="cmc-cell-primary">
                                {Math.round(p.avg_kv_cache_hit_rate * 100)}%
                              </span>
                            </td>
                            <td>
                              <span className="cmc-cell-primary">
                                {formatLatencyMs(p.median_p50_ms)}
                              </span>
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </section>

                {/* Harness Token Trajectory Chart */}
                <section className="cmc-plate">
                  <div className="cmc-story-chart-bar">
                    <div className="cmc-segmented" role="tablist" aria-label="Chart perspective">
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
                      {harness.chart_series?.length ?? 0} UTC buckets
                    </span>
                  </div>
                  {chartMode === 'trajectory' ? (
                    <InteractiveMarketChart
                      title={`${guide.displayName} Tokenomics Trajectory`}
                      series={harness.chart_series ?? []}
                      defaultMetric="verified_cap"
                      height={220}
                    />
                  ) : (
                    <DualAxisCapVolumeChart
                      title={`${guide.displayName} Verified Cap vs Raw Volume`}
                      series={harness.chart_series ?? []}
                      height={220}
                    />
                  )}
                </section>
              </>
            ) : (
              <section className="cmc-plate">
                <div className="cmc-empty" style={{ padding: '32px 16px' }}>
                  <h3>Awaiting first MCP turns from {guide.displayName}</h3>
                  <p>
                    Copy the {snippet.title} snippet on the left into <code>{guide.configPath}</code>{' '}
                    and run a coding turn. MEOW/ACC automatically attributes the exact provider and
                    model (even if only <code>model</code> is sent) and populates this Provider ×
                    Model matrix immediately.
                  </p>
                </div>
              </section>
            )}
          </div>
        </div>
      </div>
    </main>
  );
}
