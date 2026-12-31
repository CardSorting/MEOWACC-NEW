// [LAYER: UI]
'use client';

import { useState } from 'react';
import type { ModelRankingEntry } from '../../rankings/types';

type PersonaKey = 'flow' | 'strict_ci' | 'local_first' | 'token_mill';

const PERSONAS: Record<
  PersonaKey,
  {
    label: string;
    summary: string;
    weights: { ship: number; cache: number; speed: number; parallel: number; friction: number };
    isTokenMill?: boolean;
  }
> = {
  flow: {
    label: 'Daily Flow (MEOW/ACC)',
    summary: 'Balances verified shipping, fast median turns, cache reuse, and low interruption.',
    weights: { ship: 30, cache: 20, speed: 20, parallel: 15, friction: 15 },
  },
  strict_ci: {
    label: 'Production CI First',
    summary: 'Heavily rewards verified diffs that pass checks on the first try with zero rollbacks.',
    weights: { ship: 50, cache: 10, speed: 10, parallel: 10, friction: 20 },
  },
  local_first: {
    label: 'Fast Local & Low Cost',
    summary: 'Prioritizes fast median response, prompt cache discipline, and predictable ergonomics.',
    weights: { ship: 20, cache: 30, speed: 30, parallel: 10, friction: 10 },
  },
  token_mill: {
    label: 'Raw Token Volume',
    summary: 'Ignores outcomes, speed, and friction—crowns whichever model burns the most tokens.',
    weights: { ship: 0, cache: 0, speed: 0, parallel: 0, friction: 0 },
    isTokenMill: true,
  },
};

function scoreWithPersona(row: ModelRankingEntry, p: PersonaKey): number {
  const persona = PERSONAS[p];
  if (persona.isTokenMill) {
    return row.total_prompt_tokens + row.total_completion_tokens;
  }
  const w = persona.weights;
  const shipNorm = row.score_breakdown.verified_ship_pts / 30;
  const cacheNorm = row.score_breakdown.cache_discipline_pts / 20;
  const speedNorm = row.score_breakdown.responsiveness_pts / 20;
  const dagNorm = row.score_breakdown.dag_parallelism_pts / 15;
  const fricNorm = row.score_breakdown.low_friction_pts / 15;
  const raw =
    shipNorm * w.ship +
    cacheNorm * w.cache +
    speedNorm * w.speed +
    dagNorm * w.parallel +
    fricNorm * w.friction;
  return raw * row.sample_confidence + 50 * (1 - row.sample_confidence);
}

export function MetricGuide({ rankings }: { rankings: ModelRankingEntry[] }) {
  const [cacheHitPct, setCacheHitPct] = useState(85);
  const [rounds, setRounds] = useState(2);
  const [persona, setPersona] = useState<PersonaKey>('flow');

  // Interactive cost-per-100-verified-lines model ($3/M input, $0.30/M cached, $15/M output)
  const promptPerRound = 16000;
  const outputPerRound = 650;
  const verifiedLines = 60;

  // Baseline 1-round "list-price" expectation
  const baselineTurnCost =
    (promptPerRound * 3.0) / 1_000_000 + (outputPerRound * 15.0) / 1_000_000;
  const baselinePer100 = (baselineTurnCost / verifiedLines) * 100;

  // Actual multi-round cost with cache hit rate
  const totalPrompt = promptPerRound * rounds;
  const cachedTokens =
    rounds > 1 ? Math.round((totalPrompt - promptPerRound) * (cacheHitPct / 100)) : 0;
  const uncachedTokens = totalPrompt - cachedTokens;
  const totalOutput = outputPerRound * rounds;
  const turnCostUsd =
    (uncachedTokens * 3.0) / 1_000_000 +
    (cachedTokens * 0.3) / 1_000_000 +
    (totalOutput * 15.0) / 1_000_000;
  const tokensPerLine = Math.round((totalPrompt + totalOutput) / verifiedLines);
  const costPer100Lines = (turnCostUsd / verifiedLines) * 100;
  const multiplier = costPer100Lines / baselinePer100;
  const maxBarCost = 1.05;
  const baselineBarPct = Math.min(100, (baselinePer100 / maxBarCost) * 100);
  const actualBarPct = Math.min(100, (costPer100Lines / maxBarCost) * 100);

  const rankedForPersona = [...rankings]
    .map((r) => ({ row: r, score: scoreWithPersona(r, persona) }))
    .sort((a, b) => b.score - a.score)
    .slice(0, 3);

  return (
    <section className="pedagogy-section" aria-labelledby="guide-title">
      <div className="section-inner">
        <div className="pedagogy-intro">
          <h2 id="guide-title" className="studio-h2">
            Two mental models for reading any coding benchmark.
          </h2>
          <p className="studio-sub">
            Raw token volume and list price per million tokens are the easiest numbers to
            publish—and the easiest way to pick the wrong model. Stress-test the two levers that
            govern real shipping economics below.
          </p>
        </div>

        {/* Mental Model 1: Prompt Cache & Tokens per Verified Line */}
        <article className="chapter">
          <div className="chapter__prose">
            <h3>Price per million tokens is a mirage.</h3>
            <p>
              In multi-turn coding, the same repository context gets resent on every round. A model
              that keeps prompt cache reuse high and finishes in two rounds costs a fraction of a
              &ldquo;cheaper&rdquo; model that breaks cache and loops nine times to land the same
              60-line diff.
            </p>
            <div className="takehome-box">
              <strong>Take-home:</strong> Measure <strong>Tokens per Verified Line</strong> and{' '}
              <strong>Prompt Cache Hit %</strong>—never list price per million tokens in isolation.
            </div>
          </div>

          <div className="ink-plate lab-plate">
            <div className="lab-plate__head">
              <div className="seg-inline" role="group" aria-label="Cost cliff presets">
                <button
                  type="button"
                  className={cacheHitPct === 85 && rounds === 2 ? 'is-active' : ''}
                  onClick={() => {
                    setCacheHitPct(85);
                    setRounds(2);
                  }}
                >
                  Ship-First (85% · 2r)
                </button>
                <button
                  type="button"
                  className={cacheHitPct === 5 && rounds === 9 ? 'is-active' : ''}
                  onClick={() => {
                    setCacheHitPct(5);
                    setRounds(9);
                  }}
                >
                  Token Mill (5% · 9r)
                </button>
              </div>
              <code className="lab-metric">{multiplier.toFixed(1)}× list price</code>
            </div>

            <div className="calc-controls">
              <div className="calc-slider">
                <div className="calc-slider__head">
                  <label htmlFor="cache-slider">Prompt Cache Hit Rate</label>
                  <code>{cacheHitPct}%</code>
                </div>
                <input
                  id="cache-slider"
                  type="range"
                  min={0}
                  max={90}
                  step={5}
                  value={cacheHitPct}
                  onChange={(e) => setCacheHitPct(Number(e.target.value))}
                  className="race-range"
                />
              </div>

              <div className="calc-slider">
                <div className="calc-slider__head">
                  <label htmlFor="rounds-slider">Rounds to Ship 60 Verified Lines</label>
                  <code>{rounds} rounds</code>
                </div>
                <input
                  id="rounds-slider"
                  type="range"
                  min={1}
                  max={10}
                  step={1}
                  value={rounds}
                  onChange={(e) => setRounds(Number(e.target.value))}
                  className="race-range"
                />
              </div>
            </div>

            <div className="cost-bars" aria-label="List price versus true shipped cost comparison">
              <div className="cost-bar-row">
                <div className="cost-bar-row__head">
                  <span>1-round list-price expectation</span>
                  <code>${baselinePer100.toFixed(3)} / 100 lines</code>
                </div>
                <div className="cost-bar-track">
                  <span className="cost-bar-fill cost-bar-fill--base" style={{ width: `${baselineBarPct}%` }} />
                </div>
              </div>
              <div className="cost-bar-row">
                <div className="cost-bar-row__head">
                  <span>True multi-round shipped cost</span>
                  <code>${costPer100Lines.toFixed(3)} / 100 lines</code>
                </div>
                <div className="cost-bar-track">
                  <span
                    className={`cost-bar-fill ${multiplier >= 3 ? 'cost-bar-fill--cliff' : 'cost-bar-fill--good'}`}
                    style={{ width: `${actualBarPct}%` }}
                  />
                </div>
              </div>
            </div>

            <dl className="calc-outputs">
              <div>
                <dt>Tokens / Verified Line</dt>
                <dd>{tokensPerLine.toLocaleString()}</dd>
              </div>
              <div>
                <dt>Cost / 100 Verified Lines</dt>
                <dd>${costPer100Lines.toFixed(3)}</dd>
              </div>
              <div>
                <dt>Total Prompt Tokens</dt>
                <dd>
                  {(totalPrompt / 1000).toFixed(0)}K ({Math.round((cachedTokens / totalPrompt) * 100)}% cached)
                </dd>
              </div>
            </dl>
            <p className="lab-foot">
              Illustrative model at $3/M input, $0.30/M cached, $15/M output. Toggle{' '}
              <code>Token Mill</code> above or drag rounds to <code>9</code> to watch the cost cliff
              form at the exact same list price.
            </p>
          </div>
        </article>

        {/* Mental Model 2: Challenge Our Ranking Formula */}
        <article className="chapter chapter--flip">
          <div className="chapter__prose">
            <h3>Challenge our weights. See who rises.</h3>
            <p>
              No single number fits every team. A ranking is only worth trusting when its weights
              are transparent and you can stress-test what it rewards. Pick a priority below to
              re-weight the exact same cohort in real time—and compare it against raw token volume.
            </p>
            <div className="takehome-box">
              <strong>Take-home:</strong> The right model depends on your bottleneck—but across
              every serious engineering priority, verified shipping and low friction outrank raw
              token spend.
            </div>
          </div>

          <div className="ink-plate lab-plate">
            <div className="lab-plate__head">
              <div className="seg-inline seg-inline--wrap" role="group" aria-label="Scoring priority">
                {(Object.keys(PERSONAS) as PersonaKey[]).map((k) => (
                  <button
                    key={k}
                    type="button"
                    className={persona === k ? 'is-active' : ''}
                    onClick={() => setPersona(k)}
                  >
                    {PERSONAS[k].label}
                  </button>
                ))}
              </div>
            </div>

            <p className="lab-desc">{PERSONAS[persona].summary}</p>

            <ol className="persona-podium">
              {rankedForPersona.map(({ row, score }, i) => (
                <li key={`${row.provider}:${row.model}`} className="persona-row">
                  <span className="persona-rank">#{i + 1}</span>
                  <div className="persona-info">
                    <code>{row.model}</code>
                    <span>
                      {row.archetype} · {Math.round(row.verified_ship_rate * 100)}% shipped ·{' '}
                      {(row.turn_latency.p50_ms / 1000).toFixed(1)}s p50
                    </span>
                  </div>
                  <code className="persona-score">
                    {PERSONAS[persona].isTokenMill
                      ? `${(score / 1_000_000).toFixed(2)}M tok`
                      : `${score.toFixed(1)} pts`}
                  </code>
                </li>
              ))}
            </ol>

            {!PERSONAS[persona].isTokenMill && (
              <p className="lab-foot">
                Active weights: Ship <code>{PERSONAS[persona].weights.ship}</code> · Cache{' '}
                <code>{PERSONAS[persona].weights.cache}</code> · Speed{' '}
                <code>{PERSONAS[persona].weights.speed}</code> · Parallel{' '}
                <code>{PERSONAS[persona].weights.parallel}</code> · Friction{' '}
                <code>{PERSONAS[persona].weights.friction}</code> (sample-confidence weighted).
              </p>
            )}
          </div>
        </article>
      </div>
    </section>
  );
}
