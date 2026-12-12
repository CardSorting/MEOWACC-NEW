// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { RankingsDeskClient } from '@/components/rankings/RankingsDeskClient';
import { AnalyticsAuthGate } from '@/components/rankings/AnalyticsAuthGate';
import '../../rankings/rankings.css';
import '../../rankings/rankings-shell.css';

export const metadata: Metadata = {
  title: 'Pro Desk Access & Terminal Vault — Analytics | MEOW/ACC',
  description:
    'Compare Public Tape vs. Pro Desk tiers, verify contributor or organization Desk Keys, and manage pinned model watchlists and saved routing scenarios.',
  alternates: { canonical: '/analytics/desk' },
};

export default function AnalyticsDeskPage() {
  return (
    <>
      <StudioHeader tone="blush" current="analytics" />
      <AnalyticsAuthGate section="desk">
        <RankingsDeskClient />
      </AnalyticsAuthGate>
      <StudioFooter />
    </>
  );
}
