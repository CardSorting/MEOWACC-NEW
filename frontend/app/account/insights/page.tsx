// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { AccountInsightsClient } from '@/components/account/AccountInsightsClient';
import '../account.css';
import '../../ops/ops-shell.css';
import './insights.css';
import '@/components/mcp/mcp-connect.css';

export const metadata: Metadata = {
  title: 'Usage, Activity & Session Health — MEOW/ACC Account',
  description:
    'Your personalized coding activity squares, time spent per session, token & cache savings, crash stage forensics, and plain-English fixes for error codes.',
  alternates: { canonical: '/account/insights' },
};

export default function AccountInsightsPage() {
  return (
    <div className="acct-shell">
      <StudioHeader tone="blush" current="account" />
      <main id="main" style={{ flex: 1 }}>
        <AccountInsightsClient />
      </main>
      <StudioFooter />
    </div>
  );
}
