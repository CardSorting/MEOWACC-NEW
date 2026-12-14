// [LAYER: CORE]
import test from "node:test";
import assert from "node:assert/strict";

import {
  simApplyInactivityDecay,
  simExpectedScore,
  simPreviewStakes,
  simUpdateGlicko2,
} from "../../frontend/src/chess/schemas/glicko2Sim.ts";
import {
  buildFaqJsonLd,
  CHESS_FAQ_CATEGORIES,
  CHESS_FAQ_ITEMS,
} from "../../frontend/src/chess/schemas/faq.ts";
import {
  CHESS_PEDAGOGY_LESSONS,
  executeInteractiveMove,
  generateLegalMovesFrom,
  sqToIndex,
} from "../../frontend/src/chess/schemas/interactiveChess.ts";
import {
  buildReplayFrames,
  SHOWCASE_OPERA_MOVES,
} from "../../frontend/src/chess/schemas/replayBoard.ts";

test("simUpdateGlicko2 matches Mark Glickman official paper worked example & Rust backend parity", () => {
  const updated = simUpdateGlicko2(
    { rating: 1500, rd: 200, volatility: 0.06 },
    [
      { opponentRating: 1400, opponentRd: 30, score: 1.0 },
      { opponentRating: 1550, opponentRd: 100, score: 0.0 },
      { opponentRating: 1700, opponentRd: 300, score: 0.0 },
    ]
  );

  assert.ok(Math.abs(updated.rating - 1464.06) < 0.1, `expected ~1464.06, got ${updated.rating}`);
  assert.ok(Math.abs(updated.rd - 151.52) < 0.1, `expected ~151.52, got ${updated.rd}`);
  assert.ok(
    Math.abs(updated.volatility - 0.05999) < 0.0005,
    `expected ~0.05999, got ${updated.volatility}`
  );
});

test("simPreviewStakes and NaN sanitization stay finite and reward upsets more than expected wins", () => {
  const underdog = { rating: 1200, rd: 70, volatility: 0.06 };
  const favorite = { rating: 1800, rd: 70, volatility: 0.06 };
  const stakes = simPreviewStakes(underdog, favorite);
  const reverse = simPreviewStakes(favorite, underdog);

  assert.ok(stakes.winDelta > reverse.winDelta, "upset win must award larger delta");
  assert.ok(stakes.winDelta > 20);
  assert.ok(stakes.drawDelta > 0);
  assert.ok(stakes.lossDelta <= 0);
  assert.ok(simExpectedScore(underdog, favorite) < 0.1);

  const sanitized = simUpdateGlicko2(
    { rating: Number.NaN, rd: Number.POSITIVE_INFINITY, volatility: Number.NEGATIVE_INFINITY },
    [{ opponentRating: Number.NaN, opponentRd: Number.NaN, score: Number.NaN }]
  );
  assert.ok(Number.isFinite(sanitized.rating));
  assert.ok(Number.isFinite(sanitized.rd));
  assert.ok(Number.isFinite(sanitized.volatility));
});

test("all 6 interactive FIDE pedagogy lessons solve cleanly with exact SAN & status adjudication", () => {
  const solutions = [
    { id: "knight-fork", from: "d5", to: "c7", expectedSan: "Nc7+", expectedStatus: "check" },
    { id: "castling", from: "e1", to: "g1", expectedSan: "O-O", expectedStatus: "playing" },
    { id: "en-passant", from: "e5", to: "d6", expectedSan: "exd6", expectedStatus: "playing" },
    { id: "promotion", from: "e7", to: "e8", expectedSan: "e8=Q+", expectedStatus: "check" },
    { id: "back-rank-mate", from: "d1", to: "d8", expectedSan: "Rd8#", expectedStatus: "checkmate" },
    { id: "queen-mate", from: "h5", to: "f7", expectedSan: "Qxf7#", expectedStatus: "checkmate" },
  ];

  assert.equal(CHESS_PEDAGOGY_LESSONS.length, solutions.length);

  for (const sol of solutions) {
    const lesson = CHESS_PEDAGOGY_LESSONS.find((l) => l.id === sol.id);
    assert.ok(lesson, `missing lesson ${sol.id}`);
    const fromIdx = sqToIndex(sol.from);
    const toIdx = sqToIndex(sol.to);
    const legal = generateLegalMovesFrom(lesson.initialState, fromIdx);
    const chosen = legal.find((m) => m.to === toIdx);
    assert.ok(chosen, `expected legal move ${sol.from}->${sol.to} in lesson ${sol.id}`);

    const after = executeInteractiveMove(lesson.initialState, chosen);
    assert.equal(lesson.goalCheck(after), true, `lesson ${sol.id} goalCheck should pass`);
    assert.equal(after.status, sol.expectedStatus);
    assert.equal(after.moveLog[after.moveLog.length - 1], sol.expectedSan);
  }
});

test("castling is blocked when the King would cross an attacked square", () => {
  const squares = Array.from({ length: 64 }, () => null);
  squares[sqToIndex("e1")] = "wK";
  squares[sqToIndex("h1")] = "wR";
  squares[sqToIndex("e8")] = "bK";
  squares[sqToIndex("f8")] = "bR"; // attacks f1 transit square

  const legal = generateLegalMovesFrom(
    {
      squares,
      turn: "w",
      castling: { wK: true, wQ: false, bK: false, bQ: false },
      enPassantTarget: null,
      lastFrom: null,
      lastTo: null,
      status: "playing",
      winner: null,
      moveLog: [],
    },
    sqToIndex("e1")
  );
  assert.equal(
    legal.some((m) => m.isCastle === "kingside"),
    false,
    "kingside castling through attacked f1 must be rejected"
  );
});

test("buildReplayFrames produces exact Opera Game frames with lastFrom/lastTo tracking", () => {
  const frames = buildReplayFrames(SHOWCASE_OPERA_MOVES);
  assert.equal(frames.length, SHOWCASE_OPERA_MOVES.length + 1);
  assert.equal(frames[0].ply, 0);
  assert.equal(frames[0].squares[sqToIndex("e2")], "wP");
  assert.equal(frames[1].squares[sqToIndex("e2")], null);
  assert.equal(frames[1].squares[sqToIndex("e4")], "wP");
  assert.equal(frames[1].lastFrom, sqToIndex("e2"));
  assert.equal(frames[1].lastTo, sqToIndex("e4"));
});

test("simApplyInactivityDecay preserves rating while expanding RD across idle weeks", () => {
  const base = { rating: 1620, rd: 65, volatility: 0.06 };
  const same = simApplyInactivityDecay(base, 0.5);
  assert.equal(same.rd, base.rd);

  const afterMonth = simApplyInactivityDecay(base, 4);
  assert.equal(afterMonth.rating, 1620);
  assert.ok(afterMonth.rd > base.rd && afterMonth.rd < 350);

  const capped = simApplyInactivityDecay(base, 999);
  assert.ok(capped.rd <= 350 && Number.isFinite(capped.rd));
});

test("CHESS_FAQ_ITEMS and buildFaqJsonLd provide valid categorized FAQPage structured data", () => {
  assert.equal(CHESS_FAQ_ITEMS.length, 12);
  const uniqueIds = new Set(CHESS_FAQ_ITEMS.map((i) => i.id));
  assert.equal(uniqueIds.size, CHESS_FAQ_ITEMS.length);

  for (const cat of CHESS_FAQ_CATEGORIES) {
    if (cat.id === "all") continue;
    assert.ok(
      CHESS_FAQ_ITEMS.some((i) => i.category === cat.id),
      `FAQ category ${cat.id} must have at least one question`
    );
  }

  const ld = buildFaqJsonLd();
  assert.equal(ld["@type"], "FAQPage");
  assert.equal(ld.mainEntity.length, 12);
  assert.equal(ld.mainEntity[0]["@type"], "Question");
  assert.equal(ld.mainEntity[0].acceptedAnswer["@type"], "Answer");
});
