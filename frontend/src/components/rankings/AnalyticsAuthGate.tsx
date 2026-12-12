// [LAYER: UI]
'use client';

import { useEffect, type ReactNode } from 'react';
import Link from 'next/link';
import { Icon } from '@/components/Icon';
import { useAuthSession } from '@/auth/useAuthSession';
import type { RankingsRouteKey } from '@/rankings/curatedTypes';

const ANALYTICS_GATE_COPY: Record<
  RankingsRouteKey,
  { title: string; subtitle: string; path: string }
> = {
  overview: {
    title: 'Sign in to access Telemetry Analytics',
    subtitle:
      'Deep HEAV3NS-MICRO turn waterfalls, scheduled fleet pulse metrics, and cross-route telemetry dissections require an active MEOW/ACC session.',
    path: '/analytics',
  },
  models: {
    title: 'Sign in to inspect the Model Velocity Ledger',
    subtitle:
      'Multi-lens model velocity attribution, confidence tiers, and workflow-category breakdowns require an active MEOW/ACC session.',
    path: '/analytics/models',
  },
  economics: {
    title: 'Sign in to open Run Economics & Waste Tax',
    subtitle:
      'Cost vs. velocity efficient frontiers, Failure Waste Tax metering, and org routing simulators require an active MEOW/ACC session.',
    path: '/analytics/economics',
  },
  telemetry: {
    title: 'Sign in to inspect Runtime & DAG Telemetry',
    subtitle:
      'Six-pillar HDR latency waterfalls, MEOW DAG tool reliability, CAS safety gates, and D1/GLXB storage diagnostics require an active MEOW/ACC session.',
    path: '/analytics/telemetry',
  },
  drift: {
    title: 'Sign in to view Drift Watch & Chronicle',
    subtitle:
      'Multi-period velocity drift trajectories, cache-cliff regression alerts, and publication revision logs require an active MEOW/ACC session.',
    path: '/analytics/drift',
  },
  compare: {
    title: 'Sign in to open the Workday Comparator',
    subtitle:
      'Head-to-head 40-turn workday projections, prompt-cache cost cliff calculators, and scoring weight labs require an active MEOW/ACC session.',
    path: '/analytics/compare',
  },
  desk: {
    title: 'Sign in to manage Pro Desk & Terminal Vault',
    subtitle:
      'Desk Key verification, pinned model watchlists, and saved org routing portfolios require an active MEOW/ACC session.',
    path: '/analytics/desk',
  },
};

/**
 * Strict fail-closed session gate for the entire `/analytics/*` telemetry suite.
 * Mounts protected analytics children ONLY after `/api/auth/session` confirms a live,
 * non-revoked HttpOnly session (`authenticated === true`, non-null `account` and `session_id`).
 * Automatically re-validates on tab focus/visibility return so revocations take effect immediately.
 */
export function AnalyticsAuthGate({
  section,
  children,
}: {
  section: RankingsRouteKey;
  children: ReactNode;
}) {
  const { mode, session, refresh } = useAuthSession();
  const copy = ANALYTICS_GATE_COPY[section];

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

  const hasValidSession =
    mode === 'live' &&
    session.authenticated === true &&
    session.account !== null &&
    Boolean(session.session_id);

  if (hasValidSession) {
    return <>{children}</>;
  }

  const checking = mode === 'loading';
  const offline = mode === 'offline';
  const encodedReturn = encodeURIComponent(copy.path);

  return (
    <main
      id="main"
      style={{
        minHeight: '66vh',
        display: 'grid',
        placeItems: 'center',
        padding: 'clamp(36px, 6vw, 72px) 20px',
      }}
    >
      <section
        className="ink-plate"
        aria-label="Session required for Telemetry Analytics"
        style={{
          maxWidth: 660,
          width: '100%',
          padding: 'clamp(26px, 4vw, 42px)',
          borderRadius: 24,
          display: 'flex',
          flexDirection: 'column',
          gap: 16,
        }}
      >
        <h1
          style={{
            fontFamily: 'var(--font-studio-display, Fredoka, sans-serif)',
            fontSize: 'clamp(24px, 3.2vw, 34px)',
            lineHeight: 1.12,
            margin: 0,
            color: '#ffffff',
          }}
        >
          {checking ? 'Verifying your session…' : copy.title}
        </h1>

        <p
          style={{
            fontSize: 15,
            lineHeight: 1.6,
            color: 'rgba(220, 228, 252, 0.84)',
            margin: 0,
          }}
        >
          {checking
            ? 'Checking your authenticated MEOW/ACC session before loading telemetry analytics.'
            : offline
              ? 'Unable to verify your MEOW/ACC session right now. Analytics stays locked until an active session is confirmed.'
              : copy.subtitle}
        </p>

        {!checking && (
          <>
            <div style={{ display: 'flex', flexWrap: 'wrap', gap: 12, marginTop: 6 }}>
              <Link href={`/auth?return_to=${encodedReturn}`} className="btn btn--pink">
                Sign In to Analytics <Icon name="arrow-right" />
              </Link>
              <Link
                href={`/auth?mode=signup&plan=solo&interval=annual&return_to=${encodedReturn}`}
                className="btn btn--ivory"
              >
                Create Free Account
              </Link>
              {offline && (
                <button
                  type="button"
                  className="btn btn--ghost-ink"
                  onClick={() => void refresh()}
                >
                  Retry Session Check
                </button>
              )}
              <Link href="/" className="btn btn--ghost-ink">
                Public Tokenomics Rankings
              </Link>
            </div>

            <p
              style={{
                fontSize: 13,
                color: 'rgba(186, 198, 236, 0.74)',
                margin: '4px 0 0',
                lineHeight: 1.5,
              }}
            >
              After signing in, you&rsquo;ll return directly to{' '}
              <code style={{ fontFamily: 'var(--font-mono)', color: '#a9b9ff' }}>{copy.path}</code>
              . Public market cap data remains open anytime on{' '}
              <Link href="/" style={{ color: '#ff8cc3', textDecoration: 'underline' }}>
                the homepage
              </Link>
              .
            </p>
          </>
        )}
      </section>
    </main>
  );
}
