// [LAYER: UI]
'use client';

import { useEffect, useRef, useState } from 'react';
import Link from 'next/link';
import { prefetchMarketRoute } from '@/rankings/useMarketData';

export type MarketSubNavSection =
  | 'models'
  | 'providers'
  | 'creditwatch'
  | 'harnesses'
  | 'harness_trends'
  | 'categories'
  | 'protocols'
  | 'movers'
  | 'new'
  | 'screener'
  | 'signals'
  | 'heatmap'
  | 'charts'
  | 'index'
  | 'converter'
  | 'watchlist'
  | 'compare'
  | 'snapshots'
  | 'widgets'
  | 'methodology';

const PRIMARY_ITEMS: Array<{
  id: MarketSubNavSection;
  href: string;
  label: string;
}> = [
  { id: 'models', href: '/', label: 'Models' },
  { id: 'providers', href: '/providers', label: 'Providers' },
  { id: 'creditwatch', href: '/creditwatch', label: 'CreditWatch' },
  { id: 'harnesses', href: '/harnesses', label: 'Harnesses' },
  { id: 'categories', href: '/categories', label: 'Categories' },
  { id: 'protocols', href: '/protocols', label: 'Protocols' },
  { id: 'movers', href: '/movers', label: 'Movers' },
  { id: 'screener', href: '/screener', label: 'Screener' },
  { id: 'charts', href: '/charts', label: 'Charts' },
  { id: 'watchlist', href: '/watchlist', label: 'Watchlist' },
  { id: 'compare', href: '/compare', label: 'Compare' },
];

const TOOL_ITEMS: Array<{
  id: MarketSubNavSection;
  href: string;
  label: string;
  desc: string;
}> = [
  { id: 'harness_trends', href: '/harnesses/trends', label: 'Harness Trends', desc: 'Pareto frontiers by cost, latency & cache' },
  { id: 'index', href: '/meow10', label: 'MEOW-10 Index', desc: 'Cap-weighted benchmark constituents' },
  { id: 'heatmap', href: '/heatmap', label: 'Market Heatmap', desc: 'Proportional cap & ship treemap' },
  { id: 'signals', href: '/signals', label: 'Quant Signals', desc: 'Arbitrage, inversions & risk audits' },
  { id: 'new', href: '/new', label: 'Newly Observed', desc: 'Latest models + 35-model registry' },
  { id: 'converter', href: '/converter', label: 'Workload Converter', desc: 'Turns, ships & seats cost calculator' },
  { id: 'snapshots', href: '/snapshots', label: 'Historical Snapshots', desc: '15m revisions & GLXB SHA-256 log' },
  { id: 'widgets', href: '/widgets', label: 'SVG Widgets', desc: 'Embeddable ticker & model shields' },
  { id: 'methodology', href: '/methodology', label: 'Methodology & Glossary', desc: 'vTOK formulas & 16-term glossary' },
];

export function MarketSubNav({
  active,
  counts,
}: {
  active: MarketSubNavSection;
  counts?: {
    models?: number;
    exchanges?: number;
    harnesses?: number;
    categories?: number;
  };
}) {
  const [toolsOpen, setToolsOpen] = useState(false);
  const menuRef = useRef<HTMLDivElement | null>(null);
  const activeTool = TOOL_ITEMS.find((t) => t.id === active) ?? null;

  useEffect(() => {
    if (!toolsOpen) return;
    const onPointerDown = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        setToolsOpen(false);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setToolsOpen(false);
    };
    document.addEventListener('mousedown', onPointerDown);
    document.addEventListener('keydown', onKeyDown);
    return () => {
      document.removeEventListener('mousedown', onPointerDown);
      document.removeEventListener('keydown', onKeyDown);
    };
  }, [toolsOpen]);

  return (
    <nav className="cmc-subnav" aria-label="Market sections">
      <div className="cmc-subnav__inner">
        {PRIMARY_ITEMS.map((item) => {
          const badge =
            item.id === 'models' && counts?.models != null && counts.models > 0
              ? String(counts.models)
              : item.id === 'providers' && counts?.exchanges != null && counts.exchanges > 0
                ? String(counts.exchanges)
                : item.id === 'harnesses' && counts?.harnesses != null && counts.harnesses > 0
                  ? String(counts.harnesses)
                  : item.id === 'categories' && counts?.categories != null && counts.categories > 0
                    ? String(counts.categories)
                    : null;
          return (
            <Link
              key={item.id}
              href={item.href}
              className={`cmc-subnav__link ${active === item.id ? 'is-active' : ''}`}
              aria-current={active === item.id ? 'page' : undefined}
              onMouseEnter={() => prefetchMarketRoute(item.href)}
              onFocus={() => prefetchMarketRoute(item.href)}
            >
              <span>{item.label}</span>
              {badge && <span className="cmc-subnav__count">{badge}</span>}
            </Link>
          );
        })}

        <div className="cmc-subnav__tools" ref={menuRef}>
          <button
            type="button"
            className={`cmc-subnav__link cmc-subnav__tools-btn ${activeTool ? 'is-active' : ''}`}
            aria-expanded={toolsOpen}
            aria-haspopup="menu"
            onClick={() => setToolsOpen((v) => !v)}
          >
            <span>{activeTool ? activeTool.label : 'Tools'}</span>
            <span aria-hidden="true" style={{ fontSize: '0.7rem', opacity: 0.8 }}>
              ▾
            </span>
          </button>

          {toolsOpen && (
            <div className="cmc-subnav__popover" role="menu" aria-label="Market tools and resources">
              {TOOL_ITEMS.map((tool) => (
                <Link
                  key={tool.id}
                  href={tool.href}
                  role="menuitem"
                  className={`cmc-subnav__popover-item ${active === tool.id ? 'is-active' : ''}`}
                  onMouseEnter={() => prefetchMarketRoute(tool.href)}
                  onFocus={() => prefetchMarketRoute(tool.href)}
                  onClick={() => setToolsOpen(false)}
                >
                  <strong>{tool.label}</strong>
                  <span>{tool.desc}</span>
                </Link>
              ))}
            </div>
          )}
        </div>
      </div>
    </nav>
  );
}
