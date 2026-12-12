// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { RankingsDeskClient } from '@/components/rankings/RankingsDeskClient';
import '../rankings.css';
import '../rankings-shell.css';

export const metadata: Metadata = {
  title: 'Pro Desk Access & Terminal Vault — Curated Rankings | MEOW/ACC',
  description:
    'Compare Public Tape vs. Pro Desk tiers, verify contributor or organization Desk Keys, and manage pinned model watchlists and saved routing scenarios.',
  alternates: { canonical: '/rankings/desk' },
};

export default function RankingsDeskPage() {
  return (
    <>
      <StudioHeader tone="blush" current="rankings" />
      <RankingsDeskClient />
      <StudioFooter />
    </>
  );
}
