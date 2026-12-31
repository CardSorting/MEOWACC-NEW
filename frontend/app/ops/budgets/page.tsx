// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioPageFrame } from '../../../src/components/studio/StudioPageFrame';
import { OpsBudgetsClient } from '../../../src/components/ops/OpsBudgetsClient';
import '../ops.css';
import '../ops-shell.css';

export const metadata: Metadata = {
  title: 'FinOps Budgets, Forecast & Chargebacks — MEOW/ACC Ops',
  description:
    'Run-rate forecasting, calendar-paced budget burn, live monthly budget and GL controls, and department unit economics per 1,000 verified lines.',
};

export default function OpsBudgetsPage() {
  return (
    <StudioPageFrame current="ops">
      <OpsBudgetsClient />
    </StudioPageFrame>
  );
}
