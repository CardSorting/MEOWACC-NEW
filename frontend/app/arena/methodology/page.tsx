// [LAYER: UI]
import type { Metadata } from 'next';
import { ArenaMethodologyClient } from '../../../src/components/arena/ArenaMethodologyClient';

export const metadata: Metadata = {
  title: 'How Calendar Shuttles & Air-Gapped Grading Work — MA-003 AGENT ARENA',
  description:
    'Zero-overdraft Stripe settlement rules, 44-proof air-gapped Linux sandbox invariants, statistical MDE & McNemar tie honesty, and the six-point Resident Boss COI firewall.',
  alternates: { canonical: '/arena/methodology' },
};

export default function AgentArenaMethodologyPage() {
  return <ArenaMethodologyClient />;
}
