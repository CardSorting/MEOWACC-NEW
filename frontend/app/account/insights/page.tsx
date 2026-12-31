// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioPageFrame } from '../../../src/components/studio/StudioPageFrame';
import { AccountInsightsClient } from '../../../src/components/account/AccountInsightsClient';
import '../account.css';
import '../../ops/ops-shell.css';
import './insights.css';
import '../../../src/components/mcp/mcp-connect.css';

export const metadata: Metadata = {
  title: 'Usage, Activity & Session Health — MEOW/ACC Account',
  description:
    'Your personalized coding activity squares, time spent per session, token & cache savings, crash stage forensics, and plain-English fixes for error codes.',
  alternates: { canonical: '/account/insights' },
};

export default function AccountInsightsPage() {
  return (
    <StudioPageFrame preset="account">
      <AccountInsightsClient />
    </StudioPageFrame>
  );
}
