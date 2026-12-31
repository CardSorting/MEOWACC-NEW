// [LAYER: UI]
'use client';

import { useEffect, useState } from 'react';
import { readCachedAccountSettings } from '../../auth/useAuthSession';
import type { QuarterlyOpsStatement } from '../../ops/types';

type BillPart = 'productive' | 'waste' | 'local';

function fmtMoney(val: number): string {
  return `$${val.toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
}

function fmtWholeUsd(val: number): string {
  return `$${Math.round(val).toLocaleString('en-US')}`;
}

export function InvestmentProof({ statement }: { statement: QuarterlyOpsStatement }) {
  const [hourlyRate, setHourlyRate] = useState(110);
  const [minsSavedPerEdit, setMinsSavedPerEdit] = useState(3.0);
  const [activePart, setActivePart] = useState<BillPart>('productive');

  useEffect(() => {
    const cached = readCachedAccountSettings();
    if (cached.blended_eng_rate_usd >= 30 && cached.blended_eng_rate_usd <= 500) {
      setHourlyRate(cached.blended_eng_rate_usd);
    }
  }, []);

  const metered = statement.total_metered_api_usd;
  const shipped = statement.verified_shipped_turns;
  const prodPer100 =
    metered > 0 ? (statement.productive_compute_usd / metered) * 100 : 100;
  const wastePer100 = Math.max(0, 100 - prodPer100);

  // Zero-guesswork break-even math: exact minutes saved per verified edit required to cover API spend
  const breakEvenMins =
    shipped > 0 && metered > 0 ? ((metered / hourlyRate) * 60) / shipped : 0;
  const breakEvenSecs = Math.round(breakEvenMins * 60);
  const marginMultiple =
    breakEvenMins > 0 ? minsSavedPerEdit / breakEvenMins : shipped > 0 ? 99 : 0;

  // Transparent sensitivity projection strictly at user-chosen inputs
  const impliedGrossValue = (shipped * minsSavedPerEdit * hourlyRate) / 60;
  const impliedNetValue = impliedGrossValue - metered;

  const maxBarMins = Math.max(minsSavedPerEdit, breakEvenMins, 1);
  const breakEvenBarPct = Math.min(100, (breakEvenMins / maxBarMins) * 100);
  const assumedBarPct = Math.min(100, (minsSavedPerEdit / maxBarMins) * 100);

  const partDetail: Record<BillPart, string> = {
    productive: `${fmtMoney(statement.productive_compute_usd)} (${prodPer100.toFixed(1)}%) funded verified diffs that passed checks and shipped cleanly across ${shipped.toLocaleString()} turns.`,
    waste: `${fmtMoney(statement.failure_waste_usd)} (${wastePer100.toFixed(1)}%) was lost to rolled-back turns, retry loops, or cache-miss re-prefills. Reducing this directly cuts API OPEX without slowing engineers.`,
    local: `${statement.local_zero_cost_turns.toLocaleString()} additional turns executed on local hardware at $0.0000 variable API cost—expanding output without adding a cent to your provider invoice.`,
  };

  return (
    <section id="proof" className="proof-section" aria-labelledby="proof-title">
      <div className="section-inner">
        <div className="proof-layout">
          <div className="proof-prose">
            <h2 id="proof-title" className="studio-h2">
              Don&apos;t trust magic ROI claims. Stress-test your break-even floor.
            </h2>
            <p className="studio-sub">
              Most AI dashboards invent hidden productivity multipliers. MEOW/ACC separates hard
              measured facts (metered OPEX, verified lines shipped, measured wait time) from your
              own sensitivity assumptions—so finance and engineering can verify the exact break-even
              threshold on a napkin.
            </p>

            {/* Visual $100 Bill Anatomy */}
            <div className="bill-anatomy">
              <div className="bill-anatomy__head">
                <h3>Where every $100 of metered API spend went</h3>
                <code>{statement.period_label}</code>
              </div>

              <div className="bill-bar" role="tablist" aria-label="Anatomy of $100 API spend">
                <button
                  type="button"
                  role="tab"
                  aria-selected={activePart === 'productive'}
                  className={`bill-seg bill-seg--prod ${activePart === 'productive' ? 'is-active' : ''}`}
                  style={{ width: `${Math.max(prodPer100, 8)}%` }}
                  onClick={() => setActivePart('productive')}
                >
                  <span>${prodPer100.toFixed(0)} Shipped</span>
                </button>
                {wastePer100 > 0.5 && (
                  <button
                    type="button"
                    role="tab"
                    aria-selected={activePart === 'waste'}
                    className={`bill-seg bill-seg--waste ${activePart === 'waste' ? 'is-active' : ''}`}
                    style={{ width: `${Math.max(wastePer100, 12)}%` }}
                    onClick={() => setActivePart('waste')}
                  >
                    <span>${wastePer100.toFixed(0)} Waste</span>
                  </button>
                )}
              </div>

              <div className="bill-pills">
                <button
                  type="button"
                  className={activePart === 'productive' ? 'is-active' : ''}
                  onClick={() => setActivePart('productive')}
                >
                  ${prodPer100.toFixed(1)} Productive Code
                </button>
                <button
                  type="button"
                  className={activePart === 'waste' ? 'is-active' : ''}
                  onClick={() => setActivePart('waste')}
                >
                  ${wastePer100.toFixed(1)} Failure Waste Tax
                </button>
                <button
                  type="button"
                  className={activePart === 'local' ? 'is-active' : ''}
                  onClick={() => setActivePart('local')}
                >
                  +{statement.local_zero_cost_turns.toLocaleString()} Local ($0)
                </button>
              </div>
              <p className="bill-explain">{partDetail[activePart]}</p>
            </div>

            {statement.guardrails.length > 0 && (
              <div className="guardrail-box" aria-label="Automated FinOps guardrails">
                <h3>Active Governance Guardrails ({statement.guardrails.length})</h3>
                <ul className="guardrail-list">
                  {statement.guardrails.map((g) => (
                    <li
                      key={`${g.kind}-${g.headline}`}
                      className={`guardrail-item guardrail-item--${g.severity === 'warn' ? 'warn' : 'info'}`}
                    >
                      <strong>{g.headline}</strong>
                      <span>{g.action}</span>
                    </li>
                  ))}
                </ul>
              </div>
            )}
          </div>

          <div className="ink-plate proof-plate">
            <div className="proof-plate__head">
              <div>
                <h3 className="proof-plate__title">CFO Investment-Thesis Stress Test</h3>
                <p className="proof-plate__sub">
                  Set your own engineering cost and skeptical time-saved floor. Watch the margin of
                  safety.
                </p>
              </div>
              <span className="margin-badge">
                {shipped > 0 && metered > 0
                  ? `${marginMultiple.toFixed(1)}× safety margin`
                  : 'Zero metered spend'}
              </span>
            </div>

            <div className="proof-presets" role="group" aria-label="Sensitivity presets">
              <button
                type="button"
                className={minsSavedPerEdit === 1 ? 'is-active' : ''}
                onClick={() => setMinsSavedPerEdit(1)}
              >
                Ultra-Skeptical (1 min)
              </button>
              <button
                type="button"
                className={minsSavedPerEdit === 3 ? 'is-active' : ''}
                onClick={() => setMinsSavedPerEdit(3)}
              >
                Conservative (3 min)
              </button>
              <button
                type="button"
                className={minsSavedPerEdit === 8 ? 'is-active' : ''}
                onClick={() => setMinsSavedPerEdit(8)}
              >
                Complex Refactor (8 min)
              </button>
            </div>

            <div className="proof-sliders">
              <div className="proof-slider">
                <div className="proof-slider__head">
                  <label htmlFor="cfo-rate">Blended Loaded Engineering Rate</label>
                  <code>${hourlyRate} / hr</code>
                </div>
                <input
                  id="cfo-rate"
                  type="range"
                  min={60}
                  max={200}
                  step={10}
                  value={hourlyRate}
                  onChange={(e) => setHourlyRate(Number(e.target.value))}
                  className="proof-range"
                />
              </div>

              <div className="proof-slider">
                <div className="proof-slider__head">
                  <label htmlFor="cfo-mins">Your Assumed Time Saved / Verified Edit</label>
                  <code>{minsSavedPerEdit.toFixed(1)} min</code>
                </div>
                <input
                  id="cfo-mins"
                  type="range"
                  min={0.5}
                  max={10}
                  step={0.5}
                  value={minsSavedPerEdit}
                  onChange={(e) => setMinsSavedPerEdit(Number(e.target.value))}
                  className="proof-range"
                />
              </div>
            </div>

            <div className="be-bars" aria-label="Break-even threshold versus your assumption">
              <div className="be-bar-row">
                <div className="be-bar-row__head">
                  <span>Exact break-even threshold (pays for 100% of API OPEX)</span>
                  <code>
                    {breakEvenMins > 0
                      ? `${breakEvenMins.toFixed(2)} min (${breakEvenSecs}s) / edit`
                      : '0s (local / $0)'}
                  </code>
                </div>
                <div className="be-bar-track">
                  <span
                    className="be-bar-fill be-bar-fill--floor"
                    style={{ width: `${Math.max(breakEvenBarPct, 4)}%` }}
                  />
                </div>
              </div>
              <div className="be-bar-row">
                <div className="be-bar-row__head">
                  <span>Your selected assumption</span>
                  <code>{minsSavedPerEdit.toFixed(1)} min / edit</code>
                </div>
                <div className="be-bar-track">
                  <span
                    className={`be-bar-fill ${marginMultiple >= 2 ? 'be-bar-fill--safe' : 'be-bar-fill--tight'}`}
                    style={{ width: `${assumedBarPct}%` }}
                  />
                </div>
              </div>
            </div>

            <dl className="proof-outputs">
              <div>
                <dt>Hard Fact · Cost / 100 Lines</dt>
                <dd>
                  {statement.cost_per_100_verified_lines_usd != null
                    ? fmtMoney(statement.cost_per_100_verified_lines_usd)
                    : '$0.00'}
                </dd>
              </div>
              <div>
                <dt>Hard Fact · Measured Wait</dt>
                <dd>{statement.measured_wait_hours.toFixed(1)} hrs</dd>
              </div>
              <div>
                <dt>Sensitivity · Implied Net Value</dt>
                <dd className={impliedNetValue >= 0 ? 'val-good' : 'val-warn'}>
                  {impliedNetValue >= 0
                    ? `+${fmtWholeUsd(impliedNetValue)}`
                    : fmtWholeUsd(impliedNetValue)}
                </dd>
              </div>
            </dl>

            <p className="proof-foot">
              Across <code>{shipped.toLocaleString()}</code> verified shipped edits in{' '}
              <code>{statement.period_label}</code>, your{' '}
              <code>{fmtMoney(metered)}</code> API invoice breaks even if each edit saves just{' '}
              <code>{breakEvenSecs} seconds</code> at <code>${hourlyRate}/hr</code>. Zero hidden
              constants.
            </p>
          </div>
        </div>
      </div>
    </section>
  );
}
