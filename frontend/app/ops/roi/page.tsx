// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { OpsRoiClient } from '@/components/ops/OpsRoiClient';
import '../ops.css';
import '../ops-shell.css';

export const metadata: Metadata = {
  title: 'Investment Proof & CFO Stress Test — MEOW/ACC Ops',
  description:
    'Zero-assumption CFO break-even stress test and interactive $100 AI bill anatomy separating shipped compute from failure waste.',
};

export default function OpsRoiPage() {
  return (
    <>
      <StudioHeader tone="blush" current="ops" />
      <OpsRoiClient />
      <StudioFooter />
    </>
  );
}
