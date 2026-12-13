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
  CREDIT_SPECTRUM_RUNGS,
  GRADE_CHARACTER_TIERS,
  buildConsumerDecisionGuide,
  buildLayDimensions,
  buildRatingJourney,
  gradeCharacterForRating,
} from '@/creditwatch/pedagogy';
import {
  AuthorityBadge,
  CreditRatingBadge,
  CreditWatchPill,
  OriginTag,
  OutlookBadge,
  PillarBandBadge,
  formatUtcTimestamp,
} from './CreditWatchBadges';

function ArrowRightIcon() {
  return (
    <svg width="16" height="16" viewBox="0 0 16 16" fill="none" aria-hidden="true">
      <path
        d="M3 8h10m0 0-3.5-3.5M13 8l-3.5 3.5"
        stroke="currentColor"
        strokeWidth="1.75"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

function CheckIcon() {
  return (
    <svg width="14" height="14" viewBox="0 0 16 16" fill="none" aria-hidden="true">
      <path
        d="M3.2 8.4 6.5 11.7 13 4.8"
        stroke="currentColor"
        strokeWidth="2"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

function AlertIcon() {
  return (
    <svg width="14" height="14" viewBox="0 0 16 16" fill="none" aria-hidden="true">
      <path
        d="M8 2.5 14 13H2L8 2.5Zm0 3.7v3.3m0 1.8h.01"
        stroke="currentColor"
        strokeWidth="1.65"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

function ShieldLockIcon() {
  return (
    <svg width="15" height="15" viewBox="0 0 16 16" fill="none" aria-hidden="true">
      <path
        d="M8 1.8 13.2 4v3.8c0 3.1-2.1 5.6-5.2 6.5-3.1-.9-5.2-3.4-5.2-6.5V4L8 1.8Z"
        stroke="currentColor"
        strokeWidth="1.6"
        strokeLinejoin="round"
      />
      <path
        d="M6.2 7.8V6.7a1.8 1.8 0 0 1 3.6 0v1.1M5.5 7.8h5v3.1h-5V7.8Z"
        stroke="currentColor"
        strokeWidth="1.4"
        strokeLinejoin="round"
      />
    </svg>
  );
}

export function ProviderOpinionView({
  profile,
  isAdmin = false,
  mutating,
  onOpenDesk,
  onOpenPublication,
  onResolveEvidence,
}: {
  profile: ProviderCreditProfileResponse;
  isAdmin?: boolean;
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
  const [showAdminDossier, setShowAdminDossier] = useState(false);

  const guide = buildConsumerDecisionGuide(profile);
  const journeySteps = buildRatingJourney(opinion);
  const dimensions = buildLayDimensions(opinion);
  const activeCharacter = gradeCharacterForRating(opinion.current_rating);

  const badgePath = `/api/creditwatch/v1/badge/${encodeURIComponent(opinion.provider_id)}.svg`;
  const badgeMarkdown = `[![MEOW/ACC CreditWatch ${opinion.display_name}](https://meowacc.com${badgePath})](https://meowacc.com/creditwatch?tab=opinions&provider=${encodeURIComponent(opinion.provider_id)})`;

  const copyBadgeMarkdown = () => {
    if (typeof navigator === 'undefined' || !navigator.clipboard) return;
    void navigator.clipboard.writeText(badgeMarkdown).then(() => {
      setCopiedBadge(true);
      setTimeout(() => setCopiedBadge(false), 1800);
    });
  };

  // Visual proportional bar width for Typical (1x) vs Slowest 5% (ratio x), capped cleanly for layout
  const cappedRatio = guide.speedRatio != null ? Math.min(6, Math.max(1, guide.speedRatio)) : 1;
  const typicalBarPct = Math.round((1 / cappedRatio) * 100);

  return (
    <div>
      {/* 1. SHOW-DON'T-TELL VERDICT & VISUAL CREDIT SPECTRUM */}
      <section className="cw-plate">
        <div className="cw-ped-hero-wrap">
          <div className={`cw-chibi-portrait cw-chibi-portrait--${activeCharacter.tone}`}>
            <img
              src={activeCharacter.src}
              alt={activeCharacter.alt}
              width={156}
              height={156}
              className="cw-chibi-portrait__img"
            />
            <span className={`cw-chibi-portrait__tag cw-ped-verdict--${activeCharacter.tone}`}>
              {opinion.current_rating} · {activeCharacter.title}
            </span>
          </div>

          <div className="cw-ped-hero-main">
            <div className="cw-ped-hero">
              <div className="cw-ped-hero__id">
                <span
                  className="cmc-monogram"
                  style={{
                    background: opinion.color_hex,
                    width: 44,
                    height: 44,
                    fontSize: '0.9rem',
                    flexShrink: 0,
                  }}
                >
                  {opinion.monogram}
                </span>
                <div>
                  <h2 className="cw-plate__title" style={{ fontSize: '1.48rem' }}>
                    {opinion.display_name}
                  </h2>
                  <div className="cw-ped-hero__tags">
                    <span className={`cw-ped-verdict cw-ped-verdict--${guide.verdictTone}`}>
                      {guide.verdictBadge}
                    </span>
                    <OutlookBadge outlook={opinion.outlook} />
                    {opinion.creditwatch !== 'none' && (
                      <CreditWatchPill direction={opinion.creditwatch} />
                    )}
                    <span className="cw-origin-tag">{opinion.tier_label}</span>
                  </div>
                </div>
              </div>

              <div className="cw-ped-hero__seal">
                <div style={{ textAlign: 'right' }}>
                  <div style={{ fontSize: '0.75rem', color: '#a6b4d9', fontWeight: 700 }}>
                    {opinion.grade_category}
                  </div>
                  <div style={{ fontSize: '0.95rem', color: '#ffffff', fontWeight: 800 }}>
                    {opinion.rating_classification}
                  </div>
                </div>
                <CreditRatingBadge rating={opinion.current_rating} size="lg" />
              </div>
            </div>

            <p className="cw-ped-summary">{guide.verdictSummary}</p>
          </div>
        </div>

        {/* Visual Credit Scale Spectrum: instantly shows where this rating sits from AAA to D */}
        <div className="cw-spectrum" aria-label={`Credit scale position: ${opinion.current_rating}`}>
          <div className="cw-spectrum__zones">
            <span className="cw-spectrum__zone cw-spectrum__zone--good">
              Dependable (AAA – BBB)
            </span>
            <span className="cw-spectrum__zone cw-spectrum__zone--caution">
              Mixed (BB – B)
            </span>
            <span className="cw-spectrum__zone cw-spectrum__zone--risk">
              High Risk (CCC – D)
            </span>
          </div>
          <div className="cw-spectrum__bar">
            {CREDIT_SPECTRUM_RUNGS.map((rung) => {
              const isCurrent = opinion.current_rating === rung.code;
              return (
                <div
                  key={rung.code}
                  className={`cw-spectrum__rung cw-spectrum__rung--${rung.zone} ${isCurrent ? 'is-current' : ''}`}
                  title={`${rung.code}: ${rung.shortLabel}`}
                >
                  <span className="cw-spectrum__code">{rung.code}</span>
                  {isCurrent && <span className="cw-spectrum__pin">Current</span>}
                </div>
              );
            })}
          </div>
          {opinion.current_rating === 'NR' && (
            <div className="cw-spectrum__nr">
              Currently <strong>Not Rated (NR)</strong> — fewer than 5 real coding runs recorded so
              far. We refuse to guess a grade without real usage.
            </div>
          )}

          {/* 5-Tier Chibi Character Grade Visual Guide */}
          <div className="cw-chibi-strip" aria-label="Visual credit grade guide">
            {GRADE_CHARACTER_TIERS.map((tier) => {
              const isHere = tier.id === activeCharacter.id;
              return (
                <div
                  key={tier.id}
                  className={`cw-chibi-strip__item cw-chibi-strip__item--${tier.tone} ${isHere ? 'is-current' : ''}`}
                >
                  <img
                    src={tier.src}
                    alt={tier.alt}
                    width={52}
                    height={52}
                    loading="lazy"
                    className="cw-chibi-strip__img"
                  />
                  <div className="cw-chibi-strip__copy">
                    <span className="cw-chibi-strip__grades cw-mono">{tier.grades}</span>
                    <span className="cw-chibi-strip__title">{tier.title}</span>
                  </div>
                </div>
              );
            })}
          </div>
        </div>

        {/* 3 Visual Proof Tiles: Data Depth, Speed Steadiness Visual Bar, and Trend */}
        <div className="cw-ped-proof-grid">
          <div className="cw-ped-proof-tile">
            <span className="cw-stat-cell__label">Real Data Checked</span>
            <span className="cw-stat-cell__value" style={{ fontSize: '1.05rem' }}>
              {guide.confidenceLabel}
            </span>
            <span className="cw-stat-cell__sub">{guide.confidenceDetail}</span>
          </div>

          <div className="cw-ped-proof-tile">
            <span className="cw-stat-cell__label">Speed Steadiness</span>
            <span className="cw-stat-cell__value" style={{ fontSize: '1.05rem' }}>
              {guide.speedLabel}
            </span>
            {guide.speedRatio != null ? (
              <div className="cw-speed-viz" aria-label={guide.speedDetail}>
                <div className="cw-speed-viz__row">
                  <span>Typical run</span>
                  <div className="cw-speed-viz__track">
                    <div
                      className="cw-speed-viz__fill cw-speed-viz__fill--typical"
                      style={{ width: `${Math.max(14, typicalBarPct)}%` }}
                    />
                  </div>
                  <span className="cw-mono">1.0×</span>
                </div>
                <div className="cw-speed-viz__row">
                  <span>Slowest 5%</span>
                  <div className="cw-speed-viz__track">
                    <div
                      className={`cw-speed-viz__fill ${guide.speedRatio >= 3.2 ? 'cw-speed-viz__fill--risk' : guide.speedRatio >= 2.3 ? 'cw-speed-viz__fill--warn' : 'cw-speed-viz__fill--good'}`}
                      style={{ width: '100%' }}
                    />
                  </div>
                  <span className="cw-mono">{guide.speedRatio.toFixed(1)}×</span>
                </div>
              </div>
            ) : (
              <span className="cw-stat-cell__sub">{guide.speedDetail}</span>
            )}
          </div>

          <div className="cw-ped-proof-tile">
            <span className="cw-stat-cell__label">Direction</span>
            <span className="cw-stat-cell__value" style={{ fontSize: '1.05rem' }}>
              {guide.trendLabel}
            </span>
            <span className="cw-stat-cell__sub">{guide.trendDetail}</span>
          </div>
        </div>
      </section>

      {/* 2. HOW THIS RATING WAS DECIDED (VISUAL WATERFALL JOURNEY) */}
      <section className="cw-plate">
        <div className="cw-plate__head">
          <div>
            <h3 className="cw-plate__title">How {opinion.display_name} Got This Rating</h3>
            <p className="cw-plate__sub">
              Ratings are not a simple average — severe speed or reliability swings pull a provider
              down even when other areas look good.
            </p>
          </div>
        </div>
        <div className="cw-journey">
          {journeySteps.map((step, idx) => (
            <div key={step.label} className="cw-journey__slot">
              <div className={`cw-journey__card cw-journey__card--${step.tone}`}>
                <div className="cw-journey__top">
                  <span className="cw-journey__label">{step.label}</span>
                  <span className={`cw-journey__badge cw-journey__badge--${step.tone}`}>
                    {step.badge}
                  </span>
                </div>
                <p className="cw-journey__caption">{step.caption}</p>
              </div>
              {idx < journeySteps.length - 1 && (
                <div className="cw-journey__arrow" aria-hidden="true">
                  <ArrowRightIcon />
                </div>
              )}
            </div>
          ))}
        </div>
      </section>

      {/* 3. WHAT IT WAS JUDGED ON — 6 PLAIN-ENGLISH DIMENSIONS (LAY -> COMPLEX DISCLOSURE) */}
      <section className="cw-plate">
        <div className="cw-plate__head">
          <div>
            <h3 className="cw-plate__title">What It Was Judged On</h3>
            <p className="cw-plate__sub">
              Six plain-English checks measured from real coding runs. Expand any check to inspect
              the exact numbers behind the grade.
            </p>
          </div>
        </div>

        <div className="cw-dim-grid">
          {dimensions.map((dim) => (
            <div key={dim.pillar} className="cw-dim-card">
              <div className="cw-dim-card__head">
                <div>
                  <h4 className="cw-dim-card__q">{dim.question}</h4>
                  <span className="cw-dim-card__formal">{dim.formalName}</span>
                </div>
                <span className={`cw-dim-grade cw-dim-grade--${dim.tone}`}>{dim.plainGrade}</span>
              </div>

              <div className="cw-dim-meter">
                <div className="cw-dim-meter__track" aria-hidden="true">
                  <div
                    className={`cw-dim-meter__fill cw-dim-meter__fill--${dim.tone}`}
                    style={{ width: `${dim.meterPct ?? 0}%` }}
                  />
                </div>
                <span className="cw-dim-meter__stat cw-mono">{dim.headlineStat}</span>
              </div>

              <p className="cw-dim-card__body">{dim.layTakeaway}</p>

              {dim.evidenceRows.length > 0 && (
                <details className="cw-evidence-details">
                  <summary>See the numbers behind this check ({dim.evidenceRows.length})</summary>
                  <ul className="cw-list">
                    {dim.evidenceRows.map((row, idx) => (
                      <li key={idx}>
                        <strong>{row.label}:</strong>{' '}
                        <span className="cw-mono">{row.value}</span> — {row.note}
                      </li>
                    ))}
                  </ul>
                </details>
              )}
            </div>
          ))}
        </div>
      </section>

      {/* 4. INFORMED DECISION GUIDE: SHOULD YOU USE IT? */}
      <section className="cw-plate">
        <div className="cw-plate__head">
          <div>
            <h3 className="cw-plate__title">Should You Use {opinion.display_name}?</h3>
            <p className="cw-plate__sub">
              Practical guidance distilled from observed performance — no synthetic benchmarks.
            </p>
          </div>
          <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8 }}>
            <Link href={`/providers/${opinion.provider_id}`} className="cw-btn cw-btn--sm">
              View Live Exchange Telemetry
            </Link>
            <button type="button" className="cw-btn cw-btn--sm" onClick={copyBadgeMarkdown}>
              {copiedBadge ? 'Copied Badge' : 'Copy README Badge'}
            </button>
          </div>
        </div>

        <div className="cw-decision-grid">
          <div className="cw-decision-box cw-decision-box--good">
            <h4 className="cw-decision-box__title">
              <span className="cw-decision-icon cw-decision-icon--good">
                <CheckIcon />
              </span>
              Where It Shines
            </h4>
            <ul className="cw-list">
              {guide.worksWellWhen.map((item, i) => (
                <li key={i}>{item}</li>
              ))}
            </ul>
          </div>

          <div className="cw-decision-box cw-decision-box--risk">
            <h4 className="cw-decision-box__title">
              <span className="cw-decision-icon cw-decision-icon--risk">
                <AlertIcon />
              </span>
              What to Watch Out For
            </h4>
            <ul className="cw-list">
              {guide.watchOutFor.map((item, i) => (
                <li key={i}>{item}</li>
              ))}
            </ul>
          </div>
        </div>

        <div className="cw-triggers-strip">
          <div className="cw-triggers-strip__cell">
            <strong>Rating moves up if:</strong> {guide.upgradePlain}
          </div>
          <div className="cw-triggers-strip__cell">
            <strong>Rating moves down if:</strong> {guide.downgradePlain}
          </div>
        </div>
      </section>

      {/* 5. STRICT ADMIN-ONLY FULL INSTITUTIONAL DOSSIER (COMPLETELY HIDDEN FROM NON-ADMINS) */}
      {isAdmin && (
        <div className="cw-admin-gate">
          <section className="cw-plate cw-plate--admin">
            <div className="cw-plate__head" style={{ marginBottom: showAdminDossier ? 14 : 0 }}>
              <div>
                <h3 className="cw-plate__title" style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                  <ShieldLockIcon />
                  <span>Admin Institutional Dossier ({opinion.methodology_version})</span>
                </h3>
                <p className="cw-plate__sub">
                  Full analyst prose, correlation audit, Pillar 7 transport forensics, external
                  docket, and committee controls. Hidden from non-admin visitors.
                </p>
              </div>
              <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8 }}>
                <button
                  type="button"
                  className="cw-btn cw-btn--sm cw-btn--primary"
                  onClick={() => setShowAdminDossier((cur) => !cur)}
                  aria-expanded={showAdminDossier}
                >
                  {showAdminDossier ? 'Hide Full Dossier' : 'Open Full Technical Dossier'}
                </button>
                <button
                  type="button"
                  className="cw-btn cw-btn--sm"
                  onClick={() => onOpenDesk(opinion.provider_id)}
                >
                  Convene Committee / Analyst Desk
                </button>
              </div>
            </div>

            {showAdminDossier && (
              <div className="cw-admin-dossier">
                <div className="cw-admin-meta-bar">
                  <AuthorityBadge authority={opinion.authority} />
                  <span className="cw-origin-tag">
                    Last Decision: {formatUtcTimestamp(opinion.last_decided_at_ms)}
                  </span>
                  <span className="cw-origin-tag">Status: {opinion.status}</span>
                  <span className="cw-origin-tag">
                    Models: {opinion.active_models_count}/{opinion.catalog_models_count} ({opinion.wire_protocol})
                  </span>
                  {opinion.committee_override &&
                    opinion.algorithmic_indicated_rating !== opinion.current_rating && (
                      <span className="cw-origin-tag">
                        Model Indicated: {opinion.algorithmic_indicated_rating}
                      </span>
                    )}
                </div>

                {/* Full Multi-Paragraph Analyst Rating Rationale */}
                <section className="cw-plate">
                  <div className="cw-plate__head">
                    <div>
                      <h3 className="cw-plate__title">Analyst Rating Rationale</h3>
                      <p className="cw-plate__sub">
                        Formal institutional opinion distinguishing directly observed telemetry from
                        derived indicators and committee judgment.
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
                      <strong>Non-Linear Structural Ceilings &amp; Penalties Active:</strong>
                      <ul className="cw-list">
                        {opinion.structural_caps_applied.map((c, i) => (
                          <li key={i}>{c}</li>
                        ))}
                      </ul>
                    </div>
                  )}
                </section>

                {/* Technical Six-Pillar Matrix */}
                <section className="cw-plate">
                  <div className="cw-plate__head">
                    <div>
                      <h3 className="cw-plate__title">
                        Six-Pillar Analytical Assessment ({opinion.methodology_version})
                      </h3>
                      <p className="cw-plate__sub">
                        Evaluated non-linearly according to the {opinion.tier_label} risk
                        transmission archetype.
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
                  <h3 className="cw-plate__title">
                    Behavioral Volatility &amp; Correlation Anti-Double-Counting Audit
                  </h3>
                  <p className="cw-plate__sub">{bp.correlation_dedup_note}</p>
                  <div className="cw-stats-strip" style={{ paddingTop: 12 }}>
                    <div className="cw-stat-cell">
                      <span className="cw-stat-cell__label">Classification</span>
                      <span className="cw-stat-cell__value" style={{ fontSize: '0.92rem' }}>
                        {bp.classification.replace(/_/g, ' ')}
                      </span>
                      <span className="cw-stat-cell__sub">
                        Severity: {bp.severity} · Materiality: {bp.materiality}
                      </span>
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
                      <span className="cw-stat-cell__sub">
                        Recovery: {bp.recovery_status.replace(/_/g, ' ')}
                      </span>
                    </div>
                  </div>
                </section>

                {/* Pillar 7: HEAV3NS-MICRO Transport & Failover Forensics */}
                {opinion.transport_forensics && (
                  <section className="cw-plate">
                    <div className="cw-plate__head">
                      <div>
                        <h3 className="cw-plate__title">
                          Pillar 7: HEAV3NS-MICRO Transport &amp; Failover Forensics
                        </h3>
                        <p className="cw-plate__sub">
                          Zero-PII runtime counters captured directly from the local orchestration
                          layer. Primary-provider failover attribution charges failed primaries
                          rather than rescuing fallback providers.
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
                          {(opinion.transport_forensics.backoff_wait_ms_total / 1000).toFixed(2)}s
                          total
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

                {/* Analytical Assumptions, Limitations & Separation of Concepts */}
                <div className="cw-two-col">
                  <section className="cw-plate">
                    <h3 className="cw-plate__title">
                      Analytical Assumptions &amp; Evidence Limitations
                    </h3>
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
                        <strong>Operational Performance:</strong>{' '}
                        {opinion.separation.operational_performance}
                      </li>
                      <li>
                        <strong>Market Sentiment:</strong> {opinion.separation.market_sentiment}
                      </li>
                      <li>
                        <strong>Economic Productivity:</strong>{' '}
                        {opinion.separation.economic_productivity}
                      </li>
                    </ul>
                  </section>
                </div>

                {/* External Evidence Docket */}
                {profile.external_evidence.length > 0 && (
                  <section className="cw-plate">
                    <h3 className="cw-plate__title">
                      External Evidence Docket for {opinion.display_name} (
                      {profile.external_evidence.length})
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
                                <span
                                  className={`cw-pill ${ev.active ? 'cw-pill--negative' : 'cw-pill--positive'}`}
                                >
                                  {ev.active ? 'ACTIVE' : 'REMEDIATED'}
                                </span>
                              </td>
                              <td>{ev.pillar.replace(/_/g, ' ')}</td>
                              <td className="cw-mono">{ev.severity.toUpperCase()}</td>
                              <td>
                                <strong>{ev.headline}</strong>
                                <div style={{ fontSize: '0.78rem', color: '#b4c2e3' }}>
                                  {ev.detail}
                                </div>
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

                {/* Published Releases & 8-Paragraph Reports */}
                {profile.publications.length > 0 && (
                  <section className="cw-plate">
                    <h3 className="cw-plate__title">
                      Published Releases for {opinion.display_name}
                    </h3>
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
                                <div style={{ fontSize: '0.78rem', color: '#9ba8cb' }}>
                                  {pub.summary}
                                </div>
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
            )}
          </section>
        </div>
      )}
    </div>
  );
}
