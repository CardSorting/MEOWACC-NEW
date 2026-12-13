// [LAYER: UI]
'use client';

import { useState } from 'react';
import Link from 'next/link';
import type {
  CreditPublication,
  ProviderCreditProfileResponse,
  ResolveExternalEvidencePayload,
} from '@/creditwatch/types';
import {
  AuthorityBadge,
  CreditRatingBadge,
  CreditWatchPill,
  OriginTag,
  OutlookBadge,
  PillarBandBadge,
  formatUtcTimestamp,
} from './CreditWatchBadges';

export function ProviderOpinionView({
  profile,
  mutating,
  onOpenDesk,
  onOpenPublication,
  onResolveEvidence,
}: {
  profile: ProviderCreditProfileResponse;
  mutating?: boolean;
  onOpenDesk: (providerId: string) => void;
  onOpenPublication: (pub: CreditPublication) => void;
  onResolveEvidence?: (
    evidenceId: string,
    providerId: string,
    payload: ResolveExternalEvidencePayload,
  ) => Promise<{ ok: boolean; message?: string }>;
}) {
  const { opinion } = profile;
  const bp = opinion.behavioral_penalty;
  const [copiedBadge, setCopiedBadge] = useState(false);

  const badgePath = `/api/creditwatch/v1/badge/${encodeURIComponent(opinion.provider_id)}.svg`;
  const badgeMarkdown = `[![MEOW/ACC CreditWatch ${opinion.display_name}](https://meowacc.com${badgePath})](https://meowacc.com/creditwatch?tab=opinions&provider=${encodeURIComponent(opinion.provider_id)})`;

  const copyBadgeMarkdown = () => {
    if (typeof navigator === 'undefined' || !navigator.clipboard) return;
    void navigator.clipboard.writeText(badgeMarkdown).then(() => {
      setCopiedBadge(true);
      setTimeout(() => setCopiedBadge(false), 1800);
    });
  };

  return (
    <div>
      {/* Formal Rating Seal & Summary Header */}
      <section className="cw-plate">
        <div
          style={{
            display: 'flex',
            flexWrap: 'wrap',
            alignItems: 'flex-start',
            justifyContent: 'space-between',
            gap: 16,
            paddingBottom: 16,
            borderBottom: '1px solid rgba(169, 185, 255, 0.14)',
          }}
        >
          <div style={{ display: 'flex', alignItems: 'center', gap: 14 }}>
            <span
              className="cmc-monogram"
              style={{
                background: opinion.color_hex,
                width: 48,
                height: 48,
                fontSize: '0.96rem',
                flexShrink: 0,
              }}
            >
              {opinion.monogram}
            </span>
            <div>
              <h2 className="cw-plate__title" style={{ fontSize: '1.45rem' }}>
                {opinion.display_name} — Provider Credit Opinion
              </h2>
              <div style={{ display: 'flex', flexWrap: 'wrap', gap: 7, marginTop: 6 }}>
                <AuthorityBadge authority={opinion.authority} />
                <OutlookBadge outlook={opinion.outlook} />
                <CreditWatchPill direction={opinion.creditwatch} />
                <span className="cw-origin-tag">{opinion.tier_label}</span>
                <span className="cw-origin-tag">{opinion.methodology_version}</span>
              </div>
            </div>
          </div>

          <div style={{ display: 'flex', alignItems: 'center', gap: 14 }}>
            <div style={{ textAlign: 'right' }}>
              <div style={{ fontSize: '0.74rem', color: '#9ba8cb', fontWeight: 700 }}>
                {opinion.grade_category}
              </div>
              <div style={{ fontSize: '0.92rem', color: '#ffffff', fontWeight: 800 }}>
                {opinion.rating_classification}
              </div>
              {opinion.committee_override &&
                opinion.algorithmic_indicated_rating !== opinion.current_rating && (
                  <div className="cw-mono" style={{ fontSize: '0.72rem', color: '#ff9ad0' }}>
                    Model Indicated: {opinion.algorithmic_indicated_rating}
                  </div>
                )}
            </div>
            <CreditRatingBadge rating={opinion.current_rating} size="lg" />
          </div>
        </div>

        <p style={{ margin: '14px 0 12px', fontSize: '0.92rem', lineHeight: 1.6, color: '#dce4fa' }}>
          {opinion.rating_definition}
        </p>

        <div className="cw-stats-strip" style={{ paddingTop: 10 }}>
          <div className="cw-stat-cell">
            <span className="cw-stat-cell__label">Evidence Sufficiency</span>
            <span className="cw-stat-cell__value" style={{ fontSize: '1rem' }}>
              {opinion.evidence_sufficiency.toUpperCase()}
            </span>
            <span className="cw-stat-cell__sub">
              {opinion.observed_turns.toLocaleString()} turns · {opinion.distinct_time_buckets} buckets
            </span>
          </div>
          <div className="cw-stat-cell">
            <span className="cw-stat-cell__label">Behavioral Volatility</span>
            <span className="cw-stat-cell__value" style={{ fontSize: '1rem' }}>
              -{bp.deduplicated_notch_penalty} notch(es)
            </span>
            <span className="cw-stat-cell__sub">
              Tail: {bp.latency_tail_ratio != null ? `${bp.latency_tail_ratio.toFixed(2)}x` : 'N/A'} · Raw: -{bp.raw_notch_penalty}
            </span>
          </div>
          <div className="cw-stat-cell">
            <span className="cw-stat-cell__label">Active / Catalog Models</span>
            <span className="cw-stat-cell__value" style={{ fontSize: '1rem' }}>
              {opinion.active_models_count} / {opinion.catalog_models_count}
            </span>
            <span className="cw-stat-cell__sub">{opinion.wire_protocol}</span>
          </div>
          <div className="cw-stat-cell">
            <span className="cw-stat-cell__label">Last Decision</span>
            <span className="cw-stat-cell__value" style={{ fontSize: '0.86rem' }}>
              {formatUtcTimestamp(opinion.last_decided_at_ms)}
            </span>
            <span className="cw-stat-cell__sub">Status: {opinion.status}</span>
          </div>
        </div>

        <div style={{ display: 'flex', flexWrap: 'wrap', gap: 10, marginTop: 14 }}>
          <button
            type="button"
            className="cw-btn cw-btn--primary"
            onClick={() => onOpenDesk(opinion.provider_id)}
          >
            Convene Committee / Analyst Desk
          </button>
          <Link href={`/providers/${opinion.provider_id}`} className="cw-btn">
            View Provider Exchange Telemetry
          </Link>
        </div>

        <div className="cw-badge-embed">
          <div style={{ display: 'flex', alignItems: 'center', gap: 10, flexWrap: 'wrap' }}>
            <span className="cw-origin-tag">EMBEDDABLE CREDIT SHIELD</span>
            <code className="cw-mono" style={{ fontSize: '0.74rem', color: '#c4d2f5' }}>
              {badgePath}
            </code>
          </div>
          <div style={{ display: 'flex', gap: 8 }}>
            <button type="button" className="cw-btn cw-btn--sm" onClick={copyBadgeMarkdown}>
              {copiedBadge ? 'Copied Markdown' : 'Copy README Badge'}
            </button>
            <a
              href={badgePath}
              target="_blank"
              rel="noopener noreferrer"
              className="cw-btn cw-btn--sm"
            >
              Open SVG
            </a>
          </div>
        </div>
      </section>

      {/* Rating Rationale & Non-Linear Caps */}
      <section className="cw-plate">
        <div className="cw-plate__head">
          <div>
            <h3 className="cw-plate__title">Analyst Rating Rationale</h3>
            <p className="cw-plate__sub">
              Formal institutional opinion distinguishing directly observed telemetry from derived indicators and committee judgment.
            </p>
          </div>
        </div>
        <div className="cw-publication__body" style={{ maxWidth: '100%' }}>
          {opinion.rating_rationale.map((para, i) => (
            <div key={i} className="cw-pub-para">
              <h4>
                <span>{para.heading}</span>
                <OriginTag origin={para.origin} />
              </h4>
              <p>{para.body}</p>
            </div>
          ))}
        </div>
        {opinion.structural_caps_applied.length > 0 && (
          <div className="cw-alert" style={{ marginTop: 16, marginBottom: 0 }}>
            <strong>Non-Linear Structural Ceilings & Penalties Active:</strong>
            <ul className="cw-list">
              {opinion.structural_caps_applied.map((c, i) => (
                <li key={i}>{c}</li>
              ))}
            </ul>
          </div>
        )}
      </section>

      {/* Six Analytical Pillars */}
      <section className="cw-plate">
        <div className="cw-plate__head">
          <div>
            <h3 className="cw-plate__title">Six-Pillar Analytical Assessment ({opinion.methodology_version})</h3>
            <p className="cw-plate__sub">
              Evaluated non-linearly according to the {opinion.tier_label} risk transmission archetype.
            </p>
          </div>
        </div>
        <div className="cw-pillar-grid">
          {opinion.pillars.map((p) => (
            <div key={p.pillar} className="cw-pillar-box">
              <div className="cw-pillar-box__top">
                <h4>
                  {p.numeral}. {p.title}
                </h4>
                <PillarBandBadge band={p.band} />
              </div>
              <div
                style={{
                  display: 'flex',
                  flexWrap: 'wrap',
                  alignItems: 'center',
                  gap: 6,
                  marginBottom: 8,
                }}
              >
                <OriginTag origin={p.primary_origin} />
                {p.signal_score != null && (
                  <span className="cw-mono" style={{ fontSize: '0.74rem', color: '#a9b9ff' }}>
                    Indicator {p.signal_score.toFixed(1)}/100
                  </span>
                )}
              </div>
              <p style={{ margin: '0 0 8px', fontSize: '0.84rem', color: '#dce4fa', lineHeight: 1.5 }}>
                {p.summary}
              </p>
              <div style={{ fontSize: '0.75rem', color: '#9ba8cb', marginBottom: 6 }}>
                Role: {p.contextual_role}
              </div>
              {p.key_observations.length > 0 && (
                <ul className="cw-list">
                  {p.key_observations.map((obs, idx) => (
                    <li key={idx}>{obs}</li>
                  ))}
                </ul>
              )}
              {p.limitations.length > 0 && (
                <div style={{ marginTop: 8, fontSize: '0.75rem', color: '#ffdfa3' }}>
                  Limitation: {p.limitations.join(' ')}
                </div>
              )}
              {p.evidence.length > 0 && (
                <details className="cw-evidence-details">
                  <summary>Audit Evidence Trail ({p.evidence.length})</summary>
                  <ul className="cw-list">
                    {p.evidence.map((ev, eIdx) => (
                      <li key={eIdx}>
                        <strong>{ev.label}:</strong>{' '}
                        <span className="cw-mono">{ev.value}</span> — {ev.detail}
                      </li>
                    ))}
                  </ul>
                </details>
              )}
            </div>
          ))}
        </div>
      </section>

      {/* Behavioral Risk & Anti-Double-Counting Audit */}
      <section className="cw-plate">
        <h3 className="cw-plate__title">Behavioral Volatility & Correlation Anti-Double-Counting Audit</h3>
        <p className="cw-plate__sub">{bp.correlation_dedup_note}</p>
        <div className="cw-stats-strip" style={{ paddingTop: 12 }}>
          <div className="cw-stat-cell">
            <span className="cw-stat-cell__label">Classification</span>
            <span className="cw-stat-cell__value" style={{ fontSize: '0.92rem' }}>
              {bp.classification.replace(/_/g, ' ')}
            </span>
            <span className="cw-stat-cell__sub">Severity: {bp.severity} · Materiality: {bp.materiality}</span>
          </div>
          <div className="cw-stat-cell">
            <span className="cw-stat-cell__label">Tail Ratio (p95/p50)</span>
            <span className="cw-stat-cell__value" style={{ fontSize: '1rem' }}>
              {bp.latency_tail_ratio != null ? `${bp.latency_tail_ratio.toFixed(2)}x` : 'N/A'}
            </span>
            <span className="cw-stat-cell__sub">
              Bucket CV: {bp.bucket_latency_cv != null ? bp.bucket_latency_cv.toFixed(2) : 'N/A'}
            </span>
          </div>
          <div className="cw-stat-cell">
            <span className="cw-stat-cell__label">Notch Impact</span>
            <span className="cw-stat-cell__value" style={{ fontSize: '1rem' }}>
              -{bp.deduplicated_notch_penalty} (raw -{bp.raw_notch_penalty})
            </span>
            <span className="cw-stat-cell__sub">Recovery: {bp.recovery_status.replace(/_/g, ' ')}</span>
          </div>
        </div>
      </section>

      {/* Pillar 7: HEAV3NS-MICRO Zero-PII Transport & Failover Forensics */}
      {opinion.transport_forensics && (
        <section className="cw-plate">
          <div className="cw-plate__head">
            <div>
              <h3 className="cw-plate__title">
                Pillar 7: HEAV3NS-MICRO Transport &amp; Failover Forensics
              </h3>
              <p className="cw-plate__sub">
                Zero-PII runtime counters captured directly from the local orchestration layer.
                Primary-provider failover attribution charges failed primaries rather than rescuing
                fallback providers.
              </p>
            </div>
            <OriginTag origin="observed_telemetry" />
          </div>
          <div className="cw-forensics-grid">
            <div className="cw-stat-cell">
              <span className="cw-stat-cell__label">HTTP 429 Rate Limits</span>
              <span className="cw-stat-cell__value">
                {opinion.transport_forensics.rate_limit_hits.toLocaleString()}
              </span>
              <span className="cw-stat-cell__sub">
                Backoff wait:{' '}
                {(opinion.transport_forensics.backoff_wait_ms_total / 1000).toFixed(2)}s total
              </span>
            </div>
            <div className="cw-stat-cell">
              <span className="cw-stat-cell__label">5xx / Timeouts / Net</span>
              <span className="cw-stat-cell__value">
                {(
                  opinion.transport_forensics.server_error_hits +
                  opinion.transport_forensics.timeout_hits +
                  opinion.transport_forensics.network_error_hits
                ).toLocaleString()}
              </span>
              <span className="cw-stat-cell__sub">
                {opinion.transport_forensics.server_error_hits} 5xx ·{' '}
                {opinion.transport_forensics.timeout_hits} timeout ·{' '}
                {opinion.transport_forensics.network_error_hits} net
              </span>
            </div>
            <div className="cw-stat-cell">
              <span className="cw-stat-cell__label">API Contract / Budget / Auth</span>
              <span className="cw-stat-cell__value">
                {(
                  opinion.transport_forensics.contract_error_hits +
                  opinion.transport_forensics.budget_error_hits +
                  opinion.transport_forensics.auth_error_hits
                ).toLocaleString()}
              </span>
              <span className="cw-stat-cell__sub">
                {opinion.transport_forensics.contract_error_hits} schema ·{' '}
                {opinion.transport_forensics.budget_error_hits} budget ·{' '}
                {opinion.transport_forensics.auth_error_hits} auth
              </span>
            </div>
            <div className="cw-stat-cell">
              <span className="cw-stat-cell__label">Failovers &amp; Intra-Turn Jitter</span>
              <span className="cw-stat-cell__value">
                {opinion.transport_forensics.provider_failover_turns.toLocaleString()}
              </span>
              <span className="cw-stat-cell__sub">
                {opinion.transport_forensics.failed_primary_failover_events} primary-failed ·{' '}
                {opinion.transport_forensics.rescue_failover_turns} rescued ·{' '}
                {opinion.transport_forensics.avg_intra_turn_jitter != null
                  ? `${opinion.transport_forensics.avg_intra_turn_jitter.toFixed(2)}x jitter`
                  : 'jitter n/a'}
              </span>
            </div>
          </div>
        </section>
      )}

      {/* Strengths, Weaknesses, Key Risks, Triggers, Assumptions, Limitations */}
      <div className="cw-two-col">
        <section className="cw-plate">
          <h3 className="cw-plate__title">Principal Strengths</h3>
          <ul className="cw-list">
            {opinion.principal_strengths.map((s, i) => (
              <li key={i}>{s}</li>
            ))}
          </ul>
          <h3 className="cw-plate__title" style={{ marginTop: 18 }}>
            Upgrade / Upside Triggers
          </h3>
          <ul className="cw-list">
            {opinion.upgrade_triggers.map((s, i) => (
              <li key={i}>{s}</li>
            ))}
          </ul>
        </section>

        <section className="cw-plate">
          <h3 className="cw-plate__title">Principal Weaknesses & Credit Risks</h3>
          <ul className="cw-list">
            {opinion.principal_weaknesses.map((s, i) => (
              <li key={i}>{s}</li>
            ))}
            {opinion.key_credit_risks.map((s, i) => (
              <li key={`r-${i}`}>{s}</li>
            ))}
          </ul>
          <h3 className="cw-plate__title" style={{ marginTop: 18 }}>
            Downgrade / Downside Triggers
          </h3>
          <ul className="cw-list">
            {opinion.downgrade_triggers.map((s, i) => (
              <li key={i}>{s}</li>
            ))}
          </ul>
        </section>
      </div>

      <div className="cw-two-col">
        <section className="cw-plate">
          <h3 className="cw-plate__title">Analytical Assumptions & Evidence Limitations</h3>
          <ul className="cw-list">
            {opinion.analytical_assumptions.map((s, i) => (
              <li key={`a-${i}`}>
                <strong>Assumption:</strong> {s}
              </li>
            ))}
            {opinion.evidence_limitations.map((s, i) => (
              <li key={`l-${i}`}>
                <strong>Limitation:</strong> {s}
              </li>
            ))}
          </ul>
        </section>

        <section className="cw-plate">
          <h3 className="cw-plate__title">Analytical Separation of Concepts</h3>
          <ul className="cw-list">
            <li>
              <strong>Creditworthiness:</strong> {opinion.separation.creditworthiness}
            </li>
            <li>
              <strong>Operational Performance:</strong> {opinion.separation.operational_performance}
            </li>
            <li>
              <strong>Market Sentiment:</strong> {opinion.separation.market_sentiment}
            </li>
            <li>
              <strong>Economic Productivity:</strong> {opinion.separation.economic_productivity}
            </li>
          </ul>
        </section>
      </div>

      {/* External Evidence Filings for this Provider */}
      {profile.external_evidence.length > 0 && (
        <section className="cw-plate">
          <h3 className="cw-plate__title">
            External Evidence Docket for {opinion.display_name} ({profile.external_evidence.length})
          </h3>
          <div className="cw-table-wrap" style={{ marginTop: 12 }}>
            <table className="cw-table">
              <thead>
                <tr>
                  <th>Status</th>
                  <th>Pillar</th>
                  <th>Severity</th>
                  <th>Filing</th>
                  <th>Reference</th>
                  <th>Action</th>
                </tr>
              </thead>
              <tbody>
                {profile.external_evidence.map((ev) => (
                  <tr key={ev.evidence_id}>
                    <td>
                      <span className={`cw-pill ${ev.active ? 'cw-pill--negative' : 'cw-pill--positive'}`}>
                        {ev.active ? 'ACTIVE' : 'REMEDIATED'}
                      </span>
                    </td>
                    <td>{ev.pillar.replace(/_/g, ' ')}</td>
                    <td className="cw-mono">{ev.severity.toUpperCase()}</td>
                    <td>
                      <strong>{ev.headline}</strong>
                      <div style={{ fontSize: '0.78rem', color: '#b4c2e3' }}>{ev.detail}</div>
                      {ev.resolution_note && (
                        <div style={{ fontSize: '0.74rem', color: '#9dffb7', marginTop: 4 }}>
                          Resolution: {ev.resolution_note}
                        </div>
                      )}
                    </td>
                    <td className="cw-mono" style={{ fontSize: '0.74rem' }}>
                      {ev.source_reference}
                    </td>
                    <td>
                      {ev.active && onResolveEvidence ? (
                        <button
                          type="button"
                          className="cw-btn cw-btn--sm"
                          disabled={mutating}
                          onClick={() =>
                            void onResolveEvidence(ev.evidence_id, ev.provider_id, {
                              resolution_note:
                                'Remediation verified by analyst desk; lifting external evidence penalty.',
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
        </section>
      )}

      {/* Provider Action & Publication History */}
      {profile.publications.length > 0 && (
        <section className="cw-plate">
          <h3 className="cw-plate__title">Published Releases for {opinion.display_name}</h3>
          <div className="cw-table-wrap" style={{ marginTop: 12 }}>
            <table className="cw-table">
              <thead>
                <tr>
                  <th>Date (UTC)</th>
                  <th>Document</th>
                  <th>Authority</th>
                  <th>Action</th>
                </tr>
              </thead>
              <tbody>
                {profile.publications.map((pub) => (
                  <tr key={pub.publication_id}>
                    <td className="cw-mono">{formatUtcTimestamp(pub.published_at_ms)}</td>
                    <td>
                      <strong>{pub.title}</strong>
                      <div style={{ fontSize: '0.78rem', color: '#9ba8cb' }}>{pub.summary}</div>
                    </td>
                    <td>
                      <AuthorityBadge authority={pub.authority} />
                    </td>
                    <td>
                      <button
                        type="button"
                        className="cw-btn cw-btn--sm"
                        onClick={() => onOpenPublication(pub)}
                      >
                        Read Release
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>
      )}
    </div>
  );
}
