// [LAYER: UI]
'use client';

import { startTransition, useMemo, useState } from 'react';
import Link from 'next/link';
import { useMarketData } from '@/rankings/useMarketData';
import type { RankingWindow } from '@/rankings/types';
import type { MarketHarnessSummary } from '@/rankings/marketTypes';
import { rankingHarnessFactory, type HarnessCategorySlug } from '@/rankings/harnesses';
import { formatCompactTokens, formatLatencyMs } from '@/rankings/tokenomics';
import { MarketOmnibox } from './MarketOmnibox';
import { MarketSubNav } from './MarketSubNav';
import {
  HorizontalRankBarChart,
  InteractiveDonutChart,
} from './MarketChartsPrimitives';

type HarnessFilterMode =
  | 'all'
  | 'live'
  | 'cli_agent'
  | 'ai_ide'
  | 'ide_extension'
  | 'cloud_agent'
  | 'native_runtime';

type HarnessSortKey =
  | 'raw_token_volume'
  | 'verified_token_cap'
  | 'verified_ship_rate'
  | 'avg_kv_cache_hit_rate'
  | 'tokens_per_turn'
  | 'turns';

interface McpHealthCheckState {
  status: 'idle' | 'testing' | 'ok' | 'error';
  latencyMs?: number;
  protocolVersion?: string;
  serverName?: string;
  tools?: Array<{ name: string; description: string }>;
  error?: string;
}

const WINDOWS: Array<{ id: RankingWindow; label: string }> = [
  { id: '24h', label: '24h' },
  { id: '7d', label: '7d' },
  { id: '30d', label: '30d' },
  { id: 'all', label: 'All' },
];

const MCP_ENDPOINT = 'https://meowacc.com/mcp';

const CATEGORY_ORDER: HarnessCategorySlug[] = [
  'cli_agent',
  'ai_ide',
  'ide_extension',
  'cloud_agent',
  'custom_mcp',
  'native_runtime',
];

const CATEGORY_LABELS: Record<HarnessCategorySlug, string> = {
  cli_agent: 'CLI Agents',
  ai_ide: 'AI IDEs',
  ide_extension: 'IDE Extensions',
  cloud_agent: 'Cloud Agents',
  custom_mcp: 'Custom MCP',
  native_runtime: 'Native Runtime',
};

export function HarnessesClient() {
  const [windowFilter, setWindowFilter] = useState<RankingWindow>('all');
  const { data, hasLiveData, isWindowPending } = useMarketData(windowFilter);
  const [filterMode, setFilterMode] = useState<HarnessFilterMode>('all');
  const [sortKey, setSortKey] = useState<HarnessSortKey>('raw_token_volume');
  const [query, setQuery] = useState('');

  // Interactive MCP Sync Studio state
  const [selectedHarnessId, setSelectedHarnessId] = useState<string>('claude-code');
  const [customSlug, setCustomSlug] = useState<string>('');
  const [bearerToken, setBearerToken] = useState<string>('');
  const [copiedSnippet, setCopiedSnippet] = useState<boolean>(false);
  const [copiedEndpoint, setCopiedEndpoint] = useState<boolean>(false);
  const [mcpCheck, setMcpCheck] = useState<McpHealthCheckState>({ status: 'idle' });

  const allHarnesses = useMemo<MarketHarnessSummary[]>(() => {
    if (data.harnesses && data.harnesses.length > 0) {
      return data.harnesses;
    }
    return rankingHarnessFactory.catalogGuides().map((h) => ({
      id: h.id,
      display_name: h.displayName,
      monogram: h.monogram,
      color_hex: h.colorHex,
      category: h.category,
      category_slug: h.categorySlug,
      sync_transport: h.syncTransport,
      config_path: h.configPath,
      summary: h.summary,
      observed_live: false,
      rank_harness: null,
      turns: 0,
      completed_turns: 0,
      verified_ship_rate: 0,
      verified_token_cap: 0,
      verified_cap_share_pct: 0,
      raw_token_volume: 0,
      raw_token_share_pct: 0,
      fresh_prompt_tokens: 0,
      cached_prompt_tokens: 0,
      completion_tokens: 0,
      reasoning_tokens: 0,
      avg_kv_cache_hit_rate: 0,
      median_p50_ms: 0,
      p95_ms: 0,
      verified_lines_changed: 0,
      tokens_per_turn: 0,
      velocity_score: 0,
      failure_waste_tax_pct: null,
      metered_usd_total: 0,
      unique_models_count: 0,
      unique_providers_count: 0,
      top_models: [],
      top_providers: [],
      chart_series: [],
    }));
  }, [data.harnesses]);

  const observedHarnesses = useMemo(
    () => allHarnesses.filter((h) => h.observed_live),
    [allHarnesses],
  );

  const totals = useMemo(() => {
    const rawTokens = allHarnesses.reduce((s, h) => s + h.raw_token_volume, 0);
    const verifiedCap = allHarnesses.reduce((s, h) => s + h.verified_token_cap, 0);
    const turns = allHarnesses.reduce((s, h) => s + h.turns, 0);
    const externalRaw = allHarnesses
      .filter((h) => h.id !== 'heav3ns-code')
      .reduce((s, h) => s + h.raw_token_volume, 0);
    const externalSharePct = rawTokens > 0 ? (externalRaw / rawTokens) * 100 : 0;
    const leader = observedHarnesses[0] ?? null;
    return { rawTokens, verifiedCap, turns, externalSharePct, leader };
  }, [allHarnesses, observedHarnesses]);

  const filteredHarnesses = useMemo(() => {
    const q = query.trim().toLowerCase();
    const rows = allHarnesses.filter((h) => {
      if (filterMode === 'live' && !h.observed_live) return false;
      if (
        filterMode !== 'all' &&
        filterMode !== 'live' &&
        h.category_slug !== filterMode
      ) {
        return false;
      }
      if (q) {
        const hay = `${h.display_name} ${h.id} ${h.category} ${h.sync_transport} ${h.config_path}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });

    return [...rows].sort((a, b) => {
      if (a.observed_live !== b.observed_live) {
        return a.observed_live ? -1 : 1;
      }
      const av = a[sortKey];
      const bv = b[sortKey];
      if (bv !== av) return bv - av;
      return a.display_name.localeCompare(b.display_name);
    });
  }, [allHarnesses, filterMode, query, sortKey]);

  const donutSlices = useMemo(
    () =>
      observedHarnesses.map((h) => ({
        id: h.id,
        label: h.display_name,
        sublabel: `${h.turns} turns`,
        value: h.raw_token_volume,
        color: h.color_hex,
      })),
    [observedHarnesses],
  );

  const barItems = useMemo(
    () =>
      observedHarnesses.map((h) => ({
        id: h.id,
        label: h.display_name,
        sublabel: `${(h.verified_ship_rate * 100).toFixed(0)}% ship · ${Math.round(h.avg_kv_cache_hit_rate * 100)}% cache`,
        value: h.verified_token_cap,
        formattedValue: `${formatCompactTokens(h.verified_token_cap)} vTOK`,
        color: h.color_hex,
      })),
    [observedHarnesses],
  );

  const setupSnippet = useMemo(
    () =>
      rankingHarnessFactory.buildSetupSnippet(selectedHarnessId, {
        endpointUrl: MCP_ENDPOINT,
        customHarnessSlug: selectedHarnessId === 'custom-mcp' ? customSlug : undefined,
        bearerToken: bearerToken.trim() || undefined,
      }),
    [selectedHarnessId, customSlug, bearerToken],
  );

  const selectedGuide = useMemo(
    () => rankingHarnessFactory.getGuide(selectedHarnessId),
    [selectedHarnessId],
  );

  const groupedFactoryGuides = useMemo(() => {
    const guides = rankingHarnessFactory.catalogGuides();
    return CATEGORY_ORDER.map((cat) => ({
      cat,
      label: CATEGORY_LABELS[cat],
      items: guides.filter((g) => g.categorySlug === cat),
    })).filter((g) => g.items.length > 0);
  }, []);

  const copySnippet = async () => {
    try {
      await navigator.clipboard.writeText(setupSnippet.code);
      setCopiedSnippet(true);
      setTimeout(() => setCopiedSnippet(false), 1800);
    } catch {
      // Ignore clipboard errors
    }
  };

  const copyEndpoint = async () => {
    try {
      await navigator.clipboard.writeText(MCP_ENDPOINT);
      setCopiedEndpoint(true);
      setTimeout(() => setCopiedEndpoint(false), 1800);
    } catch {
      // Ignore clipboard errors
    }
  };

  const runLiveMcpProbe = async () => {
    setMcpCheck({ status: 'testing' });
    const t0 = performance.now();
    try {
      const initRes = await fetch('/mcp', {
        method: 'POST',
        headers: {
          'content-type': 'application/json',
          accept: 'application/json',
          'x-meowacc-harness': selectedHarnessId,
        },
        body: JSON.stringify({
          jsonrpc: '2.0',
          id: 1,
          method: 'initialize',
          params: {
            protocolVersion: '2025-03-26',
            clientInfo: { name: 'meowacc-web-probe', version: '1.0.0' },
          },
        }),
      });
      if (!initRes.ok) {
        throw new Error(`HTTP ${initRes.status}`);
      }
      const initJson = (await initRes.json()) as {
        result?: { protocolVersion?: string; serverInfo?: { name?: string } };
      };
      const toolsRes = await fetch('/mcp', {
        method: 'POST',
        headers: {
          'content-type': 'application/json',
          accept: 'application/json',
        },
        body: JSON.stringify({
          jsonrpc: '2.0',
          id: 2,
          method: 'tools/list',
          params: {},
        }),
      });
      if (!toolsRes.ok) {
        throw new Error(`tools/list HTTP ${toolsRes.status}`);
      }
      const toolsJson = (await toolsRes.json()) as {
        result?: { tools?: Array<{ name: string; description: string }> };
      };
      const elapsed = Math.round(performance.now() - t0);
      setMcpCheck({
        status: 'ok',
        latencyMs: elapsed,
        protocolVersion: initJson.result?.protocolVersion ?? '2025-03-26',
        serverName: initJson.result?.serverInfo?.name ?? 'meowacc-telemetry-mcp',
        tools: toolsJson.result?.tools ?? [],
      });
    } catch (err) {
      setMcpCheck({
        status: 'error',
        error: err instanceof Error ? err.message : 'Unable to reach /mcp',
      });
    }
  };

  const jumpToSyncHarness = (harnessId: string) => {
    setSelectedHarnessId(harnessId);
    const el = document.getElementById('mcp-sync');
    if (el) {
      el.scrollIntoView({ behavior: 'smooth', block: 'start' });
    }
  };

  return (
    <main id="main" className="cmc-page">
      {/* Global Ecosystem Ribbon */}
      <div className="cmc-ribbon" role="region" aria-label="Harness ecosystem ribbon">
        <div className="cmc-ribbon__inner">
          <div className="cmc-ribbon__metrics">
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Harnesses:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--accent">
                {observedHarnesses.length} live / {allHarnesses.length} Factory
              </span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Ecosystem Volume:</span>
              <span className="cmc-ribbon__v">{formatCompactTokens(totals.rawTokens)} tok</span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Leader:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--up">
                {totals.leader
                  ? `${totals.leader.display_name} (${totals.leader.raw_token_share_pct.toFixed(1)}%)`
                  : '—'}
              </span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">External MCP:</span>
              <span className="cmc-ribbon__v">{totals.externalSharePct.toFixed(1)}%</span>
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
        {/* Page Header */}
        <header className="cmc-head">
          <div>
            <h1 className="cmc-head__title">AI Coding Harness Token Rankings &amp; MCP Sync</h1>
            <p className="cmc-head__lede">
              Real-time token throughput, Verified Token Cap (vTOK), and KV-cache discipline across
              native <strong>HEAV3NS-CODE</strong> and external coding harnesses connected over the
              MEOW/ACC Streamable HTTP MCP server.
            </p>
          </div>
          <div className="cmc-head__actions">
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
            <a href="#mcp-sync" className="cmc-action-btn cmc-action-btn--pink">
              Connect Your Harness (MCP)
            </a>
          </div>
        </header>

        {/* 4 Bento KPI Plates */}
        <section className="cmc-bento" aria-label="Harness ecosystem overview">
          <article className="cmc-plate">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">Ecosystem Tokens Processed</h2>
              <span className="cmc-plate__badge cmc-plate__badge--up">
                {totals.turns.toLocaleString()} turns
              </span>
            </div>
            <div className="cmc-plate__big">
              {formatCompactTokens(totals.rawTokens)}
              <span className="cmc-plate__unit">tok</span>
            </div>
            <div className="cmc-plate__foot">
              <span>
                Verified Cap <strong>{formatCompactTokens(totals.verifiedCap)} vTOK</strong>
              </span>
              <span>
                Yield{' '}
                <strong>
                  {totals.rawTokens > 0
                    ? `${((totals.verifiedCap / totals.rawTokens) * 100).toFixed(1)}%`
                    : '—'}
                </strong>
              </span>
            </div>
          </article>

          <article className="cmc-plate">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">Top Token Harness</h2>
              <span className="cmc-plate__badge cmc-plate__badge--up">#1 Volume</span>
            </div>
            <div className="cmc-plate__big" style={{ fontSize: '1.45rem' }}>
              {totals.leader ? totals.leader.display_name : 'Awaiting Sync'}
            </div>
            <div className="cmc-plate__foot">
              <span>
                Share{' '}
                <strong>
                  {totals.leader ? `${totals.leader.raw_token_share_pct.toFixed(1)}%` : '—'}
                </strong>
              </span>
              <span>
                Ship %{' '}
                <strong>
                  {totals.leader
                    ? `${(totals.leader.verified_ship_rate * 100).toFixed(1)}%`
                    : '—'}
                </strong>
              </span>
            </div>
          </article>

          <article className="cmc-plate">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">Harness Factory Coverage</h2>
              <span className="cmc-plate__badge cmc-plate__badge--neutral">6 Families</span>
            </div>
            <div className="cmc-plate__big">
              {observedHarnesses.length}
              <span className="cmc-plate__unit">/ {allHarnesses.length} live</span>
            </div>
            <div className="cmc-plate__foot">
              <span>
                External MCP Share <strong>{totals.externalSharePct.toFixed(1)}%</strong>
              </span>
              <span>Custom slugs supported</span>
            </div>
          </article>

          <article className="cmc-plate">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">Live MCP Endpoint</h2>
              <button
                type="button"
                className="cmc-cols-popover__reset"
                onClick={() => void copyEndpoint()}
              >
                {copiedEndpoint ? 'Copied URL' : 'Copy URL'}
              </button>
            </div>
            <code className="cmc-mcp-endpoint-code">{MCP_ENDPOINT}</code>
            <div className="cmc-plate__foot">
              <span>MCP 2025-03-26 Streamable HTTP</span>
              <span style={{ color: '#5ce67e', fontWeight: 700 }}>Zero-PII Firewall</span>
            </div>
          </article>
        </section>

        {/* Dual Visual Storytelling Charts */}
        <section className="cmc-charts-grid" aria-label="Harness ecosystem token charts">
          <div className="cmc-plate">
            <InteractiveDonutChart
              title="Token Volume Share by Coding Harness"
              badge={`${observedHarnesses.length} Live`}
              slices={donutSlices}
              centerLabel="Raw Tokens"
              formatValue={(v) => `${formatCompactTokens(Math.round(v))} tok`}
            />
          </div>
          <div className="cmc-plate">
            <HorizontalRankBarChart
              title="Verified Token Cap (vTOK) by Harness"
              badge="Ship-Weighted"
              items={barItems}
            />
          </div>
        </section>

        {/* Filter Toolbar */}
        <div className="cmc-toolbar">
          <div className="cmc-cat-pills" role="tablist" aria-label="Filter harnesses">
            {(
              [
                ['all', `All (${allHarnesses.length})`],
                ['live', `Observed Live (${observedHarnesses.length})`],
                ['cli_agent', 'CLI Agents'],
                ['ai_ide', 'AI IDEs'],
                ['ide_extension', 'IDE Extensions'],
                ['cloud_agent', 'Cloud Agents'],
                ['native_runtime', 'Native Runtime'],
              ] as const
            ).map(([id, label]) => (
              <button
                key={id}
                type="button"
                role="tab"
                aria-selected={filterMode === id}
                className={`cmc-pill ${filterMode === id ? 'is-active' : ''}`}
                onClick={() => startTransition(() => setFilterMode(id))}
              >
                {label}
              </button>
            ))}
          </div>

          <div className="cmc-tools-right">
            <div className="cmc-search">
              <input
                id="cmc-harness-search"
                name="harnessSearch"
                type="search"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="Search harness or config..."
                aria-label="Search harnesses"
              />
            </div>
            <select
              aria-label="Sort harnesses by"
              className="cmc-select"
              value={sortKey}
              onChange={(e) => setSortKey(e.target.value as HarnessSortKey)}
            >
              <option value="raw_token_volume">Sort: Raw Tokens</option>
              <option value="verified_token_cap">Sort: Verified Cap</option>
              <option value="verified_ship_rate">Sort: Verified Ship %</option>
              <option value="avg_kv_cache_hit_rate">Sort: KV-Cache %</option>
              <option value="tokens_per_turn">Sort: Avg Tok / Turn</option>
              <option value="turns">Sort: Turns</option>
            </select>
          </div>
        </div>

        {/* CoinMarketCap Harness Leaderboard Table */}
        <section
          className={`cmc-table-plate ${isWindowPending ? 'is-updating' : ''}`}
          aria-label="AI coding harness rankings table"
        >
          <div className="cmc-table-scroll">
            <table className="cmc-table" style={{ minWidth: 980 }}>
              <thead>
                <tr>
                  <th className="cmc-col-rank">#</th>
                  <th className="is-left">Coding Harness</th>
                  <th>Raw Tokens</th>
                  <th>Verified Cap</th>
                  <th>Share %</th>
                  <th>Ship %</th>
                  <th>KV-Cache</th>
                  <th>Tok / Turn</th>
                  <th>p50 Latency</th>
                  <th className="is-left">Top Model</th>
                  <th>MCP Sync</th>
                </tr>
              </thead>
              <tbody>
                {filteredHarnesses.map((h) => (
                  <tr key={h.id} className="cmc-row">
                    <td className="cmc-col-rank">
                      {h.rank_harness != null ? (
                        <span className="cmc-rank-num">{h.rank_harness}</span>
                      ) : (
                        <span className="cmc-cell-sub">—</span>
                      )}
                    </td>
                    <td className="is-left">
                      <div className="cmc-asset" style={{ minWidth: 215 }}>
                        <span
                          className="cmc-monogram"
                          style={{ background: h.color_hex }}
                          aria-hidden="true"
                        >
                          {h.monogram}
                        </span>
                        <div className="cmc-asset__copy">
                          <span className="cmc-asset__name">{h.display_name}</span>
                          <div className="cmc-asset__sub">
                            <span className="cmc-tag">{h.category}</span>
                            <span className="cmc-cell-sub">{h.sync_transport}</span>
                          </div>
                        </div>
                      </div>
                    </td>
                    <td>
                      <div className="cmc-cell-stack">
                        <span className="cmc-cell-primary">
                          {h.observed_live ? `${formatCompactTokens(h.raw_token_volume)} tok` : '—'}
                        </span>
                        <span className="cmc-cell-sub">
                          {h.observed_live ? `${h.turns.toLocaleString()} turns` : 'Ready'}
                        </span>
                      </div>
                    </td>
                    <td>
                      <span className="cmc-cell-primary">
                        {h.observed_live
                          ? `${formatCompactTokens(h.verified_token_cap)} vTOK`
                          : '—'}
                      </span>
                    </td>
                    <td>
                      <span className="cmc-cell-primary">
                        {h.observed_live ? `${h.raw_token_share_pct.toFixed(1)}%` : '0.0%'}
                      </span>
                    </td>
                    <td>
                      <span
                        className="cmc-cell-primary"
                        style={{
                          color:
                            !h.observed_live
                              ? undefined
                              : h.verified_ship_rate >= 0.85
                                ? '#5ce67e'
                                : h.verified_ship_rate >= 0.7
                                  ? '#ffb340'
                                  : '#ff6f8d',
                        }}
                      >
                        {h.observed_live ? `${(h.verified_ship_rate * 100).toFixed(1)}%` : '—'}
                      </span>
                    </td>
                    <td>
                      <span className="cmc-cell-primary">
                        {h.observed_live ? `${Math.round(h.avg_kv_cache_hit_rate * 100)}%` : '—'}
                      </span>
                    </td>
                    <td>
                      <span className="cmc-cell-primary">
                        {h.observed_live ? formatCompactTokens(h.tokens_per_turn) : '—'}
                      </span>
                    </td>
                    <td>
                      <span className="cmc-cell-primary">
                        {h.observed_live && h.median_p50_ms > 0
                          ? formatLatencyMs(h.median_p50_ms)
                          : '—'}
                      </span>
                    </td>
                    <td className="is-left">
                      {h.top_models[0] ? (
                        <Link
                          href={`/models/${h.top_models[0].slug}`}
                          className="cmc-asset__name cmc-asset__name-link"
                          style={{ fontSize: '0.8rem' }}
                        >
                          {h.top_models[0].display_name}
                        </Link>
                      ) : (
                        <span className="cmc-cell-sub">{h.config_path}</span>
                      )}
                    </td>
                    <td>
                      <button
                        type="button"
                        className="cmc-cols-popover__reset"
                        onClick={() => jumpToSyncHarness(h.id)}
                      >
                        {h.id === 'heav3ns-code' ? 'Native' : 'Setup MCP'}
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>

        {/* Interactive MCP Harness Sync Studio */}
        <section
          id="mcp-sync"
          className="cmc-plate cmc-story-anchor cmc-mcp-studio"
          aria-label="Connect any external coding harness via MCP"
        >
          <div className="cmc-plate__head">
            <div>
              <h2 className="cmc-plate__title">
                Sync Any External Coding Harness via MEOW/ACC MCP Server
              </h2>
              <p className="cmc-story-sub">
                Connect Claude Code, Cursor, Codex CLI, Windsurf, Antigravity, Cline, Roo Code,
                OpenCode, Zed AI, Aider, or your own custom agent directly to{' '}
                <code>{MCP_ENDPOINT}</code>. No SDK required.
              </p>
            </div>
            <button
              type="button"
              className="cmc-action-btn cmc-action-btn--pink"
              onClick={() => void runLiveMcpProbe()}
              disabled={mcpCheck.status === 'testing'}
            >
              {mcpCheck.status === 'testing' ? 'Probing /mcp...' : 'Test Live MCP Server'}
            </button>
          </div>

          {/* Live MCP Health & Tool Discovery Output */}
          {mcpCheck.status === 'ok' && (
            <div className="cmc-story-callout" style={{ borderLeftColor: '#30d158' }}>
              <strong>
                Connected to {mcpCheck.serverName} · MCP {mcpCheck.protocolVersion} ·{' '}
                {mcpCheck.latencyMs}ms roundtrip ({mcpCheck.tools?.length ?? 0} live tools)
              </strong>
              <p>
                Tools discovered:{' '}
                {(mcpCheck.tools ?? []).map((t) => t.name).join(' · ')}
              </p>
            </div>
          )}
          {mcpCheck.status === 'error' && (
            <div className="cmc-story-callout" style={{ borderLeftColor: '#ff5c7c' }}>
              <strong>Live MCP Probe Failed</strong>
              <p>{mcpCheck.error}</p>
            </div>
          )}

          {/* Harness Family Picker */}
          <div className="cmc-mcp-families">
            {groupedFactoryGuides.map((group) => (
              <div key={group.cat} className="cmc-mcp-family-row">
                <span className="cmc-mcp-family-row__label">{group.label}</span>
                <div className="cmc-mcp-family-row__pills">
                  {group.items.map((g) => (
                    <button
                      key={g.id}
                      type="button"
                      className={`cmc-radar-peer-btn ${selectedHarnessId === g.id ? 'is-active' : ''}`}
                      onClick={() => setSelectedHarnessId(g.id)}
                    >
                      <span
                        className="cmc-mcp-dot"
                        style={{ background: g.colorHex }}
                        aria-hidden="true"
                      />
                      {g.displayName}
                    </button>
                  ))}
                </div>
              </div>
            ))}
          </div>

          {/* Optional Custom Slug & Org Token Inputs + Generated Copy-Paste Config */}
          <div className="cmc-mcp-studio-grid">
            <div className="cmc-mcp-config-pane">
              <div className="cmc-plate__head" style={{ marginBottom: 8 }}>
                <div>
                  <strong style={{ color: '#ffffff', fontSize: '0.9rem' }}>
                    {setupSnippet.title}
                  </strong>
                  <div className="cmc-cell-sub">{setupSnippet.fileHint}</div>
                </div>
                <button
                  type="button"
                  className="cmc-cols-popover__reset"
                  onClick={() => void copySnippet()}
                >
                  {copiedSnippet ? 'Copied Config' : 'Copy Config'}
                </button>
              </div>
              <pre className="cmc-code-block cmc-code-block--mcp">{setupSnippet.code}</pre>
              <p className="cmc-story-sub" style={{ marginTop: 8 }}>
                {setupSnippet.postNote}
              </p>
            </div>

            <div className="cmc-mcp-options-pane">
              <div className="cmc-mcp-meta-card">
                <strong>{selectedGuide.displayName}</strong>
                <p>{selectedGuide.summary}</p>
                <div className="cmc-mcp-meta-tags">
                  <span className="cmc-tag">{selectedGuide.category}</span>
                  <span className="cmc-tag cmc-tag--venues">{selectedGuide.syncTransport}</span>
                </div>
              </div>

              {selectedHarnessId === 'custom-mcp' && (
                <div className="cmc-mcp-field">
                  <label htmlFor="cmc-custom-harness-slug">Custom Harness Slug</label>
                  <input
                    id="cmc-custom-harness-slug"
                    type="text"
                    placeholder="e.g. acme-code-agent"
                    value={customSlug}
                    onChange={(e) => setCustomSlug(e.target.value)}
                  />
                </div>
              )}

              <div className="cmc-mcp-field">
                <label htmlFor="cmc-mcp-bearer-token">
                  Optional Seat / Desk Token (stays local in snippet)
                </label>
                <input
                  id="cmc-mcp-bearer-token"
                  type="password"
                  placeholder="Optional for org seat attribution"
                  value={bearerToken}
                  onChange={(e) => setBearerToken(e.target.value)}
                />
              </div>

              <div className="cmc-mcp-privacy-box">
                <strong>Zero-PII Privacy Firewall Enforced on /mcp</strong>
                <ul>
                  <li>
                    <strong>Accepted:</strong> harness slug, provider, model, token counts, latency
                    ms, lines added/removed, ship outcome.
                  </li>
                  <li>
                    <strong>Hard-Rejected:</strong> prompts, source code, file paths, emails, API
                    keys, or synthetic test harnesses.
                  </li>
                </ul>
              </div>
            </div>
          </div>
        </section>
      </div>
    </main>
  );
}
