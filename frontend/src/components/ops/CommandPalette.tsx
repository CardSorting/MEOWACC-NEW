// [LAYER: UI]
'use client';

import { useRouter } from 'next/navigation';
import { useEffect, useMemo, useRef, useState } from 'react';
import type { AccountingPeriod } from '../../ops/types';

type PaletteGroup =
  | 'Quick Switch'
  | 'Market & Discovery'
  | 'Personal & Account'
  | 'Ops & FinOps';

interface PaletteAction {
  id: string;
  group: PaletteGroup;
  title: string;
  subtitle: string;
  keywords: string;
  badge?: string;
  href?: string;
  onSelect?: () => void;
}

const GROUP_ORDER: PaletteGroup[] = [
  'Quick Switch',
  'Market & Discovery',
  'Personal & Account',
  'Ops & FinOps',
];

// Track whether a page-scoped palette (with extra context like period switchers) owns ⌘K
let scopedPaletteCount = 0;

export function CommandPalette({
  onSelectPeriod,
  variant = 'shell',
  isSolo = false,
}: {
  onSelectPeriod?: (p: AccountingPeriod) => void;
  variant?: 'header' | 'shell';
  isSolo?: boolean;
}) {
  const router = useRouter();
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState('');
  const [cursor, setCursor] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);
  const triggerRef = useRef<HTMLButtonElement | null>(null);
  const itemRefs = useRef<Array<HTMLButtonElement | null>>([]);
  const isScoped = variant === 'shell';

  useEffect(() => {
    if (!isScoped) return;
    scopedPaletteCount += 1;
    return () => {
      scopedPaletteCount = Math.max(0, scopedPaletteCount - 1);
    };
  }, [isScoped]);

  const currentYear = useMemo(() => new Date().getUTCFullYear(), []);

  const actions = useMemo<PaletteAction[]>(() => {
    const base: PaletteAction[] = [
      // Market & Discovery
      {
        id: 'rankings',
        group: 'Market & Discovery',
        title: 'AI Model Tokenomics Rankings',
        subtitle: '/ · Verified Token Cap, KV-cache supply & sparklines',
        keywords: 'rankings home market cap coinmarketcap tokenomics exchange ticker',
        href: '/',
      },
      {
        id: 'providers',
        group: 'Market & Discovery',
        title: 'AI Providers & Exchanges (65)',
        subtitle: '/providers · Labs, routers, local runtimes & latency arbitrage',
        keywords: 'providers exchanges labs openai anthropic gemini ollama openrouter',
        href: '/providers',
      },
      {
        id: 'creditwatch',
        group: 'Market & Discovery',
        title: 'CreditWatch Provider Ratings',
        subtitle: '/creditwatch · Independent provider credit grades & surveillance',
        keywords: 'creditwatch ratings agency grades surveillance stability',
        href: '/creditwatch',
      },
      {
        id: 'chess',
        group: 'Market & Discovery',
        title: 'Nocturne Parlor — Chess World',
        subtitle: '/chess · Nekomimi Atelier strategists & pooled Glicko-2 sanctum',
        keywords: 'chess nocturne parlor elo glicko matchmaking arena kuroha nekomimi',
        href: '/chess',
      },
      {
        id: 'chess-leaderboard',
        group: 'Market & Discovery',
        title: 'Chess Hall of Ranks (ELO Leaderboard)',
        subtitle: '/chess/leaderboard · Live Bullet, Blitz & Rapid Glicko-2 standings',
        keywords: 'chess leaderboard hall of ranks bullet blitz rapid elo ratings',
        href: '/chess/leaderboard',
      },
      {
        id: 'chess-characters',
        group: 'Market & Discovery',
        title: 'Order of Six — Nekomimi Chess Roster',
        subtitle: '/chess/characters · Kuroha, Haku, Sora, Yoru, Mikan & Nori dossiers',
        keywords: 'chess characters roster kuroha haku sora yoru mikan nori nekomimi',
        href: '/chess/characters',
      },
      {
        id: 'chess-matches',
        group: 'Market & Discovery',
        title: 'Chess Match Archive & PGN Ledger',
        subtitle: '/chess/matches · Completed matches, SAN movetext & FIDE PGN export',
        keywords: 'chess matches archive pgn san replay',
        href: '/chess/matches',
      },
      {
        id: 'chess-codex',
        group: 'Market & Discovery',
        title: 'Chess Astral Codex (Rules & Schemas)',
        subtitle: '/chess/codex · Glicko-2 math, FIDE Art. 6.9/9.2.2 & API schema',
        keywords: 'chess codex rules fide glicko2 schema api',
        href: '/chess/codex',
      },
      {
        id: 'harnesses',
        group: 'Market & Discovery',
        title: 'Coding Harnesses & MCP Sync',
        subtitle: '/harnesses · Live MEOWACC & external MCP harness rankings',
        keywords: 'harnesses mcp sync meowacc claude cursor codex windsurf',
        href: '/harnesses',
      },
      {
        id: 'arena-overview',
        group: 'Market & Discovery',
        title: 'MA-003 Agent Arena — Testing Lab & Arcade',
        subtitle: '/arena · Air-gapped Blackwell X-Ray ($99), Replay ($59) & Season 0 Boss',
        keywords: 'arena agent benchmark xray replay kuroha haku sora mikan yoru nori blackwell',
        badge: 'MA-003',
        href: '/arena',
      },
      {
        id: 'arena-shuttles',
        group: 'Market & Discovery',
        title: 'Book an Agent Arena Calendar Shuttle',
        subtitle: '/arena/shuttles · Lock 1 of 12 cash-cleared Blackwell evaluation seats',
        keywords: 'arena shuttles book reserve stripe seat xray replay',
        href: '/arena/shuttles',
      },
      {
        id: 'arena-leaderboard',
        group: 'Market & Discovery',
        title: 'Agent Arena — Season 0 Leaderboard & Boss Raid',
        subtitle: '/arena/leaderboard · Resident Boss Kuroha, 8 Divisions & Pierce the Throne',
        keywords: 'arena leaderboard boss kuroha divisions pierce the throne rankings',
        href: '/arena/leaderboard',
      },
      {
        id: 'arena-cli',
        group: 'Market & Discovery',
        title: 'Agent Arena — Self-Serve CLI & Ticket Status',
        subtitle: '/arena/cli · Free $0 local calibration, REST API & private report pull',
        keywords: 'arena cli status token report pull calibration preflight',
        href: '/arena/cli',
      },
      {
        id: 'arena-methodology',
        group: 'Market & Discovery',
        title: 'Agent Arena — How Shuttles & Grading Work',
        subtitle: '/arena/methodology · Zero-overdraft settlement, 44 proofs & COI firewall',
        keywords: 'arena methodology zero overdraft sandbox proofs coi firewall',
        href: '/arena/methodology',
      },
      {
        id: 'screener',
        group: 'Market & Discovery',
        title: 'Execution Pair Screener',
        subtitle: '/screener · Filter model + provider pairs by ship rate, cost & cache',
        keywords: 'screener filter pairs search arbitrage',
        href: '/screener',
      },
      {
        id: 'compare',
        group: 'Market & Discovery',
        title: 'Compare Models Side-by-Side',
        subtitle: '/compare · Head-to-head ship rate, latency & unit cost',
        keywords: 'compare versus head to head models',
        href: '/compare',
      },
      {
        id: 'analytics',
        group: 'Market & Discovery',
        title: 'Fleet Telemetry Analytics',
        subtitle: '/analytics · Turn waterfalls, run economics & regression drift',
        keywords: 'analytics overview models benchmark velocity pulse drift waterfall',
        href: '/analytics',
      },

      // Personal & Account
      {
        id: 'connect-mcp',
        group: 'Personal & Account',
        title: 'Connect AI Coding Harness (MCP)',
        subtitle: '/connect · 1-click setup for Claude Code, Cursor, Codex, VS Code & Windsurf',
        keywords: 'connect mcp ide harness claude cursor codex windsurf antigravity vscode setup onboarding',
        href: '/connect',
      },
      {
        id: 'account-insights',
        group: 'Personal & Account',
        title: 'My Usage, Activity Squares & Error Codes',
        subtitle: '/account/insights · Session time, tokens, cache savings & error fixes',
        keywords: 'insights usage activity squares heatmap sessions crashes error codes personal',
        href: '/account/insights',
      },
      {
        id: 'account-workspaces',
        group: 'Personal & Account',
        title: 'Workspaces & Identity',
        subtitle: '/account · Switch active workspaces or create a new workspace',
        keywords: 'account workspaces orgs switch profile',
        href: '/account',
      },
      {
        id: 'account-tokens',
        group: 'Personal & Account',
        title: 'Scoped API Tokens Vault',
        subtitle: '/account/tokens · Issue and revoke least-privilege Bearer tokens',
        keywords: 'tokens api bearer key scopes revoke mcp',
        href: '/account/tokens',
      },
      {
        id: 'account-sessions',
        group: 'Personal & Account',
        title: 'Active Sessions & Devices',
        subtitle: '/account/sessions · Inspect and revoke 7-day browser sessions',
        keywords: 'sessions devices logout cookies security',
        href: '/account/sessions',
      },
      {
        id: 'settings',
        group: 'Personal & Account',
        title: 'Account & Dashboard Settings',
        subtitle: '/settings · Default landing view, rankings lens & optional FinOps thresholds',
        keywords: 'settings preferences rate threshold password give to get',
        href: '/settings',
      },
      {
        id: 'onboarding',
        group: 'Personal & Account',
        title: 'Tier & Workspace Setup',
        subtitle: '/onboarding · Activate Solo ($0) or upgrade to Studio / Enterprise',
        keywords: 'onboarding wizard setup tier plan activate workspace',
        href: '/onboarding',
      },

      // Ops & FinOps (optional for Solo)
      {
        id: 'ops-overview',
        group: 'Ops & FinOps',
        title: 'Ops Overview & Triage',
        subtitle: '/ops · Live pulse, deployment trajectory & action queue',
        keywords: 'overview pulse dashboard home ops triage finops',
        badge: isSolo ? 'Optional' : undefined,
        href: '/ops',
      },
      {
        id: 'ops-budgets',
        group: 'Ops & FinOps',
        title: 'FinOps Budgets, Forecast & Chargebacks',
        subtitle: '/ops/budgets · Advisory spend targets, daily burn & GL cost centers',
        keywords: 'budgets forecast finops run rate burn gl cost center chargeback',
        badge: isSolo ? 'Optional' : undefined,
        href: '/ops/budgets',
      },
      {
        id: 'ops-guardrails',
        group: 'Ops & FinOps',
        title: 'FinOps Alerts & Observability Checks',
        subtitle: '/ops/guardrails · Non-blocking spend alerts, waste checks & idle seat reclaim',
        keywords: 'guardrails policy alerts waste reclaim batch remediation',
        badge: isSolo ? 'Optional' : undefined,
        href: '/ops/guardrails',
      },
      {
        id: 'ops-roi',
        group: 'Ops & FinOps',
        title: 'Investment Proof & CFO Stress Test',
        subtitle: '/ops/roi · Break-even seconds per diff & $100 API bill anatomy',
        keywords: 'roi cfo break even economics investment proof bill',
        badge: isSolo ? 'Optional' : undefined,
        href: '/ops/roi',
      },
      {
        id: 'ops-seats',
        group: 'Ops & FinOps',
        title: 'Team Seats & Spend Alerts',
        subtitle: '/ops/seats · Provision seats, set advisory spend alerts & reclaim idle seats',
        keywords: 'seats team users cap budget idle suspend reclaim',
        badge: isSolo ? 'Team' : undefined,
        href: '/ops/seats',
      },
      {
        id: 'ops-statements',
        group: 'Ops & FinOps',
        title: 'Quarterly OPEX Accounting Packet',
        subtitle: '/ops/statements · Print-ready GL ledger & SHA-256 digest',
        keywords: 'statements accounting opex finance pdf print sha256 gl chargeback',
        badge: isSolo ? 'Optional' : undefined,
        href: '/ops/statements',
      },
      {
        id: 'ops-audit',
        group: 'Ops & FinOps',
        title: 'Governance Audit Log & Desk Keys',
        subtitle: '/ops/audit · Chronological audit trail & Org Desk Key rotation',
        keywords: 'audit log security desk key rotate compliance',
        href: '/ops/audit',
      },
    ];

    if (onSelectPeriod) {
      const periods: AccountingPeriod[] = ['Q1', 'Q2', 'Q3', 'Q4', 'FY'];
      for (const p of periods) {
        base.push({
          id: `period-${p}`,
          group: 'Quick Switch',
          title: `Switch Accounting Period to ${p}`,
          subtitle: `Update all Intelligence Ops views to ${p} ${currentYear}`,
          keywords: `period quarter ${p.toLowerCase()} fiscal year`,
          onSelect: () => onSelectPeriod(p),
        });
      }
    }
    return base;
  }, [onSelectPeriod, currentYear, isSolo]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    const list = !q
      ? actions
      : actions.filter(
          (a) =>
            a.title.toLowerCase().includes(q) ||
            a.subtitle.toLowerCase().includes(q) ||
            a.keywords.includes(q) ||
            a.group.toLowerCase().includes(q),
        );
    // Keep deterministic group ordering
    return [...list].sort(
      (a, b) => GROUP_ORDER.indexOf(a.group) - GROUP_ORDER.indexOf(b.group),
    );
  }, [actions, query]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
        // Yield to a mounted page-scoped palette so we never open two overlapping dialogs
        if (!isScoped && scopedPaletteCount > 0) return;
        e.preventDefault();
        setOpen((v) => !v);
      } else if (e.key === 'Escape' && open) {
        e.preventDefault();
        setOpen(false);
        triggerRef.current?.focus();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [open, isScoped]);

  useEffect(() => {
    if (open) {
      setQuery('');
      setCursor(0);
      setTimeout(() => inputRef.current?.focus(), 10);
    }
  }, [open]);

  useEffect(() => {
    if (!open) return;
    itemRefs.current[cursor]?.scrollIntoView({ block: 'nearest' });
  }, [cursor, open]);

  const closePalette = () => {
    setOpen(false);
    triggerRef.current?.focus();
  };

  const execute = (item: PaletteAction) => {
    setOpen(false);
    if (item.onSelect) {
      item.onSelect();
    } else if (item.href) {
      router.push(item.href);
    }
  };

  const handleInputKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      setCursor((c) => (filtered.length === 0 ? 0 : (c + 1) % filtered.length));
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      setCursor((c) =>
        filtered.length === 0 ? 0 : (c - 1 + filtered.length) % filtered.length,
      );
    } else if (e.key === 'Enter' && filtered[cursor]) {
      e.preventDefault();
      execute(filtered[cursor]);
    }
  };

  return (
    <>
      <button
        ref={triggerRef}
        type="button"
        className={variant === 'header' ? 'studio-cmd-trigger' : 'cmd-trigger'}
        onClick={() => setOpen(true)}
        aria-label="Open quick jump command palette (Command+K)"
      >
        <svg
          width="14"
          height="14"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          strokeWidth="2.2"
          strokeLinecap="round"
          strokeLinejoin="round"
          aria-hidden="true"
        >
          <circle cx="11" cy="11" r="7" />
          <path d="m20 20-3.5-3.5" />
        </svg>
        {variant === 'shell' && <span>Jump to…</span>}
        <kbd>⌘K</kbd>
      </button>

      {open && (
        <div
          className="cmd-backdrop"
          role="dialog"
          aria-modal="true"
          aria-label="Quick jump command palette"
          onClick={closePalette}
        >
          <div className="cmd-dialog" onClick={(e) => e.stopPropagation()}>
            <div className="cmd-input-row">
              <svg
                width="16"
                height="16"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth="2"
                strokeLinecap="round"
                strokeLinejoin="round"
                style={{ opacity: 0.65, flexShrink: 0 }}
                aria-hidden="true"
              >
                <circle cx="11" cy="11" r="7" />
                <path d="m20 20-3.5-3.5" />
              </svg>
              <input
                ref={inputRef}
                type="search"
                className="cmd-input"
                placeholder={
                  onSelectPeriod
                    ? 'Jump to a page, switch period (Q1–FY), or search settings…'
                    : 'Jump to rankings, insights, providers, billing, or ops…'
                }
                value={query}
                onChange={(e) => {
                  setQuery(e.target.value);
                  setCursor(0);
                }}
                onKeyDown={handleInputKeyDown}
              />
              <button type="button" className="cmd-esc" onClick={closePalette}>
                ESC
              </button>
            </div>

            <div className="cmd-list" role="listbox" aria-label="Matching destinations">
              {filtered.length === 0 ? (
                <div className="cmd-empty">No matching pages or actions for &ldquo;{query}&rdquo;.</div>
              ) : (
                filtered.map((item, idx) => {
                  const showGroupHeader = idx === 0 || filtered[idx - 1].group !== item.group;
                  return (
                    <div key={item.id}>
                      {showGroupHeader && (
                        <div className="cmd-group-label" role="presentation">
                          {item.group}
                        </div>
                      )}
                      <button
                        ref={(el) => {
                          itemRefs.current[idx] = el;
                        }}
                        type="button"
                        role="option"
                        aria-selected={idx === cursor}
                        className={`cmd-item ${idx === cursor ? 'is-selected' : ''}`}
                        onMouseEnter={() => setCursor(idx)}
                        onClick={() => execute(item)}
                      >
                        <div className="cmd-item__body">
                          <div className="cmd-item__title">{item.title}</div>
                          <div className="cmd-item__sub">{item.subtitle}</div>
                        </div>
                        {item.badge && <span className="cmd-item__badge">{item.badge}</span>}
                      </button>
                    </div>
                  );
                })
              )}
            </div>

            <div className="cmd-footer" aria-hidden="true">
              <span>
                <kbd>↑</kbd> <kbd>↓</kbd> navigate
              </span>
              <span>
                <kbd>↵</kbd> open
              </span>
              <span>
                <kbd>esc</kbd> close
              </span>
            </div>
          </div>
        </div>
      )}
    </>
  );
}
