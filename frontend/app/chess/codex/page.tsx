// [LAYER: UI]
import type { Metadata } from 'next';
import { ChessCodexClient } from '../../../src/components/chess/ChessCodexClient';

export const metadata: Metadata = {
  title: 'Astral Codex — Glicko-2, Matchmaking & FIDE Laws | MEOW/ACC Chess',
  description:
    'Technical specification of MEOW/ACC pooled Glicko-2 ratings, expanding-window matchmaking, FIDE Article 6.9 & 9.2.2 adjudication, and the meowacc.chess/v1 API schema.',
  alternates: { canonical: '/chess/codex' },
};

export default function ChessCodexPage() {
  return <ChessCodexClient />;
}
