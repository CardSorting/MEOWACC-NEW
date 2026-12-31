// [LAYER: UI]
'use client';

import { useEffect } from 'react';
import Link from 'next/link';
import { useRouter } from 'next/navigation';
import { StudioHeader } from '../studio/StudioHeader';
import { StudioFooter } from '../studio/StudioFooter';

const ANALYTICS_REDIRECT_TARGETS = {
  compare: { to: '/analytics/compare', label: 'Workday Comparator' },
  desk: { to: '/analytics/desk', label: 'Pro Desk Access' },
  drift: { to: '/analytics/drift', label: 'Drift Watch' },
  economics: { to: '/analytics/economics', label: 'Run Economics' },
  models: { to: '/analytics/models', label: 'Model Velocity Leaderboard' },
  telemetry: { to: '/analytics/telemetry', label: 'Runtime Telemetry' },
} as const;

export function AnalyticsPathRedirect({
  section,
}: {
  section: keyof typeof ANALYTICS_REDIRECT_TARGETS;
}) {
  const { to, label } = ANALYTICS_REDIRECT_TARGETS[section];
  const router = useRouter();

  useEffect(() => {
    router.replace(to);
  }, [router, to]);

  return (
    <>
      <StudioHeader tone="blush" current="analytics" />
      <main
        id="main"
        style={{
          minHeight: '55vh',
          display: 'grid',
          placeItems: 'center',
          padding: '48px 20px',
          textAlign: 'center',
        }}
      >
        <div style={{ maxWidth: 460 }}>
          <h1 className="studio-h2" style={{ marginBottom: 12 }}>
            Moved to Analytics
          </h1>
          <p className="studio-sub" style={{ marginBottom: 20 }}>
            {label} now lives under <code>{to}</code> while <code>/rankings</code> hosts the
            CoinMarketCap-style Model Tokenomics Market Cap terminal.
          </p>
          <div style={{ display: 'flex', gap: 12, justifyContent: 'center', flexWrap: 'wrap' }}>
            <Link href={to} className="btn btn--pink">
              Open {label}
            </Link>
            <Link href="/rankings" className="btn btn--ghost-plum">
              View Tokenomics Rankings
            </Link>
          </div>
        </div>
      </main>
      <StudioFooter />
    </>
  );
}
