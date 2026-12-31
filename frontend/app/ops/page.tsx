// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioPageFrame } from '../../src/components/studio/StudioPageFrame';
import { OpsPageClient } from '../../src/components/ops/OpsPageClient';
import './ops.css';
import './ops-shell.css';

export const metadata: Metadata = {
  title: 'Org Operations, Team Seats & Quarterly Accounting — MEOW/ACC',
  description:
    'Operational clarity for solo makers, small studios, and enterprise engineering orgs. Manage team seats, catch idle spend, and generate signed quarterly OPEX accounting statements.',
  openGraph: {
    title: 'Org Operations & Quarterly Accounting — MEOW/ACC',
    description:
      'Team seat utilization, per-seat API budget caps, Failure Waste Tax accounting, and signed quarterly OPEX statements.',
    url: 'https://meowacc.com/ops',
  },
};

export default function OpsPage() {
  return (
    <StudioPageFrame current="ops">
      <OpsPageClient />
    </StudioPageFrame>
  );
}
