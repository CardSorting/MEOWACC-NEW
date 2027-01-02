// [LAYER: UI]
'use client';

import { useCallback, useEffect, useRef, useState } from 'react';
import Link from 'next/link';
import { prefetchMarketRoute } from '../../rankings/useMarketData';

type MarketSubNavSection =
  | 'models'
  | 'providers'
  | 'creditwatch'
  | 'harnesses'
  | 'arena'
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
  { id: 'arena', href: '/arena', label: 'Agent Arena' },
  { id: 'categories', href: '/categories', label: 'Categories' },
  { id: 'protocols', href: '/protocols', label: 'Protocols' },
  { id: 'movers', href: '/movers', label: 'Movers' },
  { id: 'screener', href: '/screener', label: 'Screener' },
  { id: 'charts', href: '/charts', label: 'Charts' },
  { id: 'watchlist', href: '/watchlist', label: 'Watchlist' },
  { id: 'compare', href: '/compare', label: 'Compare' },
];

const SECONDARY_MARKET_ITEMS = PRIMARY_ITEMS.slice(4);

const TOOL_ITEMS: Array<{
  id: MarketSubNavSection;
  href: string;
  label: string;
  desc: string;
}> = [
  {
    id: 'harness_trends',
    href: '/harnesses/trends',
    label: 'Harness Trends',
    desc: 'Pareto frontiers by cost, latency & cache',
  },
  {
    id: 'index',
    href: '/meow10',
    label: 'MEOW-10 Index',
    desc: 'Cap-weighted benchmark constituents',
  },
  {
    id: 'heatmap',
    href: '/heatmap',
    label: 'Market Heatmap',
    desc: 'Proportional cap & ship treemap',
  },
  {
    id: 'signals',
    href: '/signals',
    label: 'Quant Signals',
    desc: 'Arbitrage, inversions & risk audits',
  },
  {
    id: 'new',
    href: '/new',
    label: 'Newly Observed',
    desc: 'Latest models + 35-model registry',
  },
  {
    id: 'converter',
    href: '/converter',
    label: 'Workload Converter',
    desc: 'Turns, ships & seats cost calculator',
  },
  {
    id: 'snapshots',
    href: '/snapshots',
    label: 'Historical Snapshots',
    desc: '15m revisions & GLXB SHA-256 log',
  },
  {
    id: 'widgets',
    href: '/widgets',
    label: 'SVG Widgets',
    desc: 'Embeddable ticker & model shields',
  },
  {
    id: 'methodology',
    href: '/methodology',
    label: 'Methodology & Glossary',
    desc: 'vTOK formulas & 16-term glossary',
  },
];

function DockIcon({ kind }: { kind: 'markets' | 'providers' | 'credit' | 'harnesses' | 'explore' }) {
  if (kind === 'markets') {
    return (
      <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
        <path d="M3 17l5-5 4 4 9-9" />
        <path d="M16 7h5v5" />
      </svg>
    );
  }
  if (kind === 'providers') {
    return (
      <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
        <path d="M12 3 3 7.5 12 12l9-4.5L12 3Z" />
        <path d="M3 12l9 4.5 9-4.5" />
        <path d="M3 16.5 12 21l9-4.5" />
      </svg>
    );
  }
  if (kind === 'credit') {
    return (
      <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
        <path d="M12 3l7 3v6c0 4.5-3 7.7-7 9-4-1.3-7-4.5-7-9V6l7-3Z" />
        <path d="m9.2 12 2 2 3.8-4" />
      </svg>
    );
  }
  if (kind === 'harnesses') {
    return (
      <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
        <rect x="3" y="4" width="18" height="16" rx="3" />
        <path d="m7.5 10 3 2.5-3 2.5" />
        <path d="M12.5 15h4" />
      </svg>
    );
  }
  return (
    <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <rect x="3.5" y="3.5" width="6.8" height="6.8" rx="1.6" />
      <rect x="13.7" y="3.5" width="6.8" height="6.8" rx="1.6" />
      <rect x="3.5" y="13.7" width="6.8" height="6.8" rx="1.6" />
      <rect x="13.7" y="13.7" width="6.8" height="6.8" rx="1.6" />
    </svg>
  );
}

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
  const [canScrollLeft, setCanScrollLeft] = useState(false);
  const [canScrollRight, setCanScrollRight] = useState(false);
  const menuRef = useRef<HTMLDivElement | null>(null);
  const railRef = useRef<HTMLDivElement | null>(null);
  const activeLinkRef = useRef<HTMLAnchorElement | null>(null);
  const activeTool = TOOL_ITEMS.find((t) => t.id === active) ?? null;
  const isExploreRoute =
    active !== 'models' &&
    active !== 'providers' &&
    active !== 'creditwatch' &&
    active !== 'harnesses';

  const updateScrollEdges = useCallback(() => {
    const el = railRef.current;
    if (!el) return;
    setCanScrollLeft(el.scrollLeft > 4);
    setCanScrollRight(el.scrollLeft + el.clientWidth < el.scrollWidth - 4);
  }, []);

  // Keep active tab visible on mobile/tablet single-row rail
  useEffect(() => {
    const rail = railRef.current;
    const activeEl = activeLinkRef.current;
    if (rail && activeEl && rail.scrollWidth > rail.clientWidth) {
      const targetLeft =
        activeEl.offsetLeft - rail.clientWidth / 2 + activeEl.offsetWidth / 2;
      rail.scrollTo({ left: Math.max(0, targetLeft), behavior: 'auto' });
    }
    updateScrollEdges();
  }, [active, updateScrollEdges]);

  useEffect(() => {
    const rail = railRef.current;
    if (!rail) return;
    updateScrollEdges();
    const onScroll = () => updateScrollEdges();
    rail.addEventListener('scroll', onScroll, { passive: true });
    window.addEventListener('resize', updateScrollEdges);
    let ro: ResizeObserver | null = null;
    if (typeof ResizeObserver !== 'undefined') {
      ro = new ResizeObserver(updateScrollEdges);
      ro.observe(rail);
    }
    return () => {
      rail.removeEventListener('scroll', onScroll);
      window.removeEventListener('resize', updateScrollEdges);
      ro?.disconnect();
    };
  }, [updateScrollEdges]);

  useEffect(() => {
    if (!toolsOpen) return;
    const onPointerDown = (e: MouseEvent) => {
      const target = e.target as Node;
      if (menuRef.current && !menuRef.current.contains(target)) {
        // Also ignore clicks on the bottom-dock explore toggle button
        const dockBtn = document.getElementById('cmc-dock-explore-btn');
        if (dockBtn && dockBtn.contains(target)) return;
        setToolsOpen(false);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setToolsOpen(false);
    };
    document.addEventListener('mousedown', onPointerDown);
    document.addEventListener('keydown', onKeyDown);
    const isMobileSheet =
      typeof window !== 'undefined' && window.matchMedia('(max-width: 720px)').matches;
    const prevOverflow = isMobileSheet ? document.body.style.overflow : '';
    if (isMobileSheet) {
      document.body.style.overflow = 'hidden';
    }
    return () => {
      document.removeEventListener('mousedown', onPointerDown);
      document.removeEventListener('keydown', onKeyDown);
      if (isMobileSheet) {
        document.body.style.overflow = prevOverflow;
      }
    };
  }, [toolsOpen]);

  return (
    <>
      <nav className="cmc-subnav" aria-label="Market sections">
        <div className="cmc-subnav__inner">
          <div
            className={`cmc-subnav__rail-wrap ${canScrollLeft ? 'has-left' : ''} ${canScrollRight ? 'has-right' : ''}`}
          >
            <div className="cmc-subnav__rail" ref={railRef}>
              {PRIMARY_ITEMS.map((item) => {
                const isActive = active === item.id;
                const badge =
                  item.id === 'models' && counts?.models != null && counts.models > 0
                    ? String(counts.models)
                    : item.id === 'providers' && counts?.exchanges != null && counts.exchanges > 0
                      ? String(counts.exchanges)
                      : item.id === 'harnesses' && counts?.harnesses != null && counts.harnesses > 0
                        ? String(counts.harnesses)
                        : item.id === 'categories' &&
                            counts?.categories != null &&
                            counts.categories > 0
                          ? String(counts.categories)
                          : null;
                return (
                  <Link
                    key={item.id}
                    ref={isActive ? activeLinkRef : undefined}
                    href={item.href}
                    className={`cmc-subnav__link ${isActive ? 'is-active' : ''}`}
                    aria-current={isActive ? 'page' : undefined}
                    onMouseEnter={() => prefetchMarketRoute(item.href)}
                    onFocus={() => prefetchMarketRoute(item.href)}
                  >
                    <span>{item.label}</span>
                    {badge && <span className="cmc-subnav__count">{badge}</span>}
                  </Link>
                );
              })}
            </div>
          </div>

          <div className="cmc-subnav__tools" ref={menuRef}>
            <button
              type="button"
              className={`cmc-subnav__link cmc-subnav__tools-btn ${activeTool ? 'is-active' : ''} ${toolsOpen ? 'is-open' : ''}`}
              aria-expanded={toolsOpen}
              aria-haspopup="menu"
              aria-controls="cmc-subnav-tools-menu"
              onClick={() => setToolsOpen((v) => !v)}
            >
              <svg
                width="13"
                height="13"
                viewBox="0 0 16 16"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.75"
                strokeLinecap="round"
                strokeLinejoin="round"
                aria-hidden="true"
                className="cmc-subnav__tools-icon"
              >
                <rect x="2" y="2" width="4.5" height="4.5" rx="1" />
                <rect x="9.5" y="2" width="4.5" height="4.5" rx="1" />
                <rect x="2" y="9.5" width="4.5" height="4.5" rx="1" />
                <rect x="9.5" y="9.5" width="4.5" height="4.5" rx="1" />
              </svg>
              <span>{activeTool ? activeTool.label : 'Tools'}</span>
              <svg
                width="11"
                height="11"
                viewBox="0 0 16 16"
                fill="none"
                stroke="currentColor"
                strokeWidth="2"
                strokeLinecap="round"
                strokeLinejoin="round"
                aria-hidden="true"
                className={`cmc-subnav__caret ${toolsOpen ? 'is-open' : ''}`}
              >
                <path d="m4 6 4 4 4-4" />
              </svg>
            </button>

            {toolsOpen && (
              <>
                <div
                  className="cmc-subnav__backdrop"
                  aria-hidden="true"
                  onClick={() => setToolsOpen(false)}
                />
                <div
                  id="cmc-subnav-tools-menu"
                  className="cmc-subnav__popover"
                  role="menu"
                  aria-label="Market tools and resources"
                >
                  <div className="cmc-subnav__sheet-head">
                    <span className="cmc-subnav__sheet-handle" aria-hidden="true" />
                    <div className="cmc-subnav__sheet-bar">
                      <strong>Explore Markets &amp; Tools</strong>
                      <button
                        type="button"
                        className="cmc-subnav__sheet-close"
                        aria-label="Close market tools"
                        onClick={() => setToolsOpen(false)}
                      >
                        <svg
                          width="16"
                          height="16"
                          viewBox="0 0 24 24"
                          fill="none"
                          stroke="currentColor"
                          strokeWidth="2.2"
                          strokeLinecap="round"
                          aria-hidden="true"
                        >
                          <path d="M18 6 6 18M6 6l12 12" />
                        </svg>
                      </button>
                    </div>
                  </div>

                  {/* Mobile-only quick jump chips for secondary market tabs */}
                  <div className="cmc-subnav__sheet-quick">
                    <span className="cmc-subnav__sheet-section">Market Views</span>
                    <div className="cmc-subnav__sheet-chips">
                      {SECONDARY_MARKET_ITEMS.map((item) => (
                        <Link
                          key={item.id}
                          href={item.href}
                          role="menuitem"
                          className={`cmc-subnav__sheet-chip ${active === item.id ? 'is-active' : ''}`}
                          onClick={() => setToolsOpen(false)}
                        >
                          {item.label}
                        </Link>
                      ))}
                    </div>
                    <span className="cmc-subnav__sheet-section">Research &amp; Quant Tools</span>
                  </div>

                  <div className="cmc-subnav__popover-grid">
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

                  <div className="cmc-subnav__sheet-foot">
                    <Link href="/analytics" onClick={() => setToolsOpen(false)}>
                      Analytics Suite
                    </Link>
                    <Link href="/ops" onClick={() => setToolsOpen(false)}>
                      Ops &amp; FinOps
                    </Link>
                    <Link href="/code" onClick={() => setToolsOpen(false)}>
                      Download App
                    </Link>
                  </div>
                </div>
              </>
            )}
          </div>
        </div>
      </nav>

      {/* Persistent Mobile Thumb-Zone Bottom Navigation Dock (<= 768px) */}
      <nav className="cmc-mobile-dock" aria-label="Primary mobile navigation">
        <Link
          href="/"
          className={`cmc-mobile-dock__item ${active === 'models' ? 'is-active' : ''}`}
          aria-current={active === 'models' ? 'page' : undefined}
        >
          <DockIcon kind="markets" />
          <span>Markets</span>
        </Link>

        <Link
          href="/providers"
          className={`cmc-mobile-dock__item ${active === 'providers' ? 'is-active' : ''}`}
          aria-current={active === 'providers' ? 'page' : undefined}
        >
          <DockIcon kind="providers" />
          <span>Providers</span>
        </Link>

        <Link
          href="/creditwatch"
          className={`cmc-mobile-dock__item ${active === 'creditwatch' ? 'is-active' : ''}`}
          aria-current={active === 'creditwatch' ? 'page' : undefined}
        >
          <DockIcon kind="credit" />
          <span>Credit</span>
        </Link>

        <Link
          href="/harnesses"
          className={`cmc-mobile-dock__item ${active === 'harnesses' ? 'is-active' : ''}`}
          aria-current={active === 'harnesses' ? 'page' : undefined}
        >
          <DockIcon kind="harnesses" />
          <span>Harnesses</span>
        </Link>

        <button
          id="cmc-dock-explore-btn"
          type="button"
          className={`cmc-mobile-dock__item ${toolsOpen || isExploreRoute ? 'is-active' : ''}`}
          aria-expanded={toolsOpen}
          aria-controls="cmc-subnav-tools-menu"
          onClick={() => setToolsOpen((v) => !v)}
        >
          <DockIcon kind="explore" />
          <span>Explore</span>
        </button>
      </nav>
    </>
  );
}
