// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioPageFrame } from '../../src/components/studio/StudioPageFrame';
import { AccountPageClient } from '../../src/components/account/AccountPageClient';
import './account.css';
import '../ops/ops-shell.css';

export const metadata: Metadata = {
  title: 'Workspaces & Identity — MEOW/ACC',
  description:
    'Manage your MEOW/ACC identity and switch across Solo, Studio, and Enterprise workspaces.',
};

export default function AccountPage() {
  return (
    <StudioPageFrame preset="account">
      <AccountPageClient />
    </StudioPageFrame>
  );
}
