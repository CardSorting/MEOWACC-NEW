// [LAYER: UI]
'use client';

import { useEffect, useState } from 'react';
import Link from 'next/link';
import { Icon } from '@/components/Icon';
import type {
  DataTier,
  ModelRunEconomics,
  OrgEconomicsResponse,
  SavedOrgPortfolio,
} from '@/rankings/types';

type AnalyzerTab = 'frontier' | 'simulator';

const QUADRANT_LABELS: Record<string, string> = {
  efficiency_leader: 'Efficiency Leader',
  premium_performer: 'Premium Heavyweight',
  local_value: 'Local Value',
  spend_trap: 'Spend Trap',
};

function fmtUsd(val: number | null | undefined, digits = 3): string {
  if (val == null) return 'subscription';
  if (val === 0) return '$0.0000 (local)';
  return `$${val.toFixed(digits)}`;
}

function fmtCompactUsd(val: number): string {
  const abs = Math.abs(val);
  if (abs >= 1_000_000) return `$${(val / 1_000_000).toFixed(2)}M`;
  if (abs >= 1_000) return `$${Math.round(val).toLocaleString()}`;
  return `$${val.toFixed(0)}`;
}

interface OrgCostAnalyzerProps {
  economics: OrgEconomicsResponse;
  tier: DataTier;
  serverEnforced: boolean;
  watchlist: string[];
  portfolios: SavedOrgPortfolio[];
  onToggleWatch: (model: string) => void;
  onSavePortfolio: (portfolio: Omit<SavedOrgPortfolio, 'id' | 'savedAt'>) => void;
  onTierPreviewChange: (tier: DataTier) => void;
}

export function OrgCostAnalyzer({
  economics,
  tier,
  serverEnforced,
  watchlist,
  portfolios,
  onToggleWatch,
  onSavePortfolio,
  onTierPreviewChange,
}: OrgCostAnalyzerProps) {
  const models = economics.models;
  const isProDesk = tier === 'pro_desk';
  const [tab, setTab] = useState<AnalyzerTab>('frontier');
  const [selectedModel, setSelectedModel] = useState<string>(models[0]?.model ?? '');

  // Org Budget & Blended Routing Simulator controls
  const [engineers, setEngineers] = useState(25);
  const [turnsPerDay, setTurnsPerDay] = useState(40);
  const defaultBaseline =
    models.find((m) => m.efficiency_quadrant === 'spend_trap' && m.cost_per_run_usd != null && m.cost_per_run_usd > 0)?.model ??
    models.find((m) => m.cost_per_run_usd != null && m.cost_per_run_usd > 0)?.model ??
    models[models.length - 1]?.model ??
    '';
  const [baselineModelName, setBaselineModelName] = useState(defaultBaseline);
  const [localOffloadPct, setLocalOffloadPct] = useState(40);
  const [savedNotice, setSavedNotice] = useState<string | null>(null);

  useEffect(() => {
    if (typeof window === 'undefined' || models.length === 0) return;
    const requested = new URLSearchParams(window.location.search).get('model')?.toLowerCase();
    if (requested) {
      const hit = models.find((m) => m.model.toLowerCase() === requested);
      if (hit) {
        setSelectedModel(hit.model);
        return;
      }
    }
    if (!models.some((m) => m.model === selectedModel)) {
      setSelectedModel(models[0].model);
    }
  }, [models, selectedModel]);

  useEffect(() => {
    if (models.length > 0 && !models.some((m) => m.model === baselineModelName)) {
      const nextBase =
        models.find((m) => m.efficiency_quadrant === 'spend_trap' && m.cost_per_run_usd != null && m.cost_per_run_usd > 0)?.model ??
        models.find((m) => m.cost_per_run_usd != null && m.cost_per_run_usd > 0)?.model ??
        models[models.length - 1].model;
      setBaselineModelName(nextBase);
    }
  }, [models, baselineModelName]);

  const activeModel: ModelRunEconomics | undefined =
    models.find((m) => m.model === selectedModel) ?? models[0];

  // Pick baseline, primary frontier leader, and local offload model from active cohort
  const baselineModel =
    models.find((m) => m.model === baselineModelName) ??
    models.find((m) => m.efficiency_quadrant === 'spend_trap') ??
    models[models.length - 1];
  const frontierLeader =
    models.find((m) => m.efficiency_quadrant === 'efficiency_leader' && m.billing_mode === 'metered') ??
    models[0];
  const localModel =
    models.find((m) => m.billing_mode === 'local_no_bill') ??
    models.find((m) => m.efficiency_quadrant === 'local_value') ??
    frontierLeader;

  // 22 workdays / month
  const monthlyRuns = engineers * turnsPerDay * 22;
  const baseCostPerRun = baselineModel?.cost_per_run_usd ?? 0.158;
  const baseShipRate = baselineModel?.verified_ship_rate ?? 0.692;
  const baseP50 = baselineModel?.p50_ms ?? 11800;

  const leaderCostPerRun = frontierLeader?.cost_per_run_usd ?? 0.015;
  const leaderShipRate = frontierLeader?.verified_ship_rate ?? 0.952;
  const leaderP50 = frontierLeader?.p50_ms ?? 2400;

  const localShipRate = localModel?.verified_ship_rate ?? 0.828;
  const localP50 = localModel?.p50_ms ?? 4900;

  const localFrac = localOffloadPct / 100;
  const leaderFrac = 1 - localFrac;

  const baselineMonthlySpend = monthlyRuns * baseCostPerRun;
  const baselineWasteSpend = baselineMonthlySpend * (1 - baseShipRate);
  const baselineShippedRuns = Math.round(monthlyRuns * baseShipRate);

  const blendedMonthlySpend = monthlyRuns * leaderFrac * leaderCostPerRun;
  const blendedShipRate = leaderFrac * leaderShipRate + localFrac * localShipRate;
  const blendedShippedRuns = Math.round(monthlyRuns * blendedShipRate);
  const blendedP50 = leaderFrac * leaderP50 + localFrac * localP50;

  const monthlySavingsUsd = Math.max(0, baselineMonthlySpend - blendedMonthlySpend);
  const annualSavingsUsd = monthlySavingsUsd * 12;
  const hoursReclaimedMonth = Math.max(
    0,
    ((baseP50 - blendedP50) * monthlyRuns) / 3_600_000,
  );
  const extraShippedRuns = Math.max(0, blendedShippedRuns - baselineShippedRuns);

  // SVG Efficient Frontier geometry: X = true cost per 100 shipped runs ($0..$160, log-compressed so $0..$150 stays legible), Y = velocity score (0..100)
  const W = 560;
  const H = 228;
  const PAD_L = 42;
  const PAD_R = 22;
  const PAD_T = 22;
  const PAD_B = 30;
  const plotW = W - PAD_L - PAD_R;
  const plotH = H - PAD_T - PAD_B;

  const costToX = (m: ModelRunEconomics): number => {
    // Use log1p compression over cost per 100 shipped runs so $0, $1.58, $22.90, and $150 all separate clearly!
    const raw =
      m.cost_per_shipped_run_usd != null
        ? m.cost_per_shipped_run_usd * 100
        : m.billing_mode === 'local_no_bill'
          ? 0
          : m.efficiency_quadrant === 'spend_trap'
            ? m.verified_ship_rate < 0.45
              ? 125
              : 32
            : m.billing_mode === 'subscription'
              ? 6.5
              : 2.2;
    const norm = Math.min(1, Math.log1p(raw) / Math.log1p(160));
    return PAD_L + norm * plotW;
  };

  const scoreToY = (score: number): number =>
    PAD_T + (1 - Math.max(0, Math.min(100, score)) / 100) * plotH;

  const handleSaveCurrentPortfolio = () => {
    const label = `${engineers} eng · ${100 - localOffloadPct}% ${frontierLeader?.model ?? 'leader'} / ${localOffloadPct}% local`;
    onSavePortfolio({
      name: label,
      engineers,
      turnsPerDay,
      baselineModel: baselineModel?.model ?? baselineModelName,
      localOffloadPct,
      annualSavingsUsd,
      hoursReclaimedMonth,
    });
    setSavedNotice(`Saved "${label}" to your terminal portfolio.`);
  };

  const trendingRising = models.filter((m) => m.trend_direction === 'rising');
  const spendTraps = models.filter((m) => m.efficiency_quadrant === 'spend_trap');

  return (
    <section id="economics" className="econ-section" aria-labelledby="econ-title">
      <div className="section-inner">
        <div className="econ-layout">
          <div className="econ-prose">
            <h2 id="econ-title" className="studio-h2">
              Stop paying a Failure Waste Tax. Route your org by shipped cost.
            </h2>
            <p className="studio-sub">
              Every rolled-back turn and broken prompt cache is an invisible tax on your monthly
              run rate. A model priced at <code>$0.42/run</code> that only ships 28% of turns
              actually costs <code>$1.50</code> per verified outcome—before counting the engineer
              waiting on nine retry loops.
            </p>

            <div className="econ-brief">
              <h3>Trending Signals for Decision Makers</h3>
              <ul className="econ-signals">
                {trendingRising.slice(0, 2).map((m) => (
                  <li key={m.model} className="econ-signal econ-signal--rise">
                    <div className="econ-signal__top">
                      <span className="trend-tag trend-tag--rise">Trending Up</span>
                      <code>{m.model}</code>
                      {isProDesk && m.trend_score_delta != null && (
                        <span className="signal-delta">+{m.trend_score_delta.toFixed(1)} pts</span>
                      )}
                    </div>
                    <p>{m.recommended_role}</p>
                  </li>
                ))}
                {spendTraps.slice(0, 1).map((m) => (
                  <li key={m.model} className="econ-signal econ-signal--trap">
                    <div className="econ-signal__top">
                      <span className="trend-tag trend-tag--trap">Spend Trap</span>
                      <code>{m.model}</code>
                      {isProDesk && m.failure_waste_tax_pct != null && (
                        <span className="signal-delta signal-delta--warn">
                          {Math.round(m.failure_waste_tax_pct)}% waste tax
                        </span>
                      )}
                    </div>
                    <p>{m.recommended_role}</p>
                  </li>
                ))}
              </ul>
            </div>

            <div className="takehome-box">
              <strong>Terminal-Only Intelligence:</strong> Org budget models and watchlists stay
              live inside MEOW/ACC—never dumped into stale CSVs—so your routing mix updates
              automatically whenever model speed or cache behavior shifts.
            </div>
          </div>

          <div className="ink-plate econ-plate">
            <div className="econ-plate__head">
              <div>
                <h3 className="econ-plate__title">
                  {tab === 'frontier'
                    ? 'Cost vs. Velocity Efficient Frontier'
                    : 'Org Budget & Blended Routing Simulator'}
                </h3>
                <p className="econ-plate__sub">
                  {tab === 'frontier'
                    ? 'Top-left models ship fast at minimal cost. Bottom-right models burn budget on retries.'
                    : 'Model monthly spend, failure waste eliminated, and engineering hours reclaimed.'}
                </p>
              </div>
              <div className="seg-inline" role="tablist" aria-label="Decision workbench view">
                <button
                  type="button"
                  role="tab"
                  aria-selected={tab === 'frontier'}
                  className={tab === 'frontier' ? 'is-active' : ''}
                  onClick={() => setTab('frontier')}
                >
                  Efficient Frontier
                </button>
                <button
                  type="button"
                  role="tab"
                  aria-selected={tab === 'simulator'}
                  className={tab === 'simulator' ? 'is-active' : ''}
                  onClick={() => setTab('simulator')}
                >
                  {!isProDesk && <Icon name="lock" size={11} />} Org Simulator
                </button>
              </div>
            </div>

            {tab === 'frontier' ? (
              <>
                {activeModel && (
                  <div className="econ-selected">
                    <div className="econ-selected__head">
                      <div>
                        <code>{activeModel.model}</code>
                        <span className={`quad-pill quad-pill--${activeModel.efficiency_quadrant}`}>
                          {QUADRANT_LABELS[activeModel.efficiency_quadrant] ?? activeModel.archetype}
                        </span>
                      </div>
                      {isProDesk && (
                        <button
                          type="button"
                          className={`watch-pin-btn ${watchlist.includes(activeModel.model) ? 'is-pinned' : ''}`}
                          onClick={() => onToggleWatch(activeModel.model)}
                        >
                          {watchlist.includes(activeModel.model)
                            ? 'Pinned to Watchlist'
                            : '+ Pin to Watchlist'}
                        </button>
                      )}
                    </div>

                    <dl className="econ-readout">
                      <div>
                        <dt>Velocity</dt>
                        <dd className="val-good">{activeModel.zenith_velocity_score.toFixed(1)}</dd>
                      </div>
                      <div>
                        <dt>Verified Ship</dt>
                        <dd>{Math.round(activeModel.verified_ship_rate * 100)}%</dd>
                      </div>
                      <div>
                        <dt>Cost / Run</dt>
                        <dd>
                          {isProDesk ? (
                            fmtUsd(activeModel.cost_per_run_usd)
                          ) : (
                            <span className="pro-inline-lock">
                              <Icon name="lock" size={11} /> Pro Desk
                            </span>
                          )}
                        </dd>
                      </div>
                      <div>
                        <dt>True Cost / Shipped</dt>
                        <dd className={activeModel.efficiency_quadrant === 'spend_trap' ? 'val-warn' : ''}>
                          {isProDesk ? (
                            fmtUsd(activeModel.cost_per_shipped_run_usd)
                          ) : (
                            <span className="pro-inline-lock">
                              <Icon name="lock" size={11} /> Pro Desk
                            </span>
                          )}
                        </dd>
                      </div>
                      <div>
                        <dt>Failure Waste Tax</dt>
                        <dd className={activeModel.efficiency_quadrant === 'spend_trap' ? 'val-warn' : ''}>
                          {isProDesk && activeModel.failure_waste_tax_pct != null ? (
                            `${Math.round(activeModel.failure_waste_tax_pct)}%`
                          ) : (
                            <span className="pro-inline-lock">
                              <Icon name="lock" size={11} /> Pro Desk
                            </span>
                          )}
                        </dd>
                      </div>
                    </dl>
                  </div>
                )}

                <div className="frontier-svg-wrap">
                  <svg
                    viewBox={`0 0 ${W} ${H}`}
                    className="frontier-svg"
                    role="img"
                    aria-label="Scatter plot comparing true cost per 100 shipped runs against Verified Velocity score"
                  >
                    {/* Quadrant dividers (score 70, mid-cost) */}
                    <line
                      x1={PAD_L}
                      x2={W - PAD_R}
                      y1={scoreToY(70)}
                      y2={scoreToY(70)}
                      className="frontier-divider"
                    />
                    <line
                      x1={PAD_L + plotW * 0.48}
                      x2={PAD_L + plotW * 0.48}
                      y1={PAD_T}
                      y2={PAD_T + plotH}
                      className="frontier-divider"
                    />

                    {/* Quadrant callouts */}
                    <text x={PAD_L + 8} y={PAD_T + 14} className="quad-label quad-label--good">
                      EFFICIENCY LEADERS
                    </text>
                    <text
                      x={W - PAD_R - 8}
                      y={PAD_T + 14}
                      textAnchor="end"
                      className="quad-label"
                    >
                      PREMIUM HEAVYWEIGHTS
                    </text>
                    <text x={PAD_L + 8} y={PAD_T + plotH - 8} className="quad-label">
                      LOCAL / VALUE
                    </text>
                    <text
                      x={W - PAD_R - 8}
                      y={PAD_T + plotH - 8}
                      textAnchor="end"
                      className="quad-label quad-label--warn"
                    >
                      SPEND TRAPS
                    </text>

                    {/* Axis labels */}
                    <text x={PAD_L - 8} y={PAD_T + 6} textAnchor="end" className="chart-axis">
                      100
                    </text>
                    <text x={PAD_L - 8} y={scoreToY(50) + 4} textAnchor="end" className="chart-axis">
                      50
                    </text>
                    <text x={PAD_L - 8} y={PAD_T + plotH} textAnchor="end" className="chart-axis">
                      0
                    </text>
                    <text x={PAD_L} y={H - 8} className="chart-axis">
                      $0 (Local)
                    </text>
                    <text x={W - PAD_R} y={H - 8} textAnchor="end" className="chart-axis">
                      Higher True Cost / 100 Shipped Runs →
                    </text>

                    {models.map((m) => {
                      const cx = costToX(m);
                      const cy = scoreToY(m.zenith_velocity_score);
                      const isSel = activeModel?.model === m.model;
                      const dotClass =
                        m.efficiency_quadrant === 'efficiency_leader'
                          ? 'fdot--leader'
                          : m.efficiency_quadrant === 'local_value'
                            ? 'fdot--local'
                            : 'fdot--trap';
                      const labelAnchor = cx > W - 150 ? 'end' : 'start';
                      const labelDx = cx > W - 150 ? -11 : 11;
                      return (
                        <g key={m.model}>
                          {isSel && (
                            <circle cx={cx} cy={cy} r={13} className="fdot-ring" />
                          )}
                          <circle
                            cx={cx}
                            cy={cy}
                            r={isSel ? 7.5 : 5.5}
                            className={`fdot ${dotClass}`}
                          />
                          <text
                            x={cx + labelDx}
                            y={cy + 4}
                            textAnchor={labelAnchor}
                            className={`fdot-label ${isSel ? 'is-selected' : ''}`}
                          >
                            {m.model}
                            {m.trend_direction === 'rising'
                              ? ' ↗'
                              : m.trend_direction === 'cooling'
                                ? ' ↘'
                                : ''}
                          </text>
                        </g>
                      );
                    })}
                  </svg>
                </div>

                <div className="frontier-picker" role="tablist" aria-label="Select model on frontier">
                  {models.map((m) => (
                    <button
                      key={m.model}
                      type="button"
                      role="tab"
                      aria-selected={activeModel?.model === m.model}
                      className={activeModel?.model === m.model ? 'is-active' : ''}
                      onClick={() => setSelectedModel(m.model)}
                    >
                      {m.model}
                    </button>
                  ))}
                </div>
              </>
            ) : isProDesk ? (
              <div className="sim-body">
                <div className="sim-presets" role="group" aria-label="Routing strategy presets">
                  <button
                    type="button"
                    className={localOffloadPct === 40 ? 'is-active' : ''}
                    onClick={() => setLocalOffloadPct(40)}
                  >
                    60/40 Blended
                  </button>
                  <button
                    type="button"
                    className={localOffloadPct === 0 ? 'is-active' : ''}
                    onClick={() => setLocalOffloadPct(0)}
                  >
                    100% Frontier Speed
                  </button>
                  <button
                    type="button"
                    className={localOffloadPct === 75 ? 'is-active' : ''}
                    onClick={() => setLocalOffloadPct(75)}
                  >
                    25/75 Local-First
                  </button>
                </div>

                <div className="sim-controls">
                  <div className="sim-control">
                    <div className="calc-slider__head">
                      <label htmlFor="sim-engineers">Engineering Team Size</label>
                      <code>{engineers} engineers</code>
                    </div>
                    <input
                      id="sim-engineers"
                      type="range"
                      min={5}
                      max={250}
                      step={5}
                      value={engineers}
                      onChange={(e) => setEngineers(Number(e.target.value))}
                      className="race-range"
                    />
                  </div>

                  <div className="sim-control">
                    <div className="calc-slider__head">
                      <label htmlFor="sim-turns">Daily Coding Turns / Engineer</label>
                      <code>{turnsPerDay} turns/day</code>
                    </div>
                    <input
                      id="sim-turns"
                      type="range"
                      min={15}
                      max={80}
                      step={5}
                      value={turnsPerDay}
                      onChange={(e) => setTurnsPerDay(Number(e.target.value))}
                      className="race-range"
                    />
                  </div>

                  <div className="sim-control">
                    <div className="calc-slider__head">
                      <label htmlFor="sim-offload">Local Zero-Cost Offload Share</label>
                      <code>
                        {localOffloadPct}% local · {100 - localOffloadPct}% frontier
                      </code>
                    </div>
                    <input
                      id="sim-offload"
                      type="range"
                      min={0}
                      max={85}
                      step={5}
                      value={localOffloadPct}
                      onChange={(e) => setLocalOffloadPct(Number(e.target.value))}
                      className="race-range"
                    />
                  </div>

                  <div className="sim-baseline-row">
                    <label htmlFor="sim-baseline">Replace current baseline model:</label>
                    <select
                      id="sim-baseline"
                      value={baselineModelName}
                      onChange={(e) => setBaselineModelName(e.target.value)}
                    >
                      {models
                        .filter((m) => m.cost_per_run_usd != null && m.cost_per_run_usd > 0)
                        .map((m) => (
                          <option key={m.model} value={m.model}>
                            {m.model} ({fmtUsd(m.cost_per_run_usd)}/run)
                          </option>
                        ))}
                    </select>
                  </div>
                </div>

                <dl className="sim-outputs">
                  <div>
                    <dt>Projected Annual Savings</dt>
                    <dd className="val-good">{fmtCompactUsd(annualSavingsUsd)} / yr</dd>
                  </div>
                  <div>
                    <dt>Monthly Run Spend</dt>
                    <dd>
                      {fmtCompactUsd(blendedMonthlySpend)}{' '}
                      <span className="sim-vs">vs {fmtCompactUsd(baselineMonthlySpend)}</span>
                    </dd>
                  </div>
                  <div>
                    <dt>Failure Waste Eliminated</dt>
                    <dd>{fmtCompactUsd(baselineWasteSpend)} / mo</dd>
                  </div>
                  <div>
                    <dt>Org Eng Hours Reclaimed</dt>
                    <dd className="val-good">{Math.round(hoursReclaimedMonth)} hrs / mo</dd>
                  </div>
                </dl>

                <div className="sim-footer">
                  <p>
                    Across <code>{monthlyRuns.toLocaleString()}</code> monthly runs, this blended
                    mix delivers <code>+{extraShippedRuns.toLocaleString()}</code> additional
                    verified shipped edits/month.
                  </p>
                  <button
                    type="button"
                    className="btn btn--ultra sim-save-btn"
                    onClick={handleSaveCurrentPortfolio}
                  >
                    Save to Terminal ({portfolios.length})
                  </button>
                </div>

                {savedNotice && (
                  <p className="desk-feedback desk-feedback--ok" role="status">
                    {savedNotice}
                  </p>
                )}
              </div>
            ) : (
              <div className="drawer-pro-gate sim-gate">
                <div className="drawer-pro-gate__copy">
                  <h3>
                    <Icon name="lock" size={16} /> Org Budget &amp; Blended Routing Simulator
                    requires Pro Desk
                  </h3>
                  <p>
                    Model monthly API spend, Failure Waste Tax elimination, local-model offload
                    splits, and engineering hours reclaimed across 5–250 engineers—saved live inside
                    your MEOW/ACC Terminal.
                  </p>
                </div>
                <div className="drawer-pro-gate__actions">
                  {!serverEnforced && (
                    <button
                      type="button"
                      className="btn btn--ultra drawer-gate-btn"
                      onClick={() => onTierPreviewChange('pro_desk')}
                    >
                      Preview Pro Desk
                    </button>
                  )}
                  <Link href="/analytics/desk" className="drawer-gate-link">
                    Desk Key access →
                  </Link>
                </div>
              </div>
            )}
          </div>
        </div>
      </div>
    </section>
  );
}
