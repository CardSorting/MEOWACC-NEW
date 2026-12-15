// [LAYER: UI]
'use client';

import Link from 'next/link';
import { useEffect, useState } from 'react';
import {
  AccountingPeriodCode,
  AccountSettings,
  DEFAULT_ACCOUNT_SETTINGS,
  DefaultDashboard,
  RankingsLens,
} from '@/auth/types';
import { useAuthSession } from '@/auth/useAuthSession';
import { AccountShell } from '@/components/account/AccountShell';

export function SettingsPageClient() {
  const auth = useAuthSession();
  const account = auth.session.account;

  // Profile form state
  const [displayName, setDisplayName] = useState('');

  // Settings form state
  const [draft, setDraft] = useState<AccountSettings>(DEFAULT_ACCOUNT_SETTINGS);

  // Password form state
  const [curPw, setCurPw] = useState('');
  const [newPw, setNewPw] = useState('');
  const [confirmPw, setConfirmPw] = useState('');
  const [localPwErr, setLocalPwErr] = useState<string | null>(null);

  useEffect(() => {
    if (account) {
      setDisplayName(account.display_name);
      setDraft(account.settings);
    }
  }, [account]);

  const handleSaveProfile = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!displayName.trim()) return;
    await auth.updateProfile(displayName.trim());
  };

  const handleSaveDashboards = async (e: React.FormEvent) => {
    e.preventDefault();
    await auth.updateSettings({
      default_dashboard: draft.default_dashboard,
      default_rankings_lens: draft.default_rankings_lens,
      default_accounting_period: draft.default_accounting_period,
    });
  };

  const handleSaveFinops = async (e: React.FormEvent) => {
    e.preventDefault();
    await auth.updateSettings({
      blended_eng_rate_usd: draft.blended_eng_rate_usd,
      target_waste_tax_alert_pct: draft.target_waste_tax_alert_pct,
      idle_seat_reclaim_days: draft.idle_seat_reclaim_days,
    });
  };

  const handleSaveDataStrategy = async (e: React.FormEvent) => {
    e.preventDefault();
    await auth.updateSettings({
      telemetry_contributor_opt_in: draft.telemetry_contributor_opt_in,
      weekly_drift_digest: draft.weekly_drift_digest,
    });
  };

  const handleRotatePassword = async (e: React.FormEvent) => {
    e.preventDefault();
    setLocalPwErr(null);
    if (newPw.length < 8) {
      setLocalPwErr('New password must be at least 8 characters.');
      return;
    }
    if (newPw !== confirmPw) {
      setLocalPwErr('New password confirmation does not match.');
      return;
    }
    const ok = await auth.changePassword(curPw, newPw);
    if (ok) {
      setCurPw('');
      setNewPw('');
      setConfirmPw('');
    }
  };

  return (
    <>
      <AccountShell current="settings" mode={auth.mode} session={auth.session} />
      <div className="set-main">
      <div className="set-top">
        <div>
          <h1>Account &amp; dashboard settings.</h1>
          <p className="set-top__sub">
            Calibrate how Velocity Rankings, Org Operations, and CFO Break-Even proofs load for your
            account.
          </p>
        </div>
        <div className="set-top__actions">
          <Link href="/account" className="set-pill-link">
            ← Account Hub
          </Link>
          <Link href="/ops" className="set-pill-link">
            Open Org Ops
          </Link>
        </div>
      </div>

      {auth.error && (
        <div className="set-feedback set-feedback--error" role="alert">
          {auth.error}
        </div>
      )}
      {auth.notice && (
        <div className="set-feedback" role="status">
          {auth.notice}
        </div>
      )}

      {!auth.session.authenticated || !account ? (
        <section className="set-band set-band--ink">
          <div className="set-band__head">
            <h2>Sign in to edit persistent account settings.</h2>
            <p>
              Dashboard defaults, blended engineering rates, and password rotation require an active
              MEOW/ACC session cookie.
            </p>
          </div>
          <div>
            <Link href="/auth" className="set-save-btn" style={{ textDecoration: 'none' }}>
              Go to Sign In →
            </Link>
          </div>
        </section>
      ) : (
        <div className="set-layout">
          <nav className="set-rail" aria-label="Settings sections">
            <a href="#profile">1. Profile &amp; Identity</a>
            <a href="#dashboards">2. Dashboard Defaults</a>
            <a href="#finops">3. FinOps Observability</a>
            <a href="#data-strategy">4. Data Strategy</a>
            <a href="#security">5. Password &amp; Security</a>
            <div className="set-rail__meta">
              {auth.mode === 'live' ? 'LIVE D1 LEDGER' : 'SIGN IN REQUIRED'}
              <br />
              {account.account_id}
              <br />
              ROLE · {account.role.toUpperCase()}
            </div>
          </nav>

          <div className="set-sections">
            {/* Band 1: Profile & Identity */}
            <form id="profile" className="set-band" onSubmit={(e) => void handleSaveProfile(e)}>
              <div className="set-band__head">
                <h2>Profile &amp; Identity</h2>
                <p>Shown on workspace audit entries and quarterly OPEX statement signatures.</p>
              </div>
              <div className="set-grid-2">
                <div className="set-field">
                  <label htmlFor="set-display-name">Display name</label>
                  <input
                    id="set-display-name"
                    type="text"
                    required
                    maxLength={80}
                    className="set-input"
                    value={displayName}
                    onChange={(e) => setDisplayName(e.target.value)}
                  />
                </div>
                <div className="set-field">
                  <label htmlFor="set-email">Account email</label>
                  <input
                    id="set-email"
                    type="text"
                    readOnly
                    className="set-input set-input--readonly"
                    value={account.email}
                  />
                </div>
              </div>
              <div className="set-save-bar">
                <span className="set-slider-hint">
                  Account ID: <code>{account.account_id}</code>
                </span>
                <button type="submit" className="set-save-btn" disabled={auth.busy}>
                  Save Profile
                </button>
              </div>
            </form>

            {/* Band 2: Dashboard & Pedagogy Defaults */}
            <form
              id="dashboards"
              className="set-band"
              onSubmit={(e) => void handleSaveDashboards(e)}
            >
              <div className="set-band__head">
                <h2>Dashboard &amp; Pedagogy Defaults</h2>
                <p>Choose your landing console, default Rankings sort lens, and reporting period.</p>
              </div>
              <div className="set-grid-3">
                <div className="set-field">
                  <label htmlFor="set-default-dash">Default dashboard</label>
                  <select
                    id="set-default-dash"
                    className="set-select"
                    value={draft.default_dashboard}
                    onChange={(e) =>
                      setDraft((d) => ({
                        ...d,
                        default_dashboard: e.target.value as DefaultDashboard,
                      }))
                    }
                  >
                    <option value="insights">My Usage &amp; Insights (/account/insights)</option>
                    <option value="rankings">Velocity Rankings (/rankings)</option>
                    <option value="account">Account Command Hub (/account)</option>
                    <option value="ops">Ops &amp; FinOps (/ops)</option>
                  </select>
                </div>

                <div className="set-field">
                  <label htmlFor="set-default-lens">Default rankings lens</label>
                  <select
                    id="set-default-lens"
                    className="set-select"
                    value={draft.default_rankings_lens}
                    onChange={(e) =>
                      setDraft((d) => ({
                        ...d,
                        default_rankings_lens: e.target.value as RankingsLens,
                      }))
                    }
                  >
                    <option value="zenith">Velocity Score (Composite)</option>
                    <option value="ship_rate">Verified Ship Rate</option>
                    <option value="efficiency">Cost per Shipped Diff</option>
                    <option value="latency">P95 End-to-End Speed</option>
                    <option value="kv_cache">Prompt Cache Savings</option>
                    <option value="friction">Lowest Human Friction</option>
                    <option value="tokens">Raw Token Volume (Illusion View)</option>
                  </select>
                </div>

                <div className="set-field">
                  <label htmlFor="set-default-period">Accounting period</label>
                  <select
                    id="set-default-period"
                    className="set-select"
                    value={draft.default_accounting_period}
                    onChange={(e) =>
                      setDraft((d) => ({
                        ...d,
                        default_accounting_period: e.target.value as AccountingPeriodCode,
                      }))
                    }
                  >
                    <option value="Q1">Q1 (Jan–Mar)</option>
                    <option value="Q2">Q2 (Apr–Jun)</option>
                    <option value="Q3">Q3 (Jul–Sep)</option>
                    <option value="Q4">Q4 (Oct–Dec)</option>
                    <option value="FY">Full Fiscal Year (FY)</option>
                  </select>
                </div>
              </div>
              <div className="set-save-bar">
                <span className="set-slider-hint">
                  Applies immediately across <code>/rankings</code> and <code>/ops</code>.
                </span>
                <button type="submit" className="set-save-btn" disabled={auth.busy}>
                  Save Dashboard Defaults
                </button>
              </div>
            </form>

            {/* Band 3: FinOps & Governance Guardrails */}
            <form id="finops" className="set-band" onSubmit={(e) => void handleSaveFinops(e)}>
              <div className="set-band__head">
                <h2>FinOps Observability &amp; Alert Thresholds (Advisory Only)</h2>
                <p>
                  All FinOps thresholds are non-blocking observability alerts (and optional on Solo
                  Maker). Crossing a threshold never throttles models or restricts desktop postures;
                  these settings seed your CFO Break-Even Stress Test and alerts on{' '}
                  <code>/ops</code>.
                </p>
              </div>

              <div className="set-slider-row">
                <div className="set-slider-top">
                  <label htmlFor="set-eng-rate" style={{ fontWeight: 800, fontSize: 14 }}>
                    Blended fully-loaded engineering rate
                  </label>
                  <span className="set-slider-val">${draft.blended_eng_rate_usd}/hr</span>
                </div>
                <input
                  id="set-eng-rate"
                  type="range"
                  min={30}
                  max={500}
                  step={5}
                  className="set-range"
                  value={draft.blended_eng_rate_usd}
                  onChange={(e) =>
                    setDraft((d) => ({ ...d, blended_eng_rate_usd: Number(e.target.value) }))
                  }
                />
                <span className="set-slider-hint">
                  Used to calculate exact break-even minutes per verified edit on your quarterly
                  investment proof.
                </span>
              </div>

              <div className="set-slider-row">
                <div className="set-slider-top">
                  <label htmlFor="set-waste-alert" style={{ fontWeight: 800, fontSize: 14 }}>
                    Failure Waste Tax alert ceiling
                  </label>
                  <span className="set-slider-val">{draft.target_waste_tax_alert_pct.toFixed(1)}%</span>
                </div>
                <input
                  id="set-waste-alert"
                  type="range"
                  min={1}
                  max={50}
                  step={0.5}
                  className="set-range"
                  value={draft.target_waste_tax_alert_pct}
                  onChange={(e) =>
                    setDraft((d) => ({
                      ...d,
                      target_waste_tax_alert_pct: Number(e.target.value),
                    }))
                  }
                />
                <span className="set-slider-hint">
                  Flags any workspace or model routing tier where rolled-back turns exceed this
                  share of metered API spend.
                </span>
              </div>

              <div className="set-slider-row">
                <div className="set-slider-top">
                  <label htmlFor="set-idle-days" style={{ fontWeight: 800, fontSize: 14 }}>
                    Idle seat reclamation window
                  </label>
                  <span className="set-slider-val">{draft.idle_seat_reclaim_days} days</span>
                </div>
                <input
                  id="set-idle-days"
                  type="range"
                  min={7}
                  max={180}
                  step={1}
                  className="set-range"
                  value={draft.idle_seat_reclaim_days}
                  onChange={(e) =>
                    setDraft((d) => ({ ...d, idle_seat_reclaim_days: Number(e.target.value) }))
                  }
                />
                <span className="set-slider-hint">
                  Seats with zero verified coding turns for this period are flagged as reclaimable
                  in your seat ledger.
                </span>
              </div>

              <div className="set-save-bar">
                <span className="set-slider-hint">
                  Synced to your account ledger and local CFO simulator.
                </span>
                <button type="submit" className="set-save-btn" disabled={auth.busy}>
                  Save FinOps Thresholds
                </button>
              </div>
            </form>

            {/* Band 4: Data Strategy & Terminal Lock-In */}
            <form
              id="data-strategy"
              className="set-band"
              onSubmit={(e) => void handleSaveDataStrategy(e)}
            >
              <div className="set-band__head">
                <h2>Data Strategy &amp; Give-to-Get Entitlement</h2>
                <p>
                  Control how your workspace participates in anonymous structural benchmarks while
                  enforcing brokered-data discipline.
                </p>
              </div>

              <div>
                <div className="set-toggle-row">
                  <div>
                    <div className="set-toggle-title">Give-to-Get Structural Telemetry Opt-In</div>
                    <p className="set-toggle-desc">
                      Contribute anonymized latency, cache-hit, and ship-rate histograms (zero code,
                      zero prompts, zero file paths) to earn live Pro Desk velocity signals.
                    </p>
                  </div>
                  <button
                    type="button"
                    role="switch"
                    aria-checked={draft.telemetry_contributor_opt_in}
                    className={`set-switch ${draft.telemetry_contributor_opt_in ? 'set-switch--on' : ''}`}
                    onClick={() =>
                      setDraft((d) => ({
                        ...d,
                        telemetry_contributor_opt_in: !d.telemetry_contributor_opt_in,
                      }))
                    }
                  >
                    <span className="set-switch__thumb" />
                  </button>
                </div>

                <div className="set-toggle-row">
                  <div>
                    <div className="set-toggle-title">Weekly Velocity &amp; Drift Digest</div>
                    <p className="set-toggle-desc">
                      Receive a concise Monday summary when flagship models regress on ship rate,
                      latency, or prompt cache stability.
                    </p>
                  </div>
                  <button
                    type="button"
                    role="switch"
                    aria-checked={draft.weekly_drift_digest}
                    className={`set-switch ${draft.weekly_drift_digest ? 'set-switch--on' : ''}`}
                    onClick={() =>
                      setDraft((d) => ({ ...d, weekly_drift_digest: !d.weekly_drift_digest }))
                    }
                  >
                    <span className="set-switch__thumb" />
                  </button>
                </div>
              </div>

              <div className="set-policy-plate" aria-label="Brokered data policy">
                <div>
                  <div className="set-policy-cell__k">Global Rankings Delivery</div>
                  <div className="set-policy-cell__v">TERMINAL_ONLY</div>
                </div>
                <div>
                  <div className="set-policy-cell__k">Bulk CSV / JSON Dumps</div>
                  <div className="set-policy-cell__v">DISABLED SERVER-SIDE</div>
                </div>
                <div>
                  <div className="set-policy-cell__k">Your Org OPEX Filing</div>
                  <div className="set-policy-cell__v">SHA-256 SIGNED PDF</div>
                </div>
              </div>

              <div className="set-save-bar">
                <span className="set-slider-hint">
                  Global insights stay inside the desk; your own quarterly OPEX belongs to Finance.
                </span>
                <button type="submit" className="set-save-btn" disabled={auth.busy}>
                  Save Data Strategy
                </button>
              </div>
            </form>

            {/* Band 5: Password & Session Security */}
            <form
              id="security"
              className="set-band set-band--ink"
              onSubmit={(e) => void handleRotatePassword(e)}
            >
              <div className="set-band__head">
                <h2>Password &amp; Session Security</h2>
                <p>
                  Rotating your password re-hashes with salted PBKDF2-HMAC-SHA256 (100,000 rounds)
                  and immediately revokes every other active browser session.
                </p>
              </div>

              {localPwErr && (
                <div className="set-feedback set-feedback--error" role="alert">
                  {localPwErr}
                </div>
              )}

              <div className="set-grid-3">
                <div className="set-field">
                  <label htmlFor="pw-current">Current password</label>
                  <input
                    id="pw-current"
                    type="password"
                    required
                    autoComplete="current-password"
                    className="set-input"
                    value={curPw}
                    onChange={(e) => setCurPw(e.target.value)}
                  />
                </div>
                <div className="set-field">
                  <label htmlFor="pw-new">New password</label>
                  <input
                    id="pw-new"
                    type="password"
                    required
                    minLength={8}
                    autoComplete="new-password"
                    className="set-input"
                    placeholder="Minimum 8 characters"
                    value={newPw}
                    onChange={(e) => setNewPw(e.target.value)}
                  />
                </div>
                <div className="set-field">
                  <label htmlFor="pw-confirm">Confirm new password</label>
                  <input
                    id="pw-confirm"
                    type="password"
                    required
                    minLength={8}
                    autoComplete="new-password"
                    className="set-input"
                    value={confirmPw}
                    onChange={(e) => setConfirmPw(e.target.value)}
                  />
                </div>
              </div>

              <div className="set-save-bar">
                <span style={{ fontSize: 13, color: 'var(--mist)' }}>
                  Need to inspect active devices? Visit{' '}
                  <Link href="/account" style={{ color: 'var(--peri)' }}>
                    Account Command Hub
                  </Link>
                  .
                </span>
                <button type="submit" className="set-save-btn" disabled={auth.busy}>
                  Rotate Password
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
      </div>
    </>
  );
}
