// [LAYER: UI]
'use client';

import Link from 'next/link';
import type { WorkspaceSummary } from '@/auth/types';
import type { AccountingPeriod, QuarterlyOpsStatement } from '@/ops/types';
import { CommandPalette } from './CommandPalette';

export type OpsSection =
  | 'overview'
  | 'budgets'
  | 'guardrails'
  | 'roi'
  | 'seats'
  | 'statements'
  | 'audit';

const PERIODS: AccountingPeriod[] = ['Q1', 'Q2', 'Q3', 'Q4', 'FY'];

export function OpsShell({
  current,
  isLive,
  authMode,
  authWorkspaces,
  statement,
  period,
  onPeriodChange,
  onSwitchWorkspace,
  alertCount = 0,
  busy,
}: {
  current: OpsSection;
  isLive: boolean;
  authMode: 'cookie' | 'desk_key' | null;
  authWorkspaces: WorkspaceSummary[];
  statement: QuarterlyOpsStatement;
  period: AccountingPeriod;
  onPeriodChange: (p: AccountingPeriod) => void;
  onSwitchWorkspace: (orgId: string) => Promise<void>;
  alertCount?: number;
  busy: boolean;
}) {
  const isSolo = statement.tier === 'solo';
  const finopsEnabled =
    typeof statement.finops_enabled === 'boolean' ? statement.finops_enabled : !isSolo;

  return (
    <div className="ws-shell-bar no-print">
      <div className="ws-shell-bar__inner">
        <div className="ws-context-row">
          <div className="ws-context-left">
            <span
              className={`ws-context-dot ${isLive ? 'ws-context-dot--live' : ''}`}
              aria-hidden="true"
            />
            {isLive && authMode === 'cookie' && authWorkspaces.length > 1 ? (
              <select
                aria-label="Active workspace"
                className="ws-context-select"
                value={statement.org_id}
                disabled={busy}
                onChange={(e) => void onSwitchWorkspace(e.target.value)}
              >
                {authWorkspaces.map((ws) => (
                  <option key={ws.org_id} value={ws.org_id}>
                    {ws.name} ({ws.tier.toUpperCase()})
                  </option>
                ))}
              </select>
            ) : (
              <span className="ws-context-name">{statement.org_name}</span>
            )}
            <span className="ws-tier-pill">{statement.tier.toUpperCase()}</span>
            {isSolo && !finopsEnabled ? (
              <span className="ws-tier-pill ws-tier-pill--soft">FINOPS OPTIONAL</span>
            ) : (
              <span
                className="ws-tier-pill ws-tier-pill--soft"
                title="FinOps spend targets are advisory observability only and never block coding sessions or postures."
              >
                ADVISORY OBSERVABILITY
              </span>
            )}
            <span className="ws-context-meta">
              {finopsEnabled ? `${statement.cost_center_code} · ` : ''}
              {authMode === 'desk_key' ? 'LIVE DESK KEY' : 'LIVE SESSION'}
            </span>
          </div>

          <div className="ws-context-right">
            {isSolo && (
              <Link
                href="/account/insights"
                className="ws-shell-link"
              >
                My Insights →
              </Link>
            )}
            <CommandPalette onSelectPeriod={onPeriodChange} isSolo={isSolo} />

            <div className="ws-seg" role="tablist" aria-label="Accounting period">
              {PERIODS.map((p) => (
                <button
                  key={p}
                  type="button"
                  role="tab"
                  aria-selected={period === p}
                  className={period === p ? 'is-active' : ''}
                  onClick={() => onPeriodChange(p)}
                >
                  {p}
                </button>
              ))}
            </div>
          </div>
        </div>

        <nav className="ws-subnav" aria-label="Intelligence Ops sections">
          <Link href="/ops" aria-current={current === 'overview' ? 'page' : undefined}>
            Overview
          </Link>
          <Link href="/ops/budgets" aria-current={current === 'budgets' ? 'page' : undefined}>
            {isSolo ? 'Personal FinOps' : 'Budgets & Forecast'}
            {isSolo && !finopsEnabled && <span className="ws-subnav__tag">Optional</span>}
          </Link>
          <Link href="/ops/guardrails" aria-current={current === 'guardrails' ? 'page' : undefined}>
            Alerts &amp; Checks
            {alertCount > 0 && <span className="ws-subnav__badge">{alertCount}</span>}
          </Link>
          <Link href="/ops/roi" aria-current={current === 'roi' ? 'page' : undefined}>
            Investment Proof
          </Link>
          <Link href="/ops/seats" aria-current={current === 'seats' ? 'page' : undefined}>
            {isSolo ? 'Seat (1/1)' : 'Team Seats'}
            {!isSolo && statement.idle_seats > 0 && (
              <span className="ws-subnav__badge">{statement.idle_seats} idle</span>
            )}
          </Link>
          <Link href="/ops/statements" aria-current={current === 'statements' ? 'page' : undefined}>
            Accounting Packet
          </Link>
          <Link href="/ops/audit" aria-current={current === 'audit' ? 'page' : undefined}>
            Audit &amp; Keys
          </Link>
        </nav>
      </div>
    </div>
  );
}
