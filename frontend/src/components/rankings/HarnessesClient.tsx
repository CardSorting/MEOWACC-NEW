// [LAYER: UI]
'use client';

import { Fragment, startTransition, useMemo, useState } from 'react';
import Link from 'next/link';
import { useMarketData } from '@/rankings/useMarketData';
import type { RankingWindow } from '@/rankings/types';
import type { MarketHarnessSummary } from '@/rankings/marketTypes';
import {
  classifyHarnessClientPreview,
  rankingHarnessFactory,
  type HarnessCategorySlug,
} from '@/rankings/harnesses';
import { rankingProviderFactory } from '@/rankings/factory';
import { canonicalModelSlugClient } from '@/rankings/marketTypes';
import { deriveModelTicker, formatCompactTokens, formatLatencyMs } from '@/rankings/tokenomics';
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

interface LiveClassifierCheckState {
  status: 'idle' | 'testing' | 'ok' | 'error';
  latencyMs?: number;
  harnessId?: string;
  harnessVersion?: string;
  harnessSource?: string;
  harnessConfidence?: number;
  providerId?: string;
  providerSource?: string;
  sanitizedApiHost?: string;
  inferredBillingKind?: string;
  evidenceCount?: number;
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
  const [expandedHarnessId, setExpandedHarnessId] = useState<string | null>('heav3ns-code');

  // Interactive MCP Sync Studio state
  const [selectedHarnessId, setSelectedHarnessId] = useState<string>('claude-code');
  const [customSlug, setCustomSlug] = useState<string>('');
  const [bearerToken, setBearerToken] = useState<string>('');
  const [previewModel, setPreviewModel] = useState<string>('claude-sonnet-4.5');
  const [previewProviderOverride, setPreviewProviderOverride] = useState<string>('');
  const [previewClientSignal, setPreviewClientSignal] = useState<string>('');
  const [previewApiHost, setPreviewApiHost] = useState<string>('');
  const [previewToolsCsv, setPreviewToolsCsv] = useState<string>('');
  const [copiedSnippet, setCopiedSnippet] = useState<boolean>(false);
  const [copiedEndpoint, setCopiedEndpoint] = useState<boolean>(false);
  const [mcpCheck, setMcpCheck] = useState<McpHealthCheckState>({ status: 'idle' });
  const [liveClassifier, setLiveClassifier] = useState<LiveClassifierCheckState>({ status: 'idle' });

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
      provider_strategy: h.providerStrategy,
      provider_strategy_label: h.providerStrategyLabel,
      native_providers: h.nativeProviders,
      supports_byok: h.supportsByok,
      supports_local_models: h.supportsLocalModels,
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
      provider_breakdown: [],
      provider_model_matrix: [],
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

  const attributionPreview = useMemo(() => {
    const guides = rankingHarnessFactory.catalogGuides();
    const headerFallback =
      selectedHarnessId === 'custom-mcp' && customSlug.trim()
        ? rankingHarnessFactory.normalizeId(customSlug)
        : selectedGuide.id;
    const classified = classifyHarnessClientPreview({
      guides,
      explicitHeader: headerFallback,
      clientSignal: previewClientSignal,
      toolsCsv: previewToolsCsv,
    });
    const effHarness = classified.harnessId;
    const providerCls = rankingHarnessFactory.classifyProviderForHarnessAndModel(
      effHarness,
      previewProviderOverride || undefined,
      previewModel || 'claude-sonnet-4.5',
      previewApiHost || undefined,
    );
    const inferredProviderId = providerCls.providerId;
    const provGuide = rankingProviderFactory
      .catalogGuides()
      .find((g) => g.id === inferredProviderId);
    const modelSlug = canonicalModelSlugClient(previewModel || 'claude-sonnet-4.5');
    const ticker = deriveModelTicker(inferredProviderId, previewModel || 'claude-sonnet-4.5');
    return {
      harnessId: effHarness,
      harnessVersion: classified.harnessVersion,
      classificationSource: classified.source,
      confidencePct: Math.round(classified.confidence * 100),
      providerId: inferredProviderId,
      providerSource: providerCls.source,
      providerConfidencePct: Math.round(providerCls.confidence * 100),
      sanitizedApiHost: providerCls.sanitizedApiHost,
      providerLabel: provGuide?.displayName ?? inferredProviderId,
      providerColor: provGuide?.accent.colorHex ?? '#4c73ff',
      modelSlug,
      ticker,
    };
  }, [
    customSlug,
    previewApiHost,
    previewClientSignal,
    previewModel,
    previewProviderOverride,
    previewToolsCsv,
    selectedGuide.id,
    selectedHarnessId,
  ]);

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

  const runLiveClassifierCheck = async () => {
    setLiveClassifier({ status: 'testing' });
    const t0 = performance.now();
    try {
      const sig = previewClientSignal.trim();
      const isUa = sig.includes('/');
      const isExt = sig.includes('.') && !sig.includes(' ') && !isUa;
      const isEnv = /^[A-Z][A-Z0-9_]{3,}$/.test(sig);
      const args: Record<string, unknown> = {
        model: previewModel.trim() || 'claude-sonnet-4.5',
      };
      if (previewApiHost.trim()) args.api_host = previewApiHost.trim();
      if (previewProviderOverride.trim()) args.provider = previewProviderOverride.trim();
      const parsedTools = previewToolsCsv
        .split(',')
        .map((t) => t.trim())
        .filter(Boolean);
      if (parsedTools.length > 0) args.tools_used = parsedTools;
      if (sig) {
        if (isExt) args.extension_id = sig;
        else if (isEnv) args.env_marker = sig;
        else if (isUa) args.user_agent = sig;
        else args.client_name = sig;
      } else if (parsedTools.length === 0) {
        args.harness =
          selectedHarnessId === 'custom-mcp' && customSlug.trim()
            ? customSlug.trim()
            : selectedGuide.id;
      }

      const res = await fetch('/mcp', {
        method: 'POST',
        headers: {
          'content-type': 'application/json',
          accept: 'application/json',
        },
        body: JSON.stringify({
          jsonrpc: '2.0',
          id: 99,
          method: 'tools/call',
          params: {
            name: 'classify_harness_context',
            arguments: args,
          },
        }),
      });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const json = (await res.json()) as {
        result?: {
          structuredContent?: {
            classification?: {
              harness_id?: string;
              harness_version?: string;
              source?: string;
              confidence?: number;
              evidence_chain?: Array<{ harness_id: string; source: string }>;
            };
            provider_classification?: {
              provider_id?: string;
              source?: string;
              sanitized_api_host?: string;
              inferred_billing_kind?: string;
            };
          };
        };
      };
      const sc = json.result?.structuredContent;
      setLiveClassifier({
        status: 'ok',
        latencyMs: Math.round(performance.now() - t0),
        harnessId: sc?.classification?.harness_id ?? 'custom-mcp',
        harnessVersion: sc?.classification?.harness_version ?? '',
        harnessSource: sc?.classification?.source ?? 'fallback',
        harnessConfidence: Math.round((sc?.classification?.confidence ?? 0) * 100),
        providerId: sc?.provider_classification?.provider_id ?? '',
        providerSource: sc?.provider_classification?.source ?? '',
        sanitizedApiHost: sc?.provider_classification?.sanitized_api_host ?? '',
        inferredBillingKind: sc?.provider_classification?.inferred_billing_kind ?? '',
        evidenceCount: sc?.classification?.evidence_chain?.length ?? 0,
      });
    } catch (err) {
      setLiveClassifier({
        status: 'error',
        error: err instanceof Error ? err.message : 'Unable to reach /mcp classifier',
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
                name="harnessFilterQuery"
                type="search"
                autoComplete="off"
                data-lpignore="true"
                data-1p-ignore="true"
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
            <table className="cmc-table" style={{ minWidth: 1040 }}>
              <thead>
                <tr>
                  <th className="cmc-col-rank">#</th>
                  <th className="is-left">Coding Harness</th>
                  <th>Raw Tokens</th>
                  <th>Verified Cap</th>
                  <th>Share %</th>
                  <th>Ship %</th>
                  <th>KV-Cache</th>
                  <th>p50</th>
                  <th className="is-left">Primary Provider &amp; Model</th>
                  <th>Routing / MCP</th>
                </tr>
              </thead>
              <tbody>
                {filteredHarnesses.map((h) => {
                  const topProv = h.provider_breakdown?.[0] ?? null;
                  const topPair = h.provider_model_matrix?.[0] ?? null;
                  const isExpanded = expandedHarnessId === h.id && h.observed_live;
                  return (
                    <Fragment key={h.id}>
                      <tr className="cmc-row">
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
                              <Link
                                href={`/harnesses/${h.id}`}
                                className="cmc-asset__name cmc-asset__name-link"
                              >
                                {h.display_name}
                              </Link>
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
                              {h.observed_live
                                ? `${formatCompactTokens(h.raw_token_volume)} tok`
                                : '—'}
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
                              color: !h.observed_live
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
                            {h.observed_live && h.median_p50_ms > 0
                              ? formatLatencyMs(h.median_p50_ms)
                              : '—'}
                          </span>
                        </td>
                        <td className="is-left">
                          {topPair && topProv ? (
                            <div className="cmc-harness-pm-cell">
                              <div className="cmc-harness-pm-cell__row">
                                <span
                                  className="cmc-mcp-dot"
                                  style={{ background: topProv.provider_color }}
                                  aria-hidden="true"
                                />
                                <Link
                                  href={`/providers/${topProv.provider}`}
                                  className="cmc-asset__name cmc-asset__name-link"
                                  style={{ fontSize: '0.79rem' }}
                                >
                                  {topProv.provider_display_name}
                                </Link>
                                <span className="cmc-cell-sub">
                                  ({topProv.raw_token_share_pct.toFixed(0)}%)
                                </span>
                              </div>
                              <div className="cmc-harness-pm-cell__row">
                                <Link
                                  href={`/models/${topPair.model_slug}`}
                                  className="cmc-cell-sub cmc-asset__name-link"
                                  style={{ color: '#c4d2ff', fontWeight: 700 }}
                                >
                                  {topPair.model_display_name}
                                </Link>
                                <span className="cmc-cell-sub">
                                  {topPair.raw_token_share_pct.toFixed(0)}%
                                  {h.unique_models_count > 1
                                    ? ` · +${h.unique_models_count - 1} models`
                                    : ''}
                                </span>
                              </div>
                            </div>
                          ) : (
                            <div className="cmc-harness-pm-cell">
                              <span className="cmc-cell-sub" style={{ color: '#c4d2ff' }}>
                                {h.provider_strategy_label ?? 'Multi-Provider'}
                              </span>
                              <span className="cmc-cell-sub">
                                {(h.native_providers ?? []).slice(0, 3).join(', ') || h.config_path}
                              </span>
                            </div>
                          )}
                        </td>
                        <td>
                          <div className="cmc-harness-actions">
                            {h.observed_live && (
                              <button
                                type="button"
                                className="cmc-cols-popover__reset"
                                onClick={() =>
                                  setExpandedHarnessId((prev) => (prev === h.id ? null : h.id))
                                }
                              >
                                {isExpanded ? 'Hide Mix' : 'Provider Mix'}
                              </button>
                            )}
                            <button
                              type="button"
                              className="cmc-cols-popover__reset"
                              onClick={() => jumpToSyncHarness(h.id)}
                            >
                              {h.id === 'heav3ns-code' ? 'Native' : 'Setup MCP'}
                            </button>
                          </div>
                        </td>
                      </tr>

                      {isExpanded && (
                        <tr className="cmc-drawer-row">
                          <td colSpan={10}>
                            <div className="cmc-harness-drawer">
                              <div className="cmc-harness-drawer__col">
                                <div className="cmc-harness-drawer__head">
                                  <strong>
                                    Providers Routed by {h.display_name} (
                                    {h.provider_breakdown?.length ?? 0})
                                  </strong>
                                  <Link
                                    href={`/harnesses/${h.id}`}
                                    style={{ color: '#ff8bc3', textDecoration: 'none', fontWeight: 700, fontSize: '0.78rem' }}
                                  >
                                    Full Harness Page →
                                  </Link>
                                </div>
                                <div className="cmc-hbar-list">
                                  {(h.provider_breakdown ?? []).map((p) => (
                                    <div key={p.provider} className="cmc-hbar-row">
                                      <div className="cmc-hbar-head">
                                        <Link
                                          href={`/providers/${p.provider}`}
                                          className="cmc-hbar-label"
                                        >
                                          {p.provider_display_name} ({p.unique_models_count}{' '}
                                          {p.unique_models_count === 1 ? 'model' : 'models'})
                                        </Link>
                                        <span className="cmc-hbar-val">
                                          <strong>{formatCompactTokens(p.raw_token_volume)}</strong>
                                          <small>
                                            {p.raw_token_share_pct.toFixed(1)}% ·{' '}
                                            {(p.verified_ship_rate * 100).toFixed(0)}% ship
                                          </small>
                                        </span>
                                      </div>
                                      <div className="cmc-hbar-track">
                                        <div
                                          className="cmc-hbar-fill"
                                          style={{
                                            width: `${Math.max(4, p.raw_token_share_pct)}%`,
                                            background: p.provider_color,
                                          }}
                                        />
                                      </div>
                                    </div>
                                  ))}
                                </div>
                              </div>

                              <div className="cmc-harness-drawer__col">
                                <div className="cmc-harness-drawer__head">
                                  <strong>
                                    Active Provider × Model Pairings (
                                    {h.provider_model_matrix?.length ?? 0})
                                  </strong>
                                  <span className="cmc-cell-sub">
                                    {h.verified_lines_changed.toLocaleString()} verified lines
                                  </span>
                                </div>
                                <div className="cmc-harness-pair-list">
                                  {(h.provider_model_matrix ?? []).slice(0, 6).map((pm) => (
                                    <div key={pm.key} className="cmc-harness-pair-row">
                                      <div className="cmc-harness-pair-row__left">
                                        <span
                                          className="cmc-monogram cmc-monogram--sm"
                                          style={{ background: pm.provider_color }}
                                        >
                                          {pm.provider_monogram}
                                        </span>
                                        <div>
                                          <Link
                                            href={`/models/${pm.model_slug}`}
                                            className="cmc-asset__name cmc-asset__name-link"
                                            style={{ fontSize: '0.8rem' }}
                                          >
                                            {pm.model_display_name}
                                          </Link>
                                          <div className="cmc-cell-sub">
                                            via{' '}
                                            <Link
                                              href={`/providers/${pm.provider}`}
                                              style={{ color: '#a8bcff', textDecoration: 'none' }}
                                            >
                                              {pm.provider_display_name}
                                            </Link>{' '}
                                            · {pm.turns} turns
                                          </div>
                                        </div>
                                      </div>
                                      <div className="cmc-harness-pair-row__right">
                                        <strong>
                                          {formatCompactTokens(pm.raw_token_volume)} tok
                                        </strong>
                                        <small>
                                          {pm.raw_token_share_pct.toFixed(1)}% ·{' '}
                                          {(pm.verified_ship_rate * 100).toFixed(0)}% ship ·{' '}
                                          {Math.round(pm.avg_kv_cache_hit_rate * 100)}% cache
                                        </small>
                                      </div>
                                    </div>
                                  ))}
                                </div>
                              </div>
                            </div>
                          </td>
                        </tr>
                      )}
                    </Fragment>
                  );
                })}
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
                  <span className="cmc-tag">{selectedGuide.providerStrategyLabel}</span>
                </div>
              </div>

              {/* Live Harness -> Provider -> Model Auto-Classifier Preview */}
              <div className="cmc-mcp-preview-box">
                <div className="cmc-mcp-preview-box__head">
                  <strong>10-Tier Harness &amp; 7-Tier Provider Auto-Classifier</strong>
                  <button
                    type="button"
                    className="cmc-cols-popover__reset"
                    onClick={() => void runLiveClassifierCheck()}
                    disabled={liveClassifier.status === 'testing'}
                  >
                    {liveClassifier.status === 'testing' ? 'Testing...' : 'Verify on /mcp'}
                  </button>
                </div>
                <div className="cmc-mcp-preview-inputs">
                  <input
                    id="cmc-mcp-preview-signal"
                    name="mcpPreviewClientSignal"
                    type="text"
                    autoComplete="off"
                    data-lpignore="true"
                    data-1p-ignore="true"
                    value={previewClientSignal}
                    onChange={(e) => setPreviewClientSignal(e.target.value)}
                    placeholder="clientInfo / Extension ID / UA / ENV"
                    aria-label="Test MCP clientInfo, extension ID, User-Agent, or env marker"
                  />
                  <input
                    id="cmc-mcp-preview-model"
                    name="mcpPreviewModel"
                    type="text"
                    autoComplete="off"
                    data-lpignore="true"
                    data-1p-ignore="true"
                    value={previewModel}
                    onChange={(e) => setPreviewModel(e.target.value)}
                    placeholder="Model (e.g. claude-sonnet-4.5)"
                    aria-label="Test model identifier for attribution preview"
                  />
                </div>
                <div className="cmc-mcp-preview-inputs" style={{ marginTop: 6 }}>
                  <input
                    id="cmc-mcp-preview-host"
                    name="mcpPreviewApiHost"
                    type="text"
                    autoComplete="off"
                    data-lpignore="true"
                    data-1p-ignore="true"
                    value={previewApiHost}
                    onChange={(e) => setPreviewApiHost(e.target.value)}
                    placeholder="API Host (e.g. openrouter.ai, localhost:11434)"
                    aria-label="Optional upstream API host for cross-provider disambiguation"
                  />
                  <input
                    id="cmc-mcp-preview-tools"
                    name="mcpPreviewTools"
                    type="text"
                    autoComplete="off"
                    data-lpignore="true"
                    data-1p-ignore="true"
                    value={previewToolsCsv}
                    onChange={(e) => setPreviewToolsCsv(e.target.value)}
                    placeholder="Tools CSV (e.g. switch_mode,new_task,apply_diff)"
                    aria-label="Optional comma-separated canonical tools for structural fingerprinting"
                  />
                </div>
                <div className="cmc-mcp-preview-samples">
                  {(
                    [
                      ['Roo + OpenRouter', 'rooveterinaryinc.roo-cline', 'claude-sonnet-4.5', 'https://openrouter.ai/api/v1', ''],
                      ['Claude + Bedrock', 'claude-code/1.0.24', 'us.anthropic.claude-sonnet-4-20250514-v1:0', '', ''],
                      ['Continue + Ollama', 'continue.continue', 'qwen3:32b', 'http://localhost:11434/v1', ''],
                      ['Tools Only -> Roo', '', 'deepseek/deepseek-r1:nitro', '', 'switch_mode,new_task,apply_diff'],
                      ['Droid + Env', 'FACTORY_DROID', 'gpt-5.6-terra', '', ''],
                    ] as const
                  ).map(([label, sig, mod, host, tools]) => (
                    <button
                      key={label}
                      type="button"
                      className="cmc-sim-preset"
                      style={{ fontSize: '0.7rem', padding: '3px 8px' }}
                      onClick={() => {
                        setPreviewClientSignal(sig);
                        setPreviewModel(mod);
                        setPreviewApiHost(host);
                        setPreviewToolsCsv(tools);
                        setPreviewProviderOverride('');
                        setLiveClassifier({ status: 'idle' });
                      }}
                    >
                      {label}
                    </button>
                  ))}
                  {(previewClientSignal || previewApiHost || previewToolsCsv) && (
                    <button
                      type="button"
                      className="cmc-cols-popover__reset"
                      onClick={() => {
                        setPreviewClientSignal('');
                        setPreviewApiHost('');
                        setPreviewToolsCsv('');
                        setLiveClassifier({ status: 'idle' });
                      }}
                    >
                      Clear
                    </button>
                  )}
                </div>
                <div className="cmc-mcp-preview-chain">
                  <span className="cmc-tag">
                    {attributionPreview.harnessId}
                    {attributionPreview.harnessVersion
                      ? ` v${attributionPreview.harnessVersion}`
                      : ''}
                  </span>
                  <span className="cmc-cell-sub">→</span>
                  <span
                    className="cmc-tag"
                    style={{
                      background: 'rgba(255,255,255,0.08)',
                      border: `1px solid ${attributionPreview.providerColor}`,
                      color: '#ffffff',
                    }}
                  >
                    {attributionPreview.providerLabel} ({attributionPreview.providerId})
                  </span>
                  <span className="cmc-cell-sub">→</span>
                  <span className="cmc-tag cmc-tag--venues">
                    {attributionPreview.ticker} · {attributionPreview.modelSlug}
                  </span>
                </div>
                <div
                  className="cmc-cell-sub"
                  style={{
                    marginTop: 6,
                    whiteSpace: 'normal',
                    overflowWrap: 'anywhere',
                    lineHeight: 1.45,
                  }}
                >
                  Harness: <strong>{attributionPreview.classificationSource}</strong> (
                  {attributionPreview.confidencePct}%) · Provider:{' '}
                  <strong>{attributionPreview.providerSource}</strong> (
                  {attributionPreview.providerConfidencePct}%)
                  {attributionPreview.sanitizedApiHost
                    ? ` · Host: ${attributionPreview.sanitizedApiHost}`
                    : ''}
                </div>
                {liveClassifier.status === 'ok' && (
                  <div
                    className="cmc-cell-sub"
                    style={{
                      marginTop: 6,
                      padding: '6px 8px',
                      borderRadius: 6,
                      background: 'rgba(48, 209, 88, 0.12)',
                      color: '#9cf2b2',
                      whiteSpace: 'normal',
                      overflowWrap: 'anywhere',
                      lineHeight: 1.45,
                    }}
                  >
                    Live /mcp server ({liveClassifier.latencyMs}ms):{' '}
                    <strong>{liveClassifier.harnessId}</strong>
                    {liveClassifier.harnessVersion ? ` v${liveClassifier.harnessVersion}` : ''} [
                    {liveClassifier.harnessSource} · {liveClassifier.harnessConfidence}%
                    {liveClassifier.evidenceCount ? ` · ${liveClassifier.evidenceCount} signals` : ''}] →{' '}
                    <strong>{liveClassifier.providerId}</strong> [{liveClassifier.providerSource}]
                    {liveClassifier.inferredBillingKind &&
                    liveClassifier.inferredBillingKind !== 'unknown'
                      ? ` · ${liveClassifier.inferredBillingKind}`
                      : ''}
                    {liveClassifier.sanitizedApiHost
                      ? ` via ${liveClassifier.sanitizedApiHost}`
                      : ''}
                  </div>
                )}
                {liveClassifier.status === 'error' && (
                  <div
                    className="cmc-cell-sub"
                    style={{
                      marginTop: 6,
                      color: '#ff8da1',
                      whiteSpace: 'normal',
                      overflowWrap: 'anywhere',
                      lineHeight: 1.45,
                    }}
                  >
                    Server check error: {liveClassifier.error}
                  </div>
                )}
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
                  name="mcpDeskTokenSnippet"
                  type="text"
                  autoComplete="off"
                  spellCheck={false}
                  data-lpignore="true"
                  data-1p-ignore="true"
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
