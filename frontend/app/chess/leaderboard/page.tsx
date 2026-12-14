// [LAYER: UI]
import { Suspense } from 'react';
import type { Metadata } from 'next';
import { ChessLeaderboardClient } from '@/components/chess/ChessLeaderboardClient';

export const metadata: Metadata = {
  title: 'Hall of Ranks — MEOW/ACC Pooled Chess ELO Leaderboard',
  description:
    'Live Mark Glickman Glicko-2 leaderboards across Bullet, Blitz, and Rapid competitive chess pools on MEOW/ACC.',
  alternates: { canonical: '/chess/leaderboard' },
};

export default function ChessLeaderboardPage() {
  return (
    <Suspense fallback={<div className="cw-realm" />}>
      <ChessLeaderboardClient />
    </Suspense>
  );
}
