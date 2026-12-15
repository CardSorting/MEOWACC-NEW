// [LAYER: UI]
'use client';

import Link from 'next/link';
import { useState, type FormEvent } from 'react';
import type { SeatRole } from '@/ops/types';
import { useOrgOps } from '@/ops/useOrgOps';
import { OpsAuthGate } from './OpsAuthGate';
import { OpsShell } from './OpsShell';

type SeatFilter = 'all' | 'active' | 'idle' | 'breach' | 'suspended';

function fmtMoney(val: number): string {
  return `$${val.toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
}

export function OpsSeatsClient() {
  const ops = useOrgOps();
  const { statement, busy, feedback } = ops;
  const isSolo = statement.tier === 'solo';

  const [filter, setFilter] = useState<SeatFilter>('all');
  const [search, setSearch] = useState('');
  const [editingCapSeatId, setEditingCapSeatId] = useState<string | null>(null);
  const [editingCapVal, setEditingCapVal] = useState('');

  const [seatHandle, setSeatHandle] = useState('');
  const [seatRole, setSeatRole] = useState<SeatRole>('engineer');
  const [seatDept, setSeatDept] = useState('Forward Deployed');
  const [seatCap, setSeatCap] = useState('250');

  const handleAddSeat = async (e: FormEvent) => {
    e.preventDefault();
    const capNum = seatCap.trim() ? Number(seatCap) : null;
    await ops.addSeat({
      handle: seatHandle,
      role: seatRole,
      department: seatDept,
      monthlyCap: capNum != null && Number.isFinite(capNum) ? capNum : null,
    });
    setSeatHandle('');
  };

  const handleSaveCap = async (seatId: string) => {
    const trimmed = editingCapVal.trim();
    if (trimmed === '' || Number(trimmed) === 0) {
      await ops.updateSeatCap(seatId, null);
      setEditingCapSeatId(null);
      return;
    }
    const num = Number(trimmed);
    if (Number.isFinite(num) && num > 0) {
      await ops.updateSeatCap(seatId, num);
    }
    setEditingCapSeatId(null);
  };

  const q = search.trim().toLowerCase();
  const filteredSeats = statement.seat_ledger.filter((seat) => {
    if (filter === 'active' && seat.status !== 'active') return false;
    if (filter === 'idle' && seat.status !== 'idle') return false;
    if (filter === 'suspended' && seat.status !== 'suspended') return false;
    if (filter === 'breach' && !seat.cap_breached) return false;
    if (
      q &&
      !seat.display_handle.toLowerCase().includes(q) &&
      !seat.department.toLowerCase().includes(q) &&
      !seat.role.toLowerCase().includes(q)
    ) {
      return false;
    }
    return true;
  });

  if (!ops.isLive) {
    return <OpsAuthGate section="seats" checking={!ops.authChecked} />;
  }

  return (
    <main id="main">
      <OpsShell
        current="seats"
        isLive={ops.isLive}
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
          <h1>{isSolo ? 'Your personal Solo seat.' : 'Team seats & advisory spend alerts.'}</h1>
          <p>
            {isSolo
              ? 'Solo Maker ($0/mo) includes 1 owner seat with optional personal spend alerts (observability only). Upgrade to Small Studio (up to 15 seats flat) whenever you invite teammates.'
              : 'Track per-engineer estimated API spend with non-blocking advisory alert targets, reclaim ghost seats before renewal, and keep every seat mapped to a non-PII install hash.'}
          </p>
        </div>
        {isSolo ? (
          <Link href="/account/billing" className="btn btn--pink">
            Compare Team Plans →
          </Link>
        ) : (
          <a href="#provision-seat" className="btn btn--pink">
            + Provision Seat
          </a>
        )}
      </div>

      <section className="seats-section" style={{ paddingTop: 12 }} aria-label="Seat management">
        <div className="section-inner">
          <dl className="seat-summary-strip">
            <div>
              <dt>Provisioned</dt>
              <dd>{statement.provisioned_seats}</dd>
            </div>
            <div>
              <dt>Active</dt>
              <dd className="val-good-plum">{statement.active_seats}</dd>
            </div>
            <div>
              <dt>Idle / Reclaimable</dt>
              <dd className={statement.idle_seats > 0 ? 'val-warn-plum' : ''}>
                {statement.idle_seats}
              </dd>
            </div>
            <div>
              <dt>Suspended</dt>
              <dd>{statement.suspended_seats}</dd>
            </div>
          </dl>

          <div className="ops-filter-bar">
            <div className="ws-seg" role="tablist" aria-label="Filter seats by status">
              {(
                [
                  { id: 'all', label: `All (${statement.seat_ledger.length})` },
                  { id: 'active', label: 'Active' },
                  { id: 'idle', label: 'Idle' },
                  { id: 'breach', label: 'Alert Crossed' },
                  { id: 'suspended', label: 'Suspended' },
                ] as const
              ).map((tab) => (
                <button
                  key={tab.id}
                  type="button"
                  role="tab"
                  aria-selected={filter === tab.id}
                  className={filter === tab.id ? 'is-active' : ''}
                  onClick={() => setFilter(tab.id)}
                >
                  {tab.label}
                </button>
              ))}
            </div>

            <input
              type="search"
              className="ops-search-input"
              placeholder="Search handle, role, or dept…"
              aria-label="Search seats"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
            />
          </div>

          <div className="ops-table-wrap">
            <table className="ops-table ops-table--seats">
              <thead>
                <tr>
                  <th scope="col">Seat Handle &amp; Role</th>
                  <th scope="col">Department</th>
                  <th scope="col">Status</th>
                  <th scope="col" className="num">Turns</th>
                  <th scope="col" className="num">Ship %</th>
                  <th scope="col" className="num">Est. Spend / Alert</th>
                  <th scope="col" className="num">Actions</th>
                </tr>
              </thead>
              <tbody>
                {filteredSeats.length === 0 ? (
                  <tr>
                    <td colSpan={7} className="ops-empty-cell">
                      No seats match the current filter.
                    </td>
                  </tr>
                ) : (
                  filteredSeats.map((seat) => (
                    <tr key={seat.seat_id}>
                      <td>
                        <code className="cell-strong">{seat.display_handle}</code>
                        <span className="cell-sub">{seat.role}</span>
                      </td>
                      <td>{seat.department}</td>
                      <td>
                        <span
                          className={`seat-pill seat-pill--${seat.cap_breached ? 'breach' : seat.status}`}
                          title={
                            seat.cap_breached
                              ? 'Advisory spend alert crossed — observability only, never blocks execution.'
                              : undefined
                          }
                        >
                          {seat.cap_breached
                            ? 'Above Target'
                            : seat.reclamation_recommended && seat.status === 'idle'
                              ? 'Idle · Reclaim'
                              : seat.status}
                        </span>
                      </td>
                      <td className="num mono-cell">{seat.turns.toLocaleString()}</td>
                      <td className="num mono-cell">
                        {seat.turns > 0 ? `${Math.round(seat.verified_ship_rate * 100)}%` : '—'}
                      </td>
                      <td className="num mono-cell">
                        {editingCapSeatId === seat.seat_id ? (
                          <span className="cap-edit-inline">
                            <input
                              type="number"
                              min={0}
                              step={25}
                              placeholder="0 = none"
                              value={editingCapVal}
                              onChange={(e) => setEditingCapVal(e.target.value)}
                              aria-label={`Monthly advisory spend alert for ${seat.display_handle}`}
                            />
                            <button
                              type="button"
                              className="seat-action-btn seat-action-btn--reclaim"
                              onClick={() => void handleSaveCap(seat.seat_id)}
                            >
                              Save
                            </button>
                            <button
                              type="button"
                              className="seat-action-btn"
                              onClick={() => {
                                setEditingCapVal('');
                                void ops.updateSeatCap(seat.seat_id, null);
                                setEditingCapSeatId(null);
                              }}
                            >
                              Clear
                            </button>
                          </span>
                        ) : (
                          <>
                            ~{fmtMoney(seat.metered_usd)}
                            {seat.monthly_budget_cap_usd != null &&
                              seat.monthly_budget_cap_usd > 0 && (
                                <span className="cell-sub">
                                  alert {fmtMoney(seat.monthly_budget_cap_usd)}/mo
                                </span>
                              )}
                          </>
                        )}
                      </td>
                      <td className="num">
                        <span className="seat-actions-group">
                          {editingCapSeatId !== seat.seat_id && (
                            <button
                              type="button"
                              className="seat-action-btn"
                              onClick={() => {
                                setEditingCapSeatId(seat.seat_id);
                                setEditingCapVal(
                                  seat.monthly_budget_cap_usd && seat.monthly_budget_cap_usd > 0
                                    ? String(seat.monthly_budget_cap_usd)
                                    : '',
                                );
                              }}
                            >
                              Edit alert
                            </button>
                          )}
                          {seat.status === 'suspended' ? (
                            <button
                              type="button"
                              className="seat-action-btn"
                              disabled={busy}
                              onClick={() => void ops.toggleSeatStatus(seat.seat_id, 'active')}
                            >
                              Reactivate
                            </button>
                          ) : seat.role !== 'owner' ? (
                            <button
                              type="button"
                              className={`seat-action-btn ${seat.status === 'idle' ? 'seat-action-btn--reclaim' : ''}`}
                              disabled={busy}
                              onClick={() => void ops.toggleSeatStatus(seat.seat_id, 'suspended')}
                            >
                              {seat.status === 'idle' ? 'Reclaim' : 'Suspend'}
                            </button>
                          ) : (
                            <span className="cell-sub">Owner</span>
                          )}
                        </span>
                      </td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>

          {isSolo ? (
            <div className="ops-solo-banner" style={{ marginTop: 22 }}>
              <div className="ops-solo-banner__copy">
                <strong>Solo Maker includes 1 personal seat ($0/mo)</strong>
                <p>
                  No multi-seat provisioning or idle-seat reclamation needed for solo builders. Need
                  to add collaborators or finance reviewers? Small Studio covers up to 15 seats for
                  one flat fee.
                </p>
              </div>
              <div className="ops-solo-banner__actions">
                <Link href="/account/billing" className="btn btn--pink">
                  Upgrade to Small Studio →
                </Link>
                <Link href="/account/insights" className="btn btn--ghost-plum">
                  My Usage &amp; Insights
                </Link>
              </div>
            </div>
          ) : (
            <form id="provision-seat" className="seat-add-form" onSubmit={handleAddSeat}>
              <div className="seat-add-form__head">
                <strong>Provision a new team seat</strong>
                <span>
                  Assigns a salted non-PII install hash and optional advisory monthly spend alert
                  (non-blocking observability).
                </span>
              </div>
              <div className="seat-add-form__grid">
                <input
                  type="text"
                  value={seatHandle}
                  onChange={(e) => setSeatHandle(e.target.value)}
                  placeholder="Seat handle (e.g. jordan-core)"
                  aria-label="Seat handle"
                  required
                />
                <select
                  value={seatRole}
                  onChange={(e) => setSeatRole(e.target.value as SeatRole)}
                  aria-label="Seat role"
                >
                  <option value="engineer">Engineer</option>
                  <option value="lead">Engineering Lead</option>
                  <option value="finance">Finance / FinOps</option>
                </select>
                <input
                  type="text"
                  value={seatDept}
                  onChange={(e) => setSeatDept(e.target.value)}
                  placeholder="Department"
                  aria-label="Department"
                />
                <input
                  type="number"
                  min={0}
                  step={25}
                  value={seatCap}
                  onChange={(e) => setSeatCap(e.target.value)}
                  placeholder="Advisory alert ($/mo, optional)"
                  aria-label="Advisory monthly spend alert USD"
                />
                <button type="submit" className="btn btn--pink seat-submit-btn" disabled={busy}>
                  Add seat
                </button>
              </div>
            </form>
          )}

          {feedback && (
            <p className={`ops-feedback ops-feedback--${feedback.tone}`} role="status">
              {feedback.message}
            </p>
          )}
        </div>
      </section>
    </main>
  );
}
