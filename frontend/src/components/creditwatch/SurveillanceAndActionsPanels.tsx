// [LAYER: UI]
'use client';

import Link from 'next/link';
import type {
  CreditPublication,
  CreditWatchOverviewResponse,
  ResolveExternalEvidencePayload,
  SurveillanceTrigger,
} from '../../creditwatch/types';
import {
  AuthorityBadge,
  CreditRatingBadge,
  CreditWatchPill,
  OriginTag,
  OutlookBadge,
  formatUtcTimestamp,
} from './CreditWatchBadges';

interface CreditWatchDocketPanelProps {
  overview: CreditWatchOverviewResponse;
  isAdmin: boolean;
  onOpenDesk: () => void;
  onOpenDeskForProvider: (providerId: string) => void;
  onOpenProviderOpinion: (providerId: string) => void;
  onOpenPublication: (pub: CreditPublication) => void;
}

export function CreditWatchDocketPanel({
  overview,
  isAdmin,
  onOpenDesk,
  onOpenDeskForProvider,
  onOpenProviderOpinion,
  onOpenPublication,
}: CreditWatchDocketPanelProps) {
  return (
    <div>
      <section className="cw-plate">
        <div className="cw-plate__head">
          <div>
            <h2 className="cw-plate__title">Active CreditWatch Surveillance Docket</h2>
            <p className="cw-plate__sub">
              CreditWatch indicates an active near-term review triggered by material operational,
              behavioral, commercial, or governance developments. Placement never automatically
              mutates the standing rating.
            </p>
          </div>
          {isAdmin && (
            <button type="button" className="cw-btn cw-btn--primary" onClick={onOpenDesk}>
              Place Provider on CreditWatch
            </button>
          )}
        </div>

        {overview.active_creditwatch.length === 0 ? (
          <div className="cw-alert" style={{ marginBottom: 0 }}>
            No providers are currently placed on active CreditWatch. Inspect Market Surveillance
            triggers or open the Analyst Desk to place a provider on CreditWatch Positive, Negative,
            or Developing.
          </div>
        ) : (
          <div className="cw-table-wrap">
            <table className="cw-table">
              <thead>
                <tr>
                  <th>Provider</th>
                  <th>Standing Rating</th>
                  <th>Designation</th>
                  <th>Placed (UTC)</th>
                  <th>Resolution Window</th>
                  <th>Analytical Basis</th>
                  <th>Actions</th>
                </tr>
              </thead>
              <tbody>
                {overview.active_creditwatch.map((cw) => {
                  const bulletin = overview.publications.find(
                    (p) => p.publication_id === cw.placement_bulletin_id,
                  );
                  return (
                    <tr key={cw.case_id}>
                      <td>
                        <strong>{cw.provider_display_name}</strong>
                        <div className="cw-mono" style={{ fontSize: '0.7rem', color: '#9ba8cb' }}>
                          {cw.case_id}
                        </div>
                      </td>
                      <td>
                        <CreditRatingBadge rating={cw.rating_at_placement} />
                      </td>
                      <td>
                        <CreditWatchPill direction={cw.direction} />
                      </td>
                      <td className="cw-mono">{formatUtcTimestamp(cw.placed_at_ms)}</td>
                      <td className="cw-mono">{cw.expected_resolution_window}</td>
                      <td style={{ maxWidth: 340, color: '#d5dff7' }}>{cw.analytical_basis}</td>
                      <td>
                        <div style={{ display: 'flex', gap: 6 }}>
                          {isAdmin && bulletin && (
                            <button
                              type="button"
                              className="cw-btn cw-btn--sm"
                              onClick={() => onOpenPublication(bulletin)}
                            >
                              Bulletin
                            </button>
                          )}
                          {isAdmin ? (
                            <button
                              type="button"
                              className="cw-btn cw-btn--sm cw-btn--primary"
                              onClick={() => onOpenDeskForProvider(cw.provider_id)}
                            >
                              Resolve
                            </button>
                          ) : (
                            <button
                              type="button"
                              className="cw-btn cw-btn--sm"
                              onClick={() => onOpenProviderOpinion(cw.provider_id)}
                            >
                              View Breakdown
                            </button>
                          )}
                        </div>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
      </section>

      {overview.resolved_creditwatch.length > 0 && (
        <section className="cw-plate">
          <h3 className="cw-plate__title">Resolved CreditWatch History</h3>
          <div className="cw-table-wrap" style={{ marginTop: 12 }}>
            <table className="cw-table">
              <thead>
                <tr>
                  <th>Provider</th>
                  <th>Prior Watch</th>
                  <th>Resolved (UTC)</th>
                  <th>Resolution Summary</th>
                  <th>Bulletin</th>
                </tr>
              </thead>
              <tbody>
                {overview.resolved_creditwatch.map((cw) => {
                  const resPub = overview.publications.find(
                    (p) => p.publication_id === cw.resolution_bulletin_id,
                  );
                  return (
                    <tr key={cw.case_id}>
                      <td>{cw.provider_display_name}</td>
                      <td>
                        <CreditWatchPill direction={cw.direction} />
                      </td>
                      <td className="cw-mono">{formatUtcTimestamp(cw.resolved_at_ms)}</td>
                      <td style={{ color: '#cbd6f3' }}>{cw.resolution_summary ?? 'Resolved'}</td>
                      <td>
                        {isAdmin && resPub ? (
                          <button
                            type="button"
                            className="cw-btn cw-btn--sm"
                            onClick={() => onOpenPublication(resPub)}
                          >
                            Read Bulletin
                          </button>
                        ) : (
                          <button
                            type="button"
                            className="cw-btn cw-btn--sm"
                            onClick={() => onOpenProviderOpinion(cw.provider_id)}
                          >
                            View Breakdown
                          </button>
                        )}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        </section>
      )}
    </div>
  );
}

interface RatingActionsPanelProps {
  overview: CreditWatchOverviewResponse;
  isAdmin: boolean;
  onOpenDesk: () => void;
  onOpenProviderOpinion: (providerId: string) => void;
  onOpenPublication: (pub: CreditPublication) => void;
}

export function RatingActionsPanel({
  overview,
  isAdmin,
  onOpenDesk,
  onOpenProviderOpinion,
  onOpenPublication,
}: RatingActionsPanelProps) {
  return (
    <section className="cw-plate">
      <div className="cw-plate__head">
        <div>
          <h2 className="cw-plate__title">Historical Rating Actions Archive</h2>
          <p className="cw-plate__sub">
            Immutable institutional record of every assignment, affirmation, upgrade, downgrade,
            suspension, and withdrawal. Every action is bound to a reproducible SHA-256 digest and
            an eight-paragraph Rating Action Report.
          </p>
        </div>
        {isAdmin && (
          <button type="button" className="cw-btn cw-btn--primary" onClick={onOpenDesk}>
            Convene Rating Action
          </button>
        )}
      </div>

      {overview.recent_actions.length === 0 ? (
        <div className="cw-alert" style={{ marginBottom: 0 }}>
          No rating actions recorded yet. Once providers satisfy the minimum evidence sufficiency
          gate or the Rating Committee convenes an action, full auditable records will appear here.
        </div>
      ) : (
        <div className="cw-table-wrap">
          <table className="cw-table">
            <thead>
              <tr>
                <th>Timestamp (UTC)</th>
                <th>Provider</th>
                <th>Action</th>
                <th>Transition</th>
                <th>Outlook</th>
                <th>Authority</th>
                <th>Evidence</th>
                <th>Publication</th>
              </tr>
            </thead>
            <tbody>
              {overview.recent_actions.map((act) => {
                const pub = overview.publications.find(
                  (p) => p.publication_id === act.publication_id,
                );
                return (
                  <tr key={act.action_id}>
                    <td className="cw-mono">{formatUtcTimestamp(act.decided_at_ms)}</td>
                    <td>
                      <button
                        type="button"
                        onClick={() => onOpenProviderOpinion(act.provider_id)}
                        style={{
                          background: 'none',
                          border: 0,
                          padding: 0,
                          color: '#ffffff',
                          fontWeight: 700,
                          cursor: 'pointer',
                        }}
                      >
                        {act.provider_display_name}
                      </button>
                      <div className="cw-mono" style={{ fontSize: '0.68rem', color: '#9ba8cb' }}>
                        SHA {act.record_sha256.slice(0, 12)}
                      </div>
                    </td>
                    <td>
                      <strong>{act.action_type.replace(/_/g, ' ').toUpperCase()}</strong>
                    </td>
                    <td>
                      <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                        <CreditRatingBadge rating={act.previous_rating} size="sm" />
                        <span className="cw-mono" style={{ color: '#9ba8cb' }}>
                          →
                        </span>
                        <CreditRatingBadge rating={act.new_rating} size="sm" />
                      </span>
                    </td>
                    <td>
                      <OutlookBadge outlook={act.new_outlook} />
                    </td>
                    <td>
                      <AuthorityBadge authority={act.authority} />
                    </td>
                    <td className="cw-mono" style={{ fontSize: '0.75rem' }}>
                      {act.observed_turns} turns ({act.evidence_sufficiency})
                    </td>
                    <td>
                      {isAdmin && pub ? (
                        <button
                          type="button"
                          className="cw-btn cw-btn--sm cw-btn--primary"
                          onClick={() => onOpenPublication(pub)}
                        >
                          8-Para Report
                        </button>
                      ) : (
                        <button
                          type="button"
                          className="cw-btn cw-btn--sm"
                          onClick={() => onOpenProviderOpinion(act.provider_id)}
                        >
                          View Breakdown
                        </button>
                      )}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}

interface MarketSurveillancePanelProps {
  overview: CreditWatchOverviewResponse;
  isAdmin: boolean;
  mutating: boolean;
  onOpenDesk: () => void;
  onOpenProviderOpinion: (providerId: string) => void;
  onInitiateWatchFromTrigger: (trigger: SurveillanceTrigger) => void;
  onResolveExternalEvidence: (
    evidenceId: string,
    providerId: string,
    payload: ResolveExternalEvidencePayload,
  ) => Promise<{ ok: boolean; message?: string }>;
}

export function MarketSurveillancePanel({
  overview,
  isAdmin,
  mutating,
  onOpenDesk,
  onOpenProviderOpinion,
  onInitiateWatchFromTrigger,
  onResolveExternalEvidence,
}: MarketSurveillancePanelProps) {
  return (
    <div>
      <section className="cw-plate">
        <div className="cw-plate__head">
          <div>
            <h2 className="cw-plate__title">
              Market Surveillance — Material Credit Standing Triggers
            </h2>
            <p className="cw-plate__sub">
              Continuous surveillance detecting persistent service deterioration, latency volatility
              regimes, commercial waste tax anomalies, and external governance filings.
            </p>
          </div>
          <Link href="/signals" className="cw-btn">
            View Market Quant Signals
          </Link>
        </div>

        {overview.surveillance_triggers.length === 0 ? (
          <div className="cw-alert" style={{ marginBottom: 0 }}>
            No active surveillance triggers tripped in the current telemetry observation window.
            Filing external commercial or governance evidence in the Analyst Desk will immediately
            surface material triggers here.
          </div>
        ) : (
          <div className="cw-table-wrap">
            <table className="cw-table">
              <thead>
                <tr>
                  <th>Severity</th>
                  <th>Provider</th>
                  <th>Trigger Category</th>
                  <th>Provenance</th>
                  <th>Signal</th>
                  <th>Recommended Watch</th>
                  <th>Action</th>
                </tr>
              </thead>
              <tbody>
                {overview.surveillance_triggers.map((tr) => (
                  <tr key={tr.trigger_id}>
                    <td>
                      <span
                        className={`cw-pill ${tr.severity === 'critical' || tr.severity === 'high' ? 'cw-pill--negative' : tr.severity === 'medium' ? 'cw-pill--developing' : 'cw-pill--positive'}`}
                      >
                        {tr.severity.toUpperCase()}
                      </span>
                    </td>
                    <td>
                      <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                        <CreditRatingBadge rating={tr.current_rating} size="sm" />
                        <strong>{tr.provider_display_name}</strong>
                      </div>
                    </td>
                    <td>
                      <strong>{tr.category}</strong>
                      <div style={{ fontSize: '0.78rem', color: '#b7c4e4' }}>{tr.headline}</div>
                    </td>
                    <td>
                      <OriginTag origin={tr.origin} />
                    </td>
                    <td className="cw-mono">{tr.metric_badge}</td>
                    <td>
                      <CreditWatchPill direction={tr.suggested_creditwatch} />
                    </td>
                    <td>
                      {isAdmin ? (
                        <button
                          type="button"
                          className="cw-btn cw-btn--sm cw-btn--primary"
                          onClick={() => onInitiateWatchFromTrigger(tr)}
                        >
                          {tr.already_on_creditwatch ? 'Review Case' : 'Initiate Watch'}
                        </button>
                      ) : (
                        <button
                          type="button"
                          className="cw-btn cw-btn--sm"
                          onClick={() => onOpenProviderOpinion(tr.provider_id)}
                        >
                          View Breakdown
                        </button>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>

      {/* External Evidence Docket */}
      <section className="cw-plate">
        <div className="cw-plate__head">
          <div>
            <h3 className="cw-plate__title">External Evidence Docket</h3>
            <p className="cw-plate__sub">
              Verifiable commercial, governance, and outage filings explicitly separated from
              directly observed telemetry receipts.
            </p>
          </div>
          {isAdmin && (
            <button type="button" className="cw-btn" onClick={onOpenDesk}>
              File External Evidence
            </button>
          )}
        </div>
        {overview.external_evidence.length === 0 ? (
          <div style={{ color: '#9ba8cb', fontSize: '0.86rem' }}>
            No external evidence filings currently recorded on the docket.
          </div>
        ) : (
          <div className="cw-table-wrap">
            <table className="cw-table">
              <thead>
                <tr>
                  <th>Status</th>
                  <th>Provider</th>
                  <th>Pillar</th>
                  <th>Severity</th>
                  <th>Filing</th>
                  <th>Reference</th>
                  <th>Remediation</th>
                </tr>
              </thead>
              <tbody>
                {overview.external_evidence.map((ev) => (
                  <tr key={ev.evidence_id}>
                    <td>
                      <span
                        className={`cw-pill ${ev.active ? 'cw-pill--negative' : 'cw-pill--positive'}`}
                      >
                        {ev.active ? 'ACTIVE' : 'REMEDIATED'}
                      </span>
                    </td>
                    <td>{ev.provider_id}</td>
                    <td>{ev.pillar.replace(/_/g, ' ')}</td>
                    <td>
                      <span
                        className={`cw-pill ${ev.severity === 'critical' || ev.severity === 'high' ? 'cw-pill--negative' : 'cw-pill--developing'}`}
                      >
                        {ev.severity.toUpperCase()}
                      </span>
                    </td>
                    <td>
                      <strong>{ev.headline}</strong>
                      <div style={{ fontSize: '0.78rem', color: '#b4c2e3' }}>{ev.detail}</div>
                      {ev.resolution_note && (
                        <div style={{ fontSize: '0.74rem', color: '#9dffb7', marginTop: 4 }}>
                          Resolution: {ev.resolution_note}
                        </div>
                      )}
                    </td>
                    <td className="cw-mono" style={{ fontSize: '0.75rem' }}>
                      {ev.source_reference}
                    </td>
                    <td>
                      {ev.active ? (
                        <button
                          type="button"
                          className="cw-btn cw-btn--sm"
                          disabled={mutating}
                          onClick={() =>
                            void onResolveExternalEvidence(ev.evidence_id, ev.provider_id, {
                              resolution_note: 'Remediation confirmed via surveillance docket audit.',
                              resolved_by: 'MEOW/ACC Surveillance Desk',
                            })
                          }
                        >
                          Mark Remediated
                        </button>
                      ) : (
                        <span className="cw-mono" style={{ fontSize: '0.72rem', color: '#95a3c6' }}>
                          {formatUtcTimestamp(ev.resolved_at_ms)}
                        </span>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>
    </div>
  );
}
