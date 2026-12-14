// [LAYER: UI]
import { Suspense } from 'react';
import type { Metadata } from 'next';
import { ChessMatchesClient } from '@/components/chess/ChessMatchesClient';

export const metadata: Metadata = {
  title: 'Match Archive & PGN Ledger — MEOW/ACC Chess',
  description:
    'Browse completed rated and casual MEOW/ACC online chess matches with SAN movetext inspection and official FIDE PGN export.',
  alternates: { canonical: '/chess/matches' },
};

export default function ChessMatchesPage() {
  return (
    <Suspense fallback={<div className="cw-realm" />}>
      <ChessMatchesClient />
    </Suspense>
  );
}
