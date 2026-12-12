// [LAYER: UI]
'use client';

import Link from 'next/link';
import { useAuthSession } from '@/auth/useAuthSession';
import { AccountShell } from './AccountShell';

function fmtShortDate(iso: string | null): string {
  if (!iso) return 'No expiry';
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toISOString().slice(0, 10);
}

export function AccountSessionsClient() {
  const auth = useAuthSession({ autoFetchSecurityLists: true });

  return (
    <>
      <AccountShell current="sessions" mode={auth.mode} session={auth.session} />

      <div className="acct-main">
        <div className="acct-top">
          <h1>Active sessions &amp; devices.</h1>
          <div className="acct-top__actions">
            <Link href="/settings#security" className="acct-action-btn">
              Rotate Password
            </Link>
            {auth.session.authenticated && (
              <button
                type="button"
                className="acct-action-btn acct-action-btn--primary"
                disabled={auth.busy}
                onClick={() => void auth.logout()}
              >
                Sign Out Current
              </button>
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

        {!auth.session.authenticated || !auth.session.account ? (
          <section className="acct-signed-out">
            <h2>Sign in to audit active browser sessions.</h2>
            <p>
              Every sign-in issues a 7-day HttpOnly cookie session that can be inspected and revoked
              individually here.
            </p>
            <Link href="/auth" className="acct-action-btn acct-action-btn--primary">
              Sign In
            </Link>
          </section>
        ) : (
          <section className="acct-console-panel" aria-label="Active sessions ledger">
            <div>
              <h2>Signed-in browsers ({auth.sessions.filter((s) => !s.revoked_at).length} active)</h2>
              <p className="acct-console-sub">
                Revoke any remote browser immediately, or rotate your password in{' '}
                <Link href="/settings#security" style={{ color: 'var(--peri)' }}>
                  Settings → Security
                </Link>{' '}
                to invalidate every other session at once.
              </p>
            </div>

            <div className="acct-item-list">
              {auth.sessions.length === 0 ? (
                <p className="acct-console-sub" style={{ paddingTop: 12 }}>
                  No active session rows returned.
                </p>
              ) : (
                auth.sessions.map((sess) => (
                  <div className="acct-item-row" key={sess.session_id}>
                    <div>
                      <div className="acct-item-title">
                        {sess.device_label}{' '}
                        {sess.is_current && (
                          <span className="acct-pill acct-pill--green" style={{ marginLeft: 6 }}>
                            CURRENT
                          </span>
                        )}
                      </div>
                      <div className="acct-item-meta">
                        {sess.session_id} · Created {fmtShortDate(sess.created_at)} · Exp{' '}
                        {fmtShortDate(sess.expires_at)}
                      </div>
                    </div>
                    {sess.revoked_at ? (
                      <span className="acct-revoked-tag">REVOKED</span>
                    ) : sess.is_current ? (
                      <span className="acct-revoked-tag">THIS BROWSER</span>
                    ) : (
                      <button
                        type="button"
                        className="acct-revoke-btn"
                        disabled={auth.busy}
                        onClick={() => void auth.revokeSession(sess.session_id)}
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
