// [LAYER: UI]
import type { Metadata } from 'next';
import { ChessSuspenseFrame } from '../../../src/components/studio/StudioPageFrame';
import { ChessMatchesClient } from '../../../src/components/chess/ChessMatchesClient';

export const metadata: Metadata = {
  title: 'Match Archive & PGN Ledger — MEOW/ACC Chess',
  description:
    'Browse completed rated and casual MEOW/ACC online chess matches with SAN movetext inspection and official FIDE PGN export.',
  alternates: { canonical: '/chess/matches' },
};

export default function ChessMatchesPage() {
  return (
    <ChessSuspenseFrame>
      <ChessMatchesClient />
    </ChessSuspenseFrame>
  );
}
