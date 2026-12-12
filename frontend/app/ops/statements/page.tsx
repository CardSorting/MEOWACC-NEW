// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { OpsStatementsClient } from '@/components/ops/OpsStatementsClient';
import '../ops.css';
import '../ops-shell.css';

export const metadata: Metadata = {
  title: 'Quarterly OPEX Accounting Packet — MEOW/ACC Ops',
  description:
    'Print-ready quarterly and annual OPEX accounting statement with provider GL ledgers, department chargebacks, and SHA-256 reconciliation digest.',
};

export default function OpsStatementsPage() {
  return (
    <>
      <StudioHeader tone="blush" current="ops" />
      <OpsStatementsClient />
      <StudioFooter />
    </>
  );
}
