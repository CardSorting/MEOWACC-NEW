// [LAYER: UI]
'use client';

import Link from 'next/link';
import { useEffect, useState, type FormEvent } from 'react';
import { useAuthSession } from '@/auth/useAuthSession';
import { GoogleSignInButton } from '@/components/auth/GoogleSignInButton';

export function DeviceApproveClient() {
  const auth = useAuthSession();
  const [userCode, setUserCode] = useState('');
  const [selectedOrgId, setSelectedOrgId] = useState('');
  const [acceptTerms, setAcceptTerms] = useState(false);
  const [acceptPrivacy, setAcceptPrivacy] = useState(false);
  const [acceptTelemetry, setAcceptTelemetry] = useState(false);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [approvedInfo, setApprovedInfo] = useState<{
    org_name: string;
    plan_tier: string;
    seat_handle: string;
  } | null>(null);

  useEffect(() => {
    if (typeof window === 'undefined') return;
    const params = new URLSearchParams(window.location.search);
    const code = params.get('code');
    if (code) setUserCode(code.trim().toUpperCase());
  }, []);

  useEffect(() => {
    if (!selectedOrgId && auth.session.active_org_id) {
      setSelectedOrgId(auth.session.active_org_id);
    }
  }, [auth.session.active_org_id, selectedOrgId]);

  const allAgreed = acceptTerms && acceptPrivacy && acceptTelemetry;

  const handleApprove = async (e: FormEvent) => {
    e.preventDefault();
    if (!allAgreed || !userCode.trim()) return;
    setBusy(true);
    setErr(null);
    try {
      const resp = await fetch('/api/auth/device/approve', {
        method: 'POST',
        credentials: 'include',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          user_code: userCode.trim().toUpperCase(),
          org_id: selectedOrgId || undefined,
          accept_terms: acceptTerms,
          accept_privacy: acceptPrivacy,
          accept_telemetry_policy: acceptTelemetry,
        }),
      });
      if (!resp.ok) {
        const data = (await resp.json().catch(() => ({}))) as { message?: string };
        setErr(data.message || 'Could not authorize device code.');
        return;
      }
      const data = (await resp.json()) as {
        binding?: { org_name: string; plan_tier: string; seat_handle: string };
      };
      setApprovedInfo(
        data.binding ?? {
          org_name: 'Your Workspace',
          plan_tier: 'studio',
          seat_handle: 'seat',
        },
      );
    } catch {
      setErr('Network error while authorizing device.');
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="auth-split" aria-label="Authorize native desktop device">
      <div className="auth-editorial">
        <div className="auth-editorial__head">
          <h1>
            Link your <span className="auth-nowrap">MCP Harness</span> or desktop app to your plan.
          </h1>
          <p className="auth-editorial__lead">
            Authorizing this device binds a least-privilege, tier-attached seat token to your
            MEOW/ACC workspace for MEOWACC, CLI agents, and Streamable HTTP <code>/mcp</code>{' '}
            telemetry sync.
          </p>
        </div>

        {userCode && (
          <div className="auth-device-badge" role="status">
            <span>Device code</span>
            <code>{userCode}</code>
          </div>
        )}

        <ul className="auth-highlights">
          <li className="auth-highlight">
            <svg className="auth-highlight__icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
              <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8Z" />
              <path d="M14 2v6h6M8 13h8M8 17h5" />
            </svg>
            <div>
              <div className="auth-highlight__title">Terms of Service (v2026.12)</div>
              <p className="auth-highlight__copy">
                Seat limits, advisory spend observability, and device revocation follow your
                selected Solo, Studio, or Enterprise plan.
              </p>
            </div>
          </li>
          <li className="auth-highlight">
            <svg className="auth-highlight__icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
              <rect x="3" y="11" width="18" height="11" rx="2" />
              <path d="M7 11V7a5 5 0 0 1 10 0v4" />
            </svg>
            <div>
              <div className="auth-highlight__title">Privacy Policy (v2026.12)</div>
              <p className="auth-highlight__copy">
                Zero source code, zero prompts, and zero raw file paths leave your Mac.
              </p>
            </div>
          </li>
          <li className="auth-highlight">
            <svg className="auth-highlight__icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
              <path d="M3 3v18h18" />
              <path d="m19 9-5 5-4-4-3 3" />
            </svg>
            <div>
              <div className="auth-highlight__title">Structural Telemetry (v2026.12)</div>
              <p className="auth-highlight__copy">
                Captures latency, cache hit rate, verified ship rate, and metered spend under your
                salted seat hash.
              </p>
            </div>
          </li>
        </ul>
      </div>

      <div className="auth-card">
        <div className="auth-card__title-row">
          <h2 className="auth-card__title">Authorize device / MCP CLI</h2>
        </div>

        {approvedInfo ? (
          <div className="auth-banner auth-banner--success" role="status">
            <p>
              <strong>Mac authorized.</strong> Linked seat <code>{approvedInfo.seat_handle}</code>{' '}
              on <strong>{approvedInfo.org_name}</strong> ({approvedInfo.plan_tier.toUpperCase()}).
              You can return to MEOWACC now.
            </p>
            <div className="auth-banner__actions">
              <Link href="/ops" className="auth-btn-secondary">
                Open Intelligence Ops
              </Link>
              <Link href="/account" className="auth-btn-secondary">
                Manage Workspaces
              </Link>
            </div>
          </div>
        ) : !auth.session.authenticated || !auth.session.account ? (
          <div className="auth-form">
            <p className="auth-card__lead">
              Sign in to your MEOW/ACC account first, then you&apos;ll return right here to approve
              code <code>{userCode || 'MEOW-XXXXXX'}</code>.
            </p>
            <GoogleSignInButton
              mode="login"
              returnTo={
                userCode
                  ? `/auth/device?code=${encodeURIComponent(userCode)}`
                  : '/auth/device'
              }
              label="Continue with Google to Authorize Device"
            />
            <Link
              href={
                userCode
                  ? `/auth?mode=login&return_to=${encodeURIComponent(`/auth/device?code=${userCode}`)}`
                  : '/auth?mode=login&return_to=%2Fauth%2Fdevice'
              }
              className="auth-submit"
            >
              Sign In with Email →
            </Link>
          </div>
        ) : auth.session.tier_subscribed === false ? (
          <div className="auth-form">
            <div className="auth-banner auth-banner--error" role="status">
              <strong>Active Plan Required:</strong> Your workspace does not have an active plan
              attached yet. Activate <strong>Classic ($0)</strong>,{' '}
              <strong>Native ($8/mo annual)</strong>, <strong>Small Studio</strong>, or{' '}
              <strong>Enterprise</strong> first — we will bring you straight back to approve code{' '}
              <code>{userCode || 'MEOW-XXXXXX'}</code>.
            </div>
            <Link
              href={`/onboarding/plan?return_to=${encodeURIComponent(
                userCode ? `/auth/device?code=${userCode}` : '/auth/device',
              )}`}
              className="auth-submit"
            >
              Choose Plan (Classic $0 / Native $8/mo / Studio) →
            </Link>
          </div>
        ) : (
          <form className="auth-form" onSubmit={(e) => void handleApprove(e)}>
            {err && (
              <div className="auth-banner auth-banner--error" role="alert">
                {err}
              </div>
            )}

            <div className="auth-field">
              <label htmlFor="dev-code">Device verification code</label>
              <input
                id="dev-code"
                type="text"
                required
                className="auth-input auth-input--mono"
                placeholder="MEOW-7K4P9Q"
                value={userCode}
                onChange={(e) => setUserCode(e.target.value.toUpperCase())}
              />
            </div>

            <div className="auth-field">
              <label htmlFor="dev-org">Team &amp; plan workspace</label>
              <select
                id="dev-org"
                className="auth-input"
                value={selectedOrgId}
                onChange={(e) => setSelectedOrgId(e.target.value)}
              >
                {auth.session.workspaces.map((ws) => (
                  <option key={ws.org_id} value={ws.org_id}>
                    {ws.name} ({ws.tier.toUpperCase()} · {ws.cost_center_code})
                  </option>
                ))}
              </select>
            </div>

            <div className="auth-consent-list">
              <label className={`auth-consent-item ${acceptTerms ? 'auth-consent-item--checked' : ''}`}>
                <input
                  type="checkbox"
                  checked={acceptTerms}
                  onChange={(e) => setAcceptTerms(e.target.checked)}
                />
                <span>I agree to the HEAV3NS / MEOW/ACC Terms of Service (v2026.12).</span>
              </label>
              <label className={`auth-consent-item ${acceptPrivacy ? 'auth-consent-item--checked' : ''}`}>
                <input
                  type="checkbox"
                  checked={acceptPrivacy}
                  onChange={(e) => setAcceptPrivacy(e.target.checked)}
                />
                <span>
                  I accept the Privacy Policy (v2026.12): zero source code, prompts, or file paths
                  leave this device.
                </span>
              </label>
              <label className={`auth-consent-item ${acceptTelemetry ? 'auth-consent-item--checked' : ''}`}>
                <input
                  type="checkbox"
                  checked={acceptTelemetry}
                  onChange={(e) => setAcceptTelemetry(e.target.checked)}
                />
                <span>
                  I consent to Structural Telemetry capture (v2026.12) linked to my workspace seat
                  for latency, ship-rate, and FinOps accounting.
                </span>
              </label>
            </div>

            <button
              type="submit"
              className="auth-submit"
              disabled={busy || !allAgreed || !userCode.trim()}
              aria-busy={busy}
            >
              {busy && <span className="auth-spinner" aria-hidden="true" />}
              <span>{busy ? 'Authorizing Mac…' : 'Authorize Mac & Accept Agreements'}</span>
            </button>
          </form>
        )}
      </div>
    </section>
  );
}
