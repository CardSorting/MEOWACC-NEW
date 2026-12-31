// [LAYER: UI]
'use client';

import Link from 'next/link';
import { useEffect, useState, type FormEvent } from 'react';
import { useOrgOps } from '../../ops/useOrgOps';
import { OpsAuthGate } from './OpsAuthGate';
import { OpsShell } from './OpsShell';

function fmtMoney(val: number): string {
  return `$${val.toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
}

function parseIsoDay(iso: string): number {
  const ms = Date.parse(`${iso}T00:00:00Z`);
  return Number.isFinite(ms) ? ms : Date.now();
}

export function OpsBudgetsClient() {
  const ops = useOrgOps();
  const { statement, monthlyBudgetUsd, quarterHistory, isLive, busy, feedback } = ops;
  const isSolo = statement.tier === 'solo';
  const finopsEnabled =
    typeof statement.finops_enabled === 'boolean' ? statement.finops_enabled : !isSolo;

  const [budgetDraft, setBudgetDraft] = useState(String(monthlyBudgetUsd));
  const [ccDraft, setCcDraft] = useState(statement.cost_center_code);
  const [catDraft, setCatDraft] = useState(statement.accounting_category);

  useEffect(() => {
    setBudgetDraft(String(monthlyBudgetUsd));
    setCcDraft(statement.cost_center_code);
    setCatDraft(statement.accounting_category);
  }, [monthlyBudgetUsd, statement.cost_center_code, statement.accounting_category]);

  const handleSaveFinops = async (e: FormEvent) => {
    e.preventDefault();
    const num = budgetDraft.trim() === '' ? 0 : Number(budgetDraft);
    if (!Number.isFinite(num) || num < 0) return;
    await ops.updateOrgFinops({
      monthlyBudgetUsd: num,
      costCenterCode: ccDraft.trim() || undefined,
      accountingCategory: catDraft.trim() || undefined,
      finopsEnabled: isSolo ? true : undefined,
    });
  };

  // Deterministic calendar pacing math for the selected accounting period
  const startMs = parseIsoDay(statement.period_start_iso);
  const endMs = parseIsoDay(statement.period_end_iso);
  const totalDays = Math.max(1, Math.round((endMs - startMs) / 86_400_000) + 1);
  // Reference date: deterministic midpoint-to-late-quarter for preview, or live clock when live
  const refNowMs = isLive ? Date.now() : startMs + Math.round(totalDays * 0.72) * 86_400_000;
  const elapsedDays = Math.max(1, Math.min(totalDays, Math.round((refNowMs - startMs) / 86_400_000) + 1));
  const remainingDays = Math.max(0, totalDays - elapsedDays);
  const elapsedPct = Math.min(100, (elapsedDays / totalDays) * 100);

  const hasBudgetCap = finopsEnabled && statement.period_budget_usd > 0;
  const dailyBurnUsd = statement.total_metered_api_usd / elapsedDays;
  const projectedPeriodEndUsd = dailyBurnUsd * totalDays;
  const varianceUsd = statement.period_budget_usd - projectedPeriodEndUsd;
  const isOverrun = hasBudgetCap && varianceUsd < 0;
  const remainingBudgetUsd = Math.max(0, statement.period_budget_usd - statement.total_metered_api_usd);
  const daysToExhaustion =
    hasBudgetCap && dailyBurnUsd > 0 ? Math.floor(remainingBudgetUsd / dailyBurnUsd) : null;

  const actualBurnPct = hasBudgetCap ? Math.min(100, Math.max(0, statement.budget_utilization_pct)) : 0;

  // QoQ compression from Q1 -> Q4
  const qFirst = quarterHistory[0];
  const qLast = quarterHistory[quarterHistory.length - 1];
  const unitCostDropPct =
    qFirst && qLast && qFirst.costPerShipped > 0
      ? ((qFirst.costPerShipped - qLast.costPerShipped) / qFirst.costPerShipped) * 100
      : 0;

  if (!ops.isLive) {
    return <OpsAuthGate section="budgets" checking={!ops.authChecked} />;
  }

  return (
    <main id="main">
      <OpsShell
        current="budgets"
        isLive={isLive}
        authMode={ops.authMode}
        authWorkspaces={ops.authWorkspaces}
        statement={statement}
        period={ops.period}
        onPeriodChange={ops.setPeriod}
        onSwitchWorkspace={ops.switchAuthWorkspace}
        busy={busy}
      />

      <div className="ops-subpage-head">
        <div>
          <h1>
            {isSolo
              ? 'Personal FinOps & advisory spend alerts.'
              : 'FinOps observability, forecast & chargebacks.'}
          </h1>
          <p>
            {isSolo
              ? 'Completely optional on personal workspaces. Set a personal advisory spend alert or client GL code whenever useful—all FinOps targets are observability-only and never block coding.'
              : 'Track estimated daily API burn against advisory period pacing, update GL cost-center labels, and compare unit cost per 1,000 verified lines across departments. Alerts are non-blocking.'}
          </p>
        </div>
        <div className="ops-hero__actions" style={{ marginTop: 0 }}>
          {isSolo && (
            <button
              type="button"
              className="btn btn--ghost-plum"
              disabled={busy}
              onClick={() =>
                void ops.updateOrgFinops(
                  finopsEnabled
                    ? { finopsEnabled: false, monthlyBudgetUsd: 0 }
                    : { finopsEnabled: true, monthlyBudgetUsd: 150, costCenterCode: 'GL-6420-SOLO' },
                )
              }
            >
              {finopsEnabled ? 'Turn Off Optional FinOps' : 'Enable Personal FinOps'}
            </button>
          )}
          <Link href="/ops/statements" className="btn btn--pink">
            Open OPEX Packet
          </Link>
        </div>
      </div>

      <section className="ops-cockpit" style={{ paddingTop: 6 }} aria-label="FinOps forecast and budget controls">
        {feedback && (
          <p className={`ops-feedback ops-feedback--${feedback.tone}`} role="status">
            {feedback.message}
          </p>
        )}

        <div className="ops-cockpit__grid">
          {/* Left: Run-Rate Forecast Ink Plate */}
          <section className="ink-plate ops-pulse-plate" aria-label="Period run-rate forecast">
            <div className="pulse-top">
              <div>
                <h2 className="pulse-title">
                  Run-Rate Forecast · <code>{statement.period_label}</code>
                </h2>
                <p className="pulse-sub">
                  Day {elapsedDays} of {totalDays} ({elapsedPct.toFixed(0)}% elapsed · {remainingDays}d
                  remaining)
                </p>
              </div>
              <span className={`ops-severity ${isOverrun ? 'ops-severity--watch' : 'ops-severity--ok'}`}>
                {!hasBudgetCap
                  ? 'NO TARGET (TRACKING)'
                  : isOverrun
                    ? 'PROJECTED ABOVE TARGET'
                    : 'ON PACE'}
              </span>
            </div>

            <dl className="pulse-kpis">
              <div>
                <dt>Est. Daily Burn</dt>
                <dd>~{fmtMoney(dailyBurnUsd)}/d</dd>
              </div>
              <div>
                <dt>Projected {statement.period_label} End</dt>
                <dd className={isOverrun ? 'val-warn' : 'val-good'}>
                  ~{fmtMoney(projectedPeriodEndUsd)}
                </dd>
              </div>
              <div>
                <dt>Projected Variance</dt>
                <dd className={isOverrun ? 'val-warn' : 'val-good'}>
                  {!hasBudgetCap
                    ? 'No target'
                    : isOverrun
                      ? `+${fmtMoney(Math.abs(varianceUsd))} above`
                      : `${fmtMoney(varianceUsd)} under`}
                </dd>
              </div>
              <div>
                <dt>Advisory Target Runway</dt>
                <dd>
                  {!hasBudgetCap
                    ? 'Observability only'
                    : daysToExhaustion === null
                      ? 'Zero burn'
                      : daysToExhaustion >= remainingDays
                        ? 'Within target'
                        : `${daysToExhaustion}d to alert`}
                </dd>
              </div>
            </dl>

            {/* Pace Bar with Elapsed-Time Marker */}
            <div className="pulse-budget">
              <div className="pulse-budget__head">
                <span>
                  Actual burn <code>{actualBurnPct.toFixed(1)}%</code> vs. calendar pace{' '}
                  <code>{elapsedPct.toFixed(0)}%</code>
                </span>
                <code>
                  {fmtMoney(statement.total_metered_api_usd)} / {fmtMoney(statement.period_budget_usd)}
                </code>
              </div>
              <div className="pace-track" aria-label="Budget burn versus elapsed calendar pace">
                <span
                  className={`pace-fill ${isOverrun ? 'pace-fill--warn' : ''}`}
                  style={{ width: `${actualBurnPct}%` }}
                />
                <span
                  className="pace-marker"
                  style={{ left: `${elapsedPct}%` }}
                  title={`Elapsed calendar pace: ${elapsedPct.toFixed(0)}%`}
                />
              </div>
            </div>

            {qFirst && qLast && (
              <div className="finops-qoq-strip">
                <span>
                  QoQ Unit Efficiency ({qFirst.period} → {qLast.period}): cost per shipped run{' '}
                  <strong>
                    ${qFirst.costPerShipped.toFixed(2)} → ${qLast.costPerShipped.toFixed(2)}
                  </strong>{' '}
                  ({unitCostDropPct >= 0 ? `-${unitCostDropPct.toFixed(0)}%` : `+${Math.abs(unitCostDropPct).toFixed(0)}%`})
                </span>
              </div>
            )}
          </section>

          {/* Right: Live Budget & GL Controls Form */}
          <form className="ops-triage-panel" onSubmit={(e) => void handleSaveFinops(e)}>
            <div className="ops-triage-panel__head">
              <h2>Budget &amp; GL Controls</h2>
              <span className="ops-severity ops-severity--ok">
                {isLive ? 'PATCH /api/orgs' : 'SYNCED PREVIEW'}
              </span>
            </div>
            <p className="ops-triage-row__desc">
              Advisory observability controls—adjusting targets or GL codes recalculates period
              pacing and alerts immediately without ever blocking or throttling active workspaces.
            </p>

            <div className="finops-form">
              <div className="finops-field">
                <label htmlFor="finops-budget">
                  Monthly advisory spend target ($ USD/mo, 0 = none · non-blocking)
                </label>
                <input
                  id="finops-budget"
                  type="number"
                  min={0}
                  step={25}
                  className="finops-input finops-input--mono"
                  value={budgetDraft}
                  onChange={(e) => setBudgetDraft(e.target.value)}
                />
              </div>

              <div className="finops-field">
                <label htmlFor="finops-cc">
                  GL Cost Center code {isSolo ? '(Optional)' : ''}
                </label>
                <input
                  id="finops-cc"
                  type="text"
                  required={!isSolo}
                  maxLength={40}
                  className="finops-input finops-input--mono"
                  placeholder={isSolo ? 'PERSONAL or GL-6420-SOLO' : 'GL-6420-ENG'}
                  value={ccDraft}
                  onChange={(e) => setCcDraft(e.target.value)}
                />
              </div>

              <div className="finops-field">
                <label htmlFor="finops-cat">
                  Accounting classification {isSolo ? '(Optional)' : ''}
                </label>
                <input
                  id="finops-cat"
                  type="text"
                  required={!isSolo}
                  maxLength={96}
                  className="finops-input"
                  value={catDraft}
                  onChange={(e) => setCatDraft(e.target.value)}
                />
              </div>

              <button type="submit" className="btn btn--pink" disabled={busy}>
                {busy
                  ? 'Saving FinOps controls…'
                  : isSolo && !finopsEnabled
                    ? 'Save & Enable Personal FinOps'
                    : 'Save Budget & GL Controls'}
              </button>
            </div>
          </form>
        </div>
      </section>

      {/* Band 2: Department Unit Economics & Chargeback Ledger */}
      <section className="seats-section" style={{ paddingTop: 18 }} aria-label="Department unit economics">
        <div className="section-inner">
          <div className="ops-filter-bar">
            <div>
              <h2 className="stmt-subhead" style={{ marginBottom: 2 }}>
                Department Chargebacks &amp; Unit Economics ({statement.period_label})
              </h2>
              <p style={{ fontSize: 14, color: 'var(--plum-700)' }}>
                Compare share of metered API OPEX alongside verified lines shipped and cost per 1K
                verified lines.
              </p>
            </div>
          </div>

          <div className="ops-table-wrap">
            <table className="ops-table">
              <thead>
                <tr>
                  <th scope="col">Department</th>
                  <th scope="col" className="num">Active Seats</th>
                  <th scope="col" className="num">OPEX Share</th>
                  <th scope="col" className="num">Metered OPEX</th>
                  <th scope="col" className="num">Verified Lines</th>
                  <th scope="col" className="num">$/1K Verified Lines</th>
                </tr>
              </thead>
              <tbody>
                {statement.department_chargebacks.map((d) => {
                  const sharePct =
                    statement.total_metered_api_usd > 0
                      ? (d.metered_usd / statement.total_metered_api_usd) * 100
                      : 0;
                  const costPer1kLines =
                    d.verified_lines_shipped > 0
                      ? (d.metered_usd / d.verified_lines_shipped) * 1000
                      : 0;
                  return (
                    <tr key={d.department}>
                      <td>
                        <strong className="cell-dept">{d.department}</strong>
                        <span className="cell-sub">{d.cost_center_code}</span>
                      </td>
                      <td className="num mono-cell">
                        {d.active_seats}/{d.seat_count}
                      </td>
                      <td className="num mono-cell">{sharePct.toFixed(1)}%</td>
                      <td className="num mono-cell cell-strong">{fmtMoney(d.metered_usd)}</td>
                      <td className="num mono-cell">{d.verified_lines_shipped.toLocaleString()}</td>
                      <td className="num mono-cell">{fmtMoney(costPer1kLines)}</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        </div>
      </section>
    </main>
  );
}
