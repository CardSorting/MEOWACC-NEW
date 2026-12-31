// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioPageFrame } from '../../../src/components/studio/StudioPageFrame';
import { AccountTokensClient } from '../../../src/components/account/AccountTokensClient';
import '../account.css';
import '../../ops/ops-shell.css';

export const metadata: Metadata = {
  title: 'Scoped API Tokens — MEOW/ACC Account',
  description:
    'Issue and revoke least-privilege workspace-bound Bearer tokens for MEOW/ACC Pro Desk rankings and OPEX automation.',
};

export default function AccountTokensPage() {
  return (
    <StudioPageFrame preset="account">
      <AccountTokensClient />
    </StudioPageFrame>
  );
}
