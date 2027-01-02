// [LAYER: UI]
import type { Metadata } from 'next';
import { ArenaCliClient } from '../../../src/components/arena/ArenaCliClient';

export const metadata: Metadata = {
  title: 'Self-Serve CLI, API & Private Ticket Status — MA-003 AGENT ARENA',
  description:
    'Download meow-arena.mjs, run free local calibration to mint preflight_digest, book shuttles headlessly, check live D1 settlement state, and pull private X-Ray reports.',
  alternates: { canonical: '/arena/cli' },
};

export default function AgentArenaCliPage() {
  return <ArenaCliClient />;
}
