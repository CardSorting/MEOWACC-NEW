// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { OnboardingClient } from '@/components/onboarding/OnboardingClient';
import '../account/account.css';
import './onboarding.css';
import '@/components/mcp/mcp-connect.css';

export const metadata: Metadata = {
  title: 'Workspace Onboarding — MEOW/ACC',
  description: 'Configure your MEOW/ACC workspace, optional FinOps alerts, and MEOWACC desktop sync.',
};

export default function OnboardingPage() {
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
