// [LAYER: DOMAIN]
// Exact TypeScript implementation of MEOW/ACC's canonical Mark Glickman Glicko-2 rating engine
// (1:1 parity with `src/domain/chess/glicko2.rs`). Pure domain math, zero I/O.
// Used exclusively for the clearly labeled client-side Illustrative Glicko-2 Observatory Simulator.

import type { ChessLeagueTierSpec } from './arena';

export const GLICKO2_SCALE = 173.7178;
export const GLICKO2_BASE = 1500.0;
export const GLICKO2_TAU = 0.5;
export const GLICKO2_TOLERANCE = 1e-6;
export const GLICKO2_MIN_RD = 30.0;
export const GLICKO2_MAX_RD = 350.0;
export const GLICKO2_MIN_VOL = 0.01;
export const GLICKO2_MAX_VOL = 0.2;
export const GLICKO2_RATING_FLOOR = 100.0;
export const GLICKO2_RATING_CEILING = 3500.0;

export interface SimGlicko2State {
  readonly rating: number;
  readonly rd: number;
  readonly volatility: number;
}

export interface SimGlicko2Result {
  readonly opponentRating: number;
  readonly opponentRd: number;
  /** 1.0 = win, 0.5 = draw, 0.0 = loss */
  readonly score: number;
}

export interface SimStakesPreview {
  readonly winDelta: number;
  readonly drawDelta: number;
  readonly lossDelta: number;
  readonly expectedWinPct: number;
}

function clamp(val: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, val));
}

function sanitizeFinite(val: number, fallback: number): number {
  return Number.isFinite(val) ? val : fallback;
}

function toMu(rating: number): number {
  return (
    (clamp(sanitizeFinite(rating, GLICKO2_BASE), GLICKO2_RATING_FLOOR, GLICKO2_RATING_CEILING) -
      GLICKO2_BASE) /
    GLICKO2_SCALE
  );
}

function toPhi(rd: number): number {
  return clamp(sanitizeFinite(rd, GLICKO2_MAX_RD), GLICKO2_MIN_RD, GLICKO2_MAX_RD) / GLICKO2_SCALE;
}

function fromMu(mu: number): number {
  return clamp(
    sanitizeFinite(mu * GLICKO2_SCALE + GLICKO2_BASE, GLICKO2_BASE),
    GLICKO2_RATING_FLOOR,
    GLICKO2_RATING_CEILING
  );
}

function fromPhi(phi: number): number {
  return clamp(sanitizeFinite(phi * GLICKO2_SCALE, GLICKO2_MAX_RD), GLICKO2_MIN_RD, GLICKO2_MAX_RD);
}

function g(phi: number): number {
  return 1.0 / Math.sqrt(1.0 + (3.0 * phi * phi) / (Math.PI * Math.PI));
}

function expectedScoreInternal(mu: number, oppMu: number, oppPhi: number): number {
  const exponent = clamp(-g(oppPhi) * (mu - oppMu), -60.0, 60.0);
  return 1.0 / (1.0 + Math.exp(exponent));
}

export function simExpectedScore(player: SimGlicko2State, opponent: SimGlicko2State): number {
  return expectedScoreInternal(toMu(player.rating), toMu(opponent.rating), toPhi(opponent.rd));
}

/**
 * Exact 1:1 parity with Rust `apply_inactivity_decay` (1 period = 7 days, capped at 52 weeks).
 * Rating stays constant while RD gently expands with elapsed inactive weeks.
 */
export function simApplyInactivityDecay(
  player: SimGlicko2State,
  inactiveWeeks: number
): SimGlicko2State {
  const periods = clamp(sanitizeFinite(inactiveWeeks, 0), 0, 52);
  if (periods < 1.0) return player;
  const phi = toPhi(player.rd);
  const sigma = clamp(
    sanitizeFinite(player.volatility, 0.06),
    GLICKO2_MIN_VOL,
    GLICKO2_MAX_VOL
  );
  const decayedPhi = Math.sqrt(phi * phi + periods * sigma * sigma);
  return {
    rating: clamp(
      sanitizeFinite(player.rating, GLICKO2_BASE),
      GLICKO2_RATING_FLOOR,
      GLICKO2_RATING_CEILING
    ),
    rd: fromPhi(decayedPhi),
    volatility: sigma,
  };
}

export function simUpdateGlicko2(
  player: SimGlicko2State,
  results: ReadonlyArray<SimGlicko2Result>
): SimGlicko2State {
  const cleanRating = clamp(
    sanitizeFinite(player.rating, GLICKO2_BASE),
    GLICKO2_RATING_FLOOR,
    GLICKO2_RATING_CEILING
  );
  const cleanRd = clamp(sanitizeFinite(player.rd, GLICKO2_MAX_RD), GLICKO2_MIN_RD, GLICKO2_MAX_RD);
  const sigma = clamp(
    sanitizeFinite(player.volatility, 0.06),
    GLICKO2_MIN_VOL,
    GLICKO2_MAX_VOL
  );
  const mu = toMu(cleanRating);
  const phi = toPhi(cleanRd);

  if (results.length === 0) {
    const phiStar = Math.sqrt(phi * phi + sigma * sigma);
    return { rating: cleanRating, rd: fromPhi(phiStar), volatility: sigma };
  }

  let invV = 0.0;
  let deltaSum = 0.0;

  for (const res of results) {
    const oppMu = toMu(res.opponentRating);
    const oppPhi = toPhi(res.opponentRd);
    const score = clamp(sanitizeFinite(res.score, 0.5), 0.0, 1.0);
    const gJ = g(oppPhi);
    const eJ = expectedScoreInternal(mu, oppMu, oppPhi);
    invV += gJ * gJ * eJ * (1.0 - eJ);
    deltaSum += gJ * (score - eJ);
  }

  if (!Number.isFinite(invV) || invV <= 1e-12) {
    return { rating: cleanRating, rd: cleanRd, volatility: sigma };
  }

  const v = 1.0 / invV;
  const delta = v * deltaSum;

  const a = Math.log(sigma * sigma);
  const tau2 = GLICKO2_TAU * GLICKO2_TAU;
  const phi2 = phi * phi;
  const delta2 = delta * delta;

  const f = (x: number): number => {
    const ex = Math.exp(x);
    const denom = phi2 + v + ex;
    const left = (ex * (delta2 - phi2 - v - ex)) / (2.0 * denom * denom);
    const right = (x - a) / tau2;
    return left - right;
  };

  let upperA = a;
  let upperB: number;
  if (delta2 > phi2 + v) {
    upperB = Math.log(delta2 - phi2 - v);
  } else {
    let k = 1.0;
    while (f(a - k * GLICKO2_TAU) < 0.0 && k < 64.0) {
      k += 1.0;
    }
    upperB = a - k * GLICKO2_TAU;
  }

  let fA = f(upperA);
  let fB = f(upperB);
  let iter = 0;

  while (Math.abs(upperB - upperA) > GLICKO2_TOLERANCE && iter < 100) {
    const denom = fB - fA;
    if (Math.abs(denom) < 1e-15) break;
    const c = upperA + ((upperA - upperB) * fA) / denom;
    const fC = f(c);
    if (fC * fB <= 0.0) {
      upperA = upperB;
      fA = fB;
    } else {
      fA *= 0.5;
    }
    upperB = c;
    fB = fC;
    iter += 1;
  }

  const sigmaPrime = clamp(Math.exp(upperA / 2.0), GLICKO2_MIN_VOL, GLICKO2_MAX_VOL);
  const phiStar = Math.sqrt(phi2 + sigmaPrime * sigmaPrime);
  const phiPrime = 1.0 / Math.sqrt(1.0 / (phiStar * phiStar) + invV);
  const muPrime = mu + phiPrime * phiPrime * deltaSum;

  return {
    rating: fromMu(muPrime),
    rd: fromPhi(phiPrime),
    volatility: sigmaPrime,
  };
}

export function simPreviewStakes(
  player: SimGlicko2State,
  opponent: SimGlicko2State
): SimStakesPreview {
  const base = Math.round(player.rating);
  const calc = (score: number): number => {
    const next = simUpdateGlicko2(player, [
      { opponentRating: opponent.rating, opponentRd: opponent.rd, score },
    ]);
    return Math.round(next.rating) - base;
  };
  return {
    winDelta: calc(1.0),
    drawDelta: calc(0.5),
    lossDelta: calc(0.0),
    expectedWinPct: Math.round(simExpectedScore(player, opponent) * 100),
  };
}

export function resolveLeagueTier(
  rating: number,
  tiers: ReadonlyArray<ChessLeagueTierSpec>
): ChessLeagueTierSpec {
  let matched = tiers[0];
  for (const tier of tiers) {
    if (rating >= tier.minRating) {
      matched = tier;
    }
  }
  return matched;
}
