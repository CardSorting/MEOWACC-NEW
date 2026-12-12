// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { AccountBillingClient } from '@/components/billing/AccountBillingClient';
import '../account.css';
import '../../ops/ops-shell.css';
import '../../pricing/pricing.css';

export const metadata: Metadata = {
  title: 'Billing & Subscription Plans — MEOW/ACC',
  description:
    'Upgrade plans, apply promotional codes, switch annual/monthly intervals, and audit subscription invoices.',
};

export default function AccountBillingPage() {
  return (
    <div className="bill-shell">
      <StudioHeader tone="blush" current="account" />
      <main id="main" style={{ flex: 1 }}>
        <AccountBillingClient />
      </main>
      <StudioFooter />
    </div>
  );
}
