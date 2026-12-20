// [LAYER: UI]
'use client';

import Link from 'next/link';
import { useRouter } from 'next/navigation';
import { useEffect, useRef, useState, type KeyboardEvent } from 'react';
import { AccountTier } from '@/auth/types';
import { useAuthSession } from '@/auth/useAuthSession';
import type { BillingInterval } from '@/billing/types';
import {
  GoogleSignInButton,
  humanizeGoogleOAuthError,
  sanitizeAuthReturnTo,
} from '@/components/auth/GoogleSignInButton';
import {
  extractSignupAttribution,
  ONBOARDING_ROUTES,
  saveOnboardingDraft,
} from '@/onboarding/routing';
import { resolveAnalyticsRouteMeta } from '@/components/rankings/AnalyticsAuthGate';

type AuthMode = 'login' | 'signup';

interface PasswordAudit {
  level: 0 | 1 | 2 | 3 | 4;
  minLen: boolean;
  mixedCase: boolean;
  numberOrSymbol: boolean;
}

function auditPassword(pw: string): PasswordAudit {
  const minLen = pw.length >= 8;
  const longLen = pw.length >= 12;
  const mixedCase = /[A-Z]/.test(pw) && /[a-z]/.test(pw);
  const numberOrSymbol = /[0-9]/.test(pw) || /[^A-Za-z0-9]/.test(pw);
  let level = 0;
  if (minLen) level += 1;
  if (longLen) level += 1;
  if (mixedCase) level += 1;
  if (numberOrSymbol) level += 1;
  return { level: level as 0 | 1 | 2 | 3 | 4, minLen, mixedCase, numberOrSymbol };
}

const EMAIL_TYPO_DOMAINS: Record<string, string> = {
  'gmial.com': 'gmail.com',
  'gmal.com': 'gmail.com',
  'gmai.com': 'gmail.com',
  'gmail.co': 'gmail.com',
  'outlok.com': 'outlook.com',
  'hotmial.com': 'hotmail.com',
  'icoud.com': 'icloud.com',
  'icloud.co': 'icloud.com',
  'yaho.com': 'yahoo.com',
};

function suggestEmailCorrection(raw: string): string | null {
  const parts = raw.trim().toLowerCase().split('@');
  if (parts.length !== 2 || !parts[0] || !parts[1]) return null;
  const fixed = EMAIL_TYPO_DOMAINS[parts[1]];
  return fixed ? `${parts[0]}@${fixed}` : null;
}

function validateEmail(raw: string): string | null {
  const trimmed = raw.trim();
  if (!trimmed) return 'Enter your email address.';
  if (/\s/.test(trimmed)) return 'Email addresses cannot contain spaces.';
  const parts = trimmed.split('@');
  if (parts.length !== 2 || !parts[0] || !parts[1] || !parts[1].includes('.')) {
    return 'Enter a valid email address (for example, ada@studio.dev).';
  }
  const labels = parts[1].split('.');
  if (labels.some((l) => !l)) {
    return 'Enter a valid email address (for example, ada@studio.dev).';
  }
  return null;
}

function detectBrowserSessionLabel(): string {
  if (typeof navigator === 'undefined') return 'Web Browser';
  const ua = navigator.userAgent;
  const browser = ua.includes('Edg/')
    ? 'Edge'
    : ua.includes('Chrome/')
      ? 'Chrome'
      : ua.includes('Firefox/')
        ? 'Firefox'
        : ua.includes('Safari/')
          ? 'Safari'
          : 'Browser';
  const os = ua.includes('Mac OS X')
    ? 'macOS'
    : ua.includes('Windows')
      ? 'Windows'
      : ua.includes('Linux')
        ? 'Linux'
        : 'Web';
  return `${browser} on ${os}`;
}

function extractDeviceCode(returnTo: string): string | null {
  if (!returnTo.startsWith('/auth/device')) return null;
  const queryIndex = returnTo.indexOf('?');
  if (queryIndex === -1) return null;
  const code = new URLSearchParams(returnTo.slice(queryIndex + 1)).get('code')?.trim();
  return code ? code.toUpperCase() : null;
}

const PLAN_LABELS: Record<AccountTier, string> = {
  solo: 'Classic · MEOWACC-VS ($0)',
  native: 'Native Mac ($8/mo annual · $10/mo)',
  studio: 'Small Studio',
  enterprise: 'Enterprise',
};

function EyeIcon({ open }: { open: boolean }) {
  return open ? (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M17.94 17.94A10.94 10.94 0 0 1 12 20c-7 0-11-8-11-8a21.77 21.77 0 0 1 5.06-5.94" />
      <path d="M9.9 4.24A9.12 9.12 0 0 1 12 4c7 0 11 8 11 8a21.8 21.8 0 0 1-2.16 3.19" />
      <path d="M14.12 14.12a3 3 0 1 1-4.24-4.24" />
      <line x1="1" y1="1" x2="23" y2="23" />
    </svg>
  ) : (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8Z" />
      <circle cx="12" cy="12" r="3" />
    </svg>
  );
}

function CheckIcon({ met }: { met: boolean }) {
  return met ? (
    <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <circle cx="8" cy="8" r="6.5" />
      <path d="M5.2 8.2 7.1 10l3.7-4" />
    </svg>
  ) : (
    <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.6" aria-hidden="true">
      <circle cx="8" cy="8" r="6" opacity="0.45" />
    </svg>
  );
}

export function AuthPageClient() {
  const router = useRouter();
  const auth = useAuthSession();

  const [tab, setTab] = useState<AuthMode>('login');
  const [showPw, setShowPw] = useState(false);
  const [capsLockOn, setCapsLockOn] = useState(false);

  // Login fields
  const [loginEmail, setLoginEmail] = useState('');
  const [loginPassword, setLoginPassword] = useState('');
  const [loginFieldErrors, setLoginFieldErrors] = useState<{ email?: string; password?: string }>({});

  // Signup fields (Stage 1 focuses on name, email, password; workspace details are optional)
  const [displayName, setDisplayName] = useState('');
  const [signupEmail, setSignupEmail] = useState('');
  const [signupPassword, setSignupPassword] = useState('');
  const [showOptionalWorkspace, setShowOptionalWorkspace] = useState(false);
  const [workspaceName, setWorkspaceName] = useState('');
  const [costCenter, setCostCenter] = useState('');
  const [signupFieldErrors, setSignupFieldErrors] = useState<{
    name?: string;
    email?: string;
    password?: string;
  }>({});

  // Plan attribution carried cleanly from /pricing (defaults to Solo $0 for zero-friction start)
  const [tier, setTier] = useState<AccountTier>('solo');
  const [hasExplicitPlan, setHasExplicitPlan] = useState(false);
  const [billingInterval, setBillingInterval] = useState<BillingInterval>('annual');
  const [promoCode, setPromoCode] = useState('');

  // Flow state
  const [mintedDeskKey, setMintedDeskKey] = useState<string | null>(null);
  const [copiedKey, setCopiedKey] = useState(false);
  const [returnTo, setReturnTo] = useState<string>('/account');
  const [googleError, setGoogleError] = useState<string | null>(null);

  const loginEmailRef = useRef<HTMLInputElement>(null);
  const loginPwRef = useRef<HTMLInputElement>(null);
  const signupNameRef = useRef<HTMLInputElement>(null);
  const signupEmailRef = useRef<HTMLInputElement>(null);
  const signupPwRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (typeof window === 'undefined') return;
    const params = new URLSearchParams(window.location.search);
    if (params.get('mode') === 'signup' || params.get('tab') === 'signup') {
      setTab('signup');
    }
    const reqPlan = (params.get('plan') ?? '').trim().toLowerCase();
    if (reqPlan === 'solo' || reqPlan === 'native' || reqPlan === 'studio' || reqPlan === 'enterprise') {
      setTier(reqPlan);
      setHasExplicitPlan(true);
    }
    const reqInterval = (params.get('interval') ?? params.get('billing') ?? '').trim().toLowerCase();
    if (reqInterval === 'monthly' || reqInterval === 'annual') {
      setBillingInterval(reqInterval);
    }
    const reqPromo = (params.get('promo') ?? params.get('coupon') ?? '').trim().toUpperCase();
    if (reqPromo) {
      setPromoCode(reqPromo);
      setHasExplicitPlan(true);
    }
    const reqReturnTo = params.get('return_to');
    if (reqReturnTo) {
      setReturnTo(sanitizeAuthReturnTo(reqReturnTo, '/account'));
    }
    const reqGoogleError = params.get('google_error')?.trim() ?? '';
    if (reqGoogleError) {
      setGoogleError(humanizeGoogleOAuthError(reqGoogleError));
      const cleaned = new URL(window.location.href);
      cleaned.searchParams.delete('google_error');
      window.history.replaceState(null, '', `${cleaned.pathname}${cleaned.search}${cleaned.hash}`);
    }
  }, []);

  const switchMode = (nextMode: AuthMode) => {
    setTab(nextMode);
    setGoogleError(null);
    setLoginFieldErrors({});
    setSignupFieldErrors({});
    auth.clearMessages();
    if (typeof window !== 'undefined') {
      const nextUrl = new URL(window.location.href);
      nextUrl.searchParams.set('mode', nextMode);
      nextUrl.searchParams.delete('tab');
      window.history.replaceState(null, '', `${nextUrl.pathname}${nextUrl.search}${nextUrl.hash}`);
    }
  };

  const handleTabKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') {
      e.preventDefault();
      switchMode(tab === 'login' ? 'signup' : 'login');
    }
  };

  const handlePasswordKeyEvent = (e: KeyboardEvent<HTMLInputElement>) => {
    setCapsLockOn(e.getModifierState('CapsLock'));
  };

  const onboardingNextUrl = (() => {
    const q = new URLSearchParams({ plan: tier, interval: billingInterval });
    if (promoCode) q.set('promo', promoCode);
    if (returnTo && returnTo !== '/account') q.set('return_to', returnTo);
    return `${ONBOARDING_ROUTES.plan}?${q.toString()}`;
  })();

  const persistSignupOnboardingDraft = () => {
    const attribution =
      typeof window !== 'undefined'
        ? extractSignupAttribution(new URLSearchParams(window.location.search))
        : undefined;
    saveOnboardingDraft({
      step: 2,
      email: signupEmail.trim() || undefined,
      displayName: displayName.trim() || undefined,
      workspaceName: workspaceName.trim() || undefined,
      costCenterCode: costCenter.trim() || undefined,
      intendedPlan: tier,
      billingInterval,
      promoCode: promoCode || undefined,
      attribution,
    });
  };

  const pwAudit = auditPassword(signupPassword);
  const loginEmailSuggestion = suggestEmailCorrection(loginEmail);
  const signupEmailSuggestion = suggestEmailCorrection(signupEmail);
  const deviceCode = extractDeviceCode(returnTo);
  const isDeviceFlow = returnTo.startsWith('/auth/device');
  const isMcpFlow = returnTo.startsWith('/auth/mcp') || returnTo.startsWith('/harnesses');
  const analyticsMeta = resolveAnalyticsRouteMeta(returnTo);
  const isAnalyticsFlow = analyticsMeta !== null;

  const handleLogin = async (e: React.FormEvent) => {
    e.preventDefault();
    setGoogleError(null);
    const emailErr = validateEmail(loginEmail);
    const passwordErr = !loginPassword
      ? 'Enter your password.'
      : loginPassword.length < 8
        ? 'Passwords are at least 8 characters.'
        : undefined;

    if (emailErr || passwordErr) {
      setLoginFieldErrors({ email: emailErr ?? undefined, password: passwordErr });
      if (emailErr) loginEmailRef.current?.focus();
      else loginPwRef.current?.focus();
      return;
    }

    setLoginFieldErrors({});
    const ok = await auth.login({
      email: loginEmail.trim(),
      password: loginPassword,
      device_label: detectBrowserSessionLabel(),
    });
    if (ok) {
      router.push(returnTo || '/account');
    }
  };

  const handleSignup = async (e: React.FormEvent) => {
    e.preventDefault();
    setGoogleError(null);
    const trimmedName = displayName.trim();
    const nameErr =
      !trimmedName || trimmedName.length > 80
        ? 'Enter your full name (1–80 characters).'
        : undefined;
    const emailErr = validateEmail(signupEmail) ?? undefined;
    const passwordErr = !signupPassword
      ? 'Choose a password of at least 8 characters.'
      : signupPassword.length < 8
        ? 'Use at least 8 characters for your password.'
        : undefined;

    if (nameErr || emailErr || passwordErr) {
      setSignupFieldErrors({ name: nameErr, email: emailErr, password: passwordErr });
      if (nameErr) signupNameRef.current?.focus();
      else if (emailErr) signupEmailRef.current?.focus();
      else signupPwRef.current?.focus();
      return;
    }

    setSignupFieldErrors({});
    persistSignupOnboardingDraft();

    const res = await auth.signup({
      email: signupEmail.trim(),
      display_name: trimmedName,
      password: signupPassword,
      workspace_name: workspaceName.trim() || undefined,
      tier,
      cost_center_code: costCenter.trim() || undefined,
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

  const editorialHeading = isDeviceFlow
    ? 'Sign in to authorize your device.'
    : isMcpFlow
      ? 'Sign in to connect your MCP harness.'
      : isAnalyticsFlow
        ? tab === 'signup'
          ? `Create an account for ${analyticsMeta.label}.`
          : `Sign in to open ${analyticsMeta.label}.`
        : tab === 'signup'
          ? 'Create your MEOW/ACC account.'
          : 'Welcome back to your desk.';

  const editorialLead = isDeviceFlow
    ? 'Sign in once and we will send you straight back to device approval with your verification code ready.'
    : isMcpFlow
      ? 'Sign in or create an account on Classic ($0), Native ($8/mo), Small Studio, or Enterprise — we will return you straight to your MCP harness authorization.'
      : isAnalyticsFlow
        ? tab === 'signup'
          ? `Start free on Classic ($0) or choose Native ($8/mo annual) — once your account is ready, we will bring you straight back to ${analyticsMeta.label}.`
          : `Sign in or create a free account to inspect ${analyticsMeta.label} — you will return straight to your requested analytics view.`
        : tab === 'signup'
          ? 'Start free on Classic ($0 in VS Code) or activate Native Mac ($8/mo annual · $10/mo monthly) with 0% BYOK markup. No credit card required to create your account.'
          : 'Manage your live Velocity Rankings, team seats, and quarterly OPEX accounting packets from one workspace.';

  return (
    <section className="auth-split" aria-label="Account authentication">
      <div className="auth-editorial">
        <div className="auth-editorial__head">
          <h1>{editorialHeading}</h1>
          <p className="auth-editorial__lead">{editorialLead}</p>
        </div>

        {deviceCode && (
          <div className="auth-device-badge" role="status">
            <span>Mac verification code</span>
            <code>{deviceCode}</code>
          </div>
        )}

        {analyticsMeta && (
          <div className="auth-device-badge" role="status">
            <span>Returning to</span>
            <code>{analyticsMeta.path}</code>
          </div>
        )}

        {tab === 'signup' ? (
          <ol className="auth-steps" aria-label="Onboarding steps">
            <li className="auth-step auth-step--active">
              <span className="auth-step__num" aria-current="step">1</span>
              <div className="auth-step__body">
                <span className="auth-step__title">Create your account</span>
                <span className="auth-step__desc">
                  Use Google or your work email. Takes under 30 seconds.
                </span>
              </div>
            </li>
            <li className="auth-step">
              <span className="auth-step__num">2</span>
              <div className="auth-step__body">
                <span className="auth-step__title">Pick Classic ($0), Native ($8/mo), or Team</span>
                <span className="auth-step__desc">
                  Activate Classic free right away, or unlock Native Mac ($8/mo annual), Small Studio, or Enterprise via Stripe.
                </span>
              </div>
            </li>
            <li className="auth-step">
              <span className="auth-step__num">3</span>
              <div className="auth-step__body">
                <span className="auth-step__title">Start coding — FinOps is optional for individuals</span>
                <span className="auth-step__desc">
                  Jump straight into Classic ($0) or Native ($8/mo), or configure team budgets and seats on Small Studio &amp; Enterprise.
                </span>
              </div>
            </li>
          </ol>
        ) : (
          <ul className="auth-highlights">
            <li className="auth-highlight">
              <svg className="auth-highlight__icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                <path d="M3 3v18h18" />
                <path d="m19 9-5 5-4-4-3 3" />
              </svg>
              <div>
                <div className="auth-highlight__title">Live Velocity Rankings</div>
                <p className="auth-highlight__copy">
                  Compare verified ship rate, prompt-cache efficiency, and real execution latency across models.
                </p>
              </div>
            </li>
            <li className="auth-highlight">
              <svg className="auth-highlight__icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                <rect x="3" y="4" width="18" height="16" rx="2" />
                <path d="M7 9h10M7 13h6" />
              </svg>
              <div>
                <div className="auth-highlight__title">Team FinOps &amp; signed OPEX packets</div>
                <p className="auth-highlight__copy">
                  Track spend by cost center, reclaim idle seats, and print SHA-256-signed quarterly statements.
                </p>
              </div>
            </li>
            <li className="auth-highlight">
              <svg className="auth-highlight__icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                <rect x="2" y="4" width="20" height="14" rx="2" />
                <path d="M8 20h8M12 18v2" />
              </svg>
              <div>
                <div className="auth-highlight__title">One-click MEOWACC Mac sync</div>
                <p className="auth-highlight__copy">
                  Link your local macOS workspace with zero source code, prompts, or file paths leaving your machine.
                </p>
              </div>
            </li>
          </ul>
        )}

        <div className="auth-trust-strip">
          <span className="auth-trust-item">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
              <rect x="3" y="11" width="18" height="11" rx="2" />
              <path d="M7 11V7a5 5 0 0 1 10 0v4" />
            </svg>
            Zero source code leaves your Mac
          </span>
          <span className="auth-trust-item">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
              <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10Z" />
              <path d="m9 12 2 2 4-4" />
            </svg>
            HttpOnly sessions &amp; instant revocation
          </span>
        </div>

        <div className="auth-routes">
          <Link href="/pricing" className="auth-route-link">
            Compare plans →
          </Link>
          <Link href="/rankings" className="auth-route-link">
            Explore Velocity Rankings →
          </Link>
        </div>
      </div>

      <div className="auth-card">
        <div className="auth-card__head">
          <div
            className="auth-tabs"
            role="tablist"
            aria-label="Authentication mode"
            onKeyDown={handleTabKeyDown}
          >
            <button
              id="auth-tab-login"
              type="button"
              role="tab"
              aria-selected={tab === 'login'}
              aria-controls="auth-panel-login"
              tabIndex={tab === 'login' ? 0 : -1}
              className={`auth-tab ${tab === 'login' ? 'auth-tab--active' : ''}`}
              onClick={() => switchMode('login')}
            >
              Sign In
            </button>
            <button
              id="auth-tab-signup"
              type="button"
              role="tab"
              aria-selected={tab === 'signup'}
              aria-controls="auth-panel-signup"
              tabIndex={tab === 'signup' ? 0 : -1}
              className={`auth-tab ${tab === 'signup' ? 'auth-tab--active' : ''}`}
              onClick={() => switchMode('signup')}
            >
              Create Account
            </button>
          </div>

          {tab === 'signup' && hasExplicitPlan && (
            <div className="auth-plan-strip">
              <div className="auth-plan-strip__meta">
                <span>
                  {PLAN_LABELS[tier]}
                  {tier !== 'solo' ? ` · ${billingInterval === 'annual' ? 'Annual' : 'Monthly'}` : ''}
                </span>
                {promoCode && <span className="auth-plan-strip__promo">{promoCode}</span>}
              </div>
              <Link href="/pricing" className="auth-plan-strip__change">
                Change
              </Link>
            </div>
          )}
        </div>

        {auth.mode === 'offline' && (
          <div className="auth-banner auth-banner--warn" role="status">
            <div className="auth-banner__row">
              <svg className="auth-banner__icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                <path d="M10.29 3.86 1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0Z" />
                <line x1="12" y1="9" x2="12" y2="13" />
                <line x1="12" y1="17" x2="12.01" y2="17" />
              </svg>
              <span>
                The authentication server is temporarily unreachable. Check your connection and try
                again.
              </span>
            </div>
            <div className="auth-banner__actions">
              <button
                type="button"
                className="auth-btn-secondary"
                onClick={() => void auth.refresh()}
              >
                Retry connection
              </button>
            </div>
          </div>
        )}

        {auth.session.authenticated && auth.session.account && !mintedDeskKey && (
          <div className="auth-banner auth-banner--success">
            <div className="auth-banner__row">
              <svg className="auth-banner__icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                <circle cx="12" cy="12" r="10" />
                <path d="m9 12 2 2 4-4" />
              </svg>
              <span>
                Signed in as <strong>{auth.session.account.display_name}</strong> (
                {auth.session.account.email}).
              </span>
            </div>
            <div className="auth-banner__actions">
              {returnTo && returnTo !== '/account' && (
                <Link href={returnTo} className="auth-btn-secondary">
                  {isDeviceFlow
                    ? 'Return to Mac Authorization →'
                    : isAnalyticsFlow
                      ? `Open ${analyticsMeta.label} →`
                      : 'Continue →'}
                </Link>
              )}
              <Link href="/account" className="auth-btn-secondary">
                Account Hub
              </Link>
              <Link href="/ops" className="auth-btn-secondary">
                Org Ops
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
          <div className="auth-banner auth-banner--success" role="status">
            <p>
              <strong>Account created.</strong> Save your one-time Organization Desk Key for CLI
              automation, then continue to activate your plan.
            </p>
            <div className="auth-key-reveal">
              <span>{mintedDeskKey}</span>
              <button type="button" className="auth-btn-secondary" onClick={() => void copyKey()}>
                {copiedKey ? 'Copied' : 'Copy'}
              </button>
            </div>
            <div className="auth-banner__actions">
              <Link href={onboardingNextUrl} className="auth-submit">
                Continue to Step 2: Choose Plan →
              </Link>
            </div>
          </div>
        )}

        {(googleError || auth.error) && (
          <div className="auth-banner auth-banner--error" role="alert">
            <div className="auth-banner__row">
              <svg className="auth-banner__icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                <circle cx="12" cy="12" r="10" />
                <line x1="12" y1="8" x2="12" y2="12" />
                <line x1="12" y1="16" x2="12.01" y2="16" />
              </svg>
              <span>{googleError ?? auth.error}</span>
            </div>
          </div>
        )}

        {auth.notice && !mintedDeskKey && (
          <div className="auth-banner auth-banner--success" role="status">
            {auth.notice}
          </div>
        )}

        {!mintedDeskKey && (
          <>
            <GoogleSignInButton
              mode={tab}
              returnTo={tab === 'signup' ? onboardingNextUrl : returnTo}
              onBeforeRedirect={tab === 'signup' ? persistSignupOnboardingDraft : undefined}
            />

            {tab === 'login' ? (
              <form
                id="auth-panel-login"
                role="tabpanel"
                aria-labelledby="auth-tab-login"
                className="auth-form"
                noValidate
                onSubmit={(e) => void handleLogin(e)}
              >
                <div className="auth-field">
                  <label htmlFor="login-email">Work email</label>
                  <input
                    ref={loginEmailRef}
                    id="login-email"
                    type="email"
                    required
                    autoComplete="email"
                    inputMode="email"
                    spellCheck={false}
                    className="auth-input"
                    placeholder="you@studio.dev"
                    value={loginEmail}
                    aria-invalid={Boolean(loginFieldErrors.email)}
                    aria-describedby={loginFieldErrors.email ? 'login-email-err' : undefined}
                    onChange={(e) => {
                      setLoginEmail(e.target.value);
                      if (loginFieldErrors.email) {
                        setLoginFieldErrors((prev) => ({ ...prev, email: undefined }));
                      }
                    }}
                    onBlur={() => {
                      if (loginEmail.trim()) {
                        const err = validateEmail(loginEmail);
                        if (err) setLoginFieldErrors((prev) => ({ ...prev, email: err }));
                      }
                    }}
                  />
                  {loginEmailSuggestion && !loginFieldErrors.email && (
                    <button
                      type="button"
                      className="auth-email-suggestion"
                      onClick={() => setLoginEmail(loginEmailSuggestion)}
                    >
                      Did you mean <strong>{loginEmailSuggestion}</strong>?
                    </button>
                  )}
                  {loginFieldErrors.email && (
                    <span id="login-email-err" className="auth-field-error" role="alert">
                      {loginFieldErrors.email}
                    </span>
                  )}
                </div>

                <div className="auth-field">
                  <label htmlFor="login-password">Password</label>
                  <div className="auth-input-wrap">
                    <input
                      ref={loginPwRef}
                      id="login-password"
                      type={showPw ? 'text' : 'password'}
                      required
                      minLength={8}
                      autoComplete="current-password"
                      className="auth-input auth-input--with-toggle"
                      placeholder="Enter your password"
                      value={loginPassword}
                      aria-invalid={Boolean(loginFieldErrors.password)}
                      aria-describedby={loginFieldErrors.password ? 'login-pw-err' : undefined}
                      onKeyUp={handlePasswordKeyEvent}
                      onKeyDown={handlePasswordKeyEvent}
                      onChange={(e) => {
                        setLoginPassword(e.target.value);
                        if (loginFieldErrors.password) {
                          setLoginFieldErrors((prev) => ({ ...prev, password: undefined }));
                        }
                      }}
                    />
                    <button
                      type="button"
                      className="auth-pw-toggle"
                      aria-label={showPw ? 'Hide password' : 'Show password'}
                      aria-pressed={showPw}
                      onClick={() => setShowPw((v) => !v)}
                    >
                      <EyeIcon open={showPw} />
                    </button>
                  </div>
                  {capsLockOn && (
                    <span className="auth-caps-warning" role="status">
                      Caps Lock is on
                    </span>
                  )}
                  {loginFieldErrors.password && (
                    <span id="login-pw-err" className="auth-field-error" role="alert">
                      {loginFieldErrors.password}
                    </span>
                  )}
                </div>

                <button
                  type="submit"
                  className="auth-submit"
                  disabled={auth.busy || auth.mode === 'offline'}
                  aria-busy={auth.busy}
                >
                  {auth.busy && <span className="auth-spinner" aria-hidden="true" />}
                  <span>
                    {auth.busy
                      ? 'Signing in…'
                      : isDeviceFlow
                        ? 'Sign In & Continue to Mac Approval'
                        : isAnalyticsFlow
                          ? `Sign In & Open ${analyticsMeta.label}`
                          : 'Sign In'}
                  </span>
                </button>
              </form>
            ) : (
              <form
                id="auth-panel-signup"
                role="tabpanel"
                aria-labelledby="auth-tab-signup"
                className="auth-form"
                noValidate
                onSubmit={(e) => void handleSignup(e)}
              >
                <div className="auth-field">
                  <label htmlFor="signup-name">Full name</label>
                  <input
                    ref={signupNameRef}
                    id="signup-name"
                    type="text"
                    required
                    maxLength={80}
                    autoComplete="name"
                    className="auth-input"
                    placeholder="Ada Lovelace"
                    value={displayName}
                    aria-invalid={Boolean(signupFieldErrors.name)}
                    aria-describedby={signupFieldErrors.name ? 'signup-name-err' : undefined}
                    onChange={(e) => {
                      setDisplayName(e.target.value);
                      if (signupFieldErrors.name) {
                        setSignupFieldErrors((prev) => ({ ...prev, name: undefined }));
                      }
                    }}
                  />
                  {signupFieldErrors.name && (
                    <span id="signup-name-err" className="auth-field-error" role="alert">
                      {signupFieldErrors.name}
                    </span>
                  )}
                </div>

                <div className="auth-field">
                  <label htmlFor="signup-email">Work email</label>
                  <input
                    ref={signupEmailRef}
                    id="signup-email"
                    type="email"
                    required
                    autoComplete="email"
                    inputMode="email"
                    spellCheck={false}
                    className="auth-input"
                    placeholder="ada@studio.dev"
                    value={signupEmail}
                    aria-invalid={Boolean(signupFieldErrors.email)}
                    aria-describedby={signupFieldErrors.email ? 'signup-email-err' : undefined}
                    onChange={(e) => {
                      setSignupEmail(e.target.value);
                      if (signupFieldErrors.email) {
                        setSignupFieldErrors((prev) => ({ ...prev, email: undefined }));
                      }
                    }}
                    onBlur={() => {
                      if (signupEmail.trim()) {
                        const err = validateEmail(signupEmail);
                        if (err) setSignupFieldErrors((prev) => ({ ...prev, email: err }));
                      }
                    }}
                  />
                  {signupEmailSuggestion && !signupFieldErrors.email && (
                    <button
                      type="button"
                      className="auth-email-suggestion"
                      onClick={() => setSignupEmail(signupEmailSuggestion)}
                    >
                      Did you mean <strong>{signupEmailSuggestion}</strong>?
                    </button>
                  )}
                  {signupFieldErrors.email && (
                    <span id="signup-email-err" className="auth-field-error" role="alert">
                      {signupFieldErrors.email}
                    </span>
                  )}
                </div>

                <div className="auth-field">
                  <div className="auth-field__label-row">
                    <label htmlFor="signup-password">Password</label>
                    <span className="auth-field__hint">Minimum 8 characters</span>
                  </div>
                  <div className="auth-input-wrap">
                    <input
                      ref={signupPwRef}
                      id="signup-password"
                      type={showPw ? 'text' : 'password'}
                      required
                      minLength={8}
                      autoComplete="new-password"
                      className="auth-input auth-input--with-toggle"
                      placeholder="Create a strong password"
                      value={signupPassword}
                      aria-invalid={Boolean(signupFieldErrors.password)}
                      aria-describedby={
                        signupFieldErrors.password ? 'signup-pw-err signup-pw-reqs' : 'signup-pw-reqs'
                      }
                      onKeyUp={handlePasswordKeyEvent}
                      onKeyDown={handlePasswordKeyEvent}
                      onChange={(e) => {
                        setSignupPassword(e.target.value);
                        if (signupFieldErrors.password) {
                          setSignupFieldErrors((prev) => ({ ...prev, password: undefined }));
                        }
                      }}
                    />
                    <button
                      type="button"
                      className="auth-pw-toggle"
                      aria-label={showPw ? 'Hide password' : 'Show password'}
                      aria-pressed={showPw}
                      onClick={() => setShowPw((v) => !v)}
                    >
                      <EyeIcon open={showPw} />
                    </button>
                  </div>

                  {capsLockOn && (
                    <span className="auth-caps-warning" role="status">
                      Caps Lock is on
                    </span>
                  )}

                  {signupFieldErrors.password && (
                    <span id="signup-pw-err" className="auth-field-error" role="alert">
                      {signupFieldErrors.password}
                    </span>
                  )}

                  <div className="auth-pw-meter" id="signup-pw-reqs">
                    <div className="auth-strength" aria-hidden="true">
                      {[1, 2, 3, 4].map((idx) => {
                        const active = pwAudit.level >= idx;
                        const tone =
                          pwAudit.level <= 1
                            ? 'weak'
                            : pwAudit.level === 2
                              ? 'fair'
                              : pwAudit.level === 3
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
                    <ul className="auth-pw-checks">
                      <li className={`auth-pw-check ${pwAudit.minLen ? 'auth-pw-check--met' : ''}`}>
                        <CheckIcon met={pwAudit.minLen} />
                        8+ characters
                      </li>
                      <li
                        className={`auth-pw-check ${pwAudit.mixedCase ? 'auth-pw-check--met' : ''}`}
                      >
                        <CheckIcon met={pwAudit.mixedCase} />
                        Upper &amp; lowercase
                      </li>
                      <li
                        className={`auth-pw-check ${pwAudit.numberOrSymbol ? 'auth-pw-check--met' : ''}`}
                      >
                        <CheckIcon met={pwAudit.numberOrSymbol} />
                        Number or symbol
                      </li>
                    </ul>
                  </div>
                </div>

                <div className="auth-disclosure">
                  <button
                    type="button"
                    className="auth-disclosure__trigger"
                    aria-expanded={showOptionalWorkspace}
                    onClick={() => setShowOptionalWorkspace((open) => !open)}
                  >
                    <svg
                      className={`auth-disclosure__chevron ${showOptionalWorkspace ? 'auth-disclosure__chevron--open' : ''}`}
                      viewBox="0 0 16 16"
                      fill="none"
                      stroke="currentColor"
                      strokeWidth="2"
                      strokeLinecap="round"
                      strokeLinejoin="round"
                      aria-hidden="true"
                    >
                      <path d="m6 4 4 4-4 4" />
                    </svg>
                    <span>Add workspace name or GL code now (optional)</span>
                  </button>

                  {showOptionalWorkspace && (
                    <div className="auth-disclosure__body">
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
                            placeholder="GL-6420-AI"
                            value={costCenter}
                            onChange={(e) => setCostCenter(e.target.value)}
                          />
                        </div>
                      </div>
                    </div>
                  )}
                </div>

                <button
                  type="submit"
                  className="auth-submit"
                  disabled={auth.busy || auth.mode === 'offline'}
                  aria-busy={auth.busy}
                >
                  {auth.busy && <span className="auth-spinner" aria-hidden="true" />}
                  <span>
                    {auth.busy
                      ? 'Creating your account…'
                      : 'Create Account & Choose Plan →'}
                  </span>
                </button>
              </form>
            )}
          </>
        )}

        <div className="auth-card__footer">
          <div className="auth-switch-prompt">
            {tab === 'login' ? (
              <>
                <span>New to MEOW/ACC?</span>
                <button
                  type="button"
                  className="auth-inline-link"
                  onClick={() => switchMode('signup')}
                >
                  Create an account
                </button>
              </>
            ) : (
              <>
                <span>Already have an account?</span>
                <button
                  type="button"
                  className="auth-inline-link"
                  onClick={() => switchMode('login')}
                >
                  Sign in instead
                </button>
              </>
            )}
          </div>
          <p>
            Sessions remain active for 7 days and can be revoked anytime from{' '}
            <Link href="/account" className="auth-inline-link">
              Account Settings
            </Link>
            .
          </p>
        </div>
      </div>
    </section>
  );
}
