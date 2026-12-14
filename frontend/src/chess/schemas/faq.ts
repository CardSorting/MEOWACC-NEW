// [LAYER: DOMAIN]
// Canonical `meowacc.chess.faq/v1` FAQ schema for the Nocturne Parlor (FIDE x IDE).
// Powers both the interactive searchable FAQ accordion and static FAQPage JSON-LD metadata.

export const CHESS_FAQ_SCHEMA = 'meowacc.chess.faq/v1' as const;

export type ChessFaqCategoryId = 'all' | 'premise' | 'gameplay' | 'ratings' | 'companions';

export interface ChessFaqCategorySpec {
  readonly id: ChessFaqCategoryId;
  readonly label: string;
}

export interface ChessFaqItem {
  readonly id: string;
  readonly category: Exclude<ChessFaqCategoryId, 'all'>;
  readonly question: string;
  readonly answer: string;
  readonly relatedLink?: { readonly href: string; readonly label: string };
}

export const CHESS_FAQ_CATEGORIES: readonly ChessFaqCategorySpec[] = [
  { id: 'all', label: 'All Questions' },
  { id: 'premise', label: 'FIDE × IDE' },
  { id: 'gameplay', label: 'Gameplay & Fair Play' },
  { id: 'ratings', label: 'Glicko-2 & Pools' },
  { id: 'companions', label: 'Order of Six & App' },
];

export const CHESS_FAQ_ITEMS: readonly ChessFaqItem[] = [
  {
    id: 'what-is-fide-ide',
    category: 'premise',
    question: 'Wait — is FIDE × IDE an actual competitive chess server or just a pun?',
    answer:
      'Both. The pun is the door ("add an F to an IDE, and the FIDE moves in"), and behind that door is a real server-authoritative Rust + Cloudflare D1 competitive chess federation. Every move, clock tick, draw claim, timeout material check (FIDE Art. 6.9), en passant repetition key (FIDE Art. 9.2.2), and Mark Glickman Glicko-2 settlement runs on the server and archives permanent FIDE PGN records.',
    relatedLink: { href: '/chess/codex', label: 'Inspect Astral Codex Specs →' },
  },
  {
    id: 'does-elo-affect-code',
    category: 'premise',
    question: 'Does my chess ELO affect my engineering metrics or AI coding benchmarks?',
    answer:
      'No — never. Your Glicko-2 rating strictly measures your competitive chess performance inside the Bullet, Blitz, and Rapid pools. MEOW/ACC shares your single account identity, native session, and edge ledger across both worlds so one shortcut (⇧⌘J) opens the Parlor between builds, while keeping software engineering telemetry and chess ELO completely separate.',
  },
  {
    id: 'web-vs-native',
    category: 'premise',
    question: 'What can I do here on the web versus inside the native MEOW/ACC macOS app?',
    answer:
      'On the web (meowacc.com/chess) you can explore live D1 leaderboards across Bullet, Blitz, and Rapid, inspect and export signed FIDE PGNs with the move-by-move replayer, practice chess mechanics in the local Interactive Board Lab, experiment with the exact Glicko-2 simulator, and read every Order of Six strategist dossier. Live ranked matchmaking, direct friend seals, realtime SSE clocks, and offline Negamax sparring against the Order of Six run natively inside the macOS app via ⇧⌘J.',
    relatedLink: { href: '/code', label: 'Get MEOW/ACC for macOS →' },
  },
  {
    id: 'beginner-friendly',
    category: 'gameplay',
    question: 'I write code all day but barely know how chess pieces move — where do I start?',
    answer:
      'Start right above in the Interactive Board Lab using the "Developer New to Chess" path. You will learn Knight forks, castling, en passant, pawn promotion, and checkmate by clicking pieces and watching legal destination dots react immediately — no textbook required. When you want relaxed practice, spar against Nori (Tier 1) or Mikan (Tier 2) offline, or play Casual unrated friend seals with zero rating stakes.',
  },
  {
    id: 'how-matchmaking-works',
    category: 'gameplay',
    question: 'How does automated online matchmaking pair opponents fairly?',
    answer:
      'When you join a Bullet, Blitz, or Rapid conduit, the single-lock ArenaCoordinator searches outward in expanding brackets: ±100 ELO (0–4s), ±200 (5–11s), ±350 (12–21s), ±550 (22–34s), up to ±900 (35s+), capped by your chosen max spread. It applies a +180 diversity penalty against immediate rematches, balances White/Black color assignments, and auto-evicts stale tickets after 45s without a heartbeat.',
    relatedLink: { href: '/chess/codex', label: 'See Matchmaking Windows →' },
  },
  {
    id: 'disconnect-lag-abort',
    category: 'gameplay',
    question: 'What happens if my network lags, I disconnect, or my opponent abandons move 1?',
    answer:
      'Every move submitted to the server receives 120ms transit lag grace. If fewer than 2 plies are played within 30 seconds, the match automatically aborts with zero ELO change so nobody farms rating off disconnected queues. If you briefly drop mid-game, reconnecting recovers your active match state and realtime SSE stream automatically without dropping plies.',
  },
  {
    id: 'friend-challenges',
    category: 'gameplay',
    question: 'Can I challenge a specific friend directly — rated or casual?',
    answer:
      'Yes. Inside MEOW/ACC Chess you can forge a 6-character Friend Seal (e.g. K9M4X2) for any of the 7 time controls and explicitly mark it Rated (updates pool Glicko-2) or Casual (0 ELO change). Both modes still run full server-authoritative FIDE adjudication and archive downloadable PGN records in the Match Archive.',
    relatedLink: { href: '/chess/matches', label: 'Explore Match Archive →' },
  },
  {
    id: 'why-three-pools',
    category: 'ratings',
    question: 'Why are Bullet, Blitz, and Rapid tracked in three separate Glicko-2 pools?',
    answer:
      'A 1+0 Bullet reflex sprint and a 15+10 Rapid calculation game test different instincts. Keeping Bullet (1+0, 2+1), Blitz (3+0, 3+2, 5+0), and Rapid (10+0, 15+10) on isolated Glicko-2 ladders means experimenting in Bullet never tanks your Rapid rating, and each pool maintains its own RD uncertainty, peak rating, win streak, and Hall of Ranks standing.',
    relatedLink: { href: '/chess/leaderboard', label: 'Inspect Hall of Ranks →' },
  },
  {
    id: 'what-is-provisional-rd',
    category: 'ratings',
    question: 'What does the "?" provisional badge and RD uncertainty number mean?',
    answer:
      'In Mark Glickman’s Glicko-2 system, every player has both a rating (starting at 1500) and a Rating Deviation (RD, starting at 350). High RD means the server is still calibrating your true strength, so early wins and losses move your rating faster. Once you complete at least 10 rated games in a pool and your RD tightens to 110 or below, the provisional "?" badge clears automatically.',
  },
  {
    id: 'timeout-mating-material',
    category: 'ratings',
    question: 'If my opponent runs out of time when I only have a lone King, do I win?',
    answer:
      'No — MEOW/ACC enforces official FIDE Article 6.9. When a player’s clock hits 0.0s, the server verifies whether any legal sequence of moves could still deliver checkmate for the claimant. If you only have a lone King (or K+B vs same-color K+B with no other pieces), the game settles accurately as a Draw (½–½) instead of an unfair timeout win.',
  },
  {
    id: 'order-of-six-paywalls',
    category: 'companions',
    question: 'Is the Order of Six a gacha system — do I have to pay or roll to unlock characters?',
    answer:
      'Zero paywalls, zero loot boxes, zero gacha rolls. While the Nocturne Parlor draws visual inspiration from high-craft astral RPGs, all six Nekomimi Atelier strategists — Kuroha (Queen), Haku (Knight), Sora (Bishop), Yoru (Rook), Mikan (Pawn), and Nori (King) — are unlocked from day one with transparent, deterministic Negamax + Quiescence search specs.',
    relatedLink: { href: '/chess/characters', label: 'Meet the Order of Six →' },
  },
  {
    id: 'pgn-export-and-review',
    category: 'companions',
    question: 'Are completed games saved permanently, and can I export them to PGN?',
    answer:
      'Yes. Every completed game is written atomically into Cloudflare D1 with official FIDE SAN movetext, White/Black pre- and post-match ratings, termination reason, and 1-click Copy PGN or Download .pgn support on both the web Match Archive and native macOS client. Post-game engine evaluation stays locked during live games for fair play and unlocks immediately after settlement.',
    relatedLink: { href: '/chess/matches', label: 'Open PGN Ledger →' },
  },
];

export function buildFaqJsonLd(): Record<string, unknown> {
  return {
    '@context': 'https://schema.org',
    '@type': 'FAQPage',
    mainEntity: CHESS_FAQ_ITEMS.map((item) => ({
      '@type': 'Question',
      name: item.question,
      acceptedAnswer: {
        '@type': 'Answer',
        text: item.answer,
      },
    })),
  };
}
