// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioPageFrame } from '../../../src/components/studio/StudioPageFrame';
import { OpsSeatsClient } from '../../../src/components/ops/OpsSeatsClient';
import '../ops.css';
import '../ops-shell.css';

export const metadata: Metadata = {
  title: 'Team Seats & Spend Guardrails — MEOW/ACC Ops',
  description:
    'Manage engineering seats, enforce per-seat monthly API caps, filter idle seats, and reclaim ghost seats before renewal.',
};

export default function OpsSeatsPage() {
  return (
    <StudioPageFrame current="ops">
      <OpsSeatsClient />
    </StudioPageFrame>
  );
}
