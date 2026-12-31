// [LAYER: UI]
import type { Metadata } from 'next';
import { AnalyticsPageFrame } from '../../../src/components/studio/StudioPageFrame';
import { RankingsDeskClient } from '../../../src/components/rankings/RankingsDeskClient';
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
    <AnalyticsPageFrame section="desk">
      <RankingsDeskClient />
    </AnalyticsPageFrame>
  );
}
