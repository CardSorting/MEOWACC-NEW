// [LAYER: UI]
import { Suspense } from 'react';
import type { Metadata } from 'next';
import { ChessSanctuaryClient } from '@/components/chess/ChessSanctuaryClient';

export const metadata: Metadata = {
  title: 'Nocturne Parlor — MEOW/ACC Chess World & Pooled Glicko-2 Arena',
  description:
    'Enter the MEOW/ACC Nocturne Parlor: live Bullet, Blitz, and Rapid Glicko-2 chess pools, six Nekomimi Atelier strategists, FIDE PGN match archives, and native macOS matchmaking.',
  alternates: { canonical: '/chess' },
};

export default function ChessSanctuaryPage() {
  return (
    <Suspense fallback={<div className="cw-realm" />}>
      <ChessSanctuaryClient />
    </Suspense>
  );
}
