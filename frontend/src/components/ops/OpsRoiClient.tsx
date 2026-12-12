// [LAYER: UI]
'use client';

import Link from 'next/link';
import { useOrgOps } from '@/ops/useOrgOps';
import { InvestmentProof } from './InvestmentProof';
import { OpsAuthGate } from './OpsAuthGate';
import { OpsShell } from './OpsShell';

export function OpsRoiClient() {
  const ops = useOrgOps();

  if (!ops.isLive) {
    return <OpsAuthGate section="roi" checking={!ops.authChecked} />;
  }

  return (
    <main id="main">
      <OpsShell
        current="roi"
        isLive={ops.isLive}
        authMode={ops.authMode}
        authWorkspaces={ops.authWorkspaces}
        statement={ops.statement}
        period={ops.period}
        onPeriodChange={ops.setPeriod}
        demoTier={ops.demoTier}
        onDemoTierChange={ops.setDemoTier}
        onSwitchWorkspace={ops.switchAuthWorkspace}
        busy={ops.busy}
      />

      <div className="ops-subpage-head">
        <div>
          <h1>Investment proof &amp; CFO stress test.</h1>
          <p>
            No invented ROI multipliers. Calibrate your team&apos;s fully-loaded engineering rate
            (synced from <Link href="/settings#finops">FinOps Settings</Link>) to see the exact
            break-even seconds per verified diff.
          </p>
        </div>
        <div className="ops-hero__actions" style={{ marginTop: 0 }}>
          <Link href="/ops/statements" className="btn btn--pink">
            Open Accounting Packet
          </Link>
          <Link href="/rankings" className="btn btn--ghost-plum">
            Compare Models
          </Link>
        </div>
      </div>

      <InvestmentProof statement={ops.statement} />
    </main>
  );
}
