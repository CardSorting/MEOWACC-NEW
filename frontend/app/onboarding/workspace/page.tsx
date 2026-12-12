// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { OnboardingClient } from '@/components/onboarding/OnboardingClient';
import '../../account/account.css';
import '../../pricing/pricing.css';
import '../onboarding.css';

export const metadata: Metadata = {
  title: 'Configure Workspace — Onboarding | MEOW/ACC',
  description: 'Configure your GL cost center, monthly API cap, and sync HEAV3NS-CODE permissions.',
};

export default function OnboardingWorkspacePage() {
  return (
    <div className="onb-shell">
      <StudioHeader tone="blush" current="account" />
      <main id="main" style={{ flex: 1 }}>
        <OnboardingClient preferredStep="workspace" />
      </main>
      <StudioFooter />
    </div>
  );
}
