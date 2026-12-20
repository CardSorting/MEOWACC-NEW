// [LAYER: UI]
'use client';

import Link from 'next/link';
import { useEffect, useState } from 'react';
import { useAuthSession } from '@/auth/useAuthSession';
import { GoogleSignInButton } from '@/components/auth/GoogleSignInButton';

interface PendingOAuthRequestInfo {
  request_id: string;
  client_name: string;
  redirect_host: string;
  scopes: string[];
  expires_in_seconds: number;
}

const TIER_QUOTA_COPY: Record<string, { label: string; batch: number; rpm: number; seats: string }> = {
  solo: { label: 'Classic ($0)', batch: 25, rpm: 60, seats: '1 seat' },
  native: { label: 'Native ($8/mo annual)', batch: 50, rpm: 180, seats: '1 seat · 4 native Mac Pods' },
  studio: { label: 'Small Studio', batch: 100, rpm: 300, seats: 'Up to 15 seats + org attribution' },
  enterprise: { label: 'Enterprise', batch: 100, rpm: 1200, seats: 'Up to 250 seats + fleet telemetry' },
};

const SCOPE_LABELS: Record<string, string> = {
  'mcp:connect': 'Open authenticated Streamable HTTP /mcp sessions',
  'mcp:read': 'Query live harness, model tokenomics, and ecosystem rankings tools',
  'telemetry:ingest': 'Sync zero-PII verified turn telemetry with workspace attribution',
  'rankings:pro': 'Read Pro Desk 24h/7d cost frontier & drift lenses',
};

export function McpAuthorizeClient() {
  const auth = useAuthSession();
  const [reqId, setReqId] = useState('');
  const [pending, setPending] = useState<PendingOAuthRequestInfo | null>(null);
  const [loadingReq, setLoadingReq] = useState(true);
  const [reqErr, setReqErr] = useState<string | null>(null);
  const [selectedOrgId, setSelectedOrgId] = useState('');
  const [selectedScopes, setSelectedScopes] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    if (typeof window === 'undefined') return;
    const params = new URLSearchParams(window.location.search);
    const id = params.get('req')?.trim() ?? '';
    setReqId(id);
    if (!id) {
      setLoadingReq(false);
      return;
    }
    let active = true;
    fetch(`/api/oauth/request?req=${encodeURIComponent(id)}`, {
      credentials: 'include',
      cache: 'no-store',
    })
      .then(async (res) => {
        const data = (await res.json().catch(() => ({}))) as Partial<PendingOAuthRequestInfo> & {
          message?: string;
        };
        if (!active) return;
        if (!res.ok) {
          setReqErr(data.message || 'This MCP authorization request has expired.');
          setPending(null);
        } else if (data.request_id) {
          const info = data as PendingOAuthRequestInfo;
          setPending(info);
          setSelectedScopes(info.scopes);
        }
      })
      .catch(() => {
        if (active) setReqErr('Could not load MCP authorization request.');
      })
      .finally(() => {
        if (active) setLoadingReq(false);
      });
    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    if (!selectedOrgId && auth.session.active_org_id) {
      setSelectedOrgId(auth.session.active_org_id);
    }
  }, [auth.session.active_org_id, selectedOrgId]);

  const activeWs =
    auth.session.workspaces.find((w) => w.org_id === (selectedOrgId || auth.session.active_org_id)) ??
    auth.session.workspaces[0] ??
    null;
  const tierKey = activeWs?.tier ?? 'solo';
  const tierQuota = TIER_QUOTA_COPY[tierKey] ?? TIER_QUOTA_COPY.solo;
  const selectedWsSubscribed =
    typeof activeWs?.tier_subscribed === 'boolean'
      ? activeWs.tier_subscribed
      : Boolean(auth.session.tier_subscribed);
  const selfReturnTo = reqId ? `/auth/mcp?req=${encodeURIComponent(reqId)}` : '/auth/mcp';

  const step1Done = auth.session.authenticated && Boolean(auth.session.account);
  const step2Done = step1Done && selectedWsSubscribed;

  const toggleScope = (scope: string) => {
    setSelectedScopes((prev) => {
      if (prev.includes(scope)) {
        return prev.length > 1 ? prev.filter((s) => s !== scope) : prev;
      }
      return [...prev, scope];
    });
  };

  const handleDecision = async (deny: boolean) => {
    if (!reqId) return;
    setBusy(true);
    setErr(null);
    try {
      const resp = await fetch('/api/oauth/approve', {
        method: 'POST',
        credentials: 'include',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          request_id: reqId,
          org_id: selectedOrgId || undefined,
          scopes: selectedScopes.length > 0 ? selectedScopes : undefined,
          deny,
        }),
      });
      const data = (await resp.json().catch(() => ({}))) as {
        redirect_url?: string;
        message?: string;
        error?: string;
      };
      if (!resp.ok) {
        setErr(data.message || 'Could not complete MCP authorization.');
        return;
      }
      if (data.redirect_url) {
        window.location.assign(data.redirect_url);
      }
    } catch {
      setErr('Network error while authorizing MCP client.');
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="auth-split" aria-label="Authorize MCP coding harness">
      <div className="auth-editorial">
        <div className="auth-editorial__head">
          <h1>
            Authorize <span className="auth-nowrap">{pending?.client_name ?? 'MCP Harness'}</span>{' '}
            with your active tier.
          </h1>
          <p className="auth-editorial__lead">
            MEOW/ACC uses OAuth 2.1 with mandatory PKCE S256, RFC 8707 resource binding, and
            rotating tokens to authenticate <code>https://meowacc.com/mcp</code>. Zero prompts,
            source code, or file paths ever leave your machine.
          </p>
        </div>

        <div className="auth-device-badge" role="status">
          <span>Onboarding</span>
          <code>
            1. Account{step1Done ? ' ✓' : ''} → 2. Tier
            {step2Done ? ` (${tierKey.toUpperCase()}) ✓` : ''} → 3. Authorize
          </code>
        </div>

        <ul className="auth-highlights">
          <li className="auth-highlight">
            <svg className="auth-highlight__icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
              <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10Z" />
              <path d="m9 12 2 2 4-4" />
            </svg>
            <div>
              <div className="auth-highlight__title">Active Tier Entitlements</div>
              <p className="auth-highlight__copy">
                <strong>Solo ($0):</strong> 25 turns/batch · 60 req/min · 1 seat.{' '}
                <strong>Studio:</strong> 100 turns/batch · 300 req/min · 15 seats.{' '}
                <strong>Enterprise:</strong> 100 turns/batch · 1,200 req/min · 250 seats.
              </p>
            </div>
          </li>
          <li className="auth-highlight">
            <svg className="auth-highlight__icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
              <rect x="3" y="11" width="18" height="11" rx="2" />
              <path d="M7 11V7a5 5 0 0 1 10 0v4" />
            </svg>
            <div>
              <div className="auth-highlight__title">Zero-PII Firewall + Instant Revocation</div>
              <p className="auth-highlight__copy">
                Only structural token counts, latency, and verified ship rates are accepted. Revoke
                any harness token anytime from <code>/account/tokens</code> or{' '}
                <code>/oauth/revoke</code>.
              </p>
            </div>
          </li>
        </ul>
      </div>

      <div className="auth-card">
        <div className="auth-card__title-row">
          <h2 className="auth-card__title">
            {pending ? `Connect ${pending.client_name}` : 'MEOW/ACC MCP Authorization'}
          </h2>
        </div>

        {loadingReq ? (
          <p className="auth-card__lead">Verifying OAuth 2.1 PKCE request…</p>
        ) : reqErr ? (
          <div className="auth-form">
            <div className="auth-banner auth-banner--error" role="alert">
              {reqErr}
            </div>
            <Link href="/harnesses#mcp-sync" className="auth-submit">
              Open MCP Sync Studio →
            </Link>
          </div>
        ) : !reqId || !pending ? (
          <div className="auth-form">
            <p className="auth-card__lead">
              Point any OAuth 2.1 MCP client (Claude Code, Cursor, VS Code, Windsurf, Antigravity,
              Zed) to <code>https://meowacc.com/mcp</code> to launch automatic browser sign-in, or
              mint a workspace Bearer token directly in the 3-step Sync Studio.
            </p>
            <div className="auth-banner__actions">
              <Link href="/harnesses#mcp-sync" className="auth-submit">
                Open 3-Step MCP Sync Studio →
              </Link>
              <Link href="/account/tokens" className="auth-btn-secondary">
                Manage Scoped Tokens
              </Link>
            </div>
          </div>
        ) : !step1Done ? (
          <div className="auth-form">
            <p className="auth-card__lead">
              <strong>Step 1 of 3:</strong> Sign in or create your MEOW/ACC account to connect{' '}
              <strong>{pending.client_name}</strong> (<code>{pending.redirect_host}</code>). We will
              return you right here automatically.
            </p>
            <GoogleSignInButton
              mode="login"
              returnTo={selfReturnTo}
              label={`Continue with Google to Connect ${pending.client_name}`}
            />
            <Link
              href={`/auth?mode=login&return_to=${encodeURIComponent(selfReturnTo)}`}
              className="auth-submit"
            >
              Sign In with Email →
            </Link>
            <Link
              href={`/auth?mode=signup&return_to=${encodeURIComponent(selfReturnTo)}`}
              className="auth-btn-secondary"
              style={{ textAlign: 'center' }}
            >
              Create New Account &amp; Attach Tier
            </Link>
          </div>
        ) : (
          <div className="auth-form">
            {err && (
              <div className="auth-banner auth-banner--error" role="alert">
                {err}
              </div>
            )}

            <div className="auth-field">
              <label htmlFor="mcp-oauth-org">Authorized workspace &amp; attached tier</label>
              <select
                id="mcp-oauth-org"
                className="auth-input"
                value={selectedOrgId}
                onChange={(e) => setSelectedOrgId(e.target.value)}
              >
                {auth.session.workspaces.map((ws) => (
                  <option key={ws.org_id} value={ws.org_id}>
                    {ws.name} ({ws.tier.toUpperCase()} ·{' '}
                    {ws.tier_subscribed === false ? 'TIER REQUIRED' : ws.subscription_status || 'active'})
                  </option>
                ))}
              </select>
            </div>

            {!selectedWsSubscribed ? (
              <>
                <div className="auth-banner auth-banner--error" role="status">
                  <strong>Step 2 of 3 — Active Tier Required:</strong> Workspace{' '}
                  <strong>{activeWs?.name ?? 'selected'}</strong> does not have an active tier
                  attached yet. Activate <strong>Classic ($0)</strong>,{' '}
                  <strong>Native ($8/mo annual)</strong>, <strong>Small Studio</strong>, or{' '}
                  <strong>Enterprise</strong> to unlock{' '}
                  <code>/mcp</code> — we will bring you straight back to authorize{' '}
                  <strong>{pending.client_name}</strong>.
                </div>
                <Link
                  href={`/onboarding/plan?return_to=${encodeURIComponent(selfReturnTo)}`}
                  className="auth-submit"
                >
                  Choose Plan (Classic $0 / Native $8/mo / Studio / Enterprise) →
                </Link>
              </>
            ) : (
              <>
                <div className="auth-banner auth-banner--success" role="status">
                  <p style={{ margin: 0 }}>
                    <strong>{tierQuota.label}</strong> attached · Up to{' '}
                    <strong>{tierQuota.batch} turns/batch</strong> ·{' '}
                    <strong>{tierQuota.rpm} req/min</strong> · {tierQuota.seats}.
                  </p>
                </div>

                <div className="auth-field">
                  <label>Granted least-privilege MCP scopes (toggle to narrow)</label>
                  <div className="auth-consent-list" style={{ marginTop: 4 }}>
                    {pending.scopes.map((sc) => {
                      const checked = selectedScopes.includes(sc);
                      return (
                        <label
                          key={sc}
                          className={`auth-consent-item ${checked ? 'auth-consent-item--checked' : ''}`}
                        >
                          <input
                            type="checkbox"
                            checked={checked}
                            onChange={() => toggleScope(sc)}
                          />
                          <span>
                            <code>{sc}</code> — {SCOPE_LABELS[sc] ?? 'MCP workspace access'}
                          </span>
                        </label>
                      );
                    })}
                  </div>
                </div>

                <p style={{ fontSize: 12, opacity: 0.72, margin: 0 }}>
                  Callback target: <code>{pending.redirect_host}</code>
                </p>

                <button
                  type="button"
                  className="auth-submit"
                  disabled={busy || selectedScopes.length === 0}
                  onClick={() => void handleDecision(false)}
                >
                  {busy ? 'Authorizing…' : `Authorize ${pending.client_name} →`}
                </button>
                <button
                  type="button"
                  className="auth-btn-secondary"
                  disabled={busy}
                  onClick={() => void handleDecision(true)}
                >
                  Deny &amp; Return
                </button>
              </>
            )}
          </div>
        )}
      </div>
    </section>
  );
}
