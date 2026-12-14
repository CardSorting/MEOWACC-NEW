// [LAYER: DOMAIN]
//! Pure, zero-dependency, FIDE-compliant 8x8 Chess Rules Engine for server-authoritative move
//! validation, SAN/UCI formatting, FEN parsing/serialization, repetition/50-move/75-move draws,
//! and FIDE insufficient-mating-material adjudication. Zero I/O.

use std::collections::HashMap;

use crate::domain::chess::types::{
    ChessColor, ChessOutcome, ChessTermination, DEFAULT_INITIAL_FEN,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PieceKind {
    Pawn,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
}

impl PieceKind {
    pub fn san_letter(self) -> &'static str {
        match self {
            Self::Pawn => "",
            Self::Knight => "N",
            Self::Bishop => "B",
            Self::Rook => "R",
            Self::Queen => "Q",
            Self::King => "K",
        }
    }

    pub fn uci_promo_char(self) -> Option<char> {
        match self {
            Self::Queen => Some('q'),
            Self::Rook => Some('r'),
            Self::Bishop => Some('b'),
            Self::Knight => Some('n'),
            Self::Pawn | Self::King => None,
        }
    }

    pub fn from_uci_promo(c: char) -> Option<Self> {
        match c.to_ascii_lowercase() {
            'q' => Some(Self::Queen),
            'r' => Some(Self::Rook),
            'b' => Some(Self::Bishop),
            'n' => Some(Self::Knight),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Piece {
    pub color: ChessColor,
    pub kind: PieceKind,
}

impl Piece {
    pub fn to_fen_char(self) -> char {
        let base = match self.kind {
            PieceKind::Pawn => 'p',
            PieceKind::Knight => 'n',
            PieceKind::Bishop => 'b',
            PieceKind::Rook => 'r',
            PieceKind::Queen => 'q',
            PieceKind::King => 'k',
        };
        match self.color {
            ChessColor::White => base.to_ascii_uppercase(),
            ChessColor::Black => base,
        }
    }

    pub fn from_fen_char(c: char) -> Option<Self> {
        let color = if c.is_ascii_uppercase() {
            ChessColor::White
        } else {
            ChessColor::Black
        };
        let kind = match c.to_ascii_lowercase() {
            'p' => PieceKind::Pawn,
            'n' => PieceKind::Knight,
            'b' => PieceKind::Bishop,
            'r' => PieceKind::Rook,
            'q' => PieceKind::Queen,
            'k' => PieceKind::King,
            _ => return None,
        };
        Some(Self { color, kind })
    }
}

/// Square indexed `0..64` where row `0` = rank 8 (top), row `7` = rank 1 (bottom), col `0` = file `a`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Square {
    pub row: u8,
    pub col: u8,
}

impl Square {
    pub fn new(row: u8, col: u8) -> Option<Self> {
        if row < 8 && col < 8 {
            Some(Self { row, col })
        } else {
            None
        }
    }

    pub fn from_index(idx: usize) -> Self {
        Self {
            row: (idx / 8) as u8,
            col: (idx % 8) as u8,
        }
    }

    pub fn index(self) -> usize {
        (self.row as usize) * 8 + (self.col as usize)
    }

    pub fn file_char(self) -> char {
        (b'a' + self.col) as char
    }

    pub fn rank_char(self) -> char {
        (b'8' - self.row) as char
    }

    pub fn algebraic(self) -> String {
        let mut s = String::with_capacity(2);
        s.push(self.file_char());
        s.push(self.rank_char());
        s
    }

    pub fn parse_algebraic(s: &str) -> Option<Self> {
        let bytes = s.as_bytes();
        if bytes.len() != 2 {
            return None;
        }
        let f = bytes[0].to_ascii_lowercase();
        let r = bytes[1];
        if !(b'a'..=b'h').contains(&f) || !(b'1'..=b'8').contains(&r) {
            return None;
        }
        Some(Self {
            row: b'8' - r,
            col: f - b'a',
        })
    }

    pub fn is_dark(self) -> bool {
        (self.row + self.col) % 2 == 1
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CastlingRights {
    pub white_kingside: bool,
    pub white_queenside: bool,
    pub black_kingside: bool,
    pub black_queenside: bool,
}

impl CastlingRights {
    pub fn all() -> Self {
        Self {
            white_kingside: true,
            white_queenside: true,
            black_kingside: true,
            black_queenside: true,
        }
    }

    pub fn to_fen(self) -> String {
        let mut s = String::new();
        if self.white_kingside {
            s.push('K');
        }
        if self.white_queenside {
            s.push('Q');
        }
        if self.black_kingside {
            s.push('k');
        }
        if self.black_queenside {
            s.push('q');
        }
        if s.is_empty() {
            "-".to_string()
        } else {
            s
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegalMove {
    pub from: Square,
    pub to: Square,
    pub promotion: Option<PieceKind>,
    pub is_en_passant: bool,
    pub is_castle_kingside: bool,
    pub is_castle_queenside: bool,
    pub is_capture: bool,
}

impl LegalMove {
    pub fn to_uci(self) -> String {
        let mut s = String::with_capacity(5);
        s.push_str(&self.from.algebraic());
        s.push_str(&self.to.algebraic());
        if let Some(promo) = self.promotion.and_then(PieceKind::uci_promo_char) {
            s.push(promo);
        }
        s
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PositionStatus {
    Playing,
    Check(ChessColor),
    Finished {
        outcome: ChessOutcome,
        termination: ChessTermination,
    },
}

#[derive(Debug, Clone)]
pub struct ChessPosition {
    pub board: [Option<Piece>; 64],
    pub turn: ChessColor,
    pub castling: CastlingRights,
    pub en_passant: Option<Square>,
    pub halfmove_clock: u32,
    pub fullmove_number: u32,
    position_counts: HashMap<String, u32>,
}

impl Default for ChessPosition {
    fn default() -> Self {
        Self::from_fen(DEFAULT_INITIAL_FEN).expect("default initial FEN is valid")
    }
}

impl ChessPosition {
    pub fn from_fen(fen: &str) -> Result<Self, String> {
        let parts: Vec<&str> = fen.split_whitespace().collect();
        if parts.len() < 4 || parts.len() > 6 {
            return Err("invalid FEN field count".to_string());
        }
        let ranks: Vec<&str> = parts[0].split('/').collect();
        if ranks.len() != 8 {
            return Err("FEN must contain 8 ranks".to_string());
        }
        let mut board = [None; 64];
        let mut white_kings = 0u8;
        let mut black_kings = 0u8;

        for (r, rank_str) in ranks.iter().enumerate() {
            let mut c = 0usize;
            for ch in rank_str.chars() {
                if let Some(digit) = ch.to_digit(10) {
                    if !(1..=8).contains(&digit) {
                        return Err("invalid FEN empty run".to_string());
                    }
                    c += digit as usize;
                } else {
                    let piece = Piece::from_fen_char(ch)
                        .ok_or_else(|| format!("invalid FEN piece '{ch}'"))?;
                    if c >= 8 {
                        return Err("FEN rank exceeds 8 files".to_string());
                    }
                    if piece.kind == PieceKind::King {
                        if piece.color == ChessColor::White {
                            white_kings += 1;
                        } else {
                            black_kings += 1;
                        }
                    }
                    board[r * 8 + c] = Some(piece);
                    c += 1;
                }
            }
            if c != 8 {
                return Err("FEN rank does not sum to 8 files".to_string());
            }
        }
        if white_kings != 1 || black_kings != 1 {
            return Err("FEN must contain exactly one king per side".to_string());
        }

        let turn = match parts[1] {
            "w" => ChessColor::White,
            "b" => ChessColor::Black,
            _ => return Err("invalid FEN side to move".to_string()),
        };

        let mut castling = CastlingRights::default();
        if parts[2] != "-" {
            for ch in parts[2].chars() {
                match ch {
                    'K' => castling.white_kingside = true,
                    'Q' => castling.white_queenside = true,
                    'k' => castling.black_kingside = true,
                    'q' => castling.black_queenside = true,
                    _ => return Err("invalid FEN castling flag".to_string()),
                }
            }
        }

        let en_passant = if parts[3] == "-" {
            None
        } else {
            let sq = Square::parse_algebraic(parts[3])
                .ok_or_else(|| "invalid FEN en passant square".to_string())?;
            if sq.row != 2 && sq.row != 5 {
                return Err("en passant target must be on rank 3 or 6".to_string());
            }
            Some(sq)
        };

        let halfmove_clock = parts
            .get(4)
            .map(|s| s.parse::<u32>())
            .transpose()
            .map_err(|_| "invalid FEN halfmove clock".to_string())?
            .unwrap_or(0);
        let fullmove_number = parts
            .get(5)
            .map(|s| s.parse::<u32>())
            .transpose()
            .map_err(|_| "invalid FEN fullmove number".to_string())?
            .unwrap_or(1)
            .max(1);

        let mut pos = Self {
            board,
            turn,
            castling,
            en_passant,
            halfmove_clock,
            fullmove_number,
            position_counts: HashMap::new(),
        };
        let sig = pos.position_signature();
        pos.position_counts.insert(sig, 1);
        Ok(pos)
    }

    pub fn replay_uci(initial_fen: &str, uci_moves: &[String]) -> Result<Self, String> {
        let mut pos = Self::from_fen(initial_fen)?;
        for uci in uci_moves {
            pos.apply_uci(uci)?;
        }
        Ok(pos)
    }

    pub fn to_fen(&self) -> String {
        let mut fen = String::with_capacity(72);
        for r in 0..8 {
            if r > 0 {
                fen.push('/');
            }
            let mut empty = 0u8;
            for c in 0..8 {
                if let Some(p) = self.board[r * 8 + c] {
                    if empty > 0 {
                        fen.push((b'0' + empty) as char);
                        empty = 0;
                    }
                    fen.push(p.to_fen_char());
                } else {
                    empty += 1;
                }
            }
            if empty > 0 {
                fen.push((b'0' + empty) as char);
            }
        }
        let side = match self.turn {
            ChessColor::White => "w",
            ChessColor::Black => "b",
        };
        let ep = self
            .en_passant
            .map(Square::algebraic)
            .unwrap_or_else(|| "-".to_string());
        format!(
            "{fen} {side} {} {ep} {} {}",
            self.castling.to_fen(),
            self.halfmove_clock,
            self.fullmove_number
        )
    }

    /// FIDE Article 9.2.2: en passant target only distinguishes a position if a legal en passant
    /// capture is actually available to the side to move (adjacent friendly pawn not pinned).
    fn has_legal_en_passant(&self) -> bool {
        let Some(ep) = self.en_passant else {
            return false;
        };
        let side = self.turn;
        let pawn_row: i8 = match side {
            ChessColor::White => ep.row as i8 + 1,
            ChessColor::Black => ep.row as i8 - 1,
        };
        if !(0..8).contains(&pawn_row) {
            return false;
        }
        for dc in [-1i8, 1] {
            let pc = ep.col as i8 + dc;
            if !(0..8).contains(&pc) {
                continue;
            }
            let from = Square {
                row: pawn_row as u8,
                col: pc as u8,
            };
            if self.board[from.index()]
                != Some(Piece {
                    color: side,
                    kind: PieceKind::Pawn,
                })
            {
                continue;
            }
            let mv = LegalMove {
                from,
                to: ep,
                promotion: None,
                is_en_passant: true,
                is_castle_kingside: false,
                is_castle_queenside: false,
                is_capture: true,
            };
            let mut next = self.clone();
            next.apply_move_unchecked(mv);
            if !next.is_in_check(side) {
                return true;
            }
        }
        false
    }

    fn position_signature(&self) -> String {
        let mut sig = String::with_capacity(72);
        for cell in self.board {
            sig.push(cell.map_or('.', Piece::to_fen_char));
        }
        sig.push(match self.turn {
            ChessColor::White => 'w',
            ChessColor::Black => 'b',
        });
        sig.push_str(&self.castling.to_fen());
        if self.has_legal_en_passant() {
            if let Some(ep) = self.en_passant {
                sig.push_str(&ep.algebraic());
            }
        }
        sig
    }

    pub fn repetition_count(&self) -> u32 {
        *self
            .position_counts
            .get(&self.position_signature())
            .unwrap_or(&1)
    }

    pub fn can_claim_draw(&self) -> bool {
        self.halfmove_clock >= 100 || self.repetition_count() >= 3
    }

    pub fn king_square(&self, color: ChessColor) -> Option<Square> {
        self.board.iter().enumerate().find_map(|(i, p)| {
            if let Some(piece) = p {
                if piece.color == color && piece.kind == PieceKind::King {
                    return Some(Square::from_index(i));
                }
            }
            None
        })
    }

    pub fn is_in_check(&self, color: ChessColor) -> bool {
        self.king_square(color)
            .is_some_and(|sq| self.is_square_attacked(sq, color.opposite()))
    }

    pub fn is_square_attacked(&self, target: Square, by: ChessColor) -> bool {
        let tr = target.row as i8;
        let tc = target.col as i8;

        // 1. Pawns
        let pawn_row = match by {
            ChessColor::White => tr + 1,
            ChessColor::Black => tr - 1,
        };
        if (0..8).contains(&pawn_row) {
            for dc in [-1i8, 1] {
                let pc = tc + dc;
                if (0..8).contains(&pc) {
                    if let Some(p) = self.board[(pawn_row as usize) * 8 + (pc as usize)] {
                        if p.color == by && p.kind == PieceKind::Pawn {
                            return true;
                        }
                    }
                }
            }
        }

        // 2. Knights
        for (dr, dc) in [
            (-2, -1),
            (-2, 1),
            (-1, -2),
            (-1, 2),
            (1, -2),
            (1, 2),
            (2, -1),
            (2, 1),
        ] {
            let nr = tr + dr;
            let nc = tc + dc;
            if (0..8).contains(&nr) && (0..8).contains(&nc) {
                if let Some(p) = self.board[(nr as usize) * 8 + (nc as usize)] {
                    if p.color == by && p.kind == PieceKind::Knight {
                        return true;
                    }
                }
            }
        }

        // 3. King
        for dr in -1..=1 {
            for dc in -1..=1 {
                if dr == 0 && dc == 0 {
                    continue;
                }
                let nr = tr + dr;
                let nc = tc + dc;
                if (0..8).contains(&nr) && (0..8).contains(&nc) {
                    if let Some(p) = self.board[(nr as usize) * 8 + (nc as usize)] {
                        if p.color == by && p.kind == PieceKind::King {
                            return true;
                        }
                    }
                }
            }
        }

        // 4. Orthogonal sliders (Rook / Queen)
        for (dr, dc) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            let mut nr = tr + dr;
            let mut nc = tc + dc;
            while (0..8).contains(&nr) && (0..8).contains(&nc) {
                if let Some(p) = self.board[(nr as usize) * 8 + (nc as usize)] {
                    if p.color == by && matches!(p.kind, PieceKind::Rook | PieceKind::Queen) {
                        return true;
                    }
                    break;
                }
                nr += dr;
                nc += dc;
            }
        }

        // 5. Diagonal sliders (Bishop / Queen)
        for (dr, dc) in [(-1, -1), (-1, 1), (1, -1), (1, 1)] {
            let mut nr = tr + dr;
            let mut nc = tc + dc;
            while (0..8).contains(&nr) && (0..8).contains(&nc) {
                if let Some(p) = self.board[(nr as usize) * 8 + (nc as usize)] {
                    if p.color == by && matches!(p.kind, PieceKind::Bishop | PieceKind::Queen) {
                        return true;
                    }
                    break;
                }
                nr += dr;
                nc += dc;
            }
        }

        false
    }

    pub fn legal_moves(&self) -> Vec<LegalMove> {
        let mut out = Vec::with_capacity(40);
        let side = self.turn;
        let opp = side.opposite();

        for idx in 0..64 {
            let Some(piece) = self.board[idx] else {
                continue;
            };
            if piece.color != side {
                continue;
            }
            let from = Square::from_index(idx);
            let mut candidates = Vec::new();
            self.generate_pseudo_legal(from, piece, opp, &mut candidates);
            for mv in candidates {
                let mut next = self.clone();
                next.apply_move_unchecked(mv);
                if !next.is_in_check(side) {
                    out.push(mv);
                }
            }
        }
        out
    }

    fn generate_pseudo_legal(
        &self,
        from: Square,
        piece: Piece,
        opp: ChessColor,
        out: &mut Vec<LegalMove>,
    ) {
        let r = from.row as i8;
        let c = from.col as i8;

        match piece.kind {
            PieceKind::Pawn => {
                let dir: i8 = if piece.color == ChessColor::White {
                    -1
                } else {
                    1
                };
                let start_row: u8 = if piece.color == ChessColor::White {
                    6
                } else {
                    1
                };
                let promo_row: u8 = if piece.color == ChessColor::White {
                    0
                } else {
                    7
                };

                let push1 = r + dir;
                if (0..8).contains(&push1) {
                    let to = Square {
                        row: push1 as u8,
                        col: from.col,
                    };
                    if self.board[to.index()].is_none() {
                        self.push_pawn_move(from, to, promo_row, false, false, out);
                        if from.row == start_row {
                            let push2 = r + dir * 2;
                            let to2 = Square {
                                row: push2 as u8,
                                col: from.col,
                            };
                            if self.board[to2.index()].is_none() {
                                out.push(LegalMove {
                                    from,
                                    to: to2,
                                    promotion: None,
                                    is_en_passant: false,
                                    is_castle_kingside: false,
                                    is_castle_queenside: false,
                                    is_capture: false,
                                });
                            }
                        }
                    }
                    for dc in [-1i8, 1] {
                        let nc = c + dc;
                        if !(0..8).contains(&nc) {
                            continue;
                        }
                        let cap_to = Square {
                            row: push1 as u8,
                            col: nc as u8,
                        };
                        if let Some(target) = self.board[cap_to.index()] {
                            if target.color == opp {
                                self.push_pawn_move(from, cap_to, promo_row, true, false, out);
                            }
                        } else if self.en_passant == Some(cap_to) {
                            out.push(LegalMove {
                                from,
                                to: cap_to,
                                promotion: None,
                                is_en_passant: true,
                                is_castle_kingside: false,
                                is_castle_queenside: false,
                                is_capture: true,
                            });
                        }
                    }
                }
            }
            PieceKind::Knight => {
                for (dr, dc) in [
                    (-2, -1),
                    (-2, 1),
                    (-1, -2),
                    (-1, 2),
                    (1, -2),
                    (1, 2),
                    (2, -1),
                    (2, 1),
                ] {
                    if let (Some(nr), Some(nc)) =
                        (u8::try_from(r + dr).ok(), u8::try_from(c + dc).ok())
                    {
                        if let Some(to) = Square::new(nr, nc) {
                            match self.board[to.index()] {
                                None => out.push(LegalMove {
                                    from,
                                    to,
                                    promotion: None,
                                    is_en_passant: false,
                                    is_castle_kingside: false,
                                    is_castle_queenside: false,
                                    is_capture: false,
                                }),
                                Some(t) if t.color == opp => out.push(LegalMove {
                                    from,
                                    to,
                                    promotion: None,
                                    is_en_passant: false,
                                    is_castle_kingside: false,
                                    is_castle_queenside: false,
                                    is_capture: true,
                                }),
                                _ => {}
                            }
                        }
                    }
                }
            }
            PieceKind::Bishop => {
                self.push_slides(from, opp, &[(-1, -1), (-1, 1), (1, -1), (1, 1)], out);
            }
            PieceKind::Rook => {
                self.push_slides(from, opp, &[(-1, 0), (1, 0), (0, -1), (0, 1)], out);
            }
            PieceKind::Queen => {
                self.push_slides(
                    from,
                    opp,
                    &[
                        (-1, -1),
                        (-1, 1),
                        (1, -1),
                        (1, 1),
                        (-1, 0),
                        (1, 0),
                        (0, -1),
                        (0, 1),
                    ],
                    out,
                );
            }
            PieceKind::King => {
                for dr in -1..=1 {
                    for dc in -1..=1 {
                        if dr == 0 && dc == 0 {
                            continue;
                        }
                        if let (Some(nr), Some(nc)) =
                            (u8::try_from(r + dr).ok(), u8::try_from(c + dc).ok())
                        {
                            if let Some(to) = Square::new(nr, nc) {
                                match self.board[to.index()] {
                                    None => out.push(LegalMove {
                                        from,
                                        to,
                                        promotion: None,
                                        is_en_passant: false,
                                        is_castle_kingside: false,
                                        is_castle_queenside: false,
                                        is_capture: false,
                                    }),
                                    Some(t) if t.color == opp => out.push(LegalMove {
                                        from,
                                        to,
                                        promotion: None,
                                        is_en_passant: false,
                                        is_castle_kingside: false,
                                        is_castle_queenside: false,
                                        is_capture: true,
                                    }),
                                    _ => {}
                                }
                            }
                        }
                    }
                }

                // Castling (requires king on home square, not in check, clear path, unattacked transit squares, rook present)
                let home_row = if piece.color == ChessColor::White {
                    7
                } else {
                    0
                };
                if from.row == home_row && from.col == 4 && !self.is_square_attacked(from, opp) {
                    let ks = if piece.color == ChessColor::White {
                        self.castling.white_kingside
                    } else {
                        self.castling.black_kingside
                    };
                    if ks {
                        let f_sq = Square {
                            row: home_row,
                            col: 5,
                        };
                        let g_sq = Square {
                            row: home_row,
                            col: 6,
                        };
                        let h_sq = Square {
                            row: home_row,
                            col: 7,
                        };
                        let rook_ok = matches!(
                            self.board[h_sq.index()],
                            Some(Piece { color, kind: PieceKind::Rook }) if color == piece.color
                        );
                        if rook_ok
                            && self.board[f_sq.index()].is_none()
                            && self.board[g_sq.index()].is_none()
                            && !self.is_square_attacked(f_sq, opp)
                            && !self.is_square_attacked(g_sq, opp)
                        {
                            out.push(LegalMove {
                                from,
                                to: g_sq,
                                promotion: None,
                                is_en_passant: false,
                                is_castle_kingside: true,
                                is_castle_queenside: false,
                                is_capture: false,
                            });
                        }
                    }

                    let qs = if piece.color == ChessColor::White {
                        self.castling.white_queenside
                    } else {
                        self.castling.black_queenside
                    };
                    if qs {
                        let b_sq = Square {
                            row: home_row,
                            col: 1,
                        };
                        let c_sq = Square {
                            row: home_row,
                            col: 2,
                        };
                        let d_sq = Square {
                            row: home_row,
                            col: 3,
                        };
                        let a_sq = Square {
                            row: home_row,
                            col: 0,
                        };
                        let rook_ok = matches!(
                            self.board[a_sq.index()],
                            Some(Piece { color, kind: PieceKind::Rook }) if color == piece.color
                        );
                        if rook_ok
                            && self.board[b_sq.index()].is_none()
                            && self.board[c_sq.index()].is_none()
                            && self.board[d_sq.index()].is_none()
                            && !self.is_square_attacked(d_sq, opp)
                            && !self.is_square_attacked(c_sq, opp)
                        {
                            out.push(LegalMove {
                                from,
                                to: c_sq,
                                promotion: None,
                                is_en_passant: false,
                                is_castle_kingside: false,
                                is_castle_queenside: true,
                                is_capture: false,
                            });
                        }
                    }
                }
            }
        }
    }

    fn push_pawn_move(
        &self,
        from: Square,
        to: Square,
        promo_row: u8,
        is_capture: bool,
        is_en_passant: bool,
        out: &mut Vec<LegalMove>,
    ) {
        if to.row == promo_row {
            for kind in [
                PieceKind::Queen,
                PieceKind::Rook,
                PieceKind::Bishop,
                PieceKind::Knight,
            ] {
                out.push(LegalMove {
                    from,
                    to,
                    promotion: Some(kind),
                    is_en_passant,
                    is_castle_kingside: false,
                    is_castle_queenside: false,
                    is_capture,
                });
            }
        } else {
            out.push(LegalMove {
                from,
                to,
                promotion: None,
                is_en_passant,
                is_castle_kingside: false,
                is_castle_queenside: false,
                is_capture,
            });
        }
    }

    fn push_slides(
        &self,
        from: Square,
        opp: ChessColor,
        dirs: &[(i8, i8)],
        out: &mut Vec<LegalMove>,
    ) {
        for &(dr, dc) in dirs {
            let mut nr = from.row as i8 + dr;
            let mut nc = from.col as i8 + dc;
            while (0..8).contains(&nr) && (0..8).contains(&nc) {
                let to = Square {
                    row: nr as u8,
                    col: nc as u8,
                };
                match self.board[to.index()] {
                    None => out.push(LegalMove {
                        from,
                        to,
                        promotion: None,
                        is_en_passant: false,
                        is_castle_kingside: false,
                        is_castle_queenside: false,
                        is_capture: false,
                    }),
                    Some(t) => {
                        if t.color == opp {
                            out.push(LegalMove {
                                from,
                                to,
                                promotion: None,
                                is_en_passant: false,
                                is_castle_kingside: false,
                                is_castle_queenside: false,
                                is_capture: true,
                            });
                        }
                        break;
                    }
                }
                nr += dr;
                nc += dc;
            }
        }
    }

    fn apply_move_unchecked(&mut self, mv: LegalMove) {
        let Some(piece) = self.board[mv.from.index()] else {
            return;
        };
        let mut next_ep = None;

        self.board[mv.from.index()] = None;
        if mv.is_en_passant {
            let cap_sq = Square {
                row: mv.from.row,
                col: mv.to.col,
            };
            self.board[cap_sq.index()] = None;
        }

        let placed = Piece {
            color: piece.color,
            kind: mv.promotion.unwrap_or(piece.kind),
        };
        self.board[mv.to.index()] = Some(placed);

        if mv.is_castle_kingside {
            let rook_from = Square {
                row: mv.from.row,
                col: 7,
            };
            let rook_to = Square {
                row: mv.from.row,
                col: 5,
            };
            self.board[rook_to.index()] = self.board[rook_from.index()].take();
        } else if mv.is_castle_queenside {
            let rook_from = Square {
                row: mv.from.row,
                col: 0,
            };
            let rook_to = Square {
                row: mv.from.row,
                col: 3,
            };
            self.board[rook_to.index()] = self.board[rook_from.index()].take();
        }

        if piece.kind == PieceKind::Pawn && (mv.from.row as i8 - mv.to.row as i8).abs() == 2 {
            next_ep = Some(Square {
                row: (mv.from.row + mv.to.row) / 2,
                col: mv.from.col,
            });
        }

        // Update castling rights when kings or corner rooks move or are captured.
        if piece.kind == PieceKind::King {
            match piece.color {
                ChessColor::White => {
                    self.castling.white_kingside = false;
                    self.castling.white_queenside = false;
                }
                ChessColor::Black => {
                    self.castling.black_kingside = false;
                    self.castling.black_queenside = false;
                }
            }
        }
        for sq in [mv.from, mv.to] {
            match (sq.row, sq.col) {
                (7, 7) => self.castling.white_kingside = false,
                (7, 0) => self.castling.white_queenside = false,
                (0, 7) => self.castling.black_kingside = false,
                (0, 0) => self.castling.black_queenside = false,
                _ => {}
            }
        }

        if piece.kind == PieceKind::Pawn || mv.is_capture {
            self.halfmove_clock = 0;
        } else {
            self.halfmove_clock = self.halfmove_clock.saturating_add(1);
        }
        if piece.color == ChessColor::Black {
            self.fullmove_number = self.fullmove_number.saturating_add(1);
        }

        self.en_passant = next_ep;
        self.turn = self.turn.opposite();
    }

    /// Validates and applies a UCI move string (e.g. `"e2e4"`, `"e7e8q"`), returning `(canonical_uci, san)`.
    pub fn apply_uci(&mut self, raw_uci: &str) -> Result<(String, String), String> {
        let trimmed = raw_uci.trim().to_ascii_lowercase();
        if trimmed.len() != 4 && trimmed.len() != 5 {
            return Err("invalid UCI move length".to_string());
        }
        let from = Square::parse_algebraic(&trimmed[0..2])
            .ok_or_else(|| "invalid UCI origin square".to_string())?;
        let to = Square::parse_algebraic(&trimmed[2..4])
            .ok_or_else(|| "invalid UCI destination square".to_string())?;
        let promo = if trimmed.len() == 5 {
            Some(
                PieceKind::from_uci_promo(trimmed.chars().nth(4).unwrap_or(' '))
                    .ok_or_else(|| "invalid UCI promotion piece".to_string())?,
            )
        } else {
            None
        };

        let all_legal = self.legal_moves();
        let chosen = all_legal
            .iter()
            .copied()
            .find(|m| m.from == from && m.to == to && m.promotion == promo)
            .ok_or_else(|| format!("illegal chess move: {trimmed}"))?;

        let san = self.format_san(chosen, &all_legal);
        self.apply_move_unchecked(chosen);
        let sig = self.position_signature();
        *self.position_counts.entry(sig).or_insert(0) += 1;

        Ok((chosen.to_uci(), san))
    }

    fn format_san(&self, mv: LegalMove, all_legal: &[LegalMove]) -> String {
        let mut san = String::new();
        let piece = self.board[mv.from.index()].expect("legal move always has origin piece");

        if mv.is_castle_kingside {
            san.push_str("O-O");
        } else if mv.is_castle_queenside {
            san.push_str("O-O-O");
        } else {
            if piece.kind == PieceKind::Pawn {
                if mv.is_capture {
                    san.push(mv.from.file_char());
                    san.push('x');
                }
            } else {
                san.push_str(piece.kind.san_letter());
                let peers: Vec<LegalMove> = all_legal
                    .iter()
                    .copied()
                    .filter(|other| {
                        other.from != mv.from
                            && other.to == mv.to
                            && self.board[other.from.index()]
                                .is_some_and(|p| p.kind == piece.kind && p.color == piece.color)
                    })
                    .collect();
                if !peers.is_empty() {
                    let same_file = peers.iter().any(|p| p.from.col == mv.from.col);
                    let same_rank = peers.iter().any(|p| p.from.row == mv.from.row);
                    if !same_file {
                        san.push(mv.from.file_char());
                    } else if !same_rank {
                        san.push(mv.from.rank_char());
                    } else {
                        san.push(mv.from.file_char());
                        san.push(mv.from.rank_char());
                    }
                }
                if mv.is_capture {
                    san.push('x');
                }
            }
            san.push_str(&mv.to.algebraic());
            if let Some(promo) = mv.promotion {
                san.push('=');
                san.push_str(promo.san_letter());
            }
        }

        let mut after = self.clone();
        after.apply_move_unchecked(mv);
        if after.is_in_check(after.turn) {
            if after.legal_moves().is_empty() {
                san.push('#');
            } else {
                san.push('+');
            }
        }
        san
    }

    /// True if neither side has sufficient mating material (FIDE draw).
    pub fn has_insufficient_material(&self) -> bool {
        let mut minors: Vec<(ChessColor, PieceKind, bool)> = Vec::new();
        for (i, cell) in self.board.iter().enumerate() {
            let Some(p) = cell else { continue };
            match p.kind {
                PieceKind::King => {}
                PieceKind::Pawn | PieceKind::Rook | PieceKind::Queen => return false,
                PieceKind::Bishop | PieceKind::Knight => {
                    minors.push((p.color, p.kind, Square::from_index(i).is_dark()));
                }
            }
        }
        if minors.len() <= 1 {
            return true;
        }
        if minors.len() == 2
            && minors[0].1 == PieceKind::Bishop
            && minors[1].1 == PieceKind::Bishop
            && minors[0].2 == minors[1].2
        {
            return true;
        }
        false
    }

    /// FIDE Article 6.9: whether `color` can still theoretically checkmate by ANY legal sequence
    /// of moves when the opponent flags on time (if false, timeout settles as a draw).
    pub fn has_mating_material(&self, color: ChessColor) -> bool {
        let mut knights = 0u8;
        let mut light_bishops = 0u8;
        let mut dark_bishops = 0u8;
        let mut opp_pawns_rooks_knights = false;
        let mut opp_queens = false;
        let mut opp_light_bishops = 0u8;
        let mut opp_dark_bishops = 0u8;

        for (i, cell) in self.board.iter().enumerate() {
            let Some(p) = cell else { continue };
            if p.color != color {
                match p.kind {
                    PieceKind::King => {}
                    PieceKind::Queen => opp_queens = true,
                    PieceKind::Pawn | PieceKind::Rook | PieceKind::Knight => {
                        opp_pawns_rooks_knights = true;
                    }
                    PieceKind::Bishop => {
                        if Square::from_index(i).is_dark() {
                            opp_dark_bishops += 1;
                        } else {
                            opp_light_bishops += 1;
                        }
                    }
                }
                continue;
            }
            match p.kind {
                PieceKind::Pawn | PieceKind::Rook | PieceKind::Queen => return true,
                PieceKind::Knight => knights += 1,
                PieceKind::Bishop => {
                    if Square::from_index(i).is_dark() {
                        dark_bishops += 1;
                    } else {
                        light_bishops += 1;
                    }
                }
                PieceKind::King => {}
            }
        }

        let opp_has_non_queen_non_king =
            opp_pawns_rooks_knights || opp_light_bishops > 0 || opp_dark_bishops > 0;
        let opp_has_any_non_king = opp_has_non_queen_non_king || opp_queens;

        if light_bishops >= 1 && dark_bishops >= 1 {
            return true;
        }
        if (light_bishops + dark_bishops) >= 1 && knights >= 1 {
            return true;
        }
        if knights >= 2 && opp_has_any_non_king {
            return true;
        }
        // Single knight can deliver corner helpmate against opponent Pawn/Knight/Bishop/Rook (not bare King or Queen).
        if knights == 1 && opp_has_non_queen_non_king {
            return true;
        }
        // Same-colored bishop(s) can helpmate only if opponent has a Pawn/Knight/Rook or opposite-colored bishop.
        if light_bishops >= 1 && (opp_pawns_rooks_knights || opp_dark_bishops > 0) {
            return true;
        }
        if dark_bishops >= 1 && (opp_pawns_rooks_knights || opp_light_bishops > 0) {
            return true;
        }
        false
    }

    /// Evaluates authoritative FIDE game status (automatic checkmate, stalemate, insufficient
    /// material, 75-move rule, and 5-fold repetition).
    pub fn evaluate_status(&self) -> PositionStatus {
        let legal = self.legal_moves();
        let in_check = self.is_in_check(self.turn);
        if legal.is_empty() {
            if in_check {
                let outcome = match self.turn.opposite() {
                    ChessColor::White => ChessOutcome::WhiteWin,
                    ChessColor::Black => ChessOutcome::BlackWin,
                };
                return PositionStatus::Finished {
                    outcome,
                    termination: ChessTermination::Checkmate,
                };
            }
            return PositionStatus::Finished {
                outcome: ChessOutcome::Draw,
                termination: ChessTermination::Stalemate,
            };
        }
        if self.has_insufficient_material() {
            return PositionStatus::Finished {
                outcome: ChessOutcome::Draw,
                termination: ChessTermination::InsufficientMaterial,
            };
        }
        if self.halfmove_clock >= 150 {
            return PositionStatus::Finished {
                outcome: ChessOutcome::Draw,
                termination: ChessTermination::SeventyFiveMoveRule,
            };
        }
        if self.repetition_count() >= 5 {
            return PositionStatus::Finished {
                outcome: ChessOutcome::Draw,
                termination: ChessTermination::FivefoldRepetition,
            };
        }
        if in_check {
            PositionStatus::Check(self.turn)
        } else {
            PositionStatus::Playing
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn perft(pos: &ChessPosition, depth: u8) -> u64 {
        if depth == 0 {
            return 1;
        }
        let moves = pos.legal_moves();
        if depth == 1 {
            return moves.len() as u64;
        }
        let mut nodes = 0;
        for mv in moves {
            let mut next = pos.clone();
            next.apply_move_unchecked(mv);
            nodes += perft(&next, depth - 1);
        }
        nodes
    }

    #[test]
    fn fide_perft_startpos_and_kiwipete_are_exact() {
        let start = ChessPosition::default();
        assert_eq!(perft(&start, 1), 20);
        assert_eq!(perft(&start, 2), 400);
        assert_eq!(perft(&start, 3), 8902);

        let kiwipete = ChessPosition::from_fen(
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        )
        .unwrap();
        assert_eq!(perft(&kiwipete, 1), 48);
        assert_eq!(perft(&kiwipete, 2), 2039);
    }

    #[test]
    fn fools_mate_san_and_checkmate_detection() {
        let mut pos = ChessPosition::default();
        assert_eq!(pos.apply_uci("f2f3").unwrap().1, "f3");
        assert_eq!(pos.apply_uci("e7e5").unwrap().1, "e5");
        assert_eq!(pos.apply_uci("g2g4").unwrap().1, "g4");
        assert_eq!(pos.apply_uci("d8h4").unwrap().1, "Qh4#");
        assert_eq!(
            pos.evaluate_status(),
            PositionStatus::Finished {
                outcome: ChessOutcome::BlackWin,
                termination: ChessTermination::Checkmate
            }
        );
    }

    #[test]
    fn en_passant_horizontal_pin_is_rejected() {
        let mut pos = ChessPosition::from_fen("8/8/8/K2pP2r/8/8/8/7k w - d6 0 1").unwrap();
        assert!(pos.apply_uci("e5d6").is_err());
    }

    #[test]
    fn fide_timeout_insufficient_material_protection() {
        let pos = ChessPosition::from_fen("8/8/8/4k3/8/8/8/4K1N1 w - - 0 1").unwrap();
        assert!(!pos.has_mating_material(ChessColor::White));
        assert!(!pos.has_mating_material(ChessColor::Black));
        assert!(pos.has_insufficient_material());

        // FIDE Art. 6.9: K+N vs K+P CAN corner-mate (if Black flags, White wins!)
        let kn_vs_kp = ChessPosition::from_fen("7k/7p/8/8/8/8/8/4K1N1 w - - 0 1").unwrap();
        assert!(kn_vs_kp.has_mating_material(ChessColor::White));

        // FIDE Art. 6.9: K+B(light on f1) vs K+B(light on d5) CANNOT checkmate even by helpmate!
        let same_color_bishops =
            ChessPosition::from_fen("7k/8/8/3b4/8/8/8/4KB2 w - - 0 1").unwrap();
        assert!(!same_color_bishops.has_mating_material(ChessColor::White));
        assert!(!same_color_bishops.has_mating_material(ChessColor::Black));

        // FIDE Art. 6.9: K+B(light on f1) vs K+B(dark on e5) CAN checkmate by helpmate!
        let opp_color_bishops = ChessPosition::from_fen("7k/8/8/4b3/8/8/8/4KB2 w - - 0 1").unwrap();
        assert!(opp_color_bishops.has_mating_material(ChessColor::White));
        assert!(opp_color_bishops.has_mating_material(ChessColor::Black));
    }

    #[test]
    fn fide_article_9_2_2_phantom_en_passant_does_not_prevent_threefold_repetition() {
        let mut pos = ChessPosition::default();
        // 1. e4 (sets phantom EP square e3 with no adjacent Black pawn!)
        pos.apply_uci("e2e4").unwrap();
        // Repeat the exact post-1.e4 position twice more via knight shuffles -> MUST reach repetition 3!
        for _ in 0..2 {
            pos.apply_uci("g8f6").unwrap();
            pos.apply_uci("g1f3").unwrap();
            pos.apply_uci("f6g8").unwrap();
            pos.apply_uci("f3g1").unwrap();
        }
        assert_eq!(pos.repetition_count(), 3);
        assert!(pos.can_claim_draw());
    }
}
