// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { AccountPageClient } from '@/components/account/AccountPageClient';
import './account.css';
import '../ops/ops-shell.css';

export const metadata: Metadata = {
  title: 'Workspaces & Identity — MEOW/ACC',
  description:
    'Manage your MEOW/ACC identity and switch across Solo, Studio, and Enterprise workspaces.',
};

export default function AccountPage() {
  return (
    <div className="acct-shell">
      <StudioHeader tone="blush" current="account" />
      <main id="main" style={{ flex: 1 }}>
        <AccountPageClient />
      </main>
      <StudioFooter />
    </div>
  );
}
