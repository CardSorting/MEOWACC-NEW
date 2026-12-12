// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { OnboardingClient } from '@/components/onboarding/OnboardingClient';
import '../account/account.css';
import '../pricing/pricing.css';
import './onboarding.css';

export const metadata: Metadata = {
  title: 'Workspace Onboarding — MEOW/ACC',
  description: 'Activate your MEOW/ACC tier and configure FinOps & HEAV3NS-CODE desktop permissions.',
};

export default function OnboardingPage() {
  return (
    <div className="onb-shell">
      <StudioHeader tone="blush" current="account" />
      <main id="main" style={{ flex: 1 }}>
        <OnboardingClient preferredStep="auto" />
      </main>
      <StudioFooter />
    </div>
  );
}
