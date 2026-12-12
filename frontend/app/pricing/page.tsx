// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { PricingPageClient } from '@/components/billing/PricingPageClient';
import '../account/account.css';
import './pricing.css';

export const metadata: Metadata = {
  title: 'Pricing — $0 Solo to Flat-Org Studio & Enterprise | MEOW/ACC',
  description:
    'Transparent flat-org pricing with 0% BYOK API markup: Solo Maker ($0/mo, 1 seat), Small Studio ($39/mo annual, up to 15 seats), and Enterprise ($249/mo annual, up to 250 seats).',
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
