// [LAYER: UI]
import { Suspense } from 'react';
import type { Metadata } from 'next';
import { ChessSanctuaryClient } from '@/components/chess/ChessSanctuaryClient';

export const metadata: Metadata = {
  title: 'FIDE × IDE — The Nocturne Parlor | MEOW/ACC Chess Federation',
  description:
    'We added an F to an IDE, and the FIDE moved in. Explore the Nocturne Parlor: interactive FIDE board lessons, live Bullet/Blitz/Rapid Glicko-2 pools, six Nekomimi Atelier strategists, and native macOS matchmaking.',
  alternates: { canonical: '/chess' },
};

export default function ChessSanctuaryPage() {
  return (
    <Suspense fallback={<div className="cw-realm" />}>
      <ChessSanctuaryClient />
    </Suspense>
  );
}
