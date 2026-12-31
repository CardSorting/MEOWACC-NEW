// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioPageFrame } from '../../../src/components/studio/StudioPageFrame';
import { OpsGuardrailsClient } from '../../../src/components/ops/OpsGuardrailsClient';
import '../ops.css';
import '../ops-shell.css';

export const metadata: Metadata = {
  title: 'Guardrails & Policy Remediation — MEOW/ACC Ops',
  description:
    'Live FinOps policy evaluation against your Settings thresholds, provider waste exposure, and atomic 1-click idle seat reclamation.',
};

export default function OpsGuardrailsPage() {
  return (
    <StudioPageFrame current="ops">
      <OpsGuardrailsClient />
    </StudioPageFrame>
  );
}
