// [LAYER: UI]
'use client';

import Link from 'next/link';
import { useOrgOps } from '@/ops/useOrgOps';
import { OpsAuthGate } from './OpsAuthGate';
import { OpsShell } from './OpsShell';

function fmtMoney(val: number): string {
  return `$${val.toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
}

export function OpsGuardrailsClient() {
  const ops = useOrgOps();
  const { statement, accountSettings, isLive, busy, feedback } = ops;
  const isSolo = statement.tier === 'solo';
  const finopsEnabled =
    typeof statement.finops_enabled === 'boolean' ? statement.finops_enabled : !isSolo;

  const wasteOverCeiling =
    finopsEnabled && statement.failure_waste_pct > accountSettings.target_waste_tax_alert_pct;
  const breachedSeats = finopsEnabled ? statement.seat_ledger.filter((s) => s.cap_breached) : [];
  const idleSeats = statement.seat_ledger.filter((s) => s.status === 'idle' && s.role !== 'owner');
  const reclaimableCap = idleSeats.reduce((acc, s) => acc + (s.monthly_budget_cap_usd ?? 0), 0);
  const highWasteProviders = statement.provider_lines.filter(
    (p) => p.metered_usd > 0 && (p.failure_waste_usd / p.metered_usd) * 100 > 20,
  );
  const alertCount =
    (idleSeats.length > 0 ? 1 : 0) +
    (wasteOverCeiling ? 1 : 0) +
    (breachedSeats.length > 0 ? 1 : 0) +
    (highWasteProviders.length > 0 ? 1 : 0);

  if (!ops.isLive) {
    return <OpsAuthGate section="guardrails" checking={!ops.authChecked} />;
  }

  return (
    <main id="main">
      <OpsShell
        current="guardrails"
        isLive={isLive}
        authMode={ops.authMode}
        authWorkspaces={ops.authWorkspaces}
        statement={statement}
        period={ops.period}
        onPeriodChange={ops.setPeriod}
        onSwitchWorkspace={ops.switchAuthWorkspace}
        alertCount={alertCount}
        busy={busy}
      />

      <div className="ops-subpage-head">
        <div>
          <h1>FinOps observability &amp; advisory alerts.</h1>
          <p>
            Every check evaluates live against your saved{' '}
            <Link href="/settings#finops">FinOps Settings</Link> thresholds—strictly advisory
            observability that never blocks coding sessions or restricts desktop execution postures.
          </p>
        </div>
        <div className="ops-hero__actions" style={{ marginTop: 0 }}>
          {idleSeats.length > 0 && (
            <button
              type="button"
              className="btn btn--pink"
              disabled={busy}
              onClick={() => void ops.reclaimAllIdleSeats()}
            >
              Reclaim {idleSeats.length} Idle Seat{idleSeats.length === 1 ? '' : 's'}
            </button>
          )}
          {!isLive && (
            <button
              type="button"
              className="btn btn--ghost-plum"
              onClick={() => ops.resetPreviewData()}
            >
              Reset Preview
            </button>
          )}
        </div>
      </div>

      <section className="seats-section" style={{ paddingTop: 12 }} aria-label="Policy checks">
        <div className="section-inner" style={{ display: 'flex', flexDirection: 'column', gap: 28 }}>
          {feedback && (
            <p className={`ops-feedback ops-feedback--${feedback.tone}`} role="status">
              {feedback.message}
            </p>
          )}

          {isSolo && !finopsEnabled ? (
            <div className="ops-solo-banner" role="region" aria-label="Solo optional observability">
              <div className="ops-solo-banner__copy">
                <strong>FinOps spend alerts are optional &amp; paused on Solo Maker</strong>
                <p>
                  All FinOps features are non-blocking observability. Enable Personal FinOps in
                  Budgets whenever you want estimated monthly spend alerts.
                </p>
              </div>
              <div className="ops-solo-banner__actions">
                <Link href="/ops/budgets" className="btn btn--ghost-plum">
                  Configure Optional FinOps →
                </Link>
              </div>
            </div>
          ) : (
            <div className="ops-solo-banner" role="region" aria-label="Advisory observability guarantee">
              <div className="ops-solo-banner__copy">
                <strong>Advisory Observability Only — Zero Hard Blockers</strong>
                <p>
                  Spend figures are estimated from provider-reported/heuristic tokens and public list
                  pricing (excluding negotiated discounts or credits). Crossing any budget or seat
                  target raises an alert here and never throttles models or strips execution postures.
                </p>
              </div>
              <div className="ops-solo-banner__actions">
                <Link href="/ops/statements" className="btn btn--ghost-plum">
                  View Accuracy &amp; Packet →
                </Link>
              </div>
            </div>
          )}

          <div className="policy-list" role="list" aria-label="Live FinOps policy checks">
            {/* Policy 1: Idle Seat Reclamation */}
            <div className="policy-row" role="listitem">
              <span
                className={`ops-severity ${idleSeats.length > 0 ? 'ops-severity--action' : 'ops-severity--ok'}`}
              >
                {idleSeats.length > 0 ? 'ACTION NEEDED' : 'PASSING'}
              </span>
              <div>
                <div className="policy-row__title">Idle Seat Auto-Reclamation Window</div>
                <p className="policy-row__desc">
                  Flags non-owner seats with zero verified turns beyond your configured inactivity
                  window.
                </p>
              </div>
              <div>
                <div className="policy-row__reading">
                  {idleSeats.length} idle ({fmtMoney(reclaimableCap)}/mo cap)
                </div>
                <div className="policy-row__target">
                  Policy: &le; {accountSettings.idle_seat_reclaim_days} days inactive
                </div>
              </div>
              <div>
                {idleSeats.length > 0 ? (
                  <button
                    type="button"
                    className="seat-action-btn seat-action-btn--reclaim"
                    disabled={busy}
                    onClick={() => void ops.reclaimAllIdleSeats()}
                  >
                    Reclaim all
                  </button>
                ) : (
                  <Link href="/ops/seats" className="seat-action-btn" style={{ textDecoration: 'none' }}>
                    View seats
                  </Link>
                )}
              </div>
            </div>

            {/* Policy 2: Failure Waste Tax Ceiling */}
            <div className="policy-row" role="listitem">
              <span
                className={`ops-severity ${wasteOverCeiling ? 'ops-severity--action' : 'ops-severity--ok'}`}
              >
                {wasteOverCeiling ? 'ABOVE CEILING' : 'PASSING'}
              </span>
              <div>
                <div className="policy-row__title">Failure Waste Tax Ceiling</div>
                <p className="policy-row__desc">
                  Measures share of metered API spend lost to rolled-back turns, retry loops, or
                  cache-miss re-prefills.
                </p>
              </div>
              <div>
                <div className="policy-row__reading">
                  {statement.failure_waste_pct.toFixed(1)}% ({fmtMoney(statement.failure_waste_usd)})
                </div>
                <div className="policy-row__target">
                  Ceiling: &le; {accountSettings.target_waste_tax_alert_pct.toFixed(1)}%
                </div>
              </div>
              <div>
                <Link href="/ops/roi" className="seat-action-btn" style={{ textDecoration: 'none' }}>
                  Inspect anatomy
                </Link>
              </div>
            </div>

            {/* Policy 3: Per-Seat Advisory Spend Targets */}
            <div className="policy-row" role="listitem">
              <span
                className={`ops-severity ${breachedSeats.length > 0 ? 'ops-severity--watch' : 'ops-severity--ok'}`}
              >
                {breachedSeats.length > 0 ? 'ALERT CROSSED' : 'ON TARGET'}
              </span>
              <div>
                <div className="policy-row__title">Per-Seat Monthly Spend Alerts (Advisory)</div>
                <p className="policy-row__desc">
                  Monitors estimated per-seat API spend against optional monthly targets. Strictly
                  advisory—never blocks turns or strips desktop postures.
                </p>
              </div>
              <div>
                <div className="policy-row__reading">
                  {breachedSeats.length} above target / {statement.provisioned_seats} seats
                </div>
                <div className="policy-row__target">Advisory only · non-blocking</div>
              </div>
              <div>
                <Link href="/ops/seats" className="seat-action-btn" style={{ textDecoration: 'none' }}>
                  Adjust targets
                </Link>
              </div>
            </div>

            {/* Policy 4: Ledger Reconciliation & Token Estimation Fidelity */}
            <div className="policy-row" role="listitem">
              <span
                className={`ops-severity ${statement.guarantees.ledger_balanced && statement.guarantees.honest_billing_verified ? 'ops-severity--ok' : 'ops-severity--watch'}`}
              >
                {statement.guarantees.ledger_balanced ? 'VERIFIED' : 'CHECK'}
              </span>
              <div>
                <div className="policy-row__title">
                  Accounting Reconciliation &amp; Token Telemetry Fidelity
                </div>
                <p className="policy-row__desc">
                  Confirms provider totals equal department and seat sums to $0.0000 and tracks the
                  share of turns backed by exact provider-reported tokens vs. heuristics.
                </p>
              </div>
              <div>
                <div className="policy-row__reading">
                  {typeof statement.guarantees.exact_token_coverage_pct === 'number'
                    ? `${statement.guarantees.exact_token_coverage_pct.toFixed(0)}% exact tokens`
                    : `Drift $${statement.guarantees.seat_sum_delta_usd.toFixed(4)}`}
                </div>
                <div className="policy-row__target">
                  Drift ${statement.guarantees.seat_sum_delta_usd.toFixed(4)} ·{' '}
                  {statement.guarantees.unpriced_turns_count} unpriced turns
                </div>
              </div>
              <div>
                <Link href="/ops/statements" className="seat-action-btn" style={{ textDecoration: 'none' }}>
                  Open packet
                </Link>
              </div>
            </div>
          </div>

          {/* Provider Waste & Routing Drift Table */}
          <div>
            <div className="ops-filter-bar">
              <div>
                <h2 className="stmt-subhead" style={{ marginBottom: 2 }}>
                  Provider Waste &amp; Routing Exposure ({statement.period_label})
                </h2>
                <p style={{ fontSize: 14, color: 'var(--plum-700)' }}>
                  Spot high-waste providers dragging down workspace efficiency and benchmark
                  alternatives on Velocity Rankings.
                </p>
              </div>
              <Link href="/rankings" className="btn btn--ghost-plum">
                Compare on Rankings →
              </Link>
            </div>

            <div className="ops-table-wrap">
              <table className="ops-table">
                <thead>
                  <tr>
                    <th scope="col">Provider</th>
                    <th scope="col">Billing Mode</th>
                    <th scope="col" className="num">Ship Rate</th>
                    <th scope="col" className="num">Metered OPEX</th>
                    <th scope="col" className="num">Failure Waste</th>
                    <th scope="col" className="num">Waste %</th>
                    <th scope="col" className="num">Verdict</th>
                  </tr>
                </thead>
                <tbody>
                  {statement.provider_lines.map((line) => {
                    const shipPct = line.turns > 0 ? (line.verified_shipped_turns / line.turns) * 100 : 0;
                    const wastePct =
                      line.metered_usd > 0 ? (line.failure_waste_usd / line.metered_usd) * 100 : 0;
                    const flagged = wastePct > 20;
                    return (
                      <tr key={`${line.provider}-${line.billing_mode}`}>
                        <td>
                          <code className="cell-strong">{line.provider}</code>
                        </td>
                        <td>{line.gl_classification}</td>
                        <td className="num mono-cell">{shipPct.toFixed(0)}%</td>
                        <td className="num mono-cell">
                          {line.billing_mode === 'local_no_bill'
                            ? '$0.00 (local)'
                            : line.billing_mode === 'subscription'
                              ? 'Fixed seat'
                              : fmtMoney(line.metered_usd)}
                        </td>
                        <td className="num mono-cell">{fmtMoney(line.failure_waste_usd)}</td>
                        <td className="num mono-cell">{wastePct.toFixed(1)}%</td>
                        <td className="num">
                          <span
                            className={`ops-severity ${flagged ? 'ops-severity--action' : 'ops-severity--ok'}`}
                          >
                            {flagged ? 'RE-ROUTE' : 'HEALTHY'}
                          </span>
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          </div>
        </div>
      </section>
    </main>
  );
}
