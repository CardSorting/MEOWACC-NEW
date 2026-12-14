// [LAYER: DOMAIN]
// Canonical `meowacc.chess/v1` runtime schemas, pool descriptors, league tiers, and parsers.

export const CHESS_ARENA_SCHEMA = 'meowacc.chess/v1' as const;

export type ChessPoolId = 'bullet' | 'blitz' | 'rapid';

export interface ChessPoolSpec {
  readonly id: ChessPoolId;
  readonly label: string;
  readonly controlsLabel: string;
  readonly paceTag: string;
  readonly summary: string;
  readonly accent: string;
  readonly controls: ReadonlyArray<{ id: string; label: string; initialSecs: number; incrementSecs: number }>;
}

export interface ChessPoolSummary {
  pool: ChessPoolId;
  label: string;
  queued_players: number;
  active_matches: number;
  ranked_players: number;
  completed_matches: number;
  average_rating: number;
  top_rating: number | null;
}

export interface ChessLeaderboardEntry {
  rank: number;
  account_id: string;
  display_name: string;
  pool: ChessPoolId;
  rating: number;
  rd: number;
  provisional: boolean;
  league: string;
  league_label: string;
  peak_rating: number;
  games: number;
  wins: number;
  draws: number;
  losses: number;
  win_rate_pct: number;
  streak: number;
  best_streak: number;
  last_match_at_ms?: number | null;
}

export interface ChessMoveRecord {
  ply?: number;
  uci?: string;
  san: string;
  played_by?: 'white' | 'black';
}

export interface ChessRecentMatch {
  match_id: string;
  pool: ChessPoolId;
  time_control_id?: string;
  time_control_label: string;
  rated?: boolean;
  white_name: string;
  black_name: string;
  white_rating_before: number;
  black_rating_before: number;
  white_rating_after?: number | null;
  black_rating_after?: number | null;
  white_delta: number | null;
  black_delta: number | null;
  outcome: 'white_win' | 'black_win' | 'draw' | 'aborted' | string | null;
  termination: string | null;
  moves: ChessMoveRecord[];
  finished_at_ms?: number | null;
}

export interface ChessArenaOverviewPayload {
  schema: string;
  server_now_ms: number;
  pools: ChessPoolSummary[];
  recent_matches: ChessRecentMatch[];
}

export interface ChessLeaderboardPayload {
  schema: string;
  pool: ChessPoolId;
  pool_label: string;
  include_provisional: boolean;
  total: number;
  entries: ChessLeaderboardEntry[];
}

export interface ChessLeagueTierSpec {
  readonly id: string;
  readonly label: string;
  readonly minRating: number;
  readonly rangeLabel: string;
  readonly color: string;
  readonly crestRank: number;
  readonly motto: string;
}

export const CHESS_POOLS: readonly ChessPoolSpec[] = [
  {
    id: 'bullet',
    label: 'Bullet',
    controlsLabel: '1+0 · 2+1',
    paceTag: 'Lightning Tempo',
    summary: 'Sub-two-minute tactical sprints with 120ms lag grace and tenth-of-a-second endgame clocks.',
    accent: '#fb923c',
    controls: [
      { id: 'bullet_1_0', label: '1+0', initialSecs: 60, incrementSecs: 0 },
      { id: 'bullet_2_1', label: '2+1', initialSecs: 120, incrementSecs: 1 },
    ],
  },
  {
    id: 'blitz',
    label: 'Blitz',
    controlsLabel: '3+0 · 3+2 · 5+0',
    paceTag: 'Standard Arena',
    summary: 'The primary ranked proving ground balancing opening sharpness, calculation, and clock discipline.',
    accent: '#a78bfa',
    controls: [
      { id: 'blitz_3_0', label: '3+0', initialSecs: 180, incrementSecs: 0 },
      { id: 'blitz_3_2', label: '3+2', initialSecs: 180, incrementSecs: 2 },
      { id: 'blitz_5_0', label: '5+0', initialSecs: 300, incrementSecs: 0 },
    ],
  },
  {
    id: 'rapid',
    label: 'Rapid',
    controlsLabel: '10+0 · 15+10',
    paceTag: 'Deep Strategy',
    summary: 'Extended calculation sessions built for clean positional structures and classical endgame technique.',
    accent: '#38bdf8',
    controls: [
      { id: 'rapid_10_0', label: '10+0', initialSecs: 600, incrementSecs: 0 },
      { id: 'rapid_15_10', label: '15+10', initialSecs: 900, incrementSecs: 10 },
    ],
  },
];

export const CHESS_LEAGUE_TIERS: readonly ChessLeagueTierSpec[] = [
  { id: 'bronze', label: 'Bronze', minRating: 0, rangeLabel: '< 1100', color: '#cd8c5f', crestRank: 1, motto: 'First steps across the board' },
  { id: 'silver', label: 'Silver', minRating: 1100, rangeLabel: '1100 – 1299', color: '#c4d0e6', crestRank: 2, motto: 'Clean development & tactical sight' },
  { id: 'gold', label: 'Gold', minRating: 1300, rangeLabel: '1300 – 1499', color: '#ecc86a', crestRank: 3, motto: 'Structured middlegame initiative' },
  { id: 'platinum', label: 'Platinum', minRating: 1500, rangeLabel: '1500 – 1699', color: '#6ee7f5', crestRank: 4, motto: 'Proven arena contender' },
  { id: 'diamond', label: 'Diamond', minRating: 1700, rangeLabel: '1700 – 1899', color: '#8ea8ff', crestRank: 5, motto: 'Deep calculation & endgame precision' },
  { id: 'master', label: 'Master', minRating: 1900, rangeLabel: '1900 – 2099', color: '#c490ff', crestRank: 6, motto: 'Command over tempo and structure' },
  { id: 'grandmaster', label: 'Grandmaster', minRating: 2100, rangeLabel: '2100 – 2299', color: '#f472b6', crestRank: 7, motto: 'Apex strategic mastery' },
  { id: 'sovereign', label: 'Nocturne Sovereign', minRating: 2300, rangeLabel: '2300+', color: '#f5d08a', crestRank: 8, motto: 'Crowned atop the Nocturne Parlor' },
];

export function parsePoolSlug(raw: string | null | undefined): ChessPoolId | null {
  if (!raw) return null;
  const v = raw.trim().toLowerCase();
  if (v === 'bullet' || v === 'blitz' || v === 'rapid') return v;
  return null;
}

export function getLeagueColor(leagueIdOrLabel: string): string {
  const norm = leagueIdOrLabel.trim().toLowerCase();
  const hit = CHESS_LEAGUE_TIERS.find(
    (t) => t.id === norm || t.label.toLowerCase() === norm
  );
  return hit?.color ?? '#c4b5fd';
}

export function formatSignedDelta(delta: number | null | undefined): string {
  if (delta === null || delta === undefined) return '0';
  return delta > 0 ? `+${delta}` : `${delta}`;
}

export function formatTerminationLabel(raw: string | null | undefined): string {
  if (!raw) return 'Finished';
  return raw
    .split('_')
    .map((part) => (part.length > 0 ? part[0].toUpperCase() + part.slice(1) : part))
    .join(' ');
}

export function formatOutcomeToken(outcome: string | null | undefined): string {
  switch (outcome) {
    case 'white_win':
      return '1–0';
    case 'black_win':
      return '0–1';
    case 'draw':
      return '½–½';
    case 'aborted':
      return 'Aborted';
    default:
      return '*';
  }
}

export function parseArenaOverview(raw: unknown): ChessArenaOverviewPayload {
  const obj = (raw && typeof raw === 'object' ? raw : {}) as Record<string, unknown>;
  return {
    schema: typeof obj.schema === 'string' ? obj.schema : CHESS_ARENA_SCHEMA,
    server_now_ms: typeof obj.server_now_ms === 'number' ? obj.server_now_ms : Date.now(),
    pools: Array.isArray(obj.pools) ? (obj.pools as ChessPoolSummary[]) : [],
    recent_matches: Array.isArray(obj.recent_matches)
      ? (obj.recent_matches as ChessRecentMatch[])
      : [],
  };
}

export function parseLeaderboardPayload(
  raw: unknown,
  fallbackPool: ChessPoolId
): ChessLeaderboardPayload {
  const obj = (raw && typeof raw === 'object' ? raw : {}) as Record<string, unknown>;
  const entries = Array.isArray(obj.entries) ? (obj.entries as ChessLeaderboardEntry[]) : [];
  const pool = parsePoolSlug(typeof obj.pool === 'string' ? obj.pool : null) ?? fallbackPool;
  return {
    schema: typeof obj.schema === 'string' ? obj.schema : CHESS_ARENA_SCHEMA,
    pool,
    pool_label: typeof obj.pool_label === 'string' ? obj.pool_label : pool.toUpperCase(),
    include_provisional: typeof obj.include_provisional === 'boolean' ? obj.include_provisional : true,
    total: typeof obj.total === 'number' ? obj.total : entries.length,
    entries,
  };
}
