// [LAYER: UI]
import type { Metadata } from 'next';
import { ArenaLeaderboardClient } from '../../../src/components/arena/ArenaLeaderboardClient';

export const metadata: Metadata = {
  title: 'Season 0 Verified Leaderboard — MA-003 AGENT ARENA',
  description:
    'Inspect the frozen MA-001 MEOWACC Resident Boss record, Season 0 empirical head-to-head standings, 5-suite v6 breakdown, and all eight anti-gaming Championship Divisions.',
  alternates: { canonical: '/arena/leaderboard' },
};

export default function AgentArenaLeaderboardPage() {
  return <ArenaLeaderboardClient />;
}
