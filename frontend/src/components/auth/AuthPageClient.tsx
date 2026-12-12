// [LAYER: UI]
'use client';

import Link from 'next/link';
import { useRouter } from 'next/navigation';
import { useEffect, useState } from 'react';
import { AccountTier } from '@/auth/types';
import { useAuthSession } from '@/auth/useAuthSession';
import type { BillingInterval } from '@/billing/types';
import {
  extractSignupAttribution,
  ONBOARDING_ROUTES,
  saveOnboardingDraft,
} from '@/onboarding/routing';

type AuthMode = 'login' | 'signup';

function scorePassword(pw: string): { level: 0 | 1 | 2 | 3 | 4; label: string } {
  if (!pw) return { level: 0, label: 'Minimum 8 characters' };
  let pts = 0;
  if (pw.length >= 8) pts += 1;
  if (pw.length >= 12) pts += 1;
  if (/[A-Z]/.test(pw) && /[a-z]/.test(pw)) pts += 1;
  if (/[0-9]/.test(pw) || /[^A-Za-z0-9]/.test(pw)) pts += 1;
  const labels = ['Too short', 'Weak', 'Fair', 'Strong', 'Hardened'];
  return { level: pts as 0 | 1 | 2 | 3 | 4, label: labels[pts] };
}

export function AuthPageClient() {
  const router = useRouter();
  const auth = useAuthSession();
  const [tab, setTab] = useState<AuthMode>('login');
  const [showPw, setShowPw] = useState(false);

  // Login fields
  const [loginEmail, setLoginEmail] = useState('');
  const [loginPassword, setLoginPassword] = useState('');
  const [deviceLabel, setDeviceLabel] = useState('Studio Browser');

  // Signup fields
  const [displayName, setDisplayName] = useState('');
  const [signupEmail, setSignupEmail] = useState('');
  const [signupPassword, setSignupPassword] = useState('');
  const [workspaceName, setWorkspaceName] = useState('');
  const [tier, setTier] = useState<AccountTier>('studio');
  const [billingInterval, setBillingInterval] = useState<BillingInterval>('annual');
  const [promoCode, setPromoCode] = useState('');
  const [costCenter, setCostCenter] = useState('GL-6420-AI');
  const [monthlyBudget, setMonthlyBudget] = useState('3500');

  const [mintedDeskKey, setMintedDeskKey] = useState<string | null>(null);
  const [copiedKey, setCopiedKey] = useState(false);

  useEffect(() => {
    if (typeof window === 'undefined') return;
    const params = new URLSearchParams(window.location.search);
    if (params.get('mode') === 'signup' || params.get('tab') === 'signup') {
      setTab('signup');
    }
    const reqPlan = (params.get('plan') ?? '').trim().toLowerCase();
    if (reqPlan === 'solo' || reqPlan === 'studio' || reqPlan === 'enterprise') {
      setTier(reqPlan);
    }
    const reqInterval = (params.get('interval') ?? params.get('billing') ?? '').trim().toLowerCase();
    if (reqInterval === 'monthly' || reqInterval === 'annual') {
      setBillingInterval(reqInterval);
    }
    const reqPromo = (params.get('promo') ?? params.get('coupon') ?? '').trim().toUpperCase();
    if (reqPromo) {
      setPromoCode(reqPromo);
    }
  }, []);

  const onboardingNextUrl = (() => {
    const q = new URLSearchParams({ plan: tier, interval: billingInterval });
    if (promoCode) q.set('promo', promoCode);
    return `${ONBOARDING_ROUTES.plan}?${q.toString()}`;
  })();

  const pwStrength = scorePassword(signupPassword);

  const handleLogin = async (e: React.FormEvent) => {
    e.preventDefault();
    const ok = await auth.login({
      email: loginEmail,
      password: loginPassword,
      device_label: deviceLabel,
    });
    if (ok) {
      router.push('/account');
    }
  };

  const handleSignup = async (e: React.FormEvent) => {
    e.preventDefault();
    const parsedBudget = Number(monthlyBudget);
    const attribution =
      typeof window !== 'undefined'
        ? extractSignupAttribution(new URLSearchParams(window.location.search))
        : undefined;
    saveOnboardingDraft({
      step: 2,
      email: signupEmail.trim(),
      displayName: displayName.trim(),
      workspaceName: workspaceName.trim() || undefined,
      costCenterCode: costCenter.trim() || undefined,
      monthlyBudgetUsd: Number.isFinite(parsedBudget) && parsedBudget > 0 ? parsedBudget : undefined,
      intendedPlan: tier,
      billingInterval,
      promoCode: promoCode || undefined,
      attribution,
    });
    const res = await auth.signup({
      email: signupEmail,
      display_name: displayName,
      password: signupPassword,
      workspace_name: workspaceName || undefined,
      tier,
      cost_center_code: costCenter || undefined,
      monthly_budget_usd: Number.isFinite(parsedBudget) && parsedBudget > 0 ? parsedBudget : undefined,
      defer_tier_activation: true,
    });
    if (res.ok) {
      if (res.initialDeskKey) {
        setMintedDeskKey(res.initialDeskKey);
      } else {
        router.push(onboardingNextUrl);
      }
    }
  };

  const copyKey = async () => {
    if (!mintedDeskKey) return;
    try {
      await navigator.clipboard.writeText(mintedDeskKey);
      setCopiedKey(true);
      setTimeout(() => setCopiedKey(false), 2000);
    } catch {
      setCopiedKey(false);
    }
  };

  return (
    <section className="auth-split" aria-label="Account authentication">
      <div className="auth-editorial">
        <h1>Sign in to your MEOW/ACC desk.</h1>
        <p className="auth-editorial__lead">
          One authenticated account unlocks your live Pro Desk rankings tape, multi-workspace seat
          governance, and SHA-256-signed quarterly OPEX accounting packets—without opaque enterprise
          contracts.
        </p>

        <div className="auth-guarantees" role="list">
          <div className="auth-guarantee" role="listitem">
            <span className="auth-guarantee__spec">PBKDF2 · 100K</span>
            <p className="auth-guarantee__copy">
              <strong>Salted password hashing</strong> with constant-time verification and
              timing-attack guards on every sign-in.
            </p>
          </div>
          <div className="auth-guarantee" role="listitem">
            <span className="auth-guarantee__spec">HTTPONLY + CSRF</span>
            <p className="auth-guarantee__copy">
              <strong>Browser sessions stay out of JavaScript storage</strong> and verify
              same-origin headers on every state change.
            </p>
          </div>
          <div className="auth-guarantee" role="listitem">
            <span className="auth-guarantee__spec">TERMINAL-ONLY</span>
            <p className="auth-guarantee__copy">
              <strong>Live insights stay inside the desk.</strong> Global rankings remain
              interactive with zero bulk dumps; your own org OPEX prints clean to PDF.
            </p>
          </div>
        </div>

        <div className="auth-routes">
          <Link href="/rankings" className="auth-route-link">
            Explore Velocity Rankings →
          </Link>
          <Link href="/ops" className="auth-route-link">
            Inspect Org Ops &amp; OPEX →
          </Link>
        </div>
      </div>

      <div className="auth-plate">
        <div className="auth-plate__head">
          <div className="auth-tabs" role="tablist" aria-label="Authentication mode">
            <button
              type="button"
              role="tab"
              aria-selected={tab === 'login'}
              className={`auth-tab ${tab === 'login' ? 'auth-tab--active' : ''}`}
              onClick={() => {
                setTab('login');
                auth.clearMessages();
              }}
            >
              Sign In
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={tab === 'signup'}
              className={`auth-tab ${tab === 'signup' ? 'auth-tab--active' : ''}`}
              onClick={() => {
                setTab('signup');
                auth.clearMessages();
              }}
            >
              Create Account
            </button>
          </div>

          <span
            className={`auth-mode-pill ${auth.mode === 'offline' ? 'auth-mode-pill--preview' : ''}`}
          >
            {auth.mode === 'live'
              ? 'LIVE AUTH API'
              : auth.mode === 'offline'
                ? 'API OFFLINE'
                : 'CHECKING…'}
          </span>
        </div>

        {auth.session.authenticated && auth.session.account && !mintedDeskKey && (
          <div className="auth-banner auth-banner--success">
            Signed in as <strong>{auth.session.account.display_name}</strong> (
            {auth.session.account.email}). Your session is active across all MEOW/ACC dashboards.
            <div className="auth-banner__actions">
              <Link href="/account" className="auth-btn-secondary">
                Open Account Hub
              </Link>
              <Link href="/ops" className="auth-btn-secondary">
                Go to Org Ops
              </Link>
              <Link href="/settings" className="auth-btn-secondary">
                Settings
              </Link>
              <button
                type="button"
                className="auth-btn-secondary"
                onClick={() => void auth.logout()}
              >
                Sign Out
              </button>
            </div>
          </div>
        )}

        {mintedDeskKey && (
          <div className="auth-banner auth-banner--success">
            <strong>Workspace provisioned.</strong> Save your one-time Organization Desk Key for
            automated CLI or terminal provisioning—your browser is already signed in via HttpOnly
            cookie.
            <div className="auth-key-reveal">
              <span>{mintedDeskKey}</span>
              <button type="button" className="auth-btn-secondary" onClick={() => void copyKey()}>
                {copiedKey ? 'Copied' : 'Copy'}
              </button>
            </div>
            <div className="auth-banner__actions">
              <Link href={onboardingNextUrl} className="auth-btn-secondary">
                Continue to Step 2: Activate Tier →
              </Link>
              <Link href="/account" className="auth-btn-secondary">
                Account Hub
              </Link>
            </div>
          </div>
        )}

        {auth.error && (
          <div className="auth-banner auth-banner--error" role="alert">
            {auth.error}
          </div>
        )}

        {auth.notice && !mintedDeskKey && (
          <div className="auth-banner auth-banner--success" role="status">
            {auth.notice}
          </div>
        )}

        {tab === 'login' ? (
          <form className="auth-form" onSubmit={(e) => void handleLogin(e)}>
            <div className="auth-field">
              <label htmlFor="login-email">Work email</label>
              <input
                id="login-email"
                type="email"
                required
                autoComplete="email"
                className="auth-input"
                placeholder="you@studio.dev"
                value={loginEmail}
                onChange={(e) => setLoginEmail(e.target.value)}
              />
            </div>

            <div className="auth-field">
              <label htmlFor="login-password">Password</label>
              <div className="auth-input-wrap">
                <input
                  id="login-password"
                  type={showPw ? 'text' : 'password'}
                  required
                  minLength={8}
                  autoComplete="current-password"
                  className="auth-input"
                  placeholder="Enter your password"
                  value={loginPassword}
                  onChange={(e) => setLoginPassword(e.target.value)}
                />
                <button
                  type="button"
                  className="auth-pw-toggle"
                  onClick={() => setShowPw((v) => !v)}
                >
                  {showPw ? 'HIDE' : 'SHOW'}
                </button>
              </div>
            </div>

            <div className="auth-field">
              <label htmlFor="login-device">Session label (shown in Active Sessions)</label>
              <input
                id="login-device"
                type="text"
                maxLength={64}
                className="auth-input auth-input--mono"
                value={deviceLabel}
                onChange={(e) => setDeviceLabel(e.target.value)}
              />
            </div>

            <button type="submit" className="auth-submit" disabled={auth.busy}>
              {auth.busy ? 'Verifying credentials…' : 'Sign In to Desk'}
            </button>
          </form>
        ) : (
          <form className="auth-form" onSubmit={(e) => void handleSignup(e)}>
            <div className="auth-row-2">
              <div className="auth-field">
                <label htmlFor="signup-name">Your name</label>
                <input
                  id="signup-name"
                  type="text"
                  required
                  autoComplete="name"
                  className="auth-input"
                  placeholder="Ada Lovelace"
                  value={displayName}
                  onChange={(e) => setDisplayName(e.target.value)}
                />
              </div>

              <div className="auth-field">
                <label htmlFor="signup-email">Work email</label>
                <input
                  id="signup-email"
                  type="email"
                  required
                  autoComplete="email"
                  className="auth-input"
                  placeholder="ada@studio.dev"
                  value={signupEmail}
                  onChange={(e) => setSignupEmail(e.target.value)}
                />
              </div>
            </div>

            <div className="auth-field">
              <label htmlFor="signup-password">Password</label>
              <div className="auth-input-wrap">
                <input
                  id="signup-password"
                  type={showPw ? 'text' : 'password'}
                  required
                  minLength={8}
                  autoComplete="new-password"
                  className="auth-input"
                  placeholder="At least 8 characters"
                  value={signupPassword}
                  onChange={(e) => setSignupPassword(e.target.value)}
                />
                <button
                  type="button"
                  className="auth-pw-toggle"
                  onClick={() => setShowPw((v) => !v)}
                >
                  {showPw ? 'HIDE' : 'SHOW'}
                </button>
              </div>
              <div className="auth-strength" aria-hidden="true">
                {[1, 2, 3, 4].map((idx) => {
                  const active = pwStrength.level >= idx;
                  const tone =
                    pwStrength.level <= 1
                      ? 'weak'
                      : pwStrength.level === 2
                        ? 'fair'
                        : pwStrength.level === 3
                          ? 'good'
                          : 'strong';
                  return (
                    <span
                      key={idx}
                      className={`auth-strength__bar ${active ? `auth-strength__bar--${tone}` : ''}`}
                    />
                  );
                })}
              </div>
              <span className="auth-strength__label">Strength: {pwStrength.label}</span>
            </div>

            <div className="auth-field">
              <label>Workspace scale</label>
              <div className="auth-tier-group" role="radiogroup" aria-label="Workspace scale">
                {(
                  [
                    { id: 'solo', title: 'Solo', meta: '1 seat' },
                    { id: 'studio', title: 'Small Studio', meta: 'Up to 15' },
                    { id: 'enterprise', title: 'Enterprise', meta: 'Up to 250' },
                  ] as const
                ).map((item) => (
                  <button
                    key={item.id}
                    type="button"
                    role="radio"
                    aria-checked={tier === item.id}
                    className={`auth-tier-btn ${tier === item.id ? 'auth-tier-btn--active' : ''}`}
                    onClick={() => setTier(item.id)}
                  >
                    <strong>{item.title}</strong>
                    <span>{item.meta}</span>
                  </button>
                ))}
              </div>
            </div>

            <div className="auth-row-2">
              <div className="auth-field">
                <label htmlFor="signup-ws">Workspace name</label>
                <input
                  id="signup-ws"
                  type="text"
                  className="auth-input"
                  placeholder="Northstar Studio"
                  value={workspaceName}
                  onChange={(e) => setWorkspaceName(e.target.value)}
                />
              </div>

              <div className="auth-field">
                <label htmlFor="signup-gl">GL Cost Center</label>
                <input
                  id="signup-gl"
                  type="text"
                  className="auth-input auth-input--mono"
                  value={costCenter}
                  onChange={(e) => setCostCenter(e.target.value)}
                />
              </div>
            </div>

            <div className="auth-field">
              <label htmlFor="signup-budget">Monthly API OPEX budget cap (USD)</label>
              <input
                id="signup-budget"
                type="number"
                min={50}
                step={50}
                className="auth-input auth-input--mono"
                value={monthlyBudget}
                onChange={(e) => setMonthlyBudget(e.target.value)}
              />
            </div>

            <button type="submit" className="auth-submit" disabled={auth.busy}>
              {auth.busy ? 'Provisioning workspace…' : 'Create Account & Workspace'}
            </button>
          </form>
        )}

        <p className="auth-foot-note">
          Sessions expire after 7 days and can be revoked individually from your{' '}
          <Link href="/account">Account Command Hub</Link>.
        </p>
      </div>
    </section>
  );
}
