// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { AccountSessionsClient } from '@/components/account/AccountSessionsClient';
import '../account.css';
import '../../ops/ops-shell.css';

export const metadata: Metadata = {
  title: 'Active Sessions & Devices — MEOW/ACC Account',
  description:
    'Inspect active 7-day HttpOnly browser sessions across devices and revoke any session immediately.',
};

export default function AccountSessionsPage() {
  return (
    <div className="acct-shell">
      <StudioHeader tone="blush" current="account" />
      <main id="main" style={{ flex: 1 }}>
        <AccountSessionsClient />
      </main>
      <StudioFooter />
    </div>
  );
}
