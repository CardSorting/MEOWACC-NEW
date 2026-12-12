// [LAYER: UI]
'use client';

import Link from 'next/link';
import { useState } from 'react';
import { IssuedScopedTokenResponse, TOKEN_SCOPE_CATALOG } from '@/auth/types';
import { useAuthSession } from '@/auth/useAuthSession';
import { AccountShell } from './AccountShell';

function fmtShortDate(iso: string | null): string {
  if (!iso) return 'No expiry';
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toISOString().slice(0, 10);
}

export function AccountTokensClient() {
  const auth = useAuthSession({ autoFetchSecurityLists: true });
  const [tokLabel, setTokLabel] = useState('');
  const [tokScopes, setTokScopes] = useState<string[]>(['ops:read', 'statements:read']);
  const [tokDays, setTokDays] = useState('30');
  const [issuedToken, setIssuedToken] = useState<IssuedScopedTokenResponse | null>(null);
  const [copiedId, setCopiedId] = useState<string | null>(null);

  const toggleScope = (scope: string) => {
    setTokScopes((prev) =>
      prev.includes(scope) ? prev.filter((s) => s !== scope) : [...prev, scope],
    );
  };

  const copySecret = async (id: string, value: string) => {
    try {
      await navigator.clipboard.writeText(value);
      setCopiedId(id);
      setTimeout(() => setCopiedId(null), 2000);
    } catch {
      setCopiedId(null);
    }
  };

  const handleIssueToken = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!tokLabel.trim() || tokScopes.length === 0) return;
    const days = Number(tokDays);
    const issued = await auth.issueToken({
      label: tokLabel.trim(),
      scopes: tokScopes,
      expires_in_days: days > 0 ? days : undefined,
    });
    if (issued) {
      setIssuedToken(issued);
      setTokLabel('');
    }
  };

  const activeWs =
    auth.session.workspaces.find((w) => w.org_id === auth.session.active_org_id) ??
    auth.session.workspaces[0] ??
    null;

  return (
    <>
      <AccountShell current="tokens" mode={auth.mode} session={auth.session} />

      <div className="acct-main">
        <div className="acct-top">
          <h1>Scoped API tokens.</h1>
          <div className="acct-top__actions">
            <Link href="/account" className="acct-action-btn">
              ← Workspaces
            </Link>
            <Link href="/ops/audit" className="acct-action-btn">
              Audit Trail
            </Link>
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

        {!auth.session.authenticated || !auth.session.account ? (
          <section className="acct-signed-out">
            <h2>Sign in to issue and revoke scoped API tokens.</h2>
            <p>
              Scoped Bearer tokens are hashed at rest and strictly bound to one workspace and your
              selected permissions.
            </p>
            <Link href="/auth" className="acct-action-btn acct-action-btn--primary">
              Sign In
            </Link>
          </section>
        ) : (
          <section className="acct-console-panel" aria-label="Scoped API tokens vault">
            <div>
              <h2>Issue least-privilege Bearer token</h2>
              <p className="acct-console-sub">
                Bound strictly to <strong>{activeWs?.name ?? 'your active workspace'}</strong> (
                <code>{activeWs?.org_id}</code>). Tokens without <code>rankings:pro</code> remain
                redacted on the global rankings tape.
              </p>
            </div>

            <form
              onSubmit={(e) => void handleIssueToken(e)}
              style={{ display: 'flex', flexDirection: 'column', gap: 14 }}
            >
              <div style={{ display: 'grid', gridTemplateColumns: 'minmax(0, 1fr) 150px', gap: 10 }}>
                <div className="acct-field">
                  <label htmlFor="tok-label">Token label</label>
                  <input
                    id="tok-label"
                    type="text"
                    required
                    className="acct-input"
                    placeholder="Quarterly Bookkeeping Reader"
                    value={tokLabel}
                    onChange={(e) => setTokLabel(e.target.value)}
                  />
                </div>
                <div className="acct-field">
                  <label htmlFor="tok-exp">Expiry</label>
                  <select
                    id="tok-exp"
                    className="acct-select"
                    value={tokDays}
                    onChange={(e) => setTokDays(e.target.value)}
                  >
                    <option value="14">14 days</option>
                    <option value="30">30 days</option>
                    <option value="90">90 days</option>
                    <option value="0">Never</option>
                  </select>
                </div>
              </div>

              <div className="acct-scope-list" role="group" aria-label="Token scopes">
                <button
                  type="button"
                  className="acct-scope-chip acct-scope-chip--on"
                  title="Select recommended least-privilege scopes for /mcp harness syncing"
                  onClick={() => {
                    setTokScopes(['mcp:connect', 'mcp:read', 'telemetry:ingest']);
                    if (!tokLabel.trim()) setTokLabel('MCP Harness Sync');
                  }}
                >
                  ⚡ Preset: MCP Harness Sync
                </button>
                {TOKEN_SCOPE_CATALOG.map((sc) => {
                  const on = tokScopes.includes(sc.id);
                  return (
                    <button
                      key={sc.id}
                      type="button"
                      aria-pressed={on}
                      title={sc.description}
                      className={`acct-scope-chip ${on ? 'acct-scope-chip--on' : ''}`}
                      onClick={() => toggleScope(sc.id)}
                    >
                      {on ? '✓ ' : '+ '}
                      {sc.id}
                    </button>
                  );
                })}
              </div>

              <div>
                <button
                  type="submit"
                  className="acct-submit-sm"
                  disabled={auth.busy || tokScopes.length === 0 || !tokLabel.trim()}
                >
                  Issue Scoped Token
                </button>
              </div>
            </form>

            {issuedToken && (
              <div className="acct-token-reveal">
                <strong style={{ fontSize: 13 }}>
                  Copy your token now — it is hashed with SHA-256 and cannot be shown again:
                </strong>
                <div className="acct-token-reveal__code">
                  <span>{issuedToken.bearer_token}</span>
                  <button
                    type="button"
                    className="acct-submit-sm"
                    onClick={() => void copySecret(issuedToken.token_id, issuedToken.bearer_token)}
                  >
                    {copiedId === issuedToken.token_id ? 'Copied' : 'Copy'}
                  </button>
                </div>
              </div>
            )}

            <div className="acct-item-list">
              {auth.tokens.length === 0 ? (
                <p className="acct-console-sub" style={{ paddingTop: 12 }}>
                  No scoped API tokens issued for this workspace yet.
                </p>
              ) : (
                auth.tokens.map((tok) => (
                  <div className="acct-item-row" key={tok.token_id}>
                    <div>
                      <div className="acct-item-title">{tok.label}</div>
                      <div className="acct-item-meta">
                        {tok.token_id} · {tok.scopes.join(', ')} · Exp {fmtShortDate(tok.expires_at)}
                      </div>
                    </div>
                    {tok.revoked_at ? (
                      <span className="acct-revoked-tag">REVOKED</span>
                    ) : (
                      <button
                        type="button"
                        className="acct-revoke-btn"
                        disabled={auth.busy}
                        onClick={() => void auth.revokeToken(tok.token_id)}
                      >
                        Revoke
                      </button>
                    )}
                  </div>
                ))
              )}
            </div>
          </section>
        )}
      </div>
    </>
  );
}
