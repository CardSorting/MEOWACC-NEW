// [LAYER: UI]
'use client';

import { useEffect, useState } from 'react';

export interface GoogleOAuthConfig {
  configured: boolean;
}

export function sanitizeAuthReturnTo(raw: string | null | undefined, fallback = '/account'): string {
  const candidate = (raw ?? '').trim();
  if (
    !candidate ||
    candidate.length > 512 ||
    !candidate.startsWith('/') ||
    candidate.startsWith('//') ||
    candidate.includes('://') ||
    candidate.includes('\\')
  ) {
    return fallback;
  }
  const pathOnly = candidate.split(/[?#]/, 1)[0] ?? candidate;
  const allowed =
    pathOnly === '/account' ||
    pathOnly.startsWith('/account/') ||
    pathOnly === '/ops' ||
    pathOnly.startsWith('/ops/') ||
    pathOnly === '/onboarding' ||
    pathOnly.startsWith('/onboarding/') ||
    pathOnly === '/settings' ||
    pathOnly.startsWith('/settings/') ||
    pathOnly === '/pricing' ||
    pathOnly.startsWith('/pricing/') ||
    pathOnly === '/rankings' ||
    pathOnly.startsWith('/rankings/') ||
    pathOnly === '/analytics' ||
    pathOnly.startsWith('/analytics/') ||
    pathOnly === '/harnesses' ||
    pathOnly.startsWith('/harnesses/') ||
    pathOnly === '/auth/device' ||
    pathOnly === '/auth/mcp';
  return allowed ? candidate : fallback;
}

export function buildGoogleOAuthStartUrl(params: {
  mode?: 'login' | 'signup';
  returnTo?: string;
}): string {
  const mode = params.mode === 'signup' ? 'signup' : 'login';
  const defaultTarget = mode === 'signup' ? '/onboarding/plan' : '/account';
  const safeReturnTo = sanitizeAuthReturnTo(params.returnTo, defaultTarget);
  const qs = new URLSearchParams({
    mode,
    return_to: safeReturnTo,
  });
  return `/api/auth/google/start?${qs.toString()}`;
}

export function humanizeGoogleOAuthError(code: string): string {
  switch (code.trim().toLowerCase()) {
    case 'access_denied':
      return 'Google sign-in was canceled before completing. You can try again or use your email and password.';
    case 'not_configured':
      return 'Google sign-in is not yet configured on this server. Sign in with your email and password below.';
    case 'invalid_state':
      return 'Your Google sign-in session expired or could not be verified. Click Continue with Google to try again.';
    case 'email_unverified':
      return 'Your Google account must have a verified email address before signing in to MEOW/ACC.';
    case 'exchange_failed':
    case 'profile_failed':
      return 'Could not complete verification with Google. Please retry in a moment.';
    case 'account_failed':
      return 'Could not sign in or provision your MEOW/ACC workspace from Google. Please try again.';
    default:
      return 'Google sign-in could not be completed. Try again or continue with email below.';
  }
}

export function useGoogleOAuthConfig(): GoogleOAuthConfig {
  const [configured, setConfigured] = useState(false);

  useEffect(() => {
    let active = true;
    fetch('/api/auth/google/config', { credentials: 'include' })
      .then((res) => (res.ok ? res.json() : { configured: false }))
      .then((data: Partial<GoogleOAuthConfig>) => {
        if (active) {
          setConfigured(Boolean(data.configured));
        }
      })
      .catch(() => {
        if (active) setConfigured(false);
      });
    return () => {
      active = false;
    };
  }, []);

  return { configured };
}

interface GoogleSignInButtonProps {
  mode?: 'login' | 'signup';
  returnTo?: string;
  label?: string;
  dividerLabel?: string;
  hideDivider?: boolean;
  onBeforeRedirect?: () => void;
}

export function GoogleSignInButton({
  mode = 'login',
  returnTo,
  label,
  dividerLabel = 'or continue with email',
  hideDivider = false,
  onBeforeRedirect,
}: GoogleSignInButtonProps) {
  const { configured } = useGoogleOAuthConfig();
  const [redirecting, setRedirecting] = useState(false);

  if (!configured) {
    return null;
  }

  const buttonText = redirecting
    ? 'Redirecting to Google…'
    : (label ?? 'Continue with Google');

  const handleClick = () => {
    if (redirecting) return;
    setRedirecting(true);
    onBeforeRedirect?.();
    const targetUrl = buildGoogleOAuthStartUrl({ mode, returnTo });
    window.location.assign(targetUrl);
  };

  return (
    <div className="auth-google-wrap">
      <button
        type="button"
        className="auth-google-btn"
        onClick={handleClick}
        disabled={redirecting}
        aria-busy={redirecting}
      >
        <svg className="auth-google-btn__icon" viewBox="0 0 24 24" aria-hidden="true">
          <path
            fill="#4285F4"
            d="M23.745 12.27c0-.7-.06-1.4-.19-2.07H12v4.51h6.6c-.29 1.52-1.14 2.82-2.4 3.68v3.05h3.88c2.27-2.09 3.665-5.17 3.665-9.17Z"
          />
          <path
            fill="#34A853"
            d="M12 24c3.24 0 5.95-1.08 7.93-2.91l-3.88-3.05c-1.08.72-2.45 1.16-4.05 1.16-3.12 0-5.77-2.11-6.72-4.96H1.29v3.14C3.26 21.3 7.31 24 12 24Z"
          />
          <path
            fill="#FBBC05"
            d="M5.28 14.24c-.24-.72-.38-1.49-.38-2.24s.14-1.52.38-2.24V6.62H1.29C.47 8.24 0 10.06 0 12s.47 3.76 1.29 5.38l3.99-3.14Z"
          />
          <path
            fill="#EA4335"
            d="M12 4.75c1.77 0 3.35.61 4.6 1.8l3.42-3.42C17.95 1.19 15.24 0 12 0 7.31 0 3.26 2.7 1.29 6.62l3.99 3.14c.95-2.85 3.6-4.96 6.72-4.96Z"
          />
        </svg>
        <span>{buttonText}</span>
      </button>

      {!hideDivider && (
        <div className="auth-or-divider" role="separator" aria-label={dividerLabel}>
          <span className="auth-or-divider__line" />
          <span className="auth-or-divider__label">{dividerLabel}</span>
          <span className="auth-or-divider__line" />
        </div>
      )}
    </div>
  );
}
