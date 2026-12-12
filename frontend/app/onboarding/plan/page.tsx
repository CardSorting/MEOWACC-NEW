// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { OnboardingClient } from '@/components/onboarding/OnboardingClient';
import '../../account/account.css';
import '../../pricing/pricing.css';
import '../onboarding.css';

export const metadata: Metadata = {
  title: 'Choose Your Tier — Onboarding | MEOW/ACC',
  description: 'Start free on Solo Maker ($0/mo) or subscribe to Small Studio or Enterprise.',
};

export default function OnboardingPlanPage() {
  return (
    <div className="onb-shell">
      <StudioHeader tone="blush" current="account" />
      <main id="main" style={{ flex: 1 }}>
        <OnboardingClient preferredStep="plan" />
      </main>
      <StudioFooter />
    </div>
  );
}
