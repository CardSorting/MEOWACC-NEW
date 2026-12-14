// [LAYER: DOMAIN]
// Canonical `meowacc.chess.rules/v1` specification: Glicko-2 constants, expanding matchmaking
// windows, server-authoritative FIDE adjudication guarantees, and formal invariants I1–I4.

export const CHESS_RULES_SCHEMA = 'meowacc.chess.rules/v1' as const;

export interface Glicko2ConstantRow {
  readonly symbol: string;
  readonly name: string;
  readonly value: string;
  readonly role: string;
}

export interface MatchmakingWindowStep {
  readonly waitRange: string;
  readonly spread: string;
  readonly behavior: string;
}

export interface FideGuaranteeItem {
  readonly code: string;
  readonly title: string;
  readonly specification: string;
}

export interface ChessApiEndpointRow {
  readonly method: 'GET' | 'POST';
  readonly path: string;
  readonly auth: 'Public (Edge ETag)' | 'Bearer Session';
  readonly summary: string;
}

export const GLICKO2_CONSTANTS: readonly Glicko2ConstantRow[] = [
  { symbol: 'R₀', name: 'Initial Rating', value: '1500', role: 'Starting ELO independently seeded per pool (Bullet, Blitz, Rapid).' },
  { symbol: 'RD₀', name: 'Initial Deviation', value: '350', role: 'Uncertainty radius; decays as games are completed and gently expands after 7+ days idle.' },
  { symbol: 'σ₀', name: 'Initial Volatility', value: '0.06', role: 'Expected fluctuation rate updated via Mark Glickman Illinois root-finding (τ = 0.5).' },
  { symbol: '?', name: 'Provisional Gate', value: 'RD > 110 or < 10 games', role: 'Displays provisional marker (?) until deviation tightens and 10 rated games finish.' },
  { symbol: '[min, max]', name: 'Rating Clamping', value: '100 – 3500', role: 'Strict finite bounds enforced alongside NaN/Inf sanitization on every settlement.' },
];

export const MATCHMAKING_WINDOW_STEPS: readonly MatchmakingWindowStep[] = [
  { waitRange: '0 – 4s', spread: '±100 ELO', behavior: 'Tight skill bracket prioritizing near-equal opponents and fresh pairings.' },
  { waitRange: '5 – 11s', spread: '±200 ELO', behavior: 'Expands bracket while applying a +180 repeat-opponent diversity penalty.' },
  { waitRange: '12 – 21s', spread: '±350 ELO', behavior: 'Balanced pool sweep with automatic White/Black color-balance parity.' },
  { waitRange: '22 – 34s', spread: '±550 ELO', behavior: 'Wide pool matching capped by each player’s configured max rating spread.' },
  { waitRange: '35s+', spread: '±900 ELO', behavior: 'Maximum automated expansion; stale tickets auto-evict after 45s without heartbeat.' },
];

export const FIDE_AND_ENGINE_GUARANTEES: readonly FideGuaranteeItem[] = [
  {
    code: 'FIDE 6.9',
    title: 'Insufficient Mating Material on Timeout',
    specification: 'When a clock flags to 0.0s, the claimant only wins if a legal sequence of moves can still deliver checkmate (e.g., K+N vs K+P wins; K+B vs same-color K+B settles as a Draw).',
  },
  {
    code: 'FIDE 9.2.2',
    title: 'Exact Legal En Passant Repetition',
    specification: 'Both the Rust server engine and native Swift board engine only treat an en passant target as position-distinguishing when a legal, unpinned en passant capture exists.',
  },
  {
    code: '120ms Grace',
    title: 'Lag Grace & First-Move Abandonment',
    specification: 'Every incoming move receives 120ms transit lag grace. Matches with fewer than 2 plies auto-abort with 0 ELO change after 30 seconds of inactivity.',
  },
  {
    code: 'I1 – I4',
    title: 'Atomic Coordinator & Idempotent Settlement',
    specification: 'Single-lock ArenaCoordinator enforces at most one active match per account (I1), strict mutual exclusion across Match/Queue/Challenge (I2), deadlock-free lock ordering (I3), and crash-safe Glicko-2 history deduplication (I4).',
  },
];

export const CHESS_API_ENDPOINTS: readonly ChessApiEndpointRow[] = [
  { method: 'GET', path: '/api/chess/v1/overview', auth: 'Public (Edge ETag)', summary: 'Live pool counts, canonical time controls, and latest 20 completed matches.' },
  { method: 'GET', path: '/api/chess/v1/leaderboard', auth: 'Public (Edge ETag)', summary: 'Ranked pool standings (`?pool=bullet|blitz|rapid&include_provisional=true&limit=100`).' },
  { method: 'GET', path: '/api/chess/v1/matches/:id/pgn', auth: 'Public (Edge ETag)', summary: 'Authoritative FIDE PGN export with ELO, TimeControl, and Termination headers.' },
  { method: 'GET', path: '/api/chess/v1/matches/:id/stream', auth: 'Public (Edge ETag)', summary: 'Realtime SSE stream subscribed prior to initial snapshot so zero plies are dropped.' },
  { method: 'GET', path: '/api/chess/v1/profile/me', auth: 'Bearer Session', summary: 'All 3 pool ratings, active match recovery, open challenge, and last-40 rating history.' },
  { method: 'POST', path: '/api/chess/v1/queue/join', auth: 'Bearer Session', summary: 'Enters automated expanding-window matchmaking with atomic reservation.' },
  { method: 'POST', path: '/api/chess/v1/challenges', auth: 'Bearer Session', summary: 'Creates a 6-character Rated or Casual direct friend invite code.' },
  { method: 'POST', path: '/api/chess/v1/matches/:id/move', auth: 'Bearer Session', summary: 'Server-authoritative UCI move execution with `expected_ply` conflict guard.' },
];
