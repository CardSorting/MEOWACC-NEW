// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { CheckoutPageClient } from '@/components/billing/CheckoutPageClient';
import '../account/account.css';
import '../pricing/pricing.css';

export const metadata: Metadata = {
  title: 'Checkout — MEOW/ACC',
  description:
    'Confirm your MEOW/ACC workspace subscription and sync your HEAV3NS-CODE native seat permissions.',
};

export default function CheckoutPage() {
  return (
    <div className="bill-shell">
      <StudioHeader tone="blush" current="pricing" />
      <main id="main" style={{ flex: 1 }}>
        <CheckoutPageClient />
      </main>
      <StudioFooter />
    </div>
  );
}
