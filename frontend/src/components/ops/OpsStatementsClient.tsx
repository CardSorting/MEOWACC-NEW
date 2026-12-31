// [LAYER: UI]
'use client';

import { Icon } from '../Icon';
import { formatCompactTokenCount } from '../../lib/uiFormatters';
import { useOrgOps } from '../../ops/useOrgOps';
import { OpsAuthGate } from './OpsAuthGate';
import { OpsShell } from './OpsShell';

function fmtMoney(val: number): string {
  return `$${val.toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
}

const fmtTokens = (n: number): string =>
  formatCompactTokenCount(n, { millionDecimals: 1, thousandDecimals: 0, plainZero: false });

export function OpsStatementsClient() {
  const ops = useOrgOps();
  const { statement } = ops;

  if (!ops.isLive) {
    return <OpsAuthGate section="statements" checking={!ops.authChecked} />;
  }

  return (
    <main id="main">
      <OpsShell
        current="statements"
        isLive={ops.isLive}
        authMode={ops.authMode}
        authWorkspaces={ops.authWorkspaces}
        statement={statement}
        period={ops.period}
        onPeriodChange={ops.setPeriod}
        onSwitchWorkspace={ops.switchAuthWorkspace}
        busy={ops.busy}
      />

      <div className="ops-subpage-head">
        <div>
          <h1>Quarterly accounting &amp; OPEX packet.</h1>
          <p>
            Mathematically reconciled across providers, departments, and seats—separating variable
            metered API OPEX from fixed seat subscriptions and <code>$0.0000</code> local compute.
          </p>
        </div>
        <button
          type="button"
          className="btn btn--pink stmt-print-btn no-print"
          onClick={() => window.print()}
        >
          <Icon name="download" size={16} />
          <span>Print / Save PDF Statement</span>
        </button>
      </div>

      <section
        id="statement"
        className="stmt-section"
        style={{ paddingTop: 12 }}
        aria-label="Quarterly OPEX statement"
      >
        <div className="section-inner">
          <ul className="guarantees-strip" aria-label="Mathematical reconciliation guarantees">
            <li className={statement.guarantees.ledger_balanced ? 'is-ok' : 'is-warn'}>
              <Icon name="check" size={14} />
              <span>
                {statement.guarantees.ledger_balanced
                  ? 'Ledger Reconciled ($0.0000 drift across providers & seats)'
                  : `Reconciliation delta: $${statement.guarantees.seat_sum_delta_usd.toFixed(2)}`}
              </span>
            </li>
            <li className={statement.guarantees.honest_billing_verified ? 'is-ok' : 'is-warn'}>
              <Icon name="shield" size={14} />
              <span>
                {statement.guarantees.honest_billing_verified
                  ? 'Honest Billing Verified (0 unpriced turns)'
                  : `${statement.guarantees.unpriced_turns_count} unpriced turn(s) flagged`}
              </span>
            </li>
            <li className="is-ok">
              <Icon name="lock" size={14} />
              <span>Zero Source Code · Zero Prompts · Zero Raw Emails</span>
            </li>
            <li className="is-ok">
              <Icon name="activity" size={14} />
              <span>
                {typeof statement.guarantees.exact_token_coverage_pct === 'number'
                  ? `Token Fidelity: ${statement.guarantees.exact_token_coverage_pct.toFixed(0)}% exact provider tokens (${statement.guarantees.estimated_token_turns ?? 0} heuristic)`
                  : `Sample Confidence: ${statement.guarantees.sample_confidence_pct.toFixed(0)}% (${statement.turns_total.toLocaleString()} turns)`}
              </span>
            </li>
            <li className="is-ok">
              <Icon name="check" size={14} />
              <span>Advisory Observability · List-Rate Estimate (Zero Hard Blockers)</span>
            </li>
          </ul>

          <dl className="stmt-meta-strip">
            <div>
              <dt>Entity / Workspace</dt>
              <dd>{statement.org_name}</dd>
            </div>
            <div>
              <dt>Period Covered</dt>
              <dd>
                {statement.period_label} ({statement.period_start_iso} → {statement.period_end_iso})
              </dd>
            </div>
            <div>
              <dt>GL Cost Center</dt>
              <dd>{statement.cost_center_code}</dd>
            </div>
            <div>
              <dt>Accounting Classification</dt>
              <dd>{statement.accounting_category}</dd>
            </div>
          </dl>

          <div className="stmt-grid">
            <div>
              <h2 className="stmt-subhead">1. Provider Compute &amp; API Spend Ledger</h2>
              <div className="ops-table-wrap">
                <table className="ops-table ops-table--providers">
                  <thead>
                    <tr>
                      <th scope="col">Provider</th>
                      <th scope="col">GL Classification</th>
                      <th scope="col" className="num">Turns</th>
                      <th scope="col" className="num">Shipped</th>
                      <th scope="col" className="num">Metered OPEX</th>
                      <th scope="col" className="num">Failure Waste</th>
                    </tr>
                  </thead>
                  <tbody>
                    {statement.provider_lines.length === 0 ? (
                      <tr>
                        <td colSpan={6} className="ops-empty-cell">
                          No seat-attributed telemetry recorded in {statement.period_label} yet.
                        </td>
                      </tr>
                    ) : (
                      statement.provider_lines.map((line) => (
                        <tr key={`${line.provider}-${line.billing_mode}`}>
                          <td>
                            <code className="cell-strong">{line.provider}</code>
                            <span className="cell-sub">{fmtTokens(line.total_tokens)} tokens</span>
                          </td>
                          <td>{line.gl_classification}</td>
                          <td className="num mono-cell">{line.turns.toLocaleString()}</td>
                          <td className="num mono-cell">
                            {line.verified_shipped_turns.toLocaleString()}
                          </td>
                          <td className="num mono-cell cell-strong">
                            {line.billing_mode === 'local_no_bill'
                              ? '$0.00 (local)'
                              : line.billing_mode === 'subscription'
                                ? 'Fixed seat'
                                : fmtMoney(line.metered_usd)}
                          </td>
                          <td className="num mono-cell">
                            {line.failure_waste_usd > 0 ? fmtMoney(line.failure_waste_usd) : '$0.00'}
                          </td>
                        </tr>
                      ))
                    )}
                  </tbody>
                  <tfoot>
                    <tr>
                      <th scope="row" colSpan={2}>
                        Total Variable Metered API OPEX ({statement.period_label})
                      </th>
                      <td className="num mono-cell">{statement.turns_total.toLocaleString()}</td>
                      <td className="num mono-cell">
                        {statement.verified_shipped_turns.toLocaleString()}
                      </td>
                      <td className="num mono-cell cell-strong">
                        {fmtMoney(statement.total_metered_api_usd)}
                      </td>
                      <td className="num mono-cell">{fmtMoney(statement.failure_waste_usd)}</td>
                    </tr>
                  </tfoot>
                </table>
              </div>
            </div>

            <div>
              <h2 className="stmt-subhead">2. Department &amp; Cost-Center Chargebacks</h2>
              <div className="ops-table-wrap">
                <table className="ops-table ops-table--depts">
                  <thead>
                    <tr>
                      <th scope="col">Department</th>
                      <th scope="col" className="num">Active Seats</th>
                      <th scope="col" className="num">Verified Lines</th>
                      <th scope="col" className="num">Measured Wait</th>
                      <th scope="col" className="num">Metered OPEX</th>
                    </tr>
                  </thead>
                  <tbody>
                    {statement.department_chargebacks.map((d) => (
                      <tr key={d.department}>
                        <td>
                          <strong className="cell-dept">{d.department}</strong>
                          <span className="cell-sub">{d.cost_center_code}</span>
                        </td>
                        <td className="num mono-cell">
                          {d.active_seats}/{d.seat_count}
                        </td>
                        <td className="num mono-cell">
                          {d.verified_lines_shipped.toLocaleString()}
                        </td>
                        <td className="num mono-cell">{d.measured_wait_hours.toFixed(1)} hrs</td>
                        <td className="num mono-cell cell-strong">{fmtMoney(d.metered_usd)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>
          </div>

          <div className="ink-plate digest-plate">
            <div>
              <span className="digest-label">
                Full-Ledger Canonical Accounting Digest (SHA-256)
              </span>
              <code className="digest-hash">{statement.statement_sha256}</code>
            </div>
            <p className="digest-note">
              Hashes every provider line, department chargeback, seat ledger row, and reconciliation
              state. Altering a single cent invalidates this digest.
            </p>
          </div>
        </div>
      </section>
    </main>
  );
}
