// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioPageFrame } from '../../../src/components/studio/StudioPageFrame';
import { AccountSessionsClient } from '../../../src/components/account/AccountSessionsClient';
import '../account.css';
import '../../ops/ops-shell.css';

export const metadata: Metadata = {
  title: 'Active Sessions & Devices — MEOW/ACC Account',
  description:
    'Inspect active 7-day HttpOnly browser sessions across devices and revoke any session immediately.',
};

export default function AccountSessionsPage() {
  return (
    <StudioPageFrame preset="account">
      <AccountSessionsClient />
    </StudioPageFrame>
  );
}
