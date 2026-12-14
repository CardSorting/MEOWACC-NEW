// [LAYER: UI]
import { Suspense } from 'react';
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { ChessArenaClient } from '@/components/chess/ChessArenaClient';
import '../rankings/rankings.css';
import '../rankings/tokenomics-market.css';

export const metadata: Metadata = {
  title: 'MEOW/ACC Chess Arena — Pooled Glicko-2 ELO Rankings & Live Matchmaking',
  description:
    'Live pooled Bullet, Blitz, and Rapid chess ELO leaderboards powered by server-authoritative FIDE rules, Mark Glickman Glicko-2 ratings, and automated online matchmaking for the MEOW/ACC native app.',
  alternates: { canonical: '/chess' },
};

export default function ChessArenaPage() {
  return (
    <>
      <StudioHeader tone="blush" current="chess" />
      <Suspense fallback={<main id="main" className="cmc-page" />}>
        <ChessArenaClient />
      </Suspense>
      <StudioFooter />
    </>
  );
}
