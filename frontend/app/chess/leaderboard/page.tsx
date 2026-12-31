// [LAYER: UI]
import type { Metadata } from 'next';
import { ChessSuspenseFrame } from '../../../src/components/studio/StudioPageFrame';
import { ChessLeaderboardClient } from '../../../src/components/chess/ChessLeaderboardClient';

export const metadata: Metadata = {
  title: 'Hall of Ranks — MEOW/ACC Pooled Chess ELO Leaderboard',
  description:
    'Live Mark Glickman Glicko-2 leaderboards across Bullet, Blitz, and Rapid competitive chess pools on MEOW/ACC.',
  alternates: { canonical: '/chess/leaderboard' },
};

export default function ChessLeaderboardPage() {
  return (
    <ChessSuspenseFrame>
      <ChessLeaderboardClient />
    </ChessSuspenseFrame>
  );
}
