// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioPageFrame } from '../../../src/components/studio/StudioPageFrame';
import { OpsRoiClient } from '../../../src/components/ops/OpsRoiClient';
import '../ops.css';
import '../ops-shell.css';

export const metadata: Metadata = {
  title: 'Investment Proof & CFO Stress Test — MEOW/ACC Ops',
  description:
    'Zero-assumption CFO break-even stress test and interactive $100 AI bill anatomy separating shipped compute from failure waste.',
};

export default function OpsRoiPage() {
  return (
    <StudioPageFrame current="ops">
      <OpsRoiClient />
    </StudioPageFrame>
  );
}
