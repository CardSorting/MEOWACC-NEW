// [LAYER: UI]
'use client';

import { useEffect, useState } from 'react';
import { Icon } from '@/components/Icon';
import { rankingProviderFactory } from '@/rankings/factory';
import type { DataSourceMode, TurnStorySnapshot } from '@/rankings/types';

function fmtSec(ms: number): string {
  return ms >= 1000 ? `${(ms / 1000).toFixed(1)}s` : `${ms}ms`;
}

function fmtTokens(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(2)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}K`;
  return String(n);
}

type StageKey = 'llm' | 'tools' | 'cas' | 'approval';

const STAGE_EXPLAINERS: Record<StageKey, { label: string; desc: string }> = {
  llm: {
    label: 'Model Wait',
    desc: 'Time spent waiting on the model provider. High prompt-cache reuse and fewer retry rounds shrink this immediately.',
  },
  tools: {
    label: 'Local Tools',
    desc: 'File reads, edits, searches, and tests. Parallel fan-out and deduplicated reads keep tool execution crisp.',
  },
  cas: {
    label: 'Checkpoints',
    desc: 'Automatic content-addressed workspace snapshots before edits so every turn is safely undoable in milliseconds.',
  },
  approval: {
    label: 'Approvals',
    desc: 'Time paused waiting for human confirmation on shell commands or risky mutations.',
  },
};

interface WaterfallRaceProps {
  champion: TurnStorySnapshot;
  tokenMill: TurnStorySnapshot;
  mode: DataSourceMode;
}

export function WaterfallRace({ champion, tokenMill, mode }: WaterfallRaceProps) {
  const maxMs = Math.max(champion.duration_ms, tokenMill.duration_ms, 1000);
  const [cursorMs, setCursorMs] = useState(maxMs);
  const [playing, setPlaying] = useState(false);
  const [activeStage, setActiveStage] = useState<StageKey>('llm');

  useEffect(() => {
    setCursorMs(maxMs);
    setPlaying(false);
  }, [maxMs]);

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
    const resolved = rankingProviderFactory.resolveModel(turn.provider, turn.model);

    return (
      <div className={`race-track race-track--${kind}`}>
        <div className="race-track__head">
          <div>
            <div className="race-track__title">
              <span
                className="rk-prov-mono rk-prov-mono--xs"
                style={{
                  backgroundColor: resolved.providerAccent.bg,
                  borderColor: resolved.providerAccent.border,
                  color: resolved.providerAccent.text,
                }}
                aria-hidden="true"
              >
                {resolved.providerMonogram}
              </span>
              <span>
                {heading} · {resolved.modelLabel}
              </span>
              <code className="race-track__model">
                {turn.provider}/{turn.model}
              </code>
            </div>
            <p className="race-track__sub">{tokenRankNote}</p>
          </div>
          <div className="race-track__outcome">
            <span className={`race-pill race-pill--${kind === 'champion' ? 'ship' : 'fail'}`}>
              {!finished
                ? `Running · ${fmtSec(visibleMs)}`
                : kind === 'champion'
                  ? `Shipped +${turn.lines_added}/-${turn.lines_removed} in ${fmtSec(turn.duration_ms)}`
                  : `${turn.outcome.replace('_', ' ')} · ${fmtTokens(turn.total_tokens)} tok in ${fmtSec(turn.duration_ms)}`}
            </span>
          </div>
        </div>

        <div className="race-bar" role="presentation">
          <span
            className={`race-seg race-seg--llm ${activeStage === 'llm' ? 'is-active' : ''}`}
            style={{ width: `${Math.max(llmPct, totalPct > 0 ? 1.5 : 0)}%` }}
            onMouseEnter={() => setActiveStage('llm')}
            onClick={() => setActiveStage('llm')}
            title={`Model Wait: ${fmtSec(turn.llm_wait_ms)}`}
          />
          {toolPct > 0 && (
            <span
              className={`race-seg race-seg--tools ${activeStage === 'tools' ? 'is-active' : ''}`}
              style={{ width: `${toolPct}%` }}
              onMouseEnter={() => setActiveStage('tools')}
              onClick={() => setActiveStage('tools')}
              title={`Local Tools: ${fmtSec(turn.tool_exec_ms)}`}
            />
          )}
          {casPct > 0 && (
            <span
              className={`race-seg race-seg--cas ${activeStage === 'cas' ? 'is-active' : ''}`}
              style={{ width: `${Math.max(casPct, 0.8)}%` }}
              onMouseEnter={() => setActiveStage('cas')}
              onClick={() => setActiveStage('cas')}
              title={`Checkpoints: ${fmtSec(turn.cas_ms)}`}
            />
          )}
          {appPct > 0 && (
            <span
              className={`race-seg race-seg--approval ${activeStage === 'approval' ? 'is-active' : ''}`}
              style={{ width: `${appPct}%` }}
              onMouseEnter={() => setActiveStage('approval')}
              onClick={() => setActiveStage('approval')}
              title={`Approvals: ${fmtSec(turn.approval_wait_ms)}`}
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
            <dd>
              {Math.round(turn.kv_cache_hit_rate * 100)}% ({turn.prefix_status})
            </dd>
          </div>
          <div>
            <dt>Rounds</dt>
            <dd>
              {turn.llm_rounds}× · {turn.retries} retries
            </dd>
          </div>
          <div>
            <dt>Parallel Tools</dt>
            <dd>
              {turn.max_parallel_tools}× wide · {turn.coalesced_reads} deduped
            </dd>
          </div>
          <div>
            <dt>Honest Cost</dt>
            <dd>
              {turn.billing_kind === 'metered' && turn.estimated_usd != null
                ? `$${turn.estimated_usd.toFixed(4)}`
                : turn.billing_kind === 'local_no_bill'
                  ? '$0.00 (local)'
                  : turn.billing_kind === 'subscription'
                    ? 'subscription'
                    : 'unpriced'}
            </dd>
          </div>
        </dl>
      </div>
    );
  };

  const speedup = (tokenMill.duration_ms / Math.max(champion.duration_ms, 1)).toFixed(1);
  const tokenRatio = (tokenMill.total_tokens / Math.max(champion.total_tokens, 1)).toFixed(1);

  return (
    <section className="ink-plate race-plate" aria-label="Real HEAV3NS-MICRO turn waterfall contrast">
      <div className="race-plate__top">
        <div>
          <h2 className="race-plate__heading">Fastest Verified Ship vs. Heaviest Turn.</h2>
          <p className="race-plate__sub">
            {mode === 'live'
              ? 'Measured directly from live HEAV3NS-MICRO workspace turn receipts.'
              : 'Measured directly from the published HEAV3NS-MICRO telemetry snapshot.'}
          </p>
        </div>
        <div className="race-controls">
          <button type="button" className="btn btn--ultra race-play" onClick={togglePlay}>
            <Icon name={playing ? 'pause' : 'play'} size={15} />
            <span>{playing ? 'Pause' : cursorMs >= maxMs ? 'Replay race' : 'Resume'}</span>
          </button>
        </div>
      </div>

      <div className="race-scrubber">
        <label htmlFor="waterfall-scrub" className="race-scrubber__label">
          Wall clock <code>{fmtSec(cursorMs)}</code> / <code>{fmtSec(maxMs)}</code>
        </label>
        <input
          id="waterfall-scrub"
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
          champion,
          'champion',
          'Verified Ship Turn',
          `Real HEAV3NS-MICRO turn (${fmtTokens(champion.total_tokens)} tokens) · ${speedup}× faster wall clock`,
        )}
        {renderTrack(
          tokenMill,
          'mill',
          'Heaviest Token Turn',
          `Burned ${tokenRatio}× more tokens (${fmtTokens(tokenMill.total_tokens)}) across ${tokenMill.llm_rounds} rounds`,
        )}
      </div>

      <div className="race-legend">
        <div className="race-legend__pills" role="tablist" aria-label="Waterfall latency stages">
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
              <span>{STAGE_EXPLAINERS[key].label}</span>
            </button>
          ))}
        </div>
        <p className="race-legend__explain" role="status">
          <strong>{STAGE_EXPLAINERS[activeStage].label}:</strong>{' '}
          {STAGE_EXPLAINERS[activeStage].desc}
        </p>
      </div>
    </section>
  );
}
