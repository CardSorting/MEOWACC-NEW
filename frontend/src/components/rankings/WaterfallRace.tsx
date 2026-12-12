// [LAYER: UI]
'use client';

import { useEffect, useState } from 'react';
import { Icon } from '@/components/Icon';
import {
  SYNTHETIC_HERO_SCENARIOS,
  type HeroScenarioKey,
  type TurnStorySnapshot,
} from '@/rankings/types';
import type { DataSourceMode } from '@/rankings/useTelemetryRankings';

type StageKey = 'llm' | 'tools' | 'cas' | 'approval';

const STAGE_EXPLAINERS: Record<StageKey, { label: string; detail: string }> = {
  llm: {
    label: 'Model Wait',
    detail:
      'Time spent waiting on prompt prefill and token generation. Breaking prompt cache forces full re-prefill on every round, multiplying wall-clock latency.',
  },
  tools: {
    label: 'Tool Execution',
    detail:
      'File reads, searches, edits, and test commands. Running non-conflicting reads in parallel and avoiding duplicate lookups cuts tool wait dramatically.',
  },
  cas: {
    label: 'Safety Checkpoints',
    detail:
      'Automatic before-and-after workspace snapshots (~85 ms) that make every edit inspectable and one-click reversible.',
  },
  approval: {
    label: 'Approval Wait',
    detail:
      'Time paused awaiting human confirmation on sensitive actions. Clear permission defaults keep safe edits moving while protecting destructive commands.',
  },
};

const SCENARIO_ORDER: HeroScenarioKey[] = ['bugfix', 'refactor', 'testloop'];

function fmtSec(ms: number): string {
  return ms >= 1000 ? `${(ms / 1000).toFixed(1)}s` : `${ms}ms`;
}

function fmtTokens(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(2)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}K`;
  return String(n);
}

interface WaterfallRaceProps {
  champion: TurnStorySnapshot;
  tokenMill: TurnStorySnapshot;
  mode: DataSourceMode;
}

export function WaterfallRace({ champion, tokenMill, mode }: WaterfallRaceProps) {
  const [scenarioKey, setScenarioKey] = useState<HeroScenarioKey>('bugfix');
  const scenario = SYNTHETIC_HERO_SCENARIOS[scenarioKey];
  const showingLivePair = mode === 'live' && scenarioKey === 'bugfix';
  const activeChampion = showingLivePair ? champion : scenario.champion;
  const activeMill = showingLivePair ? tokenMill : scenario.tokenMill;

  const maxMs = Math.max(activeChampion.duration_ms, activeMill.duration_ms, 1000);
  const [cursorMs, setCursorMs] = useState(maxMs);
  const [playing, setPlaying] = useState(false);
  const [activeStage, setActiveStage] = useState<StageKey>('llm');

  useEffect(() => {
    setCursorMs(maxMs);
    setPlaying(false);
  }, [maxMs, scenarioKey]);

  useEffect(() => {
    if (!playing) return;
    let raf = 0;
    const startWall = performance.now();
    const startCursor = cursorMs >= maxMs ? 0 : cursorMs;
    const playbackMs = 3600;
    const step = (now: number) => {
      const elapsed = now - startWall;
      const next = Math.min(maxMs, startCursor + (elapsed / playbackMs) * maxMs);
      setCursorMs(Math.round(next));
      if (next < maxMs) {
        raf = requestAnimationFrame(step);
      } else {
        setPlaying(false);
      }
    };
    raf = requestAnimationFrame(step);
    return () => cancelAnimationFrame(raf);
  }, [playing, maxMs]); // eslint-disable-line react-hooks/exhaustive-deps

  const togglePlay = () => {
    if (!playing && cursorMs >= maxMs) {
      setCursorMs(0);
    }
    setPlaying((p) => !p);
  };

  const renderTrack = (
    turn: TurnStorySnapshot,
    kind: 'champion' | 'mill',
    heading: string,
    tokenRankNote: string,
  ) => {
    const visibleMs = Math.min(cursorMs, turn.duration_ms);
    const totalPct = (visibleMs / maxMs) * 100;
    const denom = Math.max(turn.duration_ms, 1);
    const llmPct = (turn.llm_wait_ms / denom) * totalPct;
    const toolPct = (turn.tool_exec_ms / denom) * totalPct;
    const casPct = (turn.cas_ms / denom) * totalPct;
    const appPct = (turn.approval_wait_ms / denom) * totalPct;
    const finished = cursorMs >= turn.duration_ms;

    return (
      <div className={`race-track race-track--${kind}`}>
        <div className="race-track__head">
          <div>
            <div className="race-track__title">
              <span>{heading}</span>
              <code className="race-track__model">{turn.model}</code>
            </div>
            <p className="race-track__sub">{tokenRankNote}</p>
          </div>
          <div className="race-track__outcome">
            <span className={`race-pill race-pill--${kind === 'champion' ? 'ship' : 'fail'}`}>
              {finished
                ? kind === 'champion'
                  ? `Shipped +${turn.lines_added}/-${turn.lines_removed} in ${fmtSec(turn.duration_ms)}`
                  : `Rolled back · 0 shipped at ${fmtSec(turn.duration_ms)}`
                : `Running · ${fmtSec(visibleMs)}`}
            </span>
          </div>
        </div>

        <div
          className="race-bar"
          role="img"
          aria-label={`${heading} latency waterfall (${fmtSec(turn.duration_ms)})`}
        >
          <button
            type="button"
            className={`race-seg race-seg--llm ${activeStage === 'llm' ? 'is-active' : ''}`}
            style={{ width: `${Math.max(llmPct, visibleMs > 0 ? 1.5 : 0)}%` }}
            onClick={() => setActiveStage('llm')}
            title={`Model Wait: ${fmtSec(turn.llm_wait_ms)}`}
            aria-label={`Inspect Model Wait (${fmtSec(turn.llm_wait_ms)})`}
          />
          <button
            type="button"
            className={`race-seg race-seg--tools ${activeStage === 'tools' ? 'is-active' : ''}`}
            style={{ width: `${Math.max(toolPct, visibleMs > 0 && turn.tool_exec_ms > 0 ? 1.2 : 0)}%` }}
            onClick={() => setActiveStage('tools')}
            title={`Tool Exec: ${fmtSec(turn.tool_exec_ms)}`}
            aria-label={`Inspect Tool Execution (${fmtSec(turn.tool_exec_ms)})`}
          />
          {turn.cas_ms > 0 && (
            <button
              type="button"
              className={`race-seg race-seg--cas ${activeStage === 'cas' ? 'is-active' : ''}`}
              style={{ width: `${Math.max(casPct, visibleMs > 0 ? 0.9 : 0)}%` }}
              onClick={() => setActiveStage('cas')}
              title={`Safety Checkpoint: ${fmtSec(turn.cas_ms)}`}
              aria-label={`Inspect Safety Checkpoint (${fmtSec(turn.cas_ms)})`}
            />
          )}
          {turn.approval_wait_ms > 0 && (
            <button
              type="button"
              className={`race-seg race-seg--approval ${activeStage === 'approval' ? 'is-active' : ''}`}
              style={{ width: `${Math.max(appPct, visibleMs > 0 ? 0.9 : 0)}%` }}
              onClick={() => setActiveStage('approval')}
              title={`Approval Wait: ${fmtSec(turn.approval_wait_ms)}`}
              aria-label={`Inspect Approval Wait (${fmtSec(turn.approval_wait_ms)})`}
            />
          )}
        </div>

        <dl className="race-facts">
          <div>
            <dt>Tokens</dt>
            <dd>{fmtTokens(turn.total_tokens)}</dd>
          </div>
          <div>
            <dt>Prompt Cache</dt>
            <dd>{Math.round(turn.kv_cache_hit_rate * 100)}% ({turn.prefix_status})</dd>
          </div>
          <div>
            <dt>Rounds</dt>
            <dd>{turn.llm_rounds}× · {turn.retries} retries</dd>
          </div>
          <div>
            <dt>Parallel Tools</dt>
            <dd>{turn.max_parallel_tools}× wide · {turn.coalesced_reads} deduped</dd>
          </div>
          <div>
            <dt>Honest Cost</dt>
            <dd>
              {turn.billing_kind === 'metered' && turn.estimated_usd != null
                ? `$${turn.estimated_usd.toFixed(3)}`
                : turn.billing_kind}
            </dd>
          </div>
        </dl>
      </div>
    );
  };

  const speedup = (activeMill.duration_ms / Math.max(activeChampion.duration_ms, 1)).toFixed(1);
  const tokenRatio = (activeMill.total_tokens / Math.max(activeChampion.total_tokens, 1)).toFixed(1);

  return (
    <section className="ink-plate race-plate" aria-label="Interactive turn waterfall race">
      <div className="race-plate__top">
        <div>
          <h2 className="race-plate__heading">{scenario.headline}</h2>
          <p className="race-plate__sub">
            {showingLivePair
              ? 'Live contrast measured directly from incoming verified turns.'
              : `${scenario.taskSummary} (Lab Replay · Synthetic contrast)`}
          </p>
        </div>
        <div className="race-controls">
          <button type="button" className="btn btn--ultra race-play" onClick={togglePlay}>
            <Icon name={playing ? 'pause' : 'play'} size={15} />
            <span>{playing ? 'Pause' : cursorMs >= maxMs ? 'Replay race' : 'Resume'}</span>
          </button>
        </div>
      </div>

      <div className="race-scenarios" role="tablist" aria-label="Developer workflow scenario">
        {SCENARIO_ORDER.map((key) => (
          <button
            key={key}
            type="button"
            role="tab"
            aria-selected={scenarioKey === key}
            className={`race-scenario-btn ${scenarioKey === key ? 'is-active' : ''}`}
            onClick={() => setScenarioKey(key)}
          >
            {SYNTHETIC_HERO_SCENARIOS[key].label}
          </button>
        ))}
      </div>

      <div className="race-scrubber">
        <label htmlFor="race-time" className="race-scrubber__label">
          Wall clock <code>{fmtSec(cursorMs)}</code> / <code>{fmtSec(maxMs)}</code>
        </label>
        <input
          id="race-time"
          type="range"
          min={0}
          max={maxMs}
          step={100}
          value={cursorMs}
          onChange={(e) => {
            setPlaying(false);
            setCursorMs(Number(e.target.value));
          }}
          className="race-range"
        />
      </div>

      <div className="race-tracks">
        {renderTrack(
          activeChampion,
          'champion',
          'Verified Velocity Turn',
          `Buried on token charts (${fmtTokens(activeChampion.total_tokens)} tokens) · ${speedup}× faster wall clock`,
        )}
        {renderTrack(
          activeMill,
          'mill',
          'The Token Mill Turn',
          `Crowned #1 on raw token volume (${tokenRatio}× more tokens burned) · CI failed & undone`,
        )}
      </div>

      <div className="race-legend">
        <div className="race-legend__pills" role="tablist" aria-label="Waterfall stages">
          {(Object.keys(STAGE_EXPLAINERS) as StageKey[]).map((key) => (
            <button
              key={key}
              type="button"
              role="tab"
              aria-selected={activeStage === key}
              className={`legend-pill legend-pill--${key} ${activeStage === key ? 'is-active' : ''}`}
              onClick={() => setActiveStage(key)}
            >
              <span className="legend-dot" aria-hidden="true" />
              {STAGE_EXPLAINERS[key].label}
            </button>
          ))}
        </div>
        <p className="race-legend__explain">{STAGE_EXPLAINERS[activeStage].detail}</p>
      </div>
    </section>
  );
}
