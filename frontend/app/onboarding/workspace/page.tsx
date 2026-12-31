// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioPageFrame } from '../../../src/components/studio/StudioPageFrame';
import { OnboardingClient } from '../../../src/components/onboarding/OnboardingClient';
import '../../account/account.css';
import '../onboarding.css';
import '../../../src/components/mcp/mcp-connect.css';

export const metadata: Metadata = {
  title: 'Configure Workspace — Onboarding | MEOW/ACC',
  description: 'Configure your workspace name, optional FinOps settings, and MEOWACC desktop sync.',
};

export default function OnboardingWorkspacePage() {
  return (
    <StudioPageFrame preset="onboarding">
      <OnboardingClient />
    </StudioPageFrame>
  );
}
