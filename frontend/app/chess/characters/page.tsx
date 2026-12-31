// [LAYER: UI]
import type { Metadata } from 'next';
import { ChessCharactersClient } from '../../../src/components/chess/ChessCharactersClient';

export const metadata: Metadata = {
  title: 'Order of Six — Nekomimi Chess Strategists | MEOW/ACC',
  description:
    'Meet the six Nekomimi Atelier chess companions — Kuroha (Queen), Haku (Knight), Sora (Bishop), Yoru (Rook), Mikan (Pawn), and Nori (King) — with verified search profiles and lore.',
  alternates: { canonical: '/chess/characters' },
};

export default function ChessCharactersPage() {
  return <ChessCharactersClient />;
}
