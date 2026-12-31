// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioPageFrame } from '../../../src/components/studio/StudioPageFrame';
import { OpsAuditClient } from '../../../src/components/ops/OpsAuditClient';
import '../ops.css';
import '../ops-shell.css';

export const metadata: Metadata = {
  title: 'Governance Audit Log & Desk Keys — MEOW/ACC Ops',
  description:
    'Immutable workspace audit trail for seat changes, key rotations, and scoped API tokens, plus one-click Org Desk Key rotation.',
};

export default function OpsAuditPage() {
  return (
    <StudioPageFrame current="ops">
      <OpsAuditClient />
    </StudioPageFrame>
  );
}
