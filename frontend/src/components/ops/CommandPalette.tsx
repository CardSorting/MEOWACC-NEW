// [LAYER: UI]
'use client';

import { useRouter } from 'next/navigation';
import { useEffect, useMemo, useRef, useState } from 'react';
import type { AccountingPeriod } from '@/ops/types';

interface PaletteAction {
  id: string;
  group: 'Intelligence Ops' | 'Account & Security' | 'Quick Switch';
  title: string;
  subtitle: string;
  keywords: string;
  href?: string;
  onSelect?: () => void;
}

export function CommandPalette({
  onSelectPeriod,
}: {
  onSelectPeriod?: (p: AccountingPeriod) => void;
}) {
  const router = useRouter();
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState('');
  const [cursor, setCursor] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);

  const actions = useMemo<PaletteAction[]>(() => {
    const base: PaletteAction[] = [
      {
        id: 'ops-overview',
        group: 'Intelligence Ops',
        title: 'Ops Overview & Triage',
        subtitle: '/ops · Live pulse, deployment trajectory, and prioritized action queue',
        keywords: 'overview pulse dashboard home ops triage',
        href: '/ops',
      },
      {
        id: 'ops-budgets',
        group: 'Intelligence Ops',
        title: 'FinOps Budgets, Forecast & Chargebacks',
        subtitle: '/ops/budgets · Daily burn rate, calendar pacing, GL controls & $/1K lines',
        keywords: 'budgets forecast finops run rate burn gl cost center chargeback',
        href: '/ops/budgets',
      },
      {
        id: 'ops-guardrails',
        group: 'Intelligence Ops',
        title: 'Guardrails & Policy Remediation',
        subtitle: '/ops/guardrails · Live FinOps policy checks & 1-click idle seat reclamation',
        keywords: 'guardrails policy alerts waste reclaim batch remediation',
        href: '/ops/guardrails',
      },
      {
        id: 'ops-roi',
        group: 'Intelligence Ops',
        title: 'Investment Proof & CFO Stress Test',
        subtitle: '/ops/roi · Break-even seconds per diff & $100 AI bill anatomy',
        keywords: 'roi cfo break even economics investment proof bill',
        href: '/ops/roi',
      },
      {
        id: 'ops-seats',
        group: 'Intelligence Ops',
        title: 'Team Seats & Spend Caps',
        subtitle: '/ops/seats · Filter seats, edit monthly caps, provision or reclaim seats',
        keywords: 'seats team users cap budget idle suspend reclaim',
        href: '/ops/seats',
      },
      {
        id: 'ops-statements',
        group: 'Intelligence Ops',
        title: 'Quarterly OPEX Accounting Packet',
        subtitle: '/ops/statements · Print-ready GL ledger, chargebacks, and SHA-256 digest',
        keywords: 'statements accounting opex finance pdf print sha256 gl chargeback',
        href: '/ops/statements',
      },
      {
        id: 'ops-audit',
        group: 'Intelligence Ops',
        title: 'Governance Audit Log & Desk Keys',
        subtitle: '/ops/audit · Immutable audit trail & one-click Org Desk Key rotation',
        keywords: 'audit log security desk key rotate compliance',
        href: '/ops/audit',
      },
      {
        id: 'onboarding',
        group: 'Account & Security',
        title: 'Tier Onboarding Wizard',
        subtitle: '/onboarding · 3-stage Account → Tier Activation → Workspace FinOps setup',
        keywords: 'onboarding wizard setup tier plan activate workspace archetype',
        href: '/onboarding',
      },
      {
        id: 'pricing',
        group: 'Account & Security',
        title: 'Pricing Tiers & TCO Calculator',
        subtitle: '/pricing · Compare $0 Solo, $39 Studio (15 seats), and $249 Enterprise (250 seats)',
        keywords: 'pricing tiers plans cost tco savings upgrade checkout',
        href: '/pricing',
      },
      {
        id: 'account-billing',
        group: 'Account & Security',
        title: 'Billing, Plans & Invoices',
        subtitle: '/account/billing · Subscribe, switch intervals, apply promo codes & view invoices',
        keywords: 'billing subscription stripe checkout invoices promo portal cancel',
        href: '/account/billing',
      },
      {
        id: 'rankings',
        group: 'Account & Security',
        title: 'AI Model Tokenomics Market Cap',
        subtitle: '/ · CoinMarketCap-style Verified Token Cap, KV-cache supply & sparklines',
        keywords: 'rankings home market cap coinmarketcap tokenomics exchange ticker watchlist',
        href: '/',
      },
      {
        id: 'harnesses',
        group: 'Account & Security',
        title: 'Coding Harnesses & MCP Sync',
        subtitle: '/harnesses · Live MEOWACC & external MCP harness rankings',
        keywords: 'harnesses mcp sync meowacc claude cursor codex',
        href: '/harnesses',
      },
      {
        id: 'analytics',
        group: 'Account & Security',
        title: 'Analytics Overview & Live Pulse',
        subtitle: '/analytics · Scheduled MEOWACC pulse, hero turn race, and podium',
        keywords: 'analytics overview models benchmark velocity pulse',
        href: '/analytics',
      },
      {
        id: 'analytics-models',
        group: 'Account & Security',
        title: 'Model Velocity Leaderboard',
        subtitle: '/analytics/models · Multi-lens verified ship rate, latency, cache & filters',
        keywords: 'analytics models leaderboard zenith tokens ship rate latency cache',
        href: '/analytics/models',
      },
      {
        id: 'analytics-economics',
        group: 'Account & Security',
        title: 'Run Economics & Failure Waste Tax',
        subtitle: '/analytics/economics · Cost frontier, honest billing mix & org routing simulator',
        keywords: 'analytics economics finops failure waste tax cost frontier routing simulator',
        href: '/analytics/economics',
      },
      {
        id: 'analytics-telemetry',
        group: 'Account & Security',
        title: 'HEAV3NS-MICRO Runtime Telemetry',
        subtitle: '/analytics/telemetry · 6-pillar latency waterfall, MEOW DAG tools & GLXB v3 codec',
        keywords: 'analytics telemetry heav3ns-micro dag tools waterfall ttft cas glxb',
        href: '/analytics/telemetry',
      },
      {
        id: 'analytics-drift',
        group: 'Account & Security',
        title: 'Drift Watch & Regression Chronicle',
        subtitle: '/analytics/drift · Weekly cache cliffs, latency drift, movers & publish log',
        keywords: 'analytics drift chronicle trends regressions alerts movers',
        href: '/analytics/drift',
      },
      {
        id: 'rankings-compare',
        group: 'Account & Security',
        title: 'Workday Comparator & Methodology Lab',
        subtitle: '/rankings/compare · 40-turn workday impact, cost/100 lines & weight personas',
        keywords: 'rankings compare workday methodology privacy weights',
        href: '/rankings/compare',
      },
      {
        id: 'rankings-desk',
        group: 'Account & Security',
        title: 'Pro Desk Access & Terminal Vault',
        subtitle: '/rankings/desk · Desk Key auth, pinned watchlist & saved routing mixes',
        keywords: 'rankings desk key pro tape watchlist vault',
        href: '/rankings/desk',
      },
      {
        id: 'account-insights',
        group: 'Account & Security',
        title: 'My Usage, Activity Squares & Error Codes',
        subtitle: '/account/insights · Session time spent, tokens, crash locations & plain-English fixes',
        keywords: 'insights usage activity squares heatmap sessions time spent crashes error codes tokens personal analytics',
        href: '/account/insights',
      },
      {
        id: 'account-workspaces',
        group: 'Account & Security',
        title: 'Workspaces & Identity',
        subtitle: '/account · Switch org contexts or provision a new workspace',
        keywords: 'account workspaces orgs switch profile',
        href: '/account',
      },
      {
        id: 'account-tokens',
        group: 'Account & Security',
        title: 'Scoped API Tokens Vault',
        subtitle: '/account/tokens · Issue and revoke least-privilege Bearer tokens',
        keywords: 'tokens api bearer key scopes revoke',
        href: '/account/tokens',
      },
      {
        id: 'account-sessions',
        group: 'Account & Security',
        title: 'Active Sessions & Devices',
        subtitle: '/account/sessions · Inspect and revoke 7-day HttpOnly cookie sessions',
        keywords: 'sessions devices logout cookies security',
        href: '/account/sessions',
      },
      {
        id: 'settings',
        group: 'Account & Security',
        title: 'Account & FinOps Settings',
        subtitle: '/settings · Blended engineering rate, waste alert ceiling, and password rotation',
        keywords: 'settings preferences rate threshold password give to get',
        href: '/settings',
      },
      {
        id: 'auth',
        group: 'Account & Security',
        title: 'Sign In / Create Account',
        subtitle: '/auth · Authenticate with HttpOnly session cookie or create a workspace',
        keywords: 'auth login signin signup register',
        href: '/auth',
      },
    ];

    if (onSelectPeriod) {
      const periods: AccountingPeriod[] = ['Q1', 'Q2', 'Q3', 'Q4', 'FY'];
      for (const p of periods) {
        base.push({
          id: `period-${p}`,
          group: 'Quick Switch',
          title: `Switch Accounting Period to ${p}`,
          subtitle: `Update all Intelligence Ops views to ${p} 2026`,
          keywords: `period quarter ${p.toLowerCase()} fiscal year`,
          onSelect: () => onSelectPeriod(p),
        });
      }
    }
    return base;
  }, [onSelectPeriod]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return actions;
    return actions.filter(
      (a) =>
        a.title.toLowerCase().includes(q) ||
        a.subtitle.toLowerCase().includes(q) ||
        a.keywords.includes(q),
    );
  }, [actions, query]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setOpen((v) => !v);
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
      setCursor((c) => Math.min(filtered.length - 1, c + 1));
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      setCursor((c) => Math.max(0, c - 1));
    } else if (e.key === 'Enter' && filtered[cursor]) {
      e.preventDefault();
      execute(filtered[cursor]);
    }
  };

  return (
    <>
      <button
        type="button"
        className="cmd-trigger"
        onClick={() => setOpen(true)}
        aria-label="Open command palette (Command+K)"
      >
        <span>Jump to…</span>
        <kbd>⌘K</kbd>
      </button>

      {open && (
        <div
          className="cmd-backdrop"
          role="dialog"
          aria-modal="true"
          aria-label="Command palette"
          onClick={() => setOpen(false)}
        >
          <div className="cmd-dialog" onClick={(e) => e.stopPropagation()}>
            <div className="cmd-input-row">
              <input
                ref={inputRef}
                type="search"
                className="cmd-input"
                placeholder="Jump to a route, switch period (Q1–FY), or open Guardrails…"
                value={query}
                onChange={(e) => {
                  setQuery(e.target.value);
                  setCursor(0);
                }}
                onKeyDown={handleInputKeyDown}
              />
              <button type="button" className="cmd-esc" onClick={() => setOpen(false)}>
                ESC
              </button>
            </div>

            <div className="cmd-list" role="listbox">
              {filtered.length === 0 ? (
                <div className="cmd-empty">No matching routes or commands.</div>
              ) : (
                filtered.map((item, idx) => (
                  <button
                    key={item.id}
                    type="button"
                    role="option"
                    aria-selected={idx === cursor}
                    className={`cmd-item ${idx === cursor ? 'is-selected' : ''}`}
                    onMouseEnter={() => setCursor(idx)}
                    onClick={() => execute(item)}
                  >
                    <div>
                      <div className="cmd-item__title">{item.title}</div>
                      <div className="cmd-item__sub">{item.subtitle}</div>
                    </div>
                    <span className="cmd-item__group">{item.group}</span>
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
