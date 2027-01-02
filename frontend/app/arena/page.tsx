// [LAYER: UI]
import { Suspense } from 'react';
import type { Metadata } from 'next';
import { ArenaClient } from '../../src/components/arena/ArenaClient';
import './arena.css';

export const metadata: Metadata = {
  title: 'MA-003 AGENT ARENA — Independent AI Agent Testing Lab & Calendar Shuttles',
  description:
    'Book a fixed-capacity Blackwell verification shuttle via web or CLI. Private AGENT XRAY forensics ($99), release AGENT REPLAY diffs ($59), and public AGENT ARENA competition ($49) — zero subscriptions, cash-cleared execution.',
  alternates: { canonical: '/arena' },
  openGraph: {
    type: 'website',
    siteName: 'MEOW/ACC',
    url: '/arena',
    title: 'MA-003 AGENT ARENA — Pierce the HEAV3NS',
    description:
      'Independent OS-sandboxed coding agent testing lab presented as a competitive arcade. Fixed-capacity Blackwell shuttles & self-serve CLI.',
    images: [{ url: '/og/home.png', width: 1200, height: 630, alt: 'MEOW/ACC MA-003 AGENT ARENA' }],
  },
};

export default function AgentArenaPage() {
  return (
    <Suspense fallback={<div style={{ minHeight: '100vh', background: '#05060a' }} />}>
      <ArenaClient />
    </Suspense>
  );
}
