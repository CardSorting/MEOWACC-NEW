// [LAYER: DOMAIN]
// Pure, zero-dependency FIDE chess rules & interactive pedagogy engine for the
// Nocturne Parlor Interactive Chessboard Lab. Handles legal moves, pins/checks,
// castling, en passant, promotion, checkmate, stalemate, and SAN notation.

import type { PieceSpriteCode } from './replayBoard';

export type SideColor = 'w' | 'b';

export interface CastlingRights {
  readonly wK: boolean;
  readonly wQ: boolean;
  readonly bK: boolean;
  readonly bQ: boolean;
}

export interface InteractiveBoardState {
  readonly squares: ReadonlyArray<PieceSpriteCode | null>;
  readonly turn: SideColor;
  readonly castling: CastlingRights;
  readonly enPassantTarget: number | null;
  readonly lastFrom: number | null;
  readonly lastTo: number | null;
  readonly status: 'playing' | 'check' | 'checkmate' | 'stalemate';
  readonly winner: SideColor | null;
  readonly moveLog: ReadonlyArray<string>;
}

export interface LegalMove {
  readonly from: number;
  readonly to: number;
  readonly isCapture: boolean;
  readonly isEnPassant: boolean;
  readonly isCastle: 'kingside' | 'queenside' | null;
  readonly promotion: 'Q' | null;
}

export interface ChessLessonSpec {
  readonly id: string;
  readonly number: string;
  readonly title: string;
  readonly pieceFocus: PieceSpriteCode;
  readonly difficulty: 'Beginner' | 'Tactical' | 'FIDE Rule';
  readonly whatYouSee: string;
  readonly whatItMeans: string;
  readonly whatToDo: string;
  readonly goalHint: string;
  readonly goalCheck: (state: InteractiveBoardState) => boolean;
  readonly successMessage: string;
  readonly initialState: InteractiveBoardState;
}

export function sqToIndex(algebraic: string): number {
  const col = algebraic.charCodeAt(0) - 97;
  const rank = algebraic.charCodeAt(1) - 48;
  return (8 - rank) * 8 + col;
}

export function indexToSq(index: number): string {
  const row = Math.floor(index / 8);
  const col = index % 8;
  return `${String.fromCharCode(97 + col)}${8 - row}`;
}

function emptyBoard(): Array<PieceSpriteCode | null> {
  return Array.from({ length: 64 }, () => null);
}

function makeBoard(placements: Record<string, PieceSpriteCode>): ReadonlyArray<PieceSpriteCode | null> {
  const board = emptyBoard();
  for (const [sq, piece] of Object.entries(placements)) {
    board[sqToIndex(sq)] = piece;
  }
  return board;
}

function opposite(color: SideColor): SideColor {
  return color === 'w' ? 'b' : 'w';
}

function pieceColor(code: PieceSpriteCode | null): SideColor | null {
  return code ? (code[0] as SideColor) : null;
}

function pieceType(code: PieceSpriteCode | null): string | null {
  return code ? code[1] : null;
}

export function isSquareAttacked(
  squares: ReadonlyArray<PieceSpriteCode | null>,
  target: number,
  byColor: SideColor
): boolean {
  const tRow = Math.floor(target / 8);
  const tCol = target % 8;

  // Pawn attacks
  const pawnFromRow = byColor === 'w' ? tRow + 1 : tRow - 1;
  if (pawnFromRow >= 0 && pawnFromRow <= 7) {
    for (const dc of [-1, 1]) {
      const c = tCol + dc;
      if (c >= 0 && c <= 7 && squares[pawnFromRow * 8 + c] === `${byColor}P`) {
        return true;
      }
    }
  }

  // Knight attacks
  const knightSteps = [
    [-2, -1], [-2, 1], [-1, -2], [-1, 2],
    [1, -2], [1, 2], [2, -1], [2, 1],
  ];
  for (const [dr, dc] of knightSteps) {
    const r = tRow + dr;
    const c = tCol + dc;
    if (r >= 0 && r <= 7 && c >= 0 && c <= 7 && squares[r * 8 + c] === `${byColor}N`) {
      return true;
    }
  }

  // King attacks
  for (let dr = -1; dr <= 1; dr++) {
    for (let dc = -1; dc <= 1; dc++) {
      if (dr === 0 && dc === 0) continue;
      const r = tRow + dr;
      const c = tCol + dc;
      if (r >= 0 && r <= 7 && c >= 0 && c <= 7 && squares[r * 8 + c] === `${byColor}K`) {
        return true;
      }
    }
  }

  // Sliding rook / queen (orthogonal)
  const orthoDirs = [[-1, 0], [1, 0], [0, -1], [0, 1]];
  for (const [dr, dc] of orthoDirs) {
    let r = tRow + dr;
    let c = tCol + dc;
    while (r >= 0 && r <= 7 && c >= 0 && c <= 7) {
      const p = squares[r * 8 + c];
      if (p) {
        if (p === `${byColor}R` || p === `${byColor}Q`) return true;
        break;
      }
      r += dr;
      c += dc;
    }
  }

  // Sliding bishop / queen (diagonal)
  const diagDirs = [[-1, -1], [-1, 1], [1, -1], [1, 1]];
  for (const [dr, dc] of diagDirs) {
    let r = tRow + dr;
    let c = tCol + dc;
    while (r >= 0 && r <= 7 && c >= 0 && c <= 7) {
      const p = squares[r * 8 + c];
      if (p) {
        if (p === `${byColor}B` || p === `${byColor}Q`) return true;
        break;
      }
      r += dr;
      c += dc;
    }
  }

  return false;
}

export function findKingSquare(
  squares: ReadonlyArray<PieceSpriteCode | null>,
  color: SideColor
): number | null {
  const target: PieceSpriteCode = `${color}K`;
  const idx = squares.indexOf(target);
  return idx >= 0 ? idx : null;
}

export function isKingInCheck(
  squares: ReadonlyArray<PieceSpriteCode | null>,
  color: SideColor
): boolean {
  const kingSq = findKingSquare(squares, color);
  if (kingSq === null) return false;
  return isSquareAttacked(squares, kingSq, opposite(color));
}

function applyRawMove(
  squares: ReadonlyArray<PieceSpriteCode | null>,
  move: LegalMove
): Array<PieceSpriteCode | null> {
  const next = [...squares];
  const moving = next[move.from];
  if (!moving) return next;
  const color = moving[0] as SideColor;
  const fromRow = Math.floor(move.from / 8);

  if (move.isEnPassant) {
    const toCol = move.to % 8;
    next[fromRow * 8 + toCol] = null;
  }

  if (move.isCastle === 'kingside') {
    next[fromRow * 8 + 5] = next[fromRow * 8 + 7];
    next[fromRow * 8 + 7] = null;
  } else if (move.isCastle === 'queenside') {
    next[fromRow * 8 + 3] = next[fromRow * 8 + 0];
    next[fromRow * 8 + 0] = null;
  }

  next[move.from] = null;
  next[move.to] = move.promotion ? (`${color}${move.promotion}` as PieceSpriteCode) : moving;
  return next;
}

export function generateLegalMovesFrom(
  state: InteractiveBoardState,
  from: number
): LegalMove[] {
  const piece = state.squares[from];
  if (!piece || pieceColor(piece) !== state.turn) return [];

  const color = state.turn;
  const enemy = opposite(color);
  const type = pieceType(piece);
  const row = Math.floor(from / 8);
  const col = from % 8;
  const pseudo: LegalMove[] = [];

  if (type === 'P') {
    const dir = color === 'w' ? -1 : 1;
    const startRow = color === 'w' ? 6 : 1;
    const promoRow = color === 'w' ? 0 : 7;
    const oneStep = (row + dir) * 8 + col;
    if (row + dir >= 0 && row + dir <= 7 && !state.squares[oneStep]) {
      pseudo.push({
        from,
        to: oneStep,
        isCapture: false,
        isEnPassant: false,
        isCastle: null,
        promotion: row + dir === promoRow ? 'Q' : null,
      });
      const twoStep = (row + 2 * dir) * 8 + col;
      if (row === startRow && !state.squares[twoStep]) {
        pseudo.push({
          from,
          to: twoStep,
          isCapture: false,
          isEnPassant: false,
          isCastle: null,
          promotion: null,
        });
      }
    }
    for (const dc of [-1, 1]) {
      const nc = col + dc;
      const nr = row + dir;
      if (nc < 0 || nc > 7 || nr < 0 || nr > 7) continue;
      const target = nr * 8 + nc;
      const occupant = state.squares[target];
      if (occupant && pieceColor(occupant) === enemy) {
        pseudo.push({
          from,
          to: target,
          isCapture: true,
          isEnPassant: false,
          isCastle: null,
          promotion: nr === promoRow ? 'Q' : null,
        });
      } else if (state.enPassantTarget === target) {
        pseudo.push({
          from,
          to: target,
          isCapture: true,
          isEnPassant: true,
          isCastle: null,
          promotion: null,
        });
      }
    }
  } else if (type === 'N') {
    const steps = [
      [-2, -1], [-2, 1], [-1, -2], [-1, 2],
      [1, -2], [1, 2], [2, -1], [2, 1],
    ];
    for (const [dr, dc] of steps) {
      const nr = row + dr;
      const nc = col + dc;
      if (nr < 0 || nr > 7 || nc < 0 || nc > 7) continue;
      const target = nr * 8 + nc;
      const occ = state.squares[target];
      if (!occ || pieceColor(occ) === enemy) {
        pseudo.push({
          from,
          to: target,
          isCapture: Boolean(occ),
          isEnPassant: false,
          isCastle: null,
          promotion: null,
        });
      }
    }
  } else if (type === 'B' || type === 'R' || type === 'Q') {
    const dirs: Array<[number, number]> = [];
    if (type === 'B' || type === 'Q') dirs.push([-1, -1], [-1, 1], [1, -1], [1, 1]);
    if (type === 'R' || type === 'Q') dirs.push([-1, 0], [1, 0], [0, -1], [0, 1]);
    for (const [dr, dc] of dirs) {
      let nr = row + dr;
      let nc = col + dc;
      while (nr >= 0 && nr <= 7 && nc >= 0 && nc <= 7) {
        const target = nr * 8 + nc;
        const occ = state.squares[target];
        if (!occ) {
          pseudo.push({
            from,
            to: target,
            isCapture: false,
            isEnPassant: false,
            isCastle: null,
            promotion: null,
          });
        } else {
          if (pieceColor(occ) === enemy) {
            pseudo.push({
              from,
              to: target,
              isCapture: true,
              isEnPassant: false,
              isCastle: null,
              promotion: null,
            });
          }
          break;
        }
        nr += dr;
        nc += dc;
      }
    }
  } else if (type === 'K') {
    for (let dr = -1; dr <= 1; dr++) {
      for (let dc = -1; dc <= 1; dc++) {
        if (dr === 0 && dc === 0) continue;
        const nr = row + dr;
        const nc = col + dc;
        if (nr < 0 || nr > 7 || nc < 0 || nc > 7) continue;
        const target = nr * 8 + nc;
        const occ = state.squares[target];
        if (!occ || pieceColor(occ) === enemy) {
          pseudo.push({
            from,
            to: target,
            isCapture: Boolean(occ),
            isEnPassant: false,
            isCastle: null,
            promotion: null,
          });
        }
      }
    }

    // Castling (only when not currently in check, squares empty, and king never crosses check)
    const homeRow = color === 'w' ? 7 : 0;
    if (row === homeRow && col === 4 && !isSquareAttacked(state.squares, from, enemy)) {
      const canK = color === 'w' ? state.castling.wK : state.castling.bK;
      const canQ = color === 'w' ? state.castling.wQ : state.castling.bQ;
      if (
        canK &&
        state.squares[homeRow * 8 + 7] === `${color}R` &&
        !state.squares[homeRow * 8 + 5] &&
        !state.squares[homeRow * 8 + 6] &&
        !isSquareAttacked(state.squares, homeRow * 8 + 5, enemy) &&
        !isSquareAttacked(state.squares, homeRow * 8 + 6, enemy)
      ) {
        pseudo.push({
          from,
          to: homeRow * 8 + 6,
          isCapture: false,
          isEnPassant: false,
          isCastle: 'kingside',
          promotion: null,
        });
      }
      if (
        canQ &&
        state.squares[homeRow * 8 + 0] === `${color}R` &&
        !state.squares[homeRow * 8 + 1] &&
        !state.squares[homeRow * 8 + 2] &&
        !state.squares[homeRow * 8 + 3] &&
        !isSquareAttacked(state.squares, homeRow * 8 + 3, enemy) &&
        !isSquareAttacked(state.squares, homeRow * 8 + 2, enemy)
      ) {
        pseudo.push({
          from,
          to: homeRow * 8 + 2,
          isCapture: false,
          isEnPassant: false,
          isCastle: 'queenside',
          promotion: null,
        });
      }
    }
  }

  return pseudo.filter((mv) => !isKingInCheck(applyRawMove(state.squares, mv), color));
}

export function generateAllLegalMoves(state: InteractiveBoardState): LegalMove[] {
  const all: LegalMove[] = [];
  for (let i = 0; i < 64; i++) {
    const p = state.squares[i];
    if (p && pieceColor(p) === state.turn) {
      all.push(...generateLegalMovesFrom(state, i));
    }
  }
  return all;
}

export function executeInteractiveMove(
  state: InteractiveBoardState,
  move: LegalMove
): InteractiveBoardState {
  const moving = state.squares[move.from];
  if (!moving) return state;

  const color = state.turn;
  const nextTurn = opposite(color);
  const nextSquares = applyRawMove(state.squares, move);

  // Update castling rights
  const castling: CastlingRights = {
    wK: state.castling.wK && move.from !== 60 && move.from !== 63 && move.to !== 63,
    wQ: state.castling.wQ && move.from !== 60 && move.from !== 56 && move.to !== 56,
    bK: state.castling.bK && move.from !== 4 && move.from !== 7 && move.to !== 7,
    bQ: state.castling.bQ && move.from !== 4 && move.from !== 0 && move.to !== 0,
  };

  // En passant target square if a pawn pushed 2 ranks
  const fromRow = Math.floor(move.from / 8);
  const toRow = Math.floor(move.to / 8);
  const enPassantTarget =
    moving[1] === 'P' && Math.abs(toRow - fromRow) === 2
      ? ((fromRow + toRow) / 2) * 8 + (move.from % 8)
      : null;

  const probeState: InteractiveBoardState = {
    squares: nextSquares,
    turn: nextTurn,
    castling,
    enPassantTarget,
    lastFrom: move.from,
    lastTo: move.to,
    status: 'playing',
    winner: null,
    moveLog: state.moveLog,
  };

  const oppInCheck = isKingInCheck(nextSquares, nextTurn);
  const oppMoves = generateAllLegalMoves(probeState);
  let status: InteractiveBoardState['status'] = 'playing';
  let winner: SideColor | null = null;

  if (oppMoves.length === 0) {
    if (oppInCheck) {
      status = 'checkmate';
      winner = color;
    } else {
      status = 'stalemate';
    }
  } else if (oppInCheck) {
    status = 'check';
  }

  // Build concise SAN notation
  const pKind = moving[1];
  let san: string;
  if (move.isCastle === 'kingside') {
    san = 'O-O';
  } else if (move.isCastle === 'queenside') {
    san = 'O-O-O';
  } else {
    const dest = indexToSq(move.to);
    if (pKind === 'P') {
      const file = indexToSq(move.from)[0];
      san = `${move.isCapture ? `${file}x` : ''}${dest}${move.promotion ? `=${move.promotion}` : ''}`;
    } else {
      san = `${pKind}${move.isCapture ? 'x' : ''}${dest}`;
    }
  }
  if (status === 'checkmate') san += '#';
  else if (status === 'check') san += '+';

  return {
    ...probeState,
    status,
    winner,
    moveLog: [...state.moveLog, san],
  };
}

const NO_CASTLE: CastlingRights = { wK: false, wQ: false, bK: false, bQ: false };

export const CHESS_PEDAGOGY_LESSONS: readonly ChessLessonSpec[] = [
  {
    id: 'knight-fork',
    number: '01',
    title: 'The Knight Fork (L-Leap)',
    pieceFocus: 'wN',
    difficulty: 'Beginner',
    whatYouSee: 'A White Knight on d5 facing Black’s King on e8 and Rook on a8 — blocked pawns stand in between.',
    whatItMeans: 'Knights are the only chess piece that jumps cleanly over obstacles in a 2+1 "L" shape. Attacking two pieces at once is called a Fork.',
    whatToDo: 'Click the White Knight on d5, inspect its highlighted legal dots, and leap to c7 to check the King and fork the Rook!',
    goalHint: 'Move the Knight from d5 → c7 (Nc7+).',
    goalCheck: (s) => s.lastTo === sqToIndex('c7') && s.squares[sqToIndex('c7')] === 'wN',
    successMessage: 'Fork landed! Nc7+ forces Black’s King to flee while your Knight wins the Rook on a8 — Haku’s favorite tactical strike.',
    initialState: {
      squares: makeBoard({ e8: 'bK', a8: 'bR', d7: 'bP', e7: 'bP', d5: 'wN', e1: 'wK' }),
      turn: 'w',
      castling: NO_CASTLE,
      enPassantTarget: null,
      lastFrom: null,
      lastTo: null,
      status: 'playing',
      winner: null,
      moveLog: [],
    },
  },
  {
    id: 'castling',
    number: '02',
    title: 'Castling the Fortress',
    pieceFocus: 'wK',
    difficulty: 'FIDE Rule',
    whatYouSee: 'White’s King on e1 and Rook on h1 with clear squares (f1, g1) between them.',
    whatItMeans: 'Once per game, if neither piece has moved and the King does not cross check, the King slides 2 squares toward the Rook and the Rook vaults beside it.',
    whatToDo: 'Click the White King on e1 and click g1 to execute Kingside Castling (O-O).',
    goalHint: 'Click King e1 → g1 (O-O).',
    goalCheck: (s) => s.squares[sqToIndex('g1')] === 'wK' && s.squares[sqToIndex('f1')] === 'wR',
    successMessage: 'O-O complete! In a single tempo, your King tucks safely behind pawns and your Rook enters the center files.',
    initialState: {
      squares: makeBoard({ e8: 'bK', d7: 'bP', e7: 'bP', e1: 'wK', h1: 'wR', f2: 'wP', g2: 'wP', h2: 'wP' }),
      turn: 'w',
      castling: { wK: true, wQ: false, bK: false, bQ: false },
      enPassantTarget: null,
      lastFrom: null,
      lastTo: null,
      status: 'playing',
      winner: null,
      moveLog: [],
    },
  },
  {
    id: 'en-passant',
    number: '03',
    title: 'En Passant (FIDE Art. 9.2.2)',
    pieceFocus: 'wP',
    difficulty: 'FIDE Rule',
    whatYouSee: 'Black’s pawn just sprinted two squares from d7 to d5, landing directly beside White’s pawn on e5.',
    whatItMeans: 'A pawn cannot dodge a capture by jumping two squares. On the very next ply, White may capture "in passing" onto the empty d6 square.',
    whatToDo: 'Click White’s pawn on e5 and capture diagonally onto the empty d6 square (exd6).',
    goalHint: 'Click Pawn e5 → d6 (exd6).',
    goalCheck: (s) => s.squares[sqToIndex('d6')] === 'wP' && s.squares[sqToIndex('d5')] === null,
    successMessage: 'exd6! En passant captured. Both MEOW/ACC’s Rust server and macOS Swift board verify exact FIDE Art. 9.2.2 en passant legality.',
    initialState: {
      squares: makeBoard({ e8: 'bK', d5: 'bP', e5: 'wP', e1: 'wK' }),
      turn: 'w',
      castling: NO_CASTLE,
      enPassantTarget: sqToIndex('d6'),
      lastFrom: sqToIndex('d7'),
      lastTo: sqToIndex('d5'),
      status: 'playing',
      winner: null,
      moveLog: ['...d5'],
    },
  },
  {
    id: 'promotion',
    number: '04',
    title: 'Pawn Ascension (Promotion)',
    pieceFocus: 'wQ',
    difficulty: 'Beginner',
    whatYouSee: 'A brave White pawn stands on e7, one step from the 8th rank.',
    whatItMeans: 'Any pawn that reaches the far edge of the board promotes immediately into a Queen, Rook, Bishop, or Knight — the ultimate comeback mechanic.',
    whatToDo: 'Click White’s pawn on e7 and advance to e8 to ascend into Kuroha’s Queen (e8=Q+).',
    goalHint: 'Click Pawn e7 → e8 (e8=Q).',
    goalCheck: (s) => s.squares[sqToIndex('e8')] === 'wQ',
    successMessage: 'e8=Q+! Your pawn ascended into a Queen with immediate check. Never underestimate an endgame passed pawn.',
    initialState: {
      squares: makeBoard({ h8: 'bK', g7: 'bP', e7: 'wP', e6: 'wK' }),
      turn: 'w',
      castling: NO_CASTLE,
      enPassantTarget: null,
      lastFrom: null,
      lastTo: null,
      status: 'playing',
      winner: null,
      moveLog: [],
    },
  },
  {
    id: 'back-rank-mate',
    number: '05',
    title: 'Checkmate in 1 (Back-Rank)',
    pieceFocus: 'wR',
    difficulty: 'Tactical',
    whatYouSee: 'Black’s King on g8 is trapped behind its own f7, g7, h7 pawns with no escape squares.',
    whatItMeans: 'Checkmate ends the game immediately (1–0): the enemy King is in check and has zero legal evasions, blocks, or captures.',
    whatToDo: 'Click White’s Rook on d1 and sweep all the way up the open d-file to d8 (Rd8#).',
    goalHint: 'Click Rook d1 → d8 (Rd8#).',
    goalCheck: (s) => s.status === 'checkmate' && s.winner === 'w',
    successMessage: 'Rd8# — Checkmate (1–0)! In live Nocturne matches, the server immediately seals the board, settles Glicko-2 deltas, and archives the PGN.',
    initialState: {
      squares: makeBoard({ g8: 'bK', f7: 'bP', g7: 'bP', h7: 'bP', d1: 'wR', g1: 'wK', f2: 'wP', g2: 'wP', h2: 'wP' }),
      turn: 'w',
      castling: NO_CASTLE,
      enPassantTarget: null,
      lastFrom: null,
      lastTo: null,
      status: 'playing',
      winner: null,
      moveLog: [],
    },
  },
  {
    id: 'queen-mate',
    number: '06',
    title: 'Queen’s Kiss Checkmate',
    pieceFocus: 'wQ',
    difficulty: 'Tactical',
    whatYouSee: 'White’s Queen on h5 and Bishop on c4 form a lethal battery targeting f7, protected against capture.',
    whatItMeans: 'Coordinating two pieces (a "battery") lets the Queen strike right beside the enemy King while the Bishop guards her from being captured.',
    whatToDo: 'Click White’s Queen on h5 and capture the pawn on f7 to deliver Scholar’s Checkmate (Qxf7#).',
    goalHint: 'Click Queen h5 → f7 (Qxf7#).',
    goalCheck: (s) => s.status === 'checkmate' && s.winner === 'w',
    successMessage: 'Qxf7# — Checkmate! The Bishop on c4 shields the Queen so the Black King cannot capture back. Classic Nocturne Parlor finish.',
    initialState: {
      squares: makeBoard({
        e8: 'bK', d8: 'bQ', c8: 'bB', f8: 'bB', a8: 'bR', h8: 'bR', b8: 'bN', g8: 'bN',
        a7: 'bP', b7: 'bP', c7: 'bP', d7: 'bP', f7: 'bP', g7: 'bP', h7: 'bP', e5: 'bP',
        h5: 'wQ', c4: 'wB', e4: 'wP', e1: 'wK', a1: 'wR', h1: 'wR',
      }),
      turn: 'w',
      castling: NO_CASTLE,
      enPassantTarget: null,
      lastFrom: null,
      lastTo: null,
      status: 'playing',
      winner: null,
      moveLog: [],
    },
  },
];
