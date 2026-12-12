// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { AccountTokensClient } from '@/components/account/AccountTokensClient';
import '../account.css';
import '../../ops/ops-shell.css';

export const metadata: Metadata = {
  title: 'Scoped API Tokens — MEOW/ACC Account',
  description:
    'Issue and revoke least-privilege workspace-bound Bearer tokens for MEOW/ACC Pro Desk rankings and OPEX automation.',
};

export default function AccountTokensPage() {
  return (
    <div className="acct-shell">
      <StudioHeader tone="blush" current="account" />
      <main id="main" style={{ flex: 1 }}>
        <AccountTokensClient />
      </main>
      <StudioFooter />
    </div>
  );
}
