// [LAYER: UI]
'use client';

import { useEffect } from 'react';
import Link from 'next/link';
import { useRouter } from 'next/navigation';

export function LegacyAnalyticsRedirect({
  to,
  label,
}: {
  to: string;
  label: string;
}) {
  const router = useRouter();

  useEffect(() => {
    router.replace(to);
  }, [router, to]);

  return (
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
  );
}
