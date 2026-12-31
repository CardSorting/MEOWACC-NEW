// [LAYER: UI]
'use client';

import { useEffect, useState } from 'react';
import type { ModelRankingEntry } from '../../rankings/types';

function projectWorkday(row: ModelRankingEntry, turnsPerDay: number) {
  const scale = turnsPerDay / Math.max(row.workday_40_turns.turns_per_day, 1);
  const waitMins = row.workday_40_turns.total_wait_minutes * scale;
  const shipped = Math.round(row.verified_ship_rate * turnsPerDay);
  const interruptions = Math.round((row.ergonomic_friction_per_100_turns / 100) * turnsPerDay);
  const dailyUsd =
    row.workday_40_turns.estimated_daily_usd != null
      ? row.workday_40_turns.estimated_daily_usd * scale
      : null;
  const billingLabel =
    dailyUsd != null
      ? `$${dailyUsd.toFixed(2)} / day`
      : row.local_no_bill_turns === row.turns
        ? '$0.00 (local)'
        : row.subscription_turns === row.turns
          ? 'subscription'
          : 'unpriced';
  return { waitMins, shipped, interruptions, dailyUsd, billingLabel };
}

export function WorkdayComparator({ rankings }: { rankings: ModelRankingEntry[] }) {
  const [leftIdx, setLeftIdx] = useState(0);
  const [rightIdx, setRightIdx] = useState(Math.max(rankings.length - 1, 0));
  const [turnsPerDay, setTurnsPerDay] = useState(40);

  useEffect(() => {
    if (typeof window === 'undefined' || rankings.length < 2) return;
    const params = new URLSearchParams(window.location.search);
    const modelA = params.get('a')?.toLowerCase();
    const modelB = params.get('b')?.toLowerCase();
    if (modelA) {
      const idxA = rankings.findIndex((r) => r.model.toLowerCase() === modelA);
      if (idxA >= 0) setLeftIdx(idxA);
    }
    if (modelB) {
      const idxB = rankings.findIndex((r) => r.model.toLowerCase() === modelB);
      if (idxB >= 0) setRightIdx(idxB);
    }
  }, [rankings]);

  if (rankings.length < 2) return null;

  const modelA = rankings[Math.min(leftIdx, rankings.length - 1)];
  const modelB = rankings[Math.min(rightIdx, rankings.length - 1)];
  const a = projectWorkday(modelA, turnsPerDay);
  const b = projectWorkday(modelB, turnsPerDay);

  const waitSavedMins = b.waitMins - a.waitMins;
  const annualHoursSaved = (Math.abs(waitSavedMins) * 240) / 60;
  const shippedDiff = a.shipped - b.shipped;
  const frictionDiff = b.interruptions - a.interruptions;

  return (
    <section className="workday-section" aria-labelledby="workday-title">
      <div className="section-inner">
        <div className="workday-layout">
          <div className="workday-intro">
            <h2 id="workday-title" className="studio-h2">
              Translate rankings into your actual workday.
            </h2>
            <p className="studio-sub">
              Nobody feels a &ldquo;2.4 second median&rdquo; on a chart. You feel{' '}
              <strong>minutes lost staring at a spinner</strong>, broken edits you have to undo, and
              whether a model respects your flow across forty turns a day. Put any two models side by
              side below.
            </p>

            <div className="hero-stories-strip" aria-label="Three industry truths">
              <article>
                <h3>The Busy-Work Illusion</h3>
                <p>
                  Raw token leaderboards treat a model that loops 9 times and fails checks as{' '}
                  <strong>4× more popular</strong> than one that ships cleanly in 2 rounds.
                </p>
              </article>
              <article>
                <h3>The Local Blind Spot</h3>
                <p>
                  Cloud token brokers cannot see local models delivering sub-200 ms first tokens at{' '}
                  <strong>$0.00</strong> with zero data leaving the laptop.
                </p>
              </article>
              <article>
                <h3>The Tail-Spike Tax</h3>
                <p>
                  A volatile <code>p95</code> freeze breaks flow far harder than a steady model that
                  streams 20 tokens/sec slower.
                </p>
              </article>
            </div>
          </div>

          <div className="ink-plate workday-plate">
            <div className="workday-pickers">
              <div className="picker-group">
                <label htmlFor="compare-a">Model A</label>
                <select
                  id="compare-a"
                  value={Math.min(leftIdx, rankings.length - 1)}
                  onChange={(e) => setLeftIdx(Number(e.target.value))}
                >
                  {rankings.map((r, i) => (
                    <option key={`${r.provider}:${r.model}`} value={i}>
                      #{r.rank_zenith} {r.model} ({r.archetype})
                    </option>
                  ))}
                </select>
              </div>
              <span className="picker-vs" aria-hidden="true">vs</span>
              <div className="picker-group">
                <label htmlFor="compare-b">Model B</label>
                <select
                  id="compare-b"
                  value={Math.min(rightIdx, rankings.length - 1)}
                  onChange={(e) => setRightIdx(Number(e.target.value))}
                >
                  {rankings.map((r, i) => (
                    <option key={`${r.provider}:${r.model}`} value={i}>
                      #{r.rank_zenith} {r.model} ({r.archetype})
                    </option>
                  ))}
                </select>
              </div>
            </div>

            <div className="workday-slider">
              <div className="calc-slider__head">
                <label htmlFor="turns-day-slider">Your coding turns per workday</label>
                <code>{turnsPerDay} turns / day</code>
              </div>
              <input
                id="turns-day-slider"
                type="range"
                min={10}
                max={100}
                step={5}
                value={turnsPerDay}
                onChange={(e) => setTurnsPerDay(Number(e.target.value))}
                className="race-range"
              />
            </div>

            <div className="workday-verdict">
              <p>
                Choosing <code>{modelA.model}</code> over <code>{modelB.model}</code> for{' '}
                <code>{turnsPerDay}</code> daily turns{' '}
                {waitSavedMins >= 0 ? (
                  <>
                    gives back <strong>{waitSavedMins.toFixed(1)} min/day</strong> (
                    <code>{annualHoursSaved.toFixed(0)} hrs/yr</code>)
                  </>
                ) : (
                  <>
                    adds <strong>{Math.abs(waitSavedMins).toFixed(1)} min/day</strong> of waiting
                  </>
                )}
                , lands{' '}
                <strong>
                  {shippedDiff >= 0 ? `+${shippedDiff}` : shippedDiff} verified edits/day
                </strong>
                , and avoids{' '}
                <strong>
                  {frictionDiff >= 0 ? frictionDiff : 0} flow interruptions
                </strong>
                .
              </p>
            </div>

            <div className="workday-compare-grid">
              <div className="wd-col">
                <div className="wd-col__head">
                  <code>{modelA.model}</code>
                  <span className={`pred-pill pred-pill--${modelA.predictability_grade}`}>
                    {modelA.predictability_grade} ({modelA.tail_jitter_ratio.toFixed(1)}× p95/p50)
                  </span>
                </div>
                <dl className="wd-metrics">
                  <div>
                    <dt>Daily Waiting</dt>
                    <dd>{a.waitMins.toFixed(1)} min</dd>
                  </div>
                  <div>
                    <dt>Verified Edits</dt>
                    <dd>{a.shipped} / {turnsPerDay}</dd>
                  </div>
                  <div>
                    <dt>Interruptions</dt>
                    <dd>{a.interruptions}</dd>
                  </div>
                  <div>
                    <dt>Honest Cost</dt>
                    <dd>{a.billingLabel}</dd>
                  </div>
                </dl>
              </div>

              <div className="wd-col">
                <div className="wd-col__head">
                  <code>{modelB.model}</code>
                  <span className={`pred-pill pred-pill--${modelB.predictability_grade}`}>
                    {modelB.predictability_grade} ({modelB.tail_jitter_ratio.toFixed(1)}× p95/p50)
                  </span>
                </div>
                <dl className="wd-metrics">
                  <div>
                    <dt>Daily Waiting</dt>
                    <dd>{b.waitMins.toFixed(1)} min</dd>
                  </div>
                  <div>
                    <dt>Verified Edits</dt>
                    <dd>{b.shipped} / {turnsPerDay}</dd>
                  </div>
                  <div>
                    <dt>Interruptions</dt>
                    <dd>{b.interruptions}</dd>
                  </div>
                  <div>
                    <dt>Honest Cost</dt>
                    <dd>{b.billingLabel}</dd>
                  </div>
                </dl>
              </div>
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}
