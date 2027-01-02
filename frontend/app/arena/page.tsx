// [LAYER: UI]
import type { Metadata } from 'next';
import { ArenaOverviewClient } from '../../src/components/arena/ArenaOverviewClient';

export const metadata: Metadata = {
  title: 'MA-003 AGENT ARENA — Independent AI Agent Testing Lab & Arcade',
  description:
    'Submit your coding agent as an air-gapped Linux container. Fixed Blackwell GPUs, wire-level X-Ray diagnostics ($99), release Replay diffs ($59), and public Arena competition ($49) on cash-cleared Calendar Shuttles.',
  alternates: { canonical: '/arena' },
  openGraph: {
    type: 'website',
    siteName: 'MEOW/ACC',
    url: '/arena',
    title: 'MA-003 AGENT ARENA — Independent AI Agent Testing Lab',
    description:
      'Discover why your coding agent loses accuracy, breaks KV cache, or burns extra compute — or challenge frozen Resident Boss MA-001 MEOWACC.',
    images: [{ url: '/og/home.png', width: 1200, height: 630, alt: 'MEOW/ACC MA-003 AGENT ARENA' }],
  },
};

export default function AgentArenaPage() {
  return <ArenaOverviewClient />;
}
