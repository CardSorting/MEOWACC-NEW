// [LAYER: UI]
'use client';

import Link from 'next/link';
import type { AuthSessionState } from '@/auth/types';
import { CommandPalette } from '@/components/ops/CommandPalette';

export type AccountSection =
  | 'workspaces'
  | 'insights'
  | 'billing'
  | 'tokens'
  | 'sessions'
  | 'settings';

export function AccountShell({
  current,
  mode,
  session,
  openErrorsBadge = 0,
}: {
  current: AccountSection;
  mode: 'loading' | 'live' | 'offline';
  session: AuthSessionState;
  openErrorsBadge?: number;
}) {
  const activeWs =
    session.workspaces.find((w) => w.org_id === session.active_org_id) ??
    session.workspaces[0] ??
    null;
  const isSolo = activeWs?.tier === 'solo';
  const finopsEnabled =
    typeof activeWs?.finops_enabled === 'boolean' ? activeWs.finops_enabled : !isSolo;

  return (
    <div className="ws-shell-bar">
      <div className="ws-shell-bar__inner">
        <div className="ws-context-row">
          <div className="ws-context-left">
            <span
              className={`ws-context-dot ${mode === 'live' && session.authenticated ? 'ws-context-dot--live' : ''}`}
              aria-hidden="true"
            />
            <span className="ws-context-name">
              {session.account ? session.account.display_name : 'MEOW/ACC Account'}
            </span>
            {activeWs && (
              <span className="ws-tier-pill">{activeWs.tier.toUpperCase()}</span>
            )}
            <span className="ws-context-meta">
              {activeWs
                ? finopsEnabled
                  ? `${activeWs.name} · ${activeWs.cost_center_code}`
                  : `${activeWs.name} · FinOps optional`
                : 'Not signed in'}{' '}
              ·{' '}
              {mode === 'loading'
                ? 'CONNECTING'
                : mode === 'live' && session.authenticated
                  ? 'LIVE SESSION'
                  : 'SIGN IN REQUIRED'}
            </span>
          </div>

          <div className="ws-context-right">
            {session.authenticated && session.tier_subscribed === false && (
              <Link
                href="/onboarding/plan"
                className="acct-action-btn acct-action-btn--primary"
                style={{ padding: '6px 12px', fontSize: 13 }}
              >
                Choose Workspace Tier →
              </Link>
            )}
            <CommandPalette isSolo={isSolo} />
            <Link
              href={isSolo && !finopsEnabled && current !== 'insights' ? '/account/insights' : '/ops'}
              className="acct-action-btn"
              style={{ padding: '6px 12px', fontSize: 13 }}
            >
              {isSolo && !finopsEnabled && current !== 'insights'
                ? 'My Insights →'
                : isSolo && !finopsEnabled
                  ? 'Ops (Optional) →'
                  : 'Intelligence Ops →'}
            </Link>
          </div>
        </div>

        <nav className="ws-subnav" aria-label="Account sections">
          <Link href="/account" aria-current={current === 'workspaces' ? 'page' : undefined}>
            Workspaces
          </Link>
          <Link href="/account/insights" aria-current={current === 'insights' ? 'page' : undefined}>
            Usage &amp; Insights
            {openErrorsBadge > 0 && (
              <span
                className="ws-subnav__badge"
                title={`${openErrorsBadge} error code${openErrorsBadge === 1 ? '' : 's'} to address`}
              >
                {openErrorsBadge}
              </span>
            )}
          </Link>
          <Link href="/account/billing" aria-current={current === 'billing' ? 'page' : undefined}>
            Billing &amp; Plans
          </Link>
          <Link href="/account/tokens" aria-current={current === 'tokens' ? 'page' : undefined}>
            API Tokens
          </Link>
          <Link href="/account/sessions" aria-current={current === 'sessions' ? 'page' : undefined}>
            Active Sessions
          </Link>
          <Link href="/settings" aria-current={current === 'settings' ? 'page' : undefined}>
            Settings
          </Link>
        </nav>
      </div>
    </div>
  );
}
