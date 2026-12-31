// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioPageFrame } from '../../src/components/studio/StudioPageFrame';
import { OnboardingClient } from '../../src/components/onboarding/OnboardingClient';
import '../account/account.css';
import './onboarding.css';
import '../../src/components/mcp/mcp-connect.css';

export const metadata: Metadata = {
  title: 'Workspace Onboarding — MEOW/ACC',
  description: 'Configure your MEOW/ACC workspace, optional FinOps alerts, and MEOWACC desktop sync.',
};

export default function OnboardingPage() {
  return (
    <StudioPageFrame preset="onboarding">
      <OnboardingClient />
    </StudioPageFrame>
  );
}
