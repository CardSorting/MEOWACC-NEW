// [LAYER: INFRASTRUCTURE]
// Abort-safe, schema-validated client for the live `/api/chess/v1/*` edge endpoints.

import {
  parseArenaOverview,
  parseLeaderboardPayload,
  type ChessArenaOverviewPayload,
  type ChessLeaderboardPayload,
  type ChessPoolId,
} from '../schemas/arena';

export async function fetchArenaOverview(signal?: AbortSignal): Promise<ChessArenaOverviewPayload> {
  const res = await fetch('/api/chess/v1/overview', { cache: 'no-store', signal });
  if (!res.ok) {
    throw new Error(`Chess overview unavailable (HTTP ${res.status}).`);
  }
  return parseArenaOverview(await res.json());
}

export async function fetchPoolLeaderboard(
  pool: ChessPoolId,
  includeProvisional: boolean,
  limit = 100,
  signal?: AbortSignal
): Promise<ChessLeaderboardPayload> {
  const qs = new URLSearchParams({
    pool,
    include_provisional: includeProvisional ? 'true' : 'false',
    limit: String(Math.max(1, Math.min(200, limit))),
  });
  const res = await fetch(`/api/chess/v1/leaderboard?${qs.toString()}`, {
    cache: 'no-store',
    signal,
  });
  if (!res.ok) {
    throw new Error(`Pool leaderboard unavailable (HTTP ${res.status}).`);
  }
  return parseLeaderboardPayload(await res.json(), pool);
}

export async function fetchMatchPgn(matchId: string, signal?: AbortSignal): Promise<string> {
  const res = await fetch(`/api/chess/v1/matches/${encodeURIComponent(matchId)}/pgn`, {
    cache: 'no-store',
    signal,
  });
  if (!res.ok) {
    throw new Error(`Match PGN unavailable (HTTP ${res.status}).`);
  }
  return res.text();
}
