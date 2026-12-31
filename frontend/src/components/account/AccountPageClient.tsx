// [LAYER: UI]
'use client';

import Link from 'next/link';
import { useState } from 'react';
import { AccountTier } from '../../auth/types';
import { useAuthSession } from '../../auth/useAuthSession';
import { AccountShell } from './AccountShell';

function initialsFor(name: string): string {
  const parts = name
    .replace(/\([^)]*\)/g, '')
    .trim()
    .split(/\s+/)
    .map((w) => w.replace(/[^A-Za-z0-9]/g, ''))
    .filter(Boolean);
  if (parts.length === 0) return 'MA';
  if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
  return `${parts[0][0]}${parts[parts.length - 1][0]}`.toUpperCase();
}

export function AccountPageClient() {
  const auth = useAuthSession();

  const [showNewWs, setShowNewWs] = useState(false);
  const [wsName, setWsName] = useState('');
  const [wsTier, setWsTier] = useState<AccountTier>('solo');
  const [wsGl, setWsGl] = useState('');
  const [wsBudget, setWsBudget] = useState('');
  const [mintedWsKey, setMintedWsKey] = useState<string | null>(null);
  const [copiedKey, setCopiedKey] = useState(false);

  const copySecret = async (value: string) => {
    try {
      await navigator.clipboard.writeText(value);
      setCopiedKey(true);
      setTimeout(() => setCopiedKey(false), 2000);
    } catch {
      setCopiedKey(false);
    }
  };

  const handleCreateWorkspace = async (e: React.FormEvent) => {
    e.preventDefault();
    const isSoloNew = wsTier === 'solo';
    const parsedBudget = Number(wsBudget);
    const hasCustomBudget = Number.isFinite(parsedBudget) && parsedBudget > 0;
    const hasCustomGl = Boolean(wsGl.trim());
    const res = await auth.createWorkspace({
      name: wsName,
      tier: wsTier,
      cost_center_code: hasCustomGl ? wsGl.trim() : undefined,
      monthly_budget_usd: hasCustomBudget ? parsedBudget : isSoloNew ? 0 : undefined,
      finops_enabled: isSoloNew ? hasCustomBudget || hasCustomGl : true,
    });
    if (res.ok) {
      setWsName('');
      setWsGl('');
      setWsBudget('');
      setShowNewWs(false);
      if (res.deskKey) setMintedWsKey(res.deskKey);
    }
  };

  const account = auth.session.account;
  const activeWs =
    auth.session.workspaces.find((w) => w.org_id === auth.session.active_org_id) ??
    auth.session.workspaces[0] ??
    null;
  const activeIsSolo = activeWs?.tier === 'solo';
  const activeFinopsEnabled =
    typeof activeWs?.finops_enabled === 'boolean' ? activeWs.finops_enabled : !activeIsSolo;

  return (
    <>
      <AccountShell current="workspaces" mode={auth.mode} session={auth.session} />

      <div className="acct-main">
        <div className="acct-top">
          <h1>Workspaces &amp; identity.</h1>
          <div className="acct-top__actions">
            <Link href="/account/insights" className="acct-action-btn">
              Usage &amp; Insights
            </Link>
            <Link href="/account/tokens" className="acct-action-btn">
              API Tokens
            </Link>
            {auth.session.authenticated ? (
              <button
                type="button"
                className="acct-action-btn acct-action-btn--primary"
                onClick={() => void auth.logout()}
                disabled={auth.busy}
              >
                Sign Out
              </button>
            ) : (
              <Link href="/auth" className="acct-action-btn acct-action-btn--primary">
                Sign In
              </Link>
            )}
          </div>
        </div>

        {auth.error && (
          <div className="acct-notice acct-notice--error" role="alert">
            {auth.error}
          </div>
        )}
        {auth.notice && (
          <div className="acct-notice" role="status">
            {auth.notice}
          </div>
        )}

        {!auth.session.authenticated || !account ? (
          <section className="acct-signed-out">
            <h2>Sign in to manage workspaces, tokens, and sessions.</h2>
            <p>
              Your browser does not currently hold an active MEOW/ACC session cookie. Sign in or
              provision a new workspace to unlock Pro Desk rankings and multi-tenant OPEX
              dashboards.
            </p>
            <div className="acct-top__actions">
              <Link href="/auth" className="acct-action-btn acct-action-btn--primary">
                Sign In
              </Link>
              <Link href="/auth?mode=signup" className="acct-action-btn">
                Create Account
              </Link>
            </div>
          </section>
        ) : (
          <>
            <section className="acct-plate" aria-label="Account identity and connected dashboards">
              <div className="acct-identity">
                <div className="acct-identity__left">
                  <div className="acct-avatar" aria-hidden="true">
                    {initialsFor(account.display_name)}
                  </div>
                  <div>
                    <p className="acct-identity__name">{account.display_name}</p>
                    <div className="acct-identity__meta">
                      <span>{account.email}</span>
                      <span>{account.account_id}</span>
                      <span>ROLE · {account.role.toUpperCase()}</span>
                    </div>
                  </div>
                </div>

                <div className="acct-badges">
                  <span className="acct-pill acct-pill--green">OPEN ACCESS · PRO DESK</span>
                  {activeWs && (
                    <span className="acct-pill">
                      {activeFinopsEnabled
                        ? `${activeWs.cost_center_code} · FINOPS ON`
                        : 'FINOPS OPTIONAL'}
                    </span>
                  )}
                </div>
              </div>

              <div className="acct-launchpad">
                <Link href="/account/insights" className="acct-launch-item">
                  <span className="acct-launch-item__title">My Usage &amp; Insights →</span>
                  <span className="acct-launch-item__sub">
                    Activity squares, time spent per session, token &amp; cache savings, crash map,
                    and error-code fixes.
                  </span>
                  <span className="acct-launch-item__spec">
                    PERSONAL ANALYTICS · MEOWACC.ACCOUNT.INSIGHTS/V1
                  </span>
                </Link>

                <Link href="/ops" className="acct-launch-item">
                  <span className="acct-launch-item__title">
                    {activeIsSolo && !activeFinopsEnabled
                      ? 'Personal FinOps (Optional) →'
                      : 'Intelligence Ops →'}
                  </span>
                  <span className="acct-launch-item__sub">
                    {activeIsSolo && !activeFinopsEnabled
                      ? 'Optional spend tracking, personal budget alerts, and freelance statements — off by default on Solo.'
                      : 'Executive pulse, CFO break-even proof, team seats, and quarterly OPEX packets.'}
                  </span>
                  <span className="acct-launch-item__spec">
                    {activeWs ? activeWs.name : 'Workspace'} ·{' '}
                    {activeFinopsEnabled ? account.settings.default_accounting_period : 'OPT-IN'}
                  </span>
                </Link>

                <Link href="/settings" className="acct-launch-item">
                  <span className="acct-launch-item__title">Dashboard &amp; Preferences →</span>
                  <span className="acct-launch-item__sub">
                    Pick your default landing view, rankings sort lens, and optional spend alerts.
                  </span>
                  <span className="acct-launch-item__spec">
                    DEFAULT: /{account.settings.default_dashboard === 'insights' ? 'account/insights' : account.settings.default_dashboard}
                  </span>
                </Link>
              </div>
            </section>

            <section className="acct-section" aria-label="Organization workspaces">
              <div className="acct-section__head">
                <div>
                  <h2>Workspaces ({auth.session.workspaces.length})</h2>
                  <p className="acct-section__sub">
                    Switch active workspaces — every workspace includes Open Access (up to 250 seats
                    and optional FinOps observability).
                  </p>
                </div>
                <button
                  type="button"
                  className="acct-action-btn acct-action-btn--primary"
                  onClick={() => setShowNewWs((v) => !v)}
                >
                  {showNewWs ? 'Close Form' : '+ New Workspace'}
                </button>
              </div>

              {mintedWsKey && (
                <div
                  className="acct-token-reveal"
                  style={{ background: '#05060a', color: '#f7faff' }}
                >
                  <strong style={{ fontSize: 13.5 }}>
                    One-time Organization Desk Key for your new workspace:
                  </strong>
                  <div className="acct-token-reveal__code">
                    <span>{mintedWsKey}</span>
                    <button
                      type="button"
                      className="acct-submit-sm"
                      onClick={() => void copySecret(mintedWsKey)}
                    >
                      {copiedKey ? 'Copied' : 'Copy Key'}
                    </button>
                  </div>
                </div>
              )}

              {showNewWs && (
                <form className="acct-drawer" onSubmit={(e) => void handleCreateWorkspace(e)}>
                  <div className="acct-drawer-grid">
                    <div className="acct-field">
                      <label htmlFor="ws-name">Workspace name</label>
                      <input
                        id="ws-name"
                        type="text"
                        required
                        className="acct-input"
                        placeholder="Enterprise Engineering"
                        value={wsName}
                        onChange={(e) => setWsName(e.target.value)}
                      />
                    </div>
                    <div className="acct-field">
                      <label htmlFor="ws-tier">Workspace profile</label>
                      <select
                        id="ws-tier"
                        className="acct-select"
                        value={wsTier}
                        onChange={(e) => setWsTier(e.target.value as AccountTier)}
                      >
                        <option value="solo">Personal (FinOps optional · 250 seats)</option>
                        <option value="studio">Team Studio (FinOps on · 250 seats)</option>
                        <option value="enterprise">Engineering Org (FinOps on · 250 seats)</option>
                      </select>
                    </div>
                    <div className="acct-field">
                      <label htmlFor="ws-gl">
                        GL Cost Center {wsTier === 'solo' ? '(Optional)' : ''}
                      </label>
                      <input
                        id="ws-gl"
                        type="text"
                        className="acct-input acct-input--mono"
                        placeholder={wsTier === 'solo' ? 'Skip for personal desk' : 'GL-6420-AI'}
                        value={wsGl}
                        onChange={(e) => setWsGl(e.target.value)}
                      />
                    </div>
                    <div className="acct-field">
                      <label htmlFor="ws-budget">
                        Monthly Cap ($) {wsTier === 'solo' ? '(Optional)' : ''}
                      </label>
                      <input
                        id="ws-budget"
                        type="number"
                        min={0}
                        step={50}
                        className="acct-input acct-input--mono"
                        placeholder={wsTier === 'solo' ? '0 (no cap)' : '1200'}
                        value={wsBudget}
                        onChange={(e) => setWsBudget(e.target.value)}
                      />
                    </div>
                    <button type="submit" className="acct-submit-sm" disabled={auth.busy}>
                      Provision
                    </button>
                  </div>
                </form>
              )}

              <div className="acct-ledger">
                <div className="acct-ws-row acct-ws-row--head" aria-hidden="true">
                  <span>Workspace</span>
                  <span>Access</span>
                  <span>Cost Center</span>
                  <span>Seat Cap</span>
                  <span>Status</span>
                </div>
                {auth.session.workspaces.map((ws) => (
                  <div className="acct-ws-row" key={ws.org_id}>
                    <div>
                      <div className="acct-ws-name">{ws.name}</div>
                      <div className="acct-ws-id">{ws.org_id}</div>
                    </div>
                    <span className="acct-mono">OPEN ACCESS</span>
                    <span className="acct-mono">
                      {ws.finops_enabled === false ? 'Optional (Off)' : ws.cost_center_code}
                    </span>
                    <span className="acct-mono">{ws.seat_limit} seat{ws.seat_limit === 1 ? '' : 's'}</span>
                    <div>
                      {ws.active ? (
                        <span className="acct-ws-active-tag">ACTIVE</span>
                      ) : (
                        <button
                          type="button"
                          className="acct-ws-switch-btn"
                          disabled={auth.busy}
                          onClick={() => void auth.switchWorkspace(ws.org_id)}
                        >
                          Switch Active
                        </button>
                      )}
                    </div>
                  </div>
                ))}
              </div>
            </section>
          </>
        )}
      </div>
    </>
  );
}
