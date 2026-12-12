// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { OpsPageClient } from '@/components/ops/OpsPageClient';
import './ops.css';
import './ops-shell.css';

export const metadata: Metadata = {
  title: 'Org Operations, Team Seats & Quarterly Accounting — MEOW/ACC',
  description:
    'Operational clarity for solo makers, small studios, and enterprise forward deployments. Manage team seats, catch idle spend, and generate signed quarterly OPEX accounting statements.',
  openGraph: {
    title: 'Org Operations & Quarterly Accounting — MEOW/ACC',
    description:
      'Team seat utilization, per-seat API budget caps, Failure Waste Tax accounting, and signed quarterly OPEX statements.',
    url: 'https://meowacc.com/ops',
  },
};

export default function OpsPage() {
  return (
    <>
      <StudioHeader tone="blush" current="ops" />
      <OpsPageClient />
      <StudioFooter />
    </>
  );
}
