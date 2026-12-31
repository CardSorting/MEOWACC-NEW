// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioPageFrame } from '../../../src/components/studio/StudioPageFrame';
import { OpsStatementsClient } from '../../../src/components/ops/OpsStatementsClient';
import '../ops.css';
import '../ops-shell.css';

export const metadata: Metadata = {
  title: 'Quarterly OPEX Accounting Packet — MEOW/ACC Ops',
  description:
    'Print-ready quarterly and annual OPEX accounting statement with provider GL ledgers, department chargebacks, and SHA-256 reconciliation digest.',
};

export default function OpsStatementsPage() {
  return (
    <StudioPageFrame current="ops">
      <OpsStatementsClient />
    </StudioPageFrame>
  );
}
