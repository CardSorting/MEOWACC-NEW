// [LAYER: UI]
'use client';

import { useCallback, useEffect, useMemo, useState } from 'react';
import Link from 'next/link';
import {
  CHESS_PEDAGOGY_LESSONS,
  executeInteractiveMove,
  generateLegalMovesFrom,
  indexToSq,
  type InteractiveBoardState,
} from '../../chess/schemas/interactiveChess';
import { AstralStarIcon, ShieldCheckIcon } from './ChessEmblems';

type AudiencePath = 'new-to-chess' | 'chess-player' | 'first-timer';

const AUDIENCE_GUIDES: Record<
  AudiencePath,
  { label: string; headline: string; guidance: string; recommendedLessonIdx: number }
> = {
  'new-to-chess': {
    label: 'Developer New to Chess',
    headline: 'Learn pieces by clicking — zero terminology wall',
    guidance:
      'Think of chess like a deterministic state machine on an 8×8 grid. Click the glowing White piece below to inspect its legal moves, test a Knight fork, castle your King, and deliver checkmate.',
    recommendedLessonIdx: 0,
  },
  'chess-player': {
    label: 'Chess Player New to MEOW/ACC',
    headline: 'Real FIDE rules, Glicko-2 pools, and zero paywalls',
    guidance:
      'MEOW/ACC is a native macOS engineering studio that houses a full server-authoritative chess federation. Test FIDE Art. 9.2.2 en passant below or jump straight to Bullet/Blitz/Rapid ladders.',
    recommendedLessonIdx: 2,
  },
  'first-timer': {
    label: 'First Time to Both',
    headline: 'Start with one move — discover the rest as you play',
    guidance:
      'Click the softly pulsing White piece on the board, then click a gold destination dot. Every lesson explains what you are looking at, what it means, and what happens when you play it.',
    recommendedLessonIdx: 4,
  },
};

export function ChessInteractiveBoardLab() {
  const [audience, setAudience] = useState<AudiencePath>('new-to-chess');
  const [lessonIdx, setLessonIdx] = useState<number>(0);
  const [history, setHistory] = useState<InteractiveBoardState[]>([
    CHESS_PEDAGOGY_LESSONS[0].initialState,
  ]);
  const [selectedSq, setSelectedSq] = useState<number | null>(null);
  const [completedIds, setCompletedIds] = useState<ReadonlySet<string>>(new Set());

  const lesson = CHESS_PEDAGOGY_LESSONS[lessonIdx] ?? CHESS_PEDAGOGY_LESSONS[0];
  const guide = AUDIENCE_GUIDES[audience];
  const boardState = history[history.length - 1] ?? lesson.initialState;
  const canUndo = history.length > 1;

  const legalMoves = useMemo(
    () => (selectedSq !== null ? generateLegalMovesFrom(boardState, selectedSq) : []),
    [boardState, selectedSq]
  );
  const legalByTarget = useMemo(
    () => new Map(legalMoves.map((m) => [m.to, m])),
    [legalMoves]
  );

  // Highlight the focus piece on turn 0 before the visitor clicks anything
  const focusHintSq = useMemo(() => {
    if (selectedSq !== null || canUndo) return null;
    const idx = boardState.squares.findIndex((p) => p === lesson.pieceFocus);
    return idx >= 0 ? idx : null;
  }, [boardState.squares, lesson.pieceFocus, selectedSq, canUndo]);

  const isSolved = lesson.goalCheck(boardState);
  const triedNonGoalMove = canUndo && !isSolved;

  const selectLesson = useCallback((idx: number) => {
    const next = CHESS_PEDAGOGY_LESSONS[idx] ?? CHESS_PEDAGOGY_LESSONS[0];
    setLessonIdx(idx);
    setHistory([next.initialState]);
    setSelectedSq(null);
  }, []);

  const handleUndo = useCallback(() => {
    setHistory((prev) => (prev.length > 1 ? prev.slice(0, -1) : prev));
    setSelectedSq(null);
  }, []);

  // Keyboard ergonomics: Escape deselects, Backspace/Cmd+Z undoes last move
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return;
      if (e.key === 'Escape' && selectedSq !== null) {
        setSelectedSq(null);
      } else if ((e.key === 'Backspace' || (e.key.toLowerCase() === 'z' && (e.metaKey || e.ctrlKey))) && canUndo) {
        e.preventDefault();
        handleUndo();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [selectedSq, canUndo, handleUndo]);

  const handleAudienceChange = (path: AudiencePath) => {
    setAudience(path);
    selectLesson(AUDIENCE_GUIDES[path].recommendedLessonIdx);
  };

  const handleSquareClick = (idx: number) => {
    if (isSolved || boardState.status === 'checkmate' || boardState.status === 'stalemate') {
      return;
    }

    const chosenMove = legalByTarget.get(idx);
    if (chosenMove) {
      const nextState = executeInteractiveMove(boardState, chosenMove);
      setHistory((prev) => [...prev, nextState]);
      setSelectedSq(null);
      if (lesson.goalCheck(nextState)) {
        setCompletedIds((prev) => new Set([...prev, lesson.id]));
      }
      return;
    }

    const piece = boardState.squares[idx];
    if (piece && piece[0] === boardState.turn) {
      setSelectedSq((curr) => (curr === idx ? null : idx));
    } else {
      setSelectedSq(null);
    }
  };

  const lastSan = boardState.moveLog[boardState.moveLog.length - 1] ?? null;

  return (
    <section id="interactive-chess-lab" className="cw-section">
      <div className="cw-shell">
        <div className="cw-heading-row">
          <div>
            <h2 className="cw-h2">Interactive Board Lab — Learn by Moving</h2>
            <p className="cw-lead" style={{ marginTop: 6 }}>
              Click the highlighted White piece to inspect legal squares, test FIDE rules hands-on,
              and watch live algebraic notation respond immediately.
            </p>
          </div>
          <span className="cw-mono" style={{ fontSize: 11.5, color: '#e8c987' }}>
            Local Interactive Chess Lab · {completedIds.size}/{CHESS_PEDAGOGY_LESSONS.length} cleared
          </span>
        </div>

        {/* Progressive Audience Selector */}
        <div className="cw-audience-bar" role="tablist" aria-label="Choose your starting path">
          {(Object.keys(AUDIENCE_GUIDES) as AudiencePath[]).map((key) => {
            const active = audience === key;
            return (
              <button
                key={key}
                type="button"
                role="tab"
                aria-selected={active}
                onClick={() => handleAudienceChange(key)}
                className={`cw-audience-tab${active ? ' cw-audience-tab--active' : ''}`}
              >
                <span style={{ fontWeight: 700, fontSize: 13 }}>{AUDIENCE_GUIDES[key].label}</span>
                <span style={{ fontSize: 11.5, color: active ? '#e8c987' : '#8e86ab' }}>
                  {AUDIENCE_GUIDES[key].headline}
                </span>
              </button>
            );
          })}
        </div>

        <p style={{ margin: '0 0 18px', fontSize: 13.5, color: '#c5bedb', lineHeight: 1.58 }}>
          {guide.guidance}
        </p>

        {/* Lesson Pills */}
        <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', marginBottom: 16 }}>
          {CHESS_PEDAGOGY_LESSONS.map((item, idx) => {
            const active = idx === lessonIdx;
            const done = completedIds.has(item.id);
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => selectLesson(idx)}
                className={`cw-btn-mini${active ? ' cw-btn-mini--live' : ''}`}
              >
                <span className="cw-mono" style={{ color: done ? '#34d399' : '#e8c987' }}>
                  {done ? '✓' : item.number}
                </span>
                <span>{item.title}</span>
              </button>
            );
          })}
        </div>

        <div className="cw-lab-grid cw-astral-panel cw-astral-panel--gold">
          {/* Interactive 8x8 Board */}
          <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 12 }}>
            <div className="cw-interactive-board" role="grid" aria-label={`Interactive chess lesson: ${lesson.title}`}>
              {boardState.squares.map((piece, idx) => {
                const row = Math.floor(idx / 8);
                const col = idx % 8;
                const isLight = (row + col) % 2 === 0;
                const isSelected = selectedSq === idx;
                const isHint = focusHintSq === idx;
                const legalMove = legalByTarget.get(idx);
                const isLast = idx === boardState.lastFrom || idx === boardState.lastTo;
                const sqName = indexToSq(idx);

                return (
                  <button
                    key={idx}
                    type="button"
                    onClick={() => handleSquareClick(idx)}
                    aria-label={`${sqName}${piece ? ` ${piece}` : ''}${legalMove ? ' legal move' : ''}`}
                    className={[
                      'cw-sq',
                      'cw-sq--interactive',
                      isLight ? 'cw-sq--light' : 'cw-sq--dark',
                      isLast ? 'cw-sq--last' : '',
                      isHint ? 'cw-sq--hint' : '',
                      isSelected ? 'cw-sq--selected' : '',
                      legalMove ? (legalMove.isCapture ? 'cw-sq--capture' : 'cw-sq--legal') : '',
                    ]
                      .filter(Boolean)
                      .join(' ')}
                  >
                    {col === 0 && (
                      <span className="cw-coord cw-coord--rank cw-mono">{8 - row}</span>
                    )}
                    {row === 7 && (
                      <span className="cw-coord cw-coord--file cw-mono">
                        {String.fromCharCode(97 + col)}
                      </span>
                    )}
                    {piece && (
                      <img src={`/chess/pieces/${piece}.webp`} alt="" width={44} height={44} />
                    )}
                    {legalMove && !legalMove.isCapture && <span className="cw-legal-dot" />}
                  </button>
                );
              })}
            </div>

            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', width: '100%', maxWidth: 384, gap: 8, flexWrap: 'wrap' }}>
              <span className="cw-mono" style={{ fontSize: 12, color: '#e8c987' }}>
                {boardState.status === 'checkmate'
                  ? '1–0 · CHECKMATE'
                  : boardState.status === 'check'
                    ? 'CHECK!'
                    : `${boardState.turn === 'w' ? 'White' : 'Black'} to move`}
                {boardState.moveLog.length > 0 ? ` · ${boardState.moveLog.join(' ')}` : ''}
              </span>
              <div style={{ display: 'flex', gap: 6 }}>
                {canUndo && (
                  <button type="button" onClick={handleUndo} className="cw-btn-mini">
                    ↩ Undo
                  </button>
                )}
                <button
                  type="button"
                  onClick={() => selectLesson(lessonIdx)}
                  className="cw-btn-mini"
                >
                  Reset
                </button>
              </div>
            </div>
          </div>

          {/* 3-Question Pedagogy Panel */}
          <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 10, flexWrap: 'wrap' }}>
              <h3 className="cw-h2" style={{ fontSize: '1.35rem' }}>
                {lesson.number}. {lesson.title}
              </h3>
              <span className="cw-mono" style={{ fontSize: 11.5, color: '#e8c987' }}>
                {lesson.difficulty}
              </span>
            </div>

            <div className="cw-pedagogy-card">
              <div className="cw-pedagogy-q">1. What am I looking at?</div>
              <p className="cw-pedagogy-a">{lesson.whatYouSee}</p>
            </div>

            <div className="cw-pedagogy-card">
              <div className="cw-pedagogy-q">2. What does it mean?</div>
              <p className="cw-pedagogy-a">{lesson.whatItMeans}</p>
            </div>

            <div className="cw-pedagogy-card">
              <div className="cw-pedagogy-q">3. What can I do with it?</div>
              <p className="cw-pedagogy-a">{lesson.whatToDo}</p>
            </div>

            {isSolved ? (
              <div className="cw-lab-success" role="status">
                <div style={{ display: 'flex', alignItems: 'center', gap: 8, color: '#34d399', fontWeight: 700, fontSize: 13.5 }}>
                  <ShieldCheckIcon size={16} color="#34d399" />
                  <span>Lesson Cleared!</span>
                </div>
                <p style={{ margin: '6px 0 0', fontSize: 13, color: '#f6f2ff', lineHeight: 1.52 }}>
                  {lesson.successMessage}
                </p>
                <div style={{ marginTop: 12, display: 'flex', gap: 8, flexWrap: 'wrap' }}>
                  {lessonIdx < CHESS_PEDAGOGY_LESSONS.length - 1 ? (
                    <button
                      type="button"
                      onClick={() => selectLesson(lessonIdx + 1)}
                      className="cw-btn-primary"
                      style={{ padding: '8px 14px', fontSize: 12.5 }}
                    >
                      Next Lesson ({CHESS_PEDAGOGY_LESSONS[lessonIdx + 1].title}) →
                    </button>
                  ) : (
                    <Link
                      href="/chess/leaderboard"
                      className="cw-btn-primary"
                      style={{ padding: '8px 14px', fontSize: 12.5 }}
                    >
                      Ready for Hall of Ranks →
                    </Link>
                  )}
                </div>
              </div>
            ) : triedNonGoalMove ? (
              <div className="cw-lab-nudge" role="status">
                <div style={{ fontSize: 13, color: '#f6f2ff', lineHeight: 1.5 }}>
                  <strong style={{ color: '#e8c987' }}>Legal move ({lastSan})!</strong> That move is
                  valid, though it does not complete this lesson’s objective yet. Undo and try:{' '}
                  <span className="cw-mono" style={{ color: '#e8c987' }}>{lesson.goalHint}</span>
                </div>
                <div style={{ marginTop: 10, display: 'flex', gap: 8 }}>
                  <button
                    type="button"
                    onClick={handleUndo}
                    className="cw-btn-primary"
                    style={{ padding: '7px 13px', fontSize: 12.5 }}
                  >
                    ↩ Undo &amp; Try Again
                  </button>
                </div>
              </div>
            ) : (
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 10, flexWrap: 'wrap', paddingTop: 4 }}>
                <span className="cw-mono" style={{ fontSize: 12, color: '#e8c987', display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                  <AstralStarIcon size={10} color="#e8c987" />
                  Hint: {lesson.goalHint}
                </span>
                <button
                  type="button"
                  onClick={() => selectLesson((lessonIdx + 1) % CHESS_PEDAGOGY_LESSONS.length)}
                  className="cw-btn-mini"
                >
                  Skip to Next →
                </button>
              </div>
            )}
          </div>
        </div>
      </div>
    </section>
  );
}
