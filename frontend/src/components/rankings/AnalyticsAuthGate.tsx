// [LAYER: UI]
'use client';

import { useEffect, useRef, type ReactNode } from 'react';
import Link from 'next/link';
import { useRouter } from 'next/navigation';
import { useAuthSession } from '@/auth/useAuthSession';
import { sanitizeAuthReturnTo } from '@/components/auth/GoogleSignInButton';
import type { RankingsRouteKey } from '@/rankings/curatedTypes';

export const ANALYTICS_ROUTE_META: Record<
  RankingsRouteKey,
  { label: string; path: string }
> = {
  overview: {
    label: 'Telemetry Analytics',
    path: '/analytics',
  },
  models: {
    label: 'Model Velocity Ledger',
    path: '/analytics/models',
  },
  economics: {
    label: 'Run Economics',
    path: '/analytics/economics',
  },
  telemetry: {
    label: 'Runtime Telemetry',
    path: '/analytics/telemetry',
  },
  drift: {
    label: 'Drift Watch',
    path: '/analytics/drift',
  },
  compare: {
    label: 'Workday Comparator',
    path: '/analytics/compare',
  },
  desk: {
    label: 'Pro Desk',
    path: '/analytics/desk',
  },
};

export function isAnalyticsReturnPath(returnTo: string): boolean {
  const pathOnly = returnTo.split(/[?#]/, 1)[0] ?? returnTo;
  return pathOnly === '/analytics' || pathOnly.startsWith('/analytics/');
}

export function resolveAnalyticsRouteMeta(
  returnTo: string,
): { label: string; path: string } | null {
  if (!isAnalyticsReturnPath(returnTo)) return null;
  const pathOnly = (returnTo.split(/[?#]/, 1)[0] ?? returnTo).replace(/\/+$/, '') || '/analytics';
  const match = Object.values(ANALYTICS_ROUTE_META).find((entry) => entry.path === pathOnly);
  return match ?? { label: 'Telemetry Analytics', path: pathOnly };
}

function buildAnalyticsAuthRedirectUrl(fallbackPath: string): string {
  const rawCurrent =
    typeof window !== 'undefined'
      ? `${window.location.pathname}${window.location.search}${window.location.hash}`
      : fallbackPath;
  const safeReturnTo = sanitizeAuthReturnTo(rawCurrent, fallbackPath);
  const target = isAnalyticsReturnPath(safeReturnTo) ? safeReturnTo : fallbackPath;
  return `/auth?return_to=${encodeURIComponent(target)}`;
}

/**
 * Fail-closed session guard for the `/analytics/*` telemetry suite.
 * Mounts protected analytics children ONLY after `/api/auth/session` confirms a live,
 * non-revoked HttpOnly session (`authenticated === true`, non-null `account` and `session_id`).
 * Unauthenticated visitors are redirected straight to `/auth` (login & sign up) with `return_to`
 * preserving the exact analytics route and query string instead of showing a blocking auth gate.
 * Automatically re-validates on tab focus/visibility return so revocations redirect immediately.
 */
export function AnalyticsAuthGate({
  section,
  children,
}: {
  section: RankingsRouteKey;
  children: ReactNode;
}) {
  const router = useRouter();
  const { mode, session, refresh } = useAuthSession();
  const routeMeta = ANALYTICS_ROUTE_META[section];
  const redirectedUrlRef = useRef<string | null>(null);

  const hasValidSession =
    mode === 'live' &&
    session.authenticated === true &&
    session.account !== null &&
    Boolean(session.session_id);

  useEffect(() => {
    router.prefetch('/auth');
  }, [router]);

  useEffect(() => {
    const onFocus = () => {
      void refresh();
    };
    const onVisibility = () => {
      if (document.visibilityState === 'visible') {
        void refresh();
      }
    };
    window.addEventListener('focus', onFocus);
    document.addEventListener('visibilitychange', onVisibility);
    return () => {
      window.removeEventListener('focus', onFocus);
      document.removeEventListener('visibilitychange', onVisibility);
    };
  }, [refresh]);

  useEffect(() => {
    if (hasValidSession) {
      redirectedUrlRef.current = null;
      return;
    }
    if (mode === 'loading') {
      return;
    }
    const targetUrl = buildAnalyticsAuthRedirectUrl(routeMeta.path);
    if (redirectedUrlRef.current === targetUrl) {
      return;
    }
    redirectedUrlRef.current = targetUrl;
    router.replace(targetUrl);
  }, [hasValidSession, mode, routeMeta.path, router]);

  if (hasValidSession) {
    return <>{children}</>;
  }

  const checking = mode === 'loading';
  const fallbackAuthHref = `/auth?return_to=${encodeURIComponent(routeMeta.path)}`;

  return (
    <main id="main" className="analytics-redirect-shell">
      <div className="analytics-redirect-status" role="status" aria-live="polite">
        <span className="analytics-redirect-spinner" aria-hidden="true" />
        <p className="analytics-redirect-text">
          {checking
            ? `Loading ${routeMeta.label}…`
            : 'Redirecting to Sign In & Create Account…'}
        </p>
        {!checking && (
          <Link href={fallbackAuthHref} className="analytics-redirect-link">
            Continue to Sign In or Sign Up →
          </Link>
        )}
      </div>
    </main>
  );
}
