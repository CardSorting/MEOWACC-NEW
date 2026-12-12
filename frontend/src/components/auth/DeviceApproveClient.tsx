// [LAYER: UI]
'use client';

import Link from 'next/link';
import { useEffect, useState, type FormEvent } from 'react';
import { useAuthSession } from '@/auth/useAuthSession';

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
        <h1>Link HEAV3NS-CODE to your team &amp; plan.</h1>
        <p className="auth-editorial__lead">
          Authorizing this Mac binds a least-privilege seat token to your chosen MEOW/ACC workspace
          so every verified coding run attributes accurately to your team&apos;s OPEX, budget caps,
          and Pro Desk rankings.
        </p>

        <div className="auth-guarantees" role="list">
          <div className="auth-guarantee" role="listitem">
            <span className="auth-guarantee__spec">TERMS v2026.12</span>
            <p className="auth-guarantee__copy">
              <strong>Workspace seat governance</strong> — seat limits, monthly API caps, and
              revocation rules follow your selected Solo, Studio, or Enterprise plan.
            </p>
          </div>
          <div className="auth-guarantee" role="listitem">
            <span className="auth-guarantee__spec">PRIVACY v2026.12</span>
            <p className="auth-guarantee__copy">
              <strong>Zero source code, zero prompts, zero raw paths.</strong> Local privacy
              projection strips every sensitive field before bytes leave your Mac.
            </p>
          </div>
          <div className="auth-guarantee" role="listitem">
            <span className="auth-guarantee__spec">TELEMETRY v2026.12</span>
            <p className="auth-guarantee__copy">
              <strong>Structural execution metrics only</strong> — turn latency, cache hit rate,
              verified ship rate, and metered spend attributed to your salted seat hash.
            </p>
          </div>
        </div>
      </div>

      <div className="auth-plate">
        <div className="auth-plate__head">
          <h2 style={{ fontFamily: 'var(--font-studio)', fontSize: 21 }}>Device Authorization</h2>
          <span className="auth-mode-pill">SEAT-BOUND TOKEN</span>
        </div>

        {approvedInfo ? (
          <div className="auth-banner auth-banner--success">
            <strong>Mac authorized.</strong> Linked seat <code>{approvedInfo.seat_handle}</code> on{' '}
            <strong>{approvedInfo.org_name}</strong> ({approvedInfo.plan_tier.toUpperCase()}). You
            can return to HEAV3NS-CODE now.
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
          <div className="auth-banner">
            Sign in to your MEOW/ACC account first, then return here to approve code{' '}
            <code>{userCode || 'MEOW-XXXXXX'}</code>.
            <div className="auth-banner__actions">
              <Link href="/auth" className="auth-btn-secondary">
                Sign In on MEOW/ACC →
              </Link>
            </div>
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

            <div style={{ display: 'flex', flexDirection: 'column', gap: 10, paddingTop: 4 }}>
              <label style={{ display: 'flex', gap: 10, alignItems: 'flex-start', fontSize: 13.5, cursor: 'pointer' }}>
                <input
                  type="checkbox"
                  checked={acceptTerms}
                  onChange={(e) => setAcceptTerms(e.target.checked)}
                  style={{ marginTop: 3 }}
                />
                <span>I agree to the HEAV3NS / MEOW/ACC Terms of Service (v2026.12).</span>
              </label>
              <label style={{ display: 'flex', gap: 10, alignItems: 'flex-start', fontSize: 13.5, cursor: 'pointer' }}>
                <input
                  type="checkbox"
                  checked={acceptPrivacy}
                  onChange={(e) => setAcceptPrivacy(e.target.checked)}
                  style={{ marginTop: 3 }}
                />
                <span>
                  I accept the Privacy Policy (v2026.12): zero source code, prompts, or file paths
                  leave this device.
                </span>
              </label>
              <label style={{ display: 'flex', gap: 10, alignItems: 'flex-start', fontSize: 13.5, cursor: 'pointer' }}>
                <input
                  type="checkbox"
                  checked={acceptTelemetry}
                  onChange={(e) => setAcceptTelemetry(e.target.checked)}
                  style={{ marginTop: 3 }}
                />
                <span>
                  I consent to Structural Telemetry capture (v2026.12) linked to my workspace seat
                  for latency, ship-rate, and FinOps accounting.
                </span>
              </label>
            </div>

            <button type="submit" className="auth-submit" disabled={busy || !allAgreed || !userCode.trim()}>
              {busy ? 'Authorizing device…' : 'Authorize Mac & Accept Agreements'}
            </button>
          </form>
        )}
      </div>
    </section>
  );
}
