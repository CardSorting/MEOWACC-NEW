// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { OpsBudgetsClient } from '@/components/ops/OpsBudgetsClient';
import '../ops.css';
import '../ops-shell.css';

export const metadata: Metadata = {
  title: 'FinOps Budgets, Forecast & Chargebacks — MEOW/ACC Ops',
  description:
    'Run-rate forecasting, calendar-paced budget burn, live monthly budget and GL controls, and department unit economics per 1,000 verified lines.',
};

export default function OpsBudgetsPage() {
  return (
    <>
      <StudioHeader tone="blush" current="ops" />
      <OpsBudgetsClient />
      <StudioFooter />
    </>
  );
}
