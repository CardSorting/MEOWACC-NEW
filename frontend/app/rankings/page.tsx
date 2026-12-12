// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { RankingsPageClient } from '@/components/rankings/RankingsPageClient';
import './rankings.css';
import './rankings-shell.css';

export const metadata: Metadata = {
  title: 'Rankings — Verified Engineering Velocity | MEOW/ACC',
  description:
    'Why raw token leaderboards reward thrashing. Interactive turn waterfalls, cost-per-verified-line analysis, and confidence-weighted model rankings.',
  alternates: { canonical: '/rankings' },
  openGraph: {
    type: 'website',
    siteName: 'MEOW/ACC',
    url: '/rankings',
    title: 'Rankings — Verified Engineering Velocity | MEOW/ACC',
    description:
      'Interactive turn waterfalls, prompt-cache economics, and verified velocity rankings for coding models.',
    images: [
      {
        url: '/og/home.png',
        width: 1200,
        height: 630,
        alt: 'MEOW/ACC Verified Velocity Rankings',
      },
    ],
  },
};

export default function RankingsPage() {
  return (
    <>
      <StudioHeader tone="blush" current="rankings" />
      <RankingsPageClient />
      <StudioFooter />
    </>
  );
}
