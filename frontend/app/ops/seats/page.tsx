// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { OpsSeatsClient } from '@/components/ops/OpsSeatsClient';
import '../ops.css';
import '../ops-shell.css';

export const metadata: Metadata = {
  title: 'Team Seats & Spend Guardrails — MEOW/ACC Ops',
  description:
    'Manage engineering seats, enforce per-seat monthly API caps, filter idle seats, and reclaim ghost seats before renewal.',
};

export default function OpsSeatsPage() {
  return (
    <>
      <StudioHeader tone="blush" current="ops" />
      <OpsSeatsClient />
      <StudioFooter />
    </>
  );
}
