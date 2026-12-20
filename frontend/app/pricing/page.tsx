// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { PricingPageClient } from '@/components/billing/PricingPageClient';
import '../account/account.css';
import './pricing.css';

export const metadata: Metadata = {
  title: 'Pricing — Free Classic (VS Code), $8/mo Native Mac & Flat-Org Teams | MEOW/ACC',
  description:
    'Free forever in VS Code (MEOWACC-VS Classic) with built-in free models & 0% BYOK markup. Step up to the signed Native Mac cockpit ($8/mo annual · $10/mo), Small Studio ($39/mo annual, 15 seats), or Enterprise ($249/mo annual, 250 seats).',
};

export default function PricingPage() {
  return (
    <div className="bill-shell">
      <StudioHeader tone="blush" current="pricing" />
      <main id="main" style={{ flex: 1 }}>
        <PricingPageClient />
      </main>
      <StudioFooter />
    </div>
  );
}
