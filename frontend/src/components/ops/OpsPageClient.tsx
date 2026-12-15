// [LAYER: UI]
'use client';

import Link from 'next/link';
import { Icon } from '@/components/Icon';
import { useOrgOps } from '@/ops/useOrgOps';
import { OpsAuthGate } from './OpsAuthGate';
import { OpsShell } from './OpsShell';

function fmtMoney(val: number): string {
  return `$${val.toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
}

export function OpsPageClient() {
  const ops = useOrgOps();
  const { statement, quarterHistory, accountSettings, isLive, busy, feedback } = ops;
  const isSolo = statement.tier === 'solo';
  const finopsEnabled =
    typeof statement.finops_enabled === 'boolean' ? statement.finops_enabled : !isSolo;

  const nonOwnerIdleSeats = statement.seat_ledger.filter(
    (s) => s.status === 'idle' && s.role !== 'owner',
  ).length;
  const wasteOverCeiling =
    finopsEnabled && statement.failure_waste_pct > accountSettings.target_waste_tax_alert_pct;
  const breachedSeats = finopsEnabled
    ? statement.seat_ledger.filter((s) => s.cap_breached).length
    : 0;
  const highWasteProviders = statement.provider_lines.filter(
    (p) => p.metered_usd > 0 && (p.failure_waste_usd / p.metered_usd) * 100 > 20,
  );
  const alertCount =
    (nonOwnerIdleSeats > 0 ? 1 : 0) +
    (wasteOverCeiling ? 1 : 0) +
    (breachedSeats > 0 ? 1 : 0) +
    (highWasteProviders.length > 0 ? 1 : 0);

  const budgetBarPct = Math.min(100, Math.max(0, statement.budget_utilization_pct));
  const productivePct =
    statement.total_metered_api_usd > 0
      ? (statement.productive_compute_usd / statement.total_metered_api_usd) * 100
      : 100;

  // SVG Q1..Q4 progress trajectory geometry
  const W = 520;
  const H = 136;
  const PAD_L = 34;
  const PAD_R = 16;
  const PAD_T = 16;
  const PAD_B = 24;
  const plotW = W - PAD_L - PAD_R;
  const plotH = H - PAD_T - PAD_B;
  const maxCost = Math.max(...quarterHistory.map((q) => q.costPerShipped), 0.1);
  const qCoords = quarterHistory.map((q, i) => ({
    x: PAD_L + (i / Math.max(1, quarterHistory.length - 1)) * plotW,
    shipY: PAD_T + (1 - q.shipRate) * plotH,
    costY: PAD_T + (1 - q.costPerShipped / maxCost) * plotH,
    q,
  }));

  if (!ops.isLive) {
    return <OpsAuthGate section="overview" checking={!ops.authChecked} />;
  }

  return (
    <main id="main">
      <OpsShell
        current="overview"
        isLive={ops.isLive}
        authMode={ops.authMode}
        authWorkspaces={ops.authWorkspaces}
        statement={statement}
        period={ops.period}
        onPeriodChange={ops.setPeriod}
        onSwitchWorkspace={ops.switchAuthWorkspace}
        alertCount={alertCount}
        busy={busy}
      />

      {/* Band 1: Operational Triage Cockpit (Executive Pulse + Live Action Queue) */}
      <section className="ops-cockpit" aria-labelledby="ops-title">
        {isSolo && !finopsEnabled && (
          <div className="ops-solo-banner" role="region" aria-label="Optional Solo FinOps notice">
            <div className="ops-solo-banner__copy">
              <strong>FinOps is optional on Solo Maker ($0/mo)</strong>
              <p>
                No GL codes or spend targets are required to code, sync MCP harnesses, or view your
                Usage &amp; Insights. Enable Personal FinOps anytime for non-blocking monthly spend
                observability or freelance client packets.
              </p>
            </div>
            <div className="ops-solo-banner__actions">
              <button
                type="button"
                className="btn btn--pink"
                disabled={busy}
                onClick={() =>
                  void ops.updateOrgFinops({
                    finopsEnabled: true,
                    monthlyBudgetUsd: 150,
                    costCenterCode: 'GL-6420-SOLO',
                  })
                }
              >
                Enable Personal FinOps
              </button>
              <Link href="/account/insights" className="btn btn--ghost-plum">
                Go to My Insights →
              </Link>
            </div>
          </div>
        )}

        <div className="ops-cockpit__bar">
          <div>
            <h1 id="ops-title">
              {statement.org_name} · <span>{statement.period_label}</span>
            </h1>
            <p className="ops-cockpit__sub">
              {isSolo && !finopsEnabled
                ? 'Personal Solo ledger · FinOps alerts off (optional) · Press ⌘K to jump anywhere'
                : `Live attributed observability ledger · Cost center ${statement.cost_center_code} · Advisory only (non-blocking) · Press ⌘K`}
            </p>
          </div>
          <div className="ops-hero__actions" style={{ marginTop: 0 }}>
            <Link href="/ops/guardrails" className="btn btn--pink">
              Review Guardrails <Icon name="arrow-right" />
            </Link>
            <Link href="/ops/statements" className="btn btn--ghost-plum">
              OPEX Packet
            </Link>
          </div>
        </div>

        {feedback && (
          <p className={`ops-feedback ops-feedback--${feedback.tone}`} role="status">
            {feedback.message}
          </p>
        )}

        <div className="ops-cockpit__grid">
          <section className="ink-plate ops-pulse-plate" aria-label="Quarterly operational pulse">
            <div className={`pulse-verdict pulse-verdict--${statement.progress_status}`}>
              <p>{statement.progress_headline}</p>
            </div>

            <dl className="pulse-kpis">
              <div>
                <dt>Metered API OPEX</dt>
                <dd>{fmtMoney(statement.total_metered_api_usd)}</dd>
              </div>
              <div>
                <dt>Verified Ship Rate</dt>
                <dd className="val-good">{Math.round(statement.verified_ship_rate * 100)}%</dd>
              </div>
              <div>
                <dt>Active Seats</dt>
                <dd>
                  {statement.active_seats}/{statement.provisioned_seats - statement.suspended_seats}{' '}
                  ({Math.round(statement.seat_utilization_rate * 100)}%)
                </dd>
              </div>
              <div>
                <dt>Failure Waste Tax</dt>
                <dd className={wasteOverCeiling ? 'val-warn' : ''}>
                  {fmtMoney(statement.failure_waste_usd)} ({statement.failure_waste_pct.toFixed(1)}%)
                </dd>
              </div>
            </dl>

            <div className="pulse-budget">
              <div className="pulse-budget__head">
                <span>
                  {finopsEnabled && statement.period_budget_usd > 0 ? (
                    <>
                      Est. period spend vs. advisory target (
                      <code>~{fmtMoney(statement.total_metered_api_usd)}</code> of{' '}
                      <code>{fmtMoney(statement.period_budget_usd)}</code>)
                    </>
                  ) : (
                    <>
                      Est. metered spend tracked (
                      <code>~{fmtMoney(statement.total_metered_api_usd)}</code> · advisory
                      observability)
                    </>
                  )}
                </span>
                <code>
                  {finopsEnabled && statement.period_budget_usd > 0
                    ? `${statement.budget_utilization_pct.toFixed(1)}%`
                    : 'OPTIONAL'}
                </code>
              </div>
              <div className="pulse-budget__track">
                <span
                  className="pulse-budget__fill pulse-budget__fill--prod"
                  style={{ width: `${(budgetBarPct * productivePct) / 100}%` }}
                  title={`Productive compute: ${fmtMoney(statement.productive_compute_usd)}`}
                />
                <span
                  className="pulse-budget__fill pulse-budget__fill--waste"
                  style={{ width: `${(budgetBarPct * (100 - productivePct)) / 100}%` }}
                  title={`Failure waste tax: ${fmtMoney(statement.failure_waste_usd)}`}
                />
              </div>
            </div>

            <div className="pulse-chart-wrap">
              <div className="pulse-chart-head">
                <span>Q1 → Q4 Verified Deployment Trajectory</span>
                <div className="pulse-chart-key">
                  <span>
                    <i className="chart-swatch chart-swatch--primary" /> Verified Ship %
                  </span>
                  <span>
                    <i className="chart-swatch chart-swatch--secondary" /> Cost / Shipped Run
                  </span>
                </div>
              </div>
              <svg
                viewBox={`0 0 ${W} ${H}`}
                className="pulse-svg"
                role="img"
                aria-label="Quarterly progress chart comparing verified ship rate against cost per shipped run from Q1 to Q4"
              >
                {[0.25, 0.5, 0.75, 1].map((t) => {
                  const y = PAD_T + (1 - t) * plotH;
                  return (
                    <g key={t}>
                      <line x1={PAD_L} x2={W - PAD_R} y1={y} y2={y} className="chart-grid" />
                      <text x={PAD_L - 6} y={y + 3} textAnchor="end" className="chart-axis">
                        {Math.round(t * 100)}%
                      </text>
                    </g>
                  );
                })}
                <polyline
                  points={qCoords.map((c) => `${c.x.toFixed(1)},${c.costY.toFixed(1)}`).join(' ')}
                  fill="none"
                  className="chart-line-secondary"
                />
                <polyline
                  points={qCoords.map((c) => `${c.x.toFixed(1)},${c.shipY.toFixed(1)}`).join(' ')}
                  fill="none"
                  className="chart-line-primary"
                />
                {qCoords.map((c) => (
                  <g key={c.q.period}>
                    <circle cx={c.x} cy={c.costY} r={4} className="chart-dot-secondary" />
                    <circle cx={c.x} cy={c.shipY} r={4.5} className="chart-dot-primary" />
                    <text x={c.x} y={H - 5} textAnchor="middle" className="chart-axis">
                      {c.q.period}
                    </text>
                  </g>
                ))}
              </svg>
            </div>
          </section>

          <aside className="ops-triage-panel" aria-label="Live operational triage queue">
            <div className="ops-triage-panel__head">
              <h2>Action Queue</h2>
              <span className={`ops-severity ${alertCount > 0 ? 'ops-severity--action' : 'ops-severity--ok'}`}>
                {alertCount > 0 ? `${alertCount} OPEN` : 'ALL CLEAR'}
              </span>
            </div>

            <div className="ops-triage-list">
              <div className="ops-triage-row">
                <div className="ops-triage-row__top">
                  <span className="ops-triage-row__title">
                    {isSolo
                      ? 'Solo owner seat (1/1)'
                      : nonOwnerIdleSeats > 0
                        ? `${nonOwnerIdleSeats} idle seat${nonOwnerIdleSeats === 1 ? '' : 's'} reclaimable`
                        : 'Zero ghost seats'}
                  </span>
                  <span
                    className={`ops-severity ${nonOwnerIdleSeats > 0 ? 'ops-severity--action' : 'ops-severity--ok'}`}
                  >
                    {isSolo ? 'SOLO' : nonOwnerIdleSeats > 0 ? 'ACTION' : 'PASS'}
                  </span>
                </div>
                <p className="ops-triage-row__desc">
                  {isSolo
                    ? 'Solo Maker includes your personal owner seat with zero idle-seat overhead. Upgrade anytime if you add teammates.'
                    : nonOwnerIdleSeats > 0
                      ? `Inactive beyond your ${accountSettings.idle_seat_reclaim_days}-day policy window. Reclaim atomically and log to Audit Trail.`
                      : `All non-owner seats are active within your ${accountSettings.idle_seat_reclaim_days}-day window.`}
                </p>
                <div className="ops-triage-row__actions">
                  {!isSolo && nonOwnerIdleSeats > 0 && (
                    <button
                      type="button"
                      className="seat-action-btn seat-action-btn--reclaim"
                      disabled={busy}
                      onClick={() => void ops.reclaimAllIdleSeats()}
                    >
                      Reclaim all idle
                    </button>
                  )}
                  <Link
                    href={isSolo ? '/account/billing' : '/ops/seats'}
                    className="seat-action-btn"
                    style={{ textDecoration: 'none' }}
                  >
                    {isSolo ? 'Compare Team Plans →' : 'Inspect seats →'}
                  </Link>
                </div>
              </div>

              <div className="ops-triage-row">
                <div className="ops-triage-row__top">
                  <span className="ops-triage-row__title">
                    {highWasteProviders.length > 0
                      ? `High waste on ${highWasteProviders[0].provider}`
                      : `Failure Waste Tax (${statement.failure_waste_pct.toFixed(1)}%)`}
                  </span>
                  <span
                    className={`ops-severity ${wasteOverCeiling || highWasteProviders.length > 0 ? 'ops-severity--watch' : 'ops-severity--ok'}`}
                  >
                    {wasteOverCeiling || highWasteProviders.length > 0 ? 'WATCH' : 'PASS'}
                  </span>
                </div>
                <p className="ops-triage-row__desc">
                  {highWasteProviders.length > 0
                    ? `${highWasteProviders[0].provider} lost ${((highWasteProviders[0].failure_waste_usd / highWasteProviders[0].metered_usd) * 100).toFixed(1)}% of spend to rollbacks. Compare replacements on Rankings.`
                    : `Within your ${accountSettings.target_waste_tax_alert_pct.toFixed(1)}% alert ceiling from FinOps Settings.`}
                </p>
                <div className="ops-triage-row__actions">
                  <Link href="/ops/guardrails" className="seat-action-btn" style={{ textDecoration: 'none' }}>
                    Open Guardrails →
                  </Link>
                  <Link href="/ops/roi" className="seat-action-btn" style={{ textDecoration: 'none' }}>
                    Stress-test ROI →
                  </Link>
                </div>
              </div>

              <div className="ops-triage-row">
                <div className="ops-triage-row__top">
                  <span className="ops-triage-row__title">
                    {statement.period_label} OPEX Filing
                  </span>
                  <span className="ops-severity ops-severity--ok">
                    {statement.guarantees.ledger_balanced ? '$0.0000 DRIFT' : 'CHECK'}
                  </span>
                </div>
                <p className="ops-triage-row__desc">
                  Reconciled across {statement.provider_lines.length} providers &amp;{' '}
                  {statement.department_chargebacks.length} departments with canonical SHA-256
                  digest.
                </p>
                <div className="ops-triage-row__actions">
                  <Link href="/ops/statements" className="seat-action-btn" style={{ textDecoration: 'none' }}>
                    Open Accounting Packet →
                  </Link>
                </div>
              </div>
            </div>
          </aside>
        </div>
      </section>

      {/* Band 2: Direct Route Deck */}
      <section className="seats-section" style={{ paddingTop: 24 }} aria-label="Operational workstreams">
        <div className="section-inner">
          <div className="ops-flow-grid">
            <Link href="/ops/guardrails" className="ops-flow-step">
              <div>
                <div className={`ops-flow-step__metric ${alertCount > 0 ? 'ops-flow-step__metric--warn' : ''}`}>
                  {alertCount} active {alertCount === 1 ? 'policy' : 'policies'}
                </div>
                <div className="ops-flow-step__title">Alerts &amp; Observability Checks</div>
                <p className="ops-flow-step__desc">
                  Evaluate non-blocking FinOps thresholds against your Settings targets, audit
                  provider waste, and execute 1-click idle seat reclamation.
                </p>
              </div>
              <span className="ops-flow-step__cta">Open Guardrails →</span>
            </Link>

            <Link href="/ops/roi" className="ops-flow-step">
              <div>
                <div className="ops-flow-step__metric">
                  ${accountSettings.blended_eng_rate_usd}/hr rate
                </div>
                <div className="ops-flow-step__title">Investment Proof &amp; Bill Anatomy</div>
                <p className="ops-flow-step__desc">
                  Inspect how every $100 splits between shipped code vs. retry waste, and run the
                  zero-assumption CFO break-even stress test.
                </p>
              </div>
              <span className="ops-flow-step__cta">Open Investment Proof →</span>
            </Link>

            <Link href="/ops/audit" className="ops-flow-step">
              <div>
                <div className="ops-flow-step__metric">{ops.auditEvents.length} events</div>
                <div className="ops-flow-step__title">Audit Trail &amp; Desk Keys</div>
                <p className="ops-flow-step__desc">
                  Review chronological seat, key, and token governance entries or rotate your Org
                  Desk Key with zero downtime.
                </p>
              </div>
              <span className="ops-flow-step__cta">Open Audit &amp; Keys →</span>
            </Link>
          </div>
        </div>
      </section>
    </main>
  );
}
