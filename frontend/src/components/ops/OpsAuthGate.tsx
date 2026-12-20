// [LAYER: UI]
'use client';

import Link from 'next/link';
import type { OpsSection } from './OpsShell';

const SECTION_COPY: Record<OpsSection, { title: string; subtitle: string }> = {
  overview: {
    title: 'Intelligence Ops & Live FinOps',
    subtitle:
      'Sign in to inspect your live metered API spend, verified ship rate, seat utilization, and prioritized FinOps action queue.',
  },
  budgets: {
    title: 'FinOps Budgets, Forecast & Chargebacks',
    subtitle:
      'Sign in to track daily burn rate, calendar pacing, GL cost centers, and per-department cost per 1,000 shipped lines.',
  },
  guardrails: {
    title: 'FinOps Observability & Advisory Alerts',
    subtitle:
      'Sign in to evaluate live waste-tax signals, non-blocking seat spend alerts, and 1-click idle seat reclamation.',
  },
  roi: {
    title: 'Investment Proof & CFO Stress Test',
    subtitle:
      'Sign in to model your organization’s break-even seconds per diff and real $100 API bill anatomy.',
  },
  seats: {
    title: 'Team Seats & Spend Alerts',
    subtitle:
      'Sign in to provision seats, configure advisory monthly spend alerts (non-blocking), and sync live MEOWACC desktop permissions.',
  },
  statements: {
    title: 'Quarterly & Annual OPEX Accounting Packet',
    subtitle:
      'Sign in to generate SHA-256-signed GL statements ready for quarterly bookkeeping and finance review.',
  },
  audit: {
    title: 'Governance Audit Log & Org Desk Keys',
    subtitle:
      'Sign in to inspect immutable organization governance events and rotate your Org Desk Key.',
  },
};

export function OpsAuthGate({
  section,
  checking,
}: {
  section: OpsSection;
  checking: boolean;
}) {
  const copy = SECTION_COPY[section];

  return (
    <main id="main" style={{ minHeight: '65vh', display: 'grid', placeItems: 'center', padding: '48px 20px' }}>
      <section
        className="ink-plate"
        aria-label="Sign in required for Intelligence Ops"
        style={{
          maxWidth: 680,
          width: '100%',
          padding: 'clamp(24px, 4vw, 40px)',
          borderRadius: 24,
          display: 'flex',
          flexDirection: 'column',
          gap: 18,
        }}
      >
        <span
          style={{
            fontFamily: 'var(--font-mono)',
            fontSize: 11,
            fontWeight: 700,
            letterSpacing: '0.12em',
            textTransform: 'uppercase',
            color: 'var(--pink-400, #ff7eb6)',
          }}
        >
          LIVE ORGANIZATION CONSOLE · ZERO FAKE DEMO DATA
        </span>
        <h1 style={{ fontSize: 'clamp(24px, 3.2vw, 36px)', lineHeight: 1.08 }}>
          {checking ? 'Connecting to your workspace…' : copy.title}
        </h1>
        <p style={{ fontSize: 15, lineHeight: 1.6, opacity: 0.82 }}>
          {checking
            ? 'Checking your authenticated MEOW/ACC session and active organization ledger.'
            : copy.subtitle}
        </p>

        {!checking && (
          <>
            <div style={{ display: 'flex', flexWrap: 'wrap', gap: 12, marginTop: 6 }}>
              <Link href="/auth" className="btn btn--pink">
                Sign In to Workspace →
              </Link>
              <Link href="/auth?mode=signup&plan=solo&interval=annual" className="btn btn--ivory">
                Start Free on Classic ($0)
              </Link>
              <Link href="/pricing" className="btn btn--ghost-ink">
                Compare Plans &amp; TCO
              </Link>
            </div>
            <p style={{ fontSize: 12.5, opacity: 0.65, marginTop: 4 }}>
              Classic is $0 forever with 0% BYOK markup — FinOps budgets and GL codes are optional
              for individual seats. Upgrade to Native Mac ($8/mo annual · $10/mo monthly), Small
              Studio ($39/mo annual, up to 15 seats), or Enterprise ($249/mo annual, up to 250
              seats) whenever you’re ready.
            </p>
          </>
        )}
      </section>
    </main>
  );
}
