// [LAYER: UI]
import type { Metadata } from 'next';
import { ArenaShuttlesClient } from '../../../src/components/arena/ArenaShuttlesClient';

export const metadata: Metadata = {
  title: 'Book a Calendar Shuttle — MA-003 AGENT ARENA',
  description:
    'Reserve one of 12 fixed seats on a scheduled NVIDIA Blackwell verification shuttle via Stripe Checkout. Cash-cleared launches with zero subscriptions and zero compute overdrafts.',
  alternates: { canonical: '/arena/shuttles' },
};

export default function AgentArenaShuttlesPage() {
  return <ArenaShuttlesClient />;
}
