// [LAYER: DOMAIN]
// Pure, zero-dependency UCI board replayer for interactive Match Archive & Sanctuary previews.
// Supports normal moves, captures, castling, en passant, and pawn promotions.

export type PieceSpriteCode =
  | 'wK' | 'wQ' | 'wR' | 'wB' | 'wN' | 'wP'
  | 'bK' | 'bQ' | 'bR' | 'bB' | 'bN' | 'bP';

export interface ReplayBoardFrame {
  readonly ply: number;
  readonly squares: ReadonlyArray<PieceSpriteCode | null>;
  readonly lastFrom: number | null;
  readonly lastTo: number | null;
  readonly san: string | null;
}

export const INITIAL_BOARD_SQUARES: ReadonlyArray<PieceSpriteCode | null> = [
  'bR', 'bN', 'bB', 'bQ', 'bK', 'bB', 'bN', 'bR',
  'bP', 'bP', 'bP', 'bP', 'bP', 'bP', 'bP', 'bP',
  null, null, null, null, null, null, null, null,
  null, null, null, null, null, null, null, null,
  null, null, null, null, null, null, null, null,
  null, null, null, null, null, null, null, null,
  'wP', 'wP', 'wP', 'wP', 'wP', 'wP', 'wP', 'wP',
  'wR', 'wN', 'wB', 'wQ', 'wK', 'wB', 'wN', 'wR',
];

function algebraicToIndex(sq: string): number | null {
  if (sq.length !== 2) return null;
  const col = sq.charCodeAt(0) - 97; // 'a' = 97
  const rank = sq.charCodeAt(1) - 48; // '1' = 49
  if (col < 0 || col > 7 || rank < 1 || rank > 8) return null;
  const row = 8 - rank;
  return row * 8 + col;
}

function promoCode(colorPrefix: 'w' | 'b', ch: string): PieceSpriteCode {
  switch (ch.toLowerCase()) {
    case 'r':
      return `${colorPrefix}R` as PieceSpriteCode;
    case 'b':
      return `${colorPrefix}B` as PieceSpriteCode;
    case 'n':
      return `${colorPrefix}N` as PieceSpriteCode;
    default:
      return `${colorPrefix}Q` as PieceSpriteCode;
  }
}

export function buildReplayFrames(
  moves: ReadonlyArray<{ uci?: string; san: string }>
): ReplayBoardFrame[] {
  const board: Array<PieceSpriteCode | null> = [...INITIAL_BOARD_SQUARES];
  const frames: ReplayBoardFrame[] = [
    { ply: 0, squares: [...board], lastFrom: null, lastTo: null, san: null },
  ];

  for (let i = 0; i < moves.length; i++) {
    const entry = moves[i];
    const uci = (entry.uci ?? '').trim().toLowerCase();
    if (uci.length < 4) {
      frames.push({
        ply: i + 1,
        squares: [...board],
        lastFrom: null,
        lastTo: null,
        san: entry.san,
      });
      continue;
    }

    const from = algebraicToIndex(uci.slice(0, 2));
    const to = algebraicToIndex(uci.slice(2, 4));
    if (from === null || to === null) {
      frames.push({
        ply: i + 1,
        squares: [...board],
        lastFrom: null,
        lastTo: null,
        san: entry.san,
      });
      continue;
    }

    const moving = board[from];
    if (!moving) {
      frames.push({
        ply: i + 1,
        squares: [...board],
        lastFrom: from,
        lastTo: to,
        san: entry.san,
      });
      continue;
    }

    const colorPrefix = moving[0] as 'w' | 'b';
    const pieceKind = moving[1];
    const fromRow = Math.floor(from / 8);
    const fromCol = from % 8;
    const toCol = to % 8;

    // En passant capture: pawn moves diagonally onto an empty square
    if (pieceKind === 'P' && fromCol !== toCol && board[to] === null) {
      board[fromRow * 8 + toCol] = null;
    }

    // Castling: king slides 2 files horizontally
    if (pieceKind === 'K' && Math.abs(toCol - fromCol) === 2) {
      if (toCol === 6) {
        board[fromRow * 8 + 5] = board[fromRow * 8 + 7];
        board[fromRow * 8 + 7] = null;
      } else if (toCol === 2) {
        board[fromRow * 8 + 3] = board[fromRow * 8 + 0];
        board[fromRow * 8 + 0] = null;
      }
    }

    board[from] = null;
    board[to] = uci.length === 5 ? promoCode(colorPrefix, uci[4]) : moving;

    frames.push({
      ply: i + 1,
      squares: [...board],
      lastFrom: from,
      lastTo: to,
      san: entry.san,
    });
  }

  return frames;
}

/** Curated classical showcase sequence for interactive previews when live archive is empty. */
export const SHOWCASE_OPERA_MOVES: ReadonlyArray<{ uci: string; san: string; note: string }> = [
  { uci: 'e2e4', san: 'e4', note: 'White seizes central space immediately.' },
  { uci: 'e7e5', san: 'e5', note: 'Black contests the center symmetrically.' },
  { uci: 'g1f3', san: 'Nf3', note: 'Rapid kingside development targeting e5.' },
  { uci: 'd7d6', san: 'd6', note: 'Philidor Defense solidifying the center pawn.' },
  { uci: 'd2d4', san: 'd4', note: 'Immediate central tension across d4/e5.' },
  { uci: 'c8g4', san: 'Bg4', note: 'Pinning the knight against the queen.' },
  { uci: 'd4e5', san: 'dxe5', note: 'Opening the d-file for tactical tempo.' },
  { uci: 'g4f3', san: 'Bxf3', note: 'Trading bishop for knight to preserve the pawn.' },
  { uci: 'd1f3', san: 'Qxf3', note: 'Queen recaptures with direct f7 pressure.' },
  { uci: 'd6e5', san: 'dxe5', note: 'Center stabilizes — rapid piece attack follows.' },
  { uci: 'f1c4', san: 'Bc4', note: 'Battery aimed directly at f7!' },
  { uci: 'g8f6', san: 'Nf6', note: 'Blocking the immediate mate threat.' },
  { uci: 'f3b3', san: 'Qb3', note: 'Double attack on b7 and f7 simultaneously.' },
  { uci: 'd8e7', san: 'Qe7', note: 'Defending f7 while conceding b7.' },
  { uci: 'b1c3', san: 'Nc3', note: 'Development over greed — every piece enters the fray.' },
];
