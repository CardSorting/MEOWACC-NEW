// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { OpsAuditClient } from '@/components/ops/OpsAuditClient';
import '../ops.css';
import '../ops-shell.css';

export const metadata: Metadata = {
  title: 'Governance Audit Log & Desk Keys — MEOW/ACC Ops',
  description:
    'Immutable workspace audit trail for seat changes, key rotations, and scoped API tokens, plus one-click Org Desk Key rotation.',
};

export default function OpsAuditPage() {
  return (
    <>
      <StudioHeader tone="blush" current="ops" />
      <OpsAuditClient />
      <StudioFooter />
    </>
  );
}
