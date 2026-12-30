// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { OnboardingClient } from '@/components/onboarding/OnboardingClient';
import '../../account/account.css';
import '../onboarding.css';
import '@/components/mcp/mcp-connect.css';

export const metadata: Metadata = {
  title: 'Configure Workspace — Onboarding | MEOW/ACC',
  description: 'Configure your workspace name, optional FinOps settings, and MEOWACC desktop sync.',
};

export default function OnboardingWorkspacePage() {
  return (
    <div className="onb-shell">
      <StudioHeader tone="blush" current="account" />
      <main id="main" style={{ flex: 1 }}>
        <OnboardingClient />
      </main>
      <StudioFooter />
    </div>
  );
}
