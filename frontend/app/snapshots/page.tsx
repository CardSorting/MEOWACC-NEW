// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { SnapshotsHistoryClient } from '@/components/rankings/SnapshotsHistoryClient';
import '../rankings/rankings-shell.css';
import '../rankings/tokenomics-market.css';

export const metadata: Metadata = {
  title: 'Historical Publication Snapshots & GLXB Audit Log — MEOW/ACC',
  description:
    'CoinMarketCap-style historical market snapshots: chronological scheduled publication revisions, SHA-256 digests, and GLXB v2/v3 shard integrity verification.',
  alternates: { canonical: 'https://meowacc.com/snapshots' },
};

export default function SnapshotsPage() {
  return (
    <>
      <StudioHeader tone="blush" current="rankings" />
      <SnapshotsHistoryClient />
      <StudioFooter />
    </>
  );
}
