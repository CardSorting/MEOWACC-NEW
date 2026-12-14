// [LAYER: UI]
'use client';

import { useEffect, useMemo, useRef, useState } from 'react';
import { useRouter } from 'next/navigation';
import type { CanonicalModelAsset, ProviderExchangeEntry } from '@/rankings/marketTypes';
import { rankingHarnessFactory } from '@/rankings/harnesses';
import { SearchIcon } from './TokenomicsPrimitives';

interface OmniboxItem {
  id: string;
  group: 'Models' | 'Providers' | 'Coding Harnesses' | 'Navigation';
  title: string;
  badge: string;
  subtitle: string;
  color?: string;
  monogram?: string;
  href: string;
  keywords: string;
}

export function MarketOmnibox({
  assets,
  exchanges,
}: {
  assets: CanonicalModelAsset[];
  exchanges: ProviderExchangeEntry[];
}) {
  const router = useRouter();
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState('');
  const [cursor, setCursor] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName;
      const inInput = tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT';
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setOpen((v) => !v);
      } else if (e.key === '/' && !inInput && !open) {
        e.preventDefault();
        setOpen(true);
      } else if (e.key === 'Escape' && open) {
        e.preventDefault();
        setOpen(false);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [open]);

  useEffect(() => {
    if (open) {
      setQuery('');
      setCursor(0);
      setTimeout(() => inputRef.current?.focus(), 10);
    }
  }, [open]);

  const items = useMemo<OmniboxItem[]>(() => {
    const all: OmniboxItem[] = [
      ...assets.map((a) => ({
        id: `asset-${a.slug}`,
        group: 'Models' as const,
        title: a.display_name,
        badge: a.ticker,
        subtitle: `${Math.round(a.verified_ship_rate * 100)}% ship · ${a.zenith_velocity_score.toFixed(1)} vel · ${a.venue_count} ${a.venue_count === 1 ? 'venue' : 'venues'}`,
        color: a.primary_provider_color,
        monogram: a.primary_provider_monogram,
        href: `/models/${a.slug}`,
        keywords: `${a.display_name} ${a.ticker} ${a.slug} ${a.primary_provider_display_name} ${a.model_role}`.toLowerCase(),
      })),
      ...exchanges.map((ex) => ({
        id: `ex-${ex.id}`,
        group: 'Providers' as const,
        title: ex.display_name,
        badge: ex.observed_live ? `Live #${ex.rank_exchange}` : ex.billing_hint,
        subtitle: ex.observed_live
          ? `${ex.active_models_count} active models · ${ex.turns.toLocaleString()} turns · ${Math.round(ex.avg_kv_cache_hit_rate * 100)}% cache`
          : `${ex.catalog_models_count} catalog models · ${ex.wire_protocol}`,
        color: ex.color_hex,
        monogram: ex.monogram,
        href: `/providers/${ex.id}`,
        keywords: `${ex.display_name} ${ex.id} ${ex.monogram} ${ex.tier} ${ex.billing_hint} ${ex.catalog_model_ids.join(' ')}`.toLowerCase(),
      })),
      ...rankingHarnessFactory.catalogGuides().map((h) => ({
        id: `harness-${h.id}`,
        group: 'Coding Harnesses' as const,
        title: h.displayName,
        badge: h.category,
        subtitle: `${h.providerStrategyLabel} · ${h.nativeProviders.slice(0, 3).join(', ')} · ${h.syncTransport}`,
        color: h.colorHex,
        monogram: h.monogram,
        href: `/harnesses/${h.id}`,
        keywords: `${h.displayName} ${h.id} ${h.category} ${h.aliases.join(' ')} ${h.nativeProviders.join(' ')} mcp harness agent`.toLowerCase(),
      })),
      {
        id: 'nav-harnesses',
        group: 'Navigation',
        title: 'AI Coding Harnesses & MCP Sync',
        badge: `${rankingHarnessFactory.catalogGuides().length} Factory`,
        subtitle: '/harnesses · Token leaderboard by agent harness, provider×model matrix & live /mcp',
        href: '/harnesses',
        keywords: 'harnesses mcp claude code cursor codex cli windsurf cline roo aider opencode sync',
      },
      {
        id: 'nav-harness-trends',
        group: 'Navigation',
        title: 'Harness Pareto Trends & Frontiers',
        badge: '5 Trends',
        subtitle: '/harnesses/trends · Dedicated Pareto charts for cost, latency, KV-cache, yield & portability',
        href: '/harnesses/trends',
        keywords: 'harnesses trends pareto frontier scatter cost latency cache volume portability i18n',
      },
      {
        id: 'nav-providers',
        group: 'Navigation',
        title: 'Providers Hub',
        badge: `${exchanges.length} providers`,
        subtitle: '/providers · Ranked AI labs, routers, and local runtimes',
        href: '/providers',
        keywords: 'providers exchanges venues directory hub labs routers local',
      },
      {
        id: 'nav-categories',
        group: 'Navigation',
        title: 'AI Tokenomics Categories & Sectors',
        badge: 'Sectors',
        subtitle: '/categories · Frontier labs, subscription transports, local $0, KV-cache leaders',
        href: '/categories',
        keywords: 'categories sectors tiers local sovereign efficiency cache arbitrage',
      },
      {
        id: 'nav-protocols',
        group: 'Navigation',
        title: 'AI Wire Protocols & Ecosystems',
        badge: 'Chains',
        subtitle: '/protocols · OpenAI Responses, Anthropic Messages, Gemini & Ollama Native',
        href: '/protocols',
        keywords: 'protocols chains ecosystems wire openai anthropic gemini ollama bedrock',
      },
      {
        id: 'nav-index',
        group: 'Navigation',
        title: 'MEOW-10 Verified Tokenomics Index',
        badge: 'MEOW10',
        subtitle: '/meow10 · Verified-Cap weighted benchmark constituents & live SVG badge',
        href: '/meow10',
        keywords: 'index meow10 cmc100 benchmark constituents weights composite',
      },
      {
        id: 'nav-charts',
        group: 'Navigation',
        title: 'Global Market Charts & Dominance',
        badge: 'Charts',
        subtitle: '/charts · Verified vs raw token waste gap, dominance & sentiment index',
        href: '/charts',
        keywords: 'charts global market cap dominance sentiment fear greed season history',
      },
      {
        id: 'nav-movers',
        group: 'Navigation',
        title: 'Gainers, Laggards & Cap Inversions',
        badge: 'Movers',
        subtitle: '/movers · Top velocity breakouts, cap shifts, fastest p50 & cache leaders',
        href: '/movers',
        keywords: 'movers gainers losers trending inversions fastest cache breakouts',
      },
      {
        id: 'nav-new',
        group: 'Navigation',
        title: 'Newly Observed Models & Registry',
        badge: 'New',
        subtitle: '/new · Latest models detected in HEAV3NS-MICRO + 35-model canonical catalog',
        href: '/new',
        keywords: 'new recently added listings observed catalog registry models',
      },
      {
        id: 'nav-screener',
        group: 'Navigation',
        title: 'AI Execution Pair Screener',
        badge: 'DexScan',
        subtitle: '/screener · Multi-facet sliders & plain-English filters across Model @ Provider pairs',
        href: '/screener',
        keywords: 'screener filter dexscan pairs sliders query ship latency cache',
      },
      {
        id: 'nav-signals',
        group: 'Navigation',
        title: 'Quantitative Market Signals & Risk Audits',
        badge: 'Signals',
        subtitle: '/signals · Live arbitrage spreads, cap inversions, cache breakouts & spend-trap flags',
        href: '/signals',
        keywords: 'signals anomalies alerts arbitrage spend trap risk sse live',
      },
      {
        id: 'nav-heatmap',
        group: 'Navigation',
        title: 'AI Tokenomics Market Heatmap',
        badge: 'Treemap',
        subtitle: '/heatmap · Proportional market cap & ship-rate treemap of models and providers',
        href: '/heatmap',
        keywords: 'heatmap treemap map visual market cap blocks overview',
      },
      {
        id: 'nav-converter',
        group: 'Navigation',
        title: 'Tokenomics & Run-Cost Converter',
        badge: 'Calc',
        subtitle: '/converter · Convert turns, ships, tokens, or seats across every venue',
        href: '/converter',
        keywords: 'converter calculator cost usd tokens turns ships workload',
      },
      {
        id: 'nav-watchlist',
        group: 'Navigation',
        title: 'Watchlist & Fleet Routing Simulator',
        badge: 'Portfolio',
        subtitle: '/watchlist · Starred models & blended multi-model traffic allocation simulator',
        href: '/watchlist',
        keywords: 'watchlist portfolio simulator fleet routing weights starred',
      },
      {
        id: 'nav-snapshots',
        group: 'Navigation',
        title: 'Historical Snapshots & GLXB Audit Log',
        badge: 'Proof',
        subtitle: '/snapshots · Chronological revisions, SHA-256 digests & GLXB shard catalog',
        href: '/snapshots',
        keywords: 'snapshots history revisions sha256 glxb audit proof of telemetry',
      },
      {
        id: 'nav-widgets',
        group: 'Navigation',
        title: 'Embeddable Ticker & SVG Badge Studio',
        badge: 'SVG',
        subtitle: '/widgets · Live ticker strip SVG & customizable canonical model shields',
        href: '/widgets',
        keywords: 'widgets embed ticker marquee svg badge shield readme',
      },
      {
        id: 'nav-methodology',
        group: 'Navigation',
        title: 'Methodology, Proof of Telemetry & Glossary',
        badge: 'Docs',
        subtitle: '/methodology · vTOK formulas, 5-pillar velocity scoring & 16-term glossary',
        href: '/methodology',
        keywords: 'methodology glossary formulas proof of telemetry vtok definitions',
      },
      {
        id: 'nav-compare',
        group: 'Navigation',
        title: 'Compare Models & Providers',
        badge: 'Head-to-Head',
        subtitle: '/compare · Side-by-side Verified Cap, ship %, cache & workday latency',
        href: '/compare',
        keywords: 'compare versus head to head benchmark models providers',
      },
      {
        id: 'nav-analytics',
        group: 'Navigation',
        title: 'Telemetry Analytics Suite',
        badge: 'Session',
        subtitle: '/analytics · Deep turn waterfalls, run economics, drift & Pro Desk',
        href: '/analytics',
        keywords: 'analytics telemetry waterfall economics drift compare desk',
      },
      {
        id: 'nav-harnesses',
        group: 'Navigation',
        title: 'AI Coding Harnesses & MCP Sync',
        badge: 'MCP',
        subtitle: '/harnesses · MEOWACC native telemetry & external coding harnesses',
        href: '/harnesses',
        keywords: 'harnesses mcp sync meowacc claude cursor codex',
      },
    ];

    const q = query.trim().toLowerCase();
    if (!q) {
      return [
        ...all.filter((i) => i.group === 'Models').slice(0, 5),
        ...all.filter((i) => i.group === 'Providers').slice(0, 6),
        ...all.filter((i) => i.group === 'Navigation'),
      ];
    }
    return all
      .filter((i) => i.keywords.includes(q) || i.title.toLowerCase().includes(q))
      .slice(0, 14);
  }, [assets, exchanges, query]);

  const navigate = (href: string) => {
    setOpen(false);
    router.push(href);
  };

  return (
    <>
      <button
        type="button"
        className="cmc-omni-trigger"
        onClick={() => setOpen(true)}
        aria-label="Search models and 65 providers (Command+K)"
      >
        <SearchIcon />
        <span>Search 65 providers &amp; models…</span>
        <kbd>⌘K</kbd>
      </button>

      {open && (
        <div
          className="cmc-omni-backdrop"
          role="dialog"
          aria-modal="true"
          aria-label="Search AI models and providers"
          onClick={() => setOpen(false)}
        >
          <div className="cmc-omni-dialog" onClick={(e) => e.stopPropagation()}>
            <div className="cmc-omni-head">
              <SearchIcon />
              <input
                ref={inputRef}
                type="search"
                className="cmc-omni-input"
                placeholder="Jump to any model ticker (CDX-6L, CLD-S45) or 65 providers (OpenAI, Ollama, OpenRouter)…"
                value={query}
                onChange={(e) => {
                  setQuery(e.target.value);
                  setCursor(0);
                }}
                onKeyDown={(e) => {
                  if (e.key === 'ArrowDown') {
                    e.preventDefault();
                    setCursor((c) => Math.min(items.length - 1, c + 1));
                  } else if (e.key === 'ArrowUp') {
                    e.preventDefault();
                    setCursor((c) => Math.max(0, c - 1));
                  } else if (e.key === 'Enter' && items[cursor]) {
                    e.preventDefault();
                    navigate(items[cursor].href);
                  }
                }}
              />
              <button type="button" className="cmc-omni-esc" onClick={() => setOpen(false)}>
                ESC
              </button>
            </div>

            <div className="cmc-omni-list" role="listbox">
              {items.length === 0 ? (
                <div className="cmc-omni-empty">No matching models or providers.</div>
              ) : (
                items.map((item, idx) => (
                  <button
                    key={item.id}
                    type="button"
                    role="option"
                    aria-selected={idx === cursor}
                    className={`cmc-omni-item ${idx === cursor ? 'is-selected' : ''}`}
                    onMouseEnter={() => setCursor(idx)}
                    onClick={() => navigate(item.href)}
                  >
                    <span className="cmc-omni-item__left">
                      {item.monogram ? (
                        <span
                          className="cmc-monogram cmc-monogram--sm"
                          style={{ background: item.color ?? '#2849bc' }}
                        >
                          {item.monogram}
                        </span>
                      ) : null}
                      <span className="cmc-omni-item__copy">
                        <strong>
                          {item.title} <em>{item.badge}</em>
                        </strong>
                        <span>{item.subtitle}</span>
                      </span>
                    </span>
                    <span className="cmc-omni-item__group">{item.group}</span>
                  </button>
                ))
              )}
            </div>
          </div>
        </div>
      )}
    </>
  );
}
