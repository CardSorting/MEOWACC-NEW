// [LAYER: UI]
'use client';

import { useEffect, useState } from 'react';
import type {
  CommitteeActionPayload,
  CreditPublication,
  CreditRatingCode,
  CreditWatchCase,
  CreditWatchOverviewResponse,
  PillarId,
  PlaceCreditWatchPayload,
  RatingActionType,
  RatingOutlook,
  ReleaseOverridePayload,
  ResolveCreditWatchPayload,
  RunPeriodicReviewPayload,
  SubmitExternalEvidencePayload,
  SurveillanceTrigger,
} from '../../creditwatch/types';
import { ratingRank } from '../../creditwatch/fallbackEngine';
import {
  AuthorityBadge,
  CreditRatingBadge,
  CreditWatchPill,
  OutlookBadge,
  formatUtcTimestamp,
} from './CreditWatchBadges';

const ALL_RATINGS: CreditRatingCode[] = [
  'AAA',
  'AA',
  'A',
  'BBB',
  'BB',
  'B',
  'CCC',
  'CC',
  'C',
  'D',
];

export function AnalystDeskView({
  overview,
  selectedProviderId,
  onSelectProvider,
  prefillTrigger,
  onClearPrefill,
  mutating,
  liveReachable,
  onSubmitCommitteeAction,
  onPlaceCreditWatch,
  onResolveCreditWatch,
  onSubmitExternalEvidence,
  onReleaseOverride,
  onRunPeriodicReview,
  onOpenPublication,
}: {
  overview: CreditWatchOverviewResponse;
  selectedProviderId: string;
  onSelectProvider: (providerId: string) => void;
  prefillTrigger?: SurveillanceTrigger | null;
  onClearPrefill?: () => void;
  mutating: boolean;
  liveReachable: boolean;
  onSubmitCommitteeAction: (
    payload: CommitteeActionPayload,
  ) => Promise<{ ok: boolean; publication?: CreditPublication; message?: string }>;
  onPlaceCreditWatch: (
    payload: PlaceCreditWatchPayload,
  ) => Promise<{ ok: boolean; bulletin?: CreditPublication; message?: string }>;
  onResolveCreditWatch: (
    caseId: string,
    providerId: string,
    payload: ResolveCreditWatchPayload,
  ) => Promise<{ ok: boolean; bulletin?: CreditPublication; message?: string }>;
  onSubmitExternalEvidence: (
    payload: SubmitExternalEvidencePayload,
  ) => Promise<{ ok: boolean; message?: string }>;
  onReleaseOverride: (
    payload: ReleaseOverridePayload,
  ) => Promise<{ ok: boolean; publication?: CreditPublication; message?: string }>;
  onRunPeriodicReview: (
    payload: RunPeriodicReviewPayload,
  ) => Promise<{ ok: boolean; publication?: CreditPublication; message?: string }>;
  onOpenPublication: (pub: CreditPublication) => void;
}) {
  const selectedEntry =
    overview.registry.find((r) => r.provider_id === selectedProviderId) ??
    overview.registry[0] ??
    null;

  // 1. Rating Committee Action Form State
  const [actionType, setActionType] = useState<RatingActionType>('downgraded');
  const [targetRating, setTargetRating] = useState<CreditRatingCode>('BBB');
  const [targetOutlook, setTargetOutlook] = useState<RatingOutlook>('negative');
  const [committeeChair, setCommitteeChair] = useState('EGG, Founder & Chief Cat Economist');
  const [rationale, setRationale] = useState(
    'Persistent tail-latency variance and elevated operational risk across recent observation windows warrant formal institutional reassessment under CW-METH-2026.1.',
  );
  const [triggerText, setTriggerText] = useState(
    'Sustained p95/p50 latency dispersion, Formal periodic docket review',
  );

  // 2. CreditWatch Placement Form State
  const [cwDirection, setCwDirection] = useState<'positive' | 'negative' | 'developing'>(
    'negative',
  );
  const [cwBasis, setCwBasis] = useState(
    'Monitoring recent operational volatility and external commercial filings prior to formal rating committee determination.',
  );
  const [cwTriggers, setCwTriggers] = useState('Elevated tail volatility, Pending pricing audit');
  const [cwWindow, setCwWindow] = useState('14–30 days');

  // 3. External Evidence Docket Form State
  const [evPillar, setEvPillar] = useState<PillarId>('commercial_integrity');
  const [evCategory, setEvCategory] = useState('Pricing Discrepancy');
  const [evSeverity, setEvSeverity] = useState<'low' | 'medium' | 'high' | 'critical'>('high');
  const [evHeadline, setEvHeadline] = useState('');
  const [evDetail, setEvDetail] = useState('');
  const [evSource, setEvSource] = useState('');

  // 4. Resolution State
  const [resolvingCaseId, setResolvingCaseId] = useState<string | null>(null);
  const [resSummary, setResSummary] = useState(
    'Surveillance review concluded after verifying chronological reliability and commercial docket filings.',
  );
  const [resAction, setResAction] = useState<string>('affirmed');
  const [resRating, setResRating] = useState<CreditRatingCode>('BBB');
  const [resOutlook, setResOutlook] = useState<RatingOutlook>('stable');

  const [feedback, setFeedback] = useState<{
    tone: 'success' | 'error';
    text: string;
    pub?: CreditPublication;
  } | null>(null);

  // Smart form defaults whenever the target provider changes
  useEffect(() => {
    if (!selectedEntry) return;
    if (selectedEntry.current_rating === 'NR') {
      setActionType('assigned');
      setTargetRating('BBB');
      setTargetOutlook('stable');
    } else {
      const rank = ratingRank(selectedEntry.current_rating);
      if (rank > 1) {
        setActionType('downgraded');
        const oneNotchLower = ALL_RATINGS[Math.min(ALL_RATINGS.length - 1, 10 - (rank - 1))] ?? 'D';
        setTargetRating(oneNotchLower);
        setTargetOutlook('negative');
      } else {
        setActionType('affirmed');
        setTargetRating('D');
        setTargetOutlook('not_meaningful');
      }
    }
  }, [selectedEntry?.provider_id, selectedEntry?.current_rating]);

  // Auto-hydrate CreditWatch placement form when routed from a Market Surveillance trigger
  useEffect(() => {
    if (!prefillTrigger) return;
    if (
      prefillTrigger.suggested_creditwatch === 'positive' ||
      prefillTrigger.suggested_creditwatch === 'negative' ||
      prefillTrigger.suggested_creditwatch === 'developing'
    ) {
      setCwDirection(prefillTrigger.suggested_creditwatch);
    } else {
      setCwDirection('negative');
    }
    setCwTriggers(`${prefillTrigger.category}: ${prefillTrigger.headline} (${prefillTrigger.metric_badge})`);
    setCwBasis(
      `Surveillance trigger [${prefillTrigger.severity.toUpperCase()} / ${prefillTrigger.category}]: ${prefillTrigger.detail}`,
    );
    setCwWindow(prefillTrigger.severity === 'critical' ? '7–14 days' : '14–30 days');
  }, [prefillTrigger]);

  const handleReleaseOverrideClick = async () => {
    if (!selectedEntry) return;
    setFeedback(null);
    const res = await onReleaseOverride({
      provider_id: selectedEntry.provider_id,
      committee_chair: committeeChair,
    });
    if (res.ok) {
      setFeedback({
        tone: 'success',
        text: `Committee override released on ${selectedEntry.display_name}; standing rating realigned with CW-METH-2026.1 algorithmic surveillance.`,
        pub: res.publication,
      });
    } else {
      setFeedback({ tone: 'error', text: res.message || 'Failed to release committee override.' });
    }
  };

  const previewNewRating: CreditRatingCode =
    actionType === 'withdrawn'
      ? 'NR'
      : actionType === 'affirmed' || actionType === 'outlook_changed'
        ? selectedEntry?.current_rating ?? 'NR'
        : targetRating;

  const handleCommitteeSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!selectedEntry) return;
    setFeedback(null);
    const triggers = triggerText
      .split(',')
      .map((s) => s.trim())
      .filter(Boolean);
    const res = await onSubmitCommitteeAction({
      provider_id: selectedEntry.provider_id,
      action_type: actionType,
      new_rating:
        actionType === 'affirmed' ||
        actionType === 'outlook_changed' ||
        actionType === 'withdrawn'
          ? undefined
          : targetRating,
      new_outlook:
        actionType === 'withdrawn' || actionType === 'suspended' ? undefined : targetOutlook,
      committee_chair: committeeChair,
      rationale,
      triggering_events: triggers,
    });
    if (res.ok) {
      setFeedback({
        tone: 'success',
        text: `Rating Committee ${actionType.toUpperCase()} recorded for ${selectedEntry.display_name}. An auditable 8-paragraph Rating Action Report has been published.`,
        pub: res.publication,
      });
    } else {
      setFeedback({ tone: 'error', text: res.message || 'Rating action rejected.' });
    }
  };

  const handlePlaceCw = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!selectedEntry) return;
    setFeedback(null);
    const res = await onPlaceCreditWatch({
      provider_id: selectedEntry.provider_id,
      direction: cwDirection,
      analytical_basis: cwBasis,
      trigger_events: cwTriggers
        .split(',')
        .map((s) => s.trim())
        .filter(Boolean),
      expected_resolution_window: cwWindow,
    });
    if (res.ok) {
      setFeedback({
        tone: 'success',
        text: `${selectedEntry.display_name} placed on CreditWatch ${cwDirection.toUpperCase()} without changing its current '${selectedEntry.current_rating}' rating. Bulletin published.`,
        pub: res.bulletin,
      });
    } else {
      setFeedback({ tone: 'error', text: res.message || 'CreditWatch placement failed.' });
    }
  };

  const handleResolveCase = async (cwCase: CreditWatchCase) => {
    setFeedback(null);
    const res = await onResolveCreditWatch(cwCase.case_id, cwCase.provider_id, {
      resolution_summary: resSummary,
      resulting_action_type: resAction === 'none' ? undefined : resAction,
      resulting_rating:
        resAction === 'upgraded' || resAction === 'downgraded' || resAction === 'assigned'
          ? resRating
          : undefined,
      resulting_outlook: resAction === 'none' ? undefined : resOutlook,
      committee_chair: committeeChair,
    });
    if (res.ok) {
      setResolvingCaseId(null);
      setFeedback({
        tone: 'success',
        text: `Surveillance case ${cwCase.case_id} resolved for ${cwCase.provider_display_name}. Resolution Bulletin published.`,
        pub: res.bulletin,
      });
    } else {
      setFeedback({ tone: 'error', text: res.message || 'Failed to resolve case.' });
    }
  };

  const handleEvidenceSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!selectedEntry) return;
    setFeedback(null);
    const res = await onSubmitExternalEvidence({
      provider_id: selectedEntry.provider_id,
      pillar: evPillar,
      category: evCategory,
      severity: evSeverity,
      headline: evHeadline,
      detail: evDetail,
      source_reference: evSource || undefined,
      submitted_by: committeeChair,
    });
    if (res.ok) {
      setEvHeadline('');
      setEvDetail('');
      setEvSource('');
      setFeedback({
        tone: 'success',
        text: `External evidence filed on ${selectedEntry.display_name} (${evPillar.replace(/_/g, ' ')}). Surveillance triggers and structural ceilings recalculated.`,
      });
    } else {
      setFeedback({ tone: 'error', text: res.message || 'Evidence filing rejected.' });
    }
  };

  const handleRunReview = async (scopeProviderId?: string) => {
    setFeedback(null);
    const res = await onRunPeriodicReview({
      provider_id: scopeProviderId,
      reviewer: committeeChair,
      apply_algorithmic_actions: true,
    });
    if (res.ok) {
      setFeedback({
        tone: 'success',
        text: scopeProviderId
          ? `Periodic Credit Review completed for ${selectedEntry?.display_name ?? scopeProviderId}.`
          : 'Fleet-wide Periodic Credit Review completed and published.',
        pub: res.publication,
      });
    } else {
      setFeedback({ tone: 'error', text: res.message || 'Periodic review failed.' });
    }
  };

  return (
    <div>
      {prefillTrigger && (
        <div
          className="cw-alert"
          style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 12 }}
        >
          <span>
            <strong>Surveillance Trigger Pre-Filled:</strong> {prefillTrigger.provider_display_name} —{' '}
            {prefillTrigger.headline} ({prefillTrigger.metric_badge}). CreditWatch placement form is
            ready for review below.
          </span>
          {onClearPrefill && (
            <button type="button" className="cw-btn cw-btn--sm" onClick={onClearPrefill}>
              Dismiss
            </button>
          )}
        </div>
      )}
      {!liveReachable && (
        <div className="cw-alert">
          <strong>Local Committee Preview Mode:</strong> Live backend container is offline; committee actions and publications are stored in your browser session against verified GLXB shard telemetry. Connect the Rust server for durable WAL/D1 archival.
        </div>
      )}

      {feedback && (
        <div className={`cw-alert ${feedback.tone === 'error' ? 'cw-alert--error' : 'cw-alert--success'}`}>
          <div style={{ display: 'flex', flexWrap: 'wrap', alignItems: 'center', justifyContent: 'space-between', gap: 10 }}>
            <span>{feedback.text}</span>
            {feedback.pub && (
              <button
                type="button"
                className="cw-btn cw-btn--sm cw-btn--primary"
                onClick={() => onOpenPublication(feedback.pub!)}
              >
                Read Published 8-Paragraph Release
              </button>
            )}
          </div>
        </div>
      )}

      {/* Provider Selector & Standing Context */}
      <section className="cw-plate">
        <div className="cw-plate__head">
          <div>
            <h2 className="cw-plate__title">Analyst Desk & Rating Committee Workbench</h2>
            <p className="cw-plate__sub">
              Every committee decision is permanently archived and automatically publishes an eight-paragraph formal Rating Action Report.
            </p>
          </div>
          <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8 }}>
            <button
              type="button"
              className="cw-btn"
              disabled={mutating || !selectedEntry}
              onClick={() => void handleRunReview(selectedEntry?.provider_id)}
            >
              Run Provider Credit Review
            </button>
            <button
              type="button"
              className="cw-btn cw-btn--primary"
              disabled={mutating}
              onClick={() => void handleRunReview(undefined)}
            >
              Run Fleet Periodic Review
            </button>
          </div>
        </div>

        <div className="cw-form-grid">
          <div className="cw-field">
            <label htmlFor="cw-desk-provider">Target Inference Provider</label>
            <select
              id="cw-desk-provider"
              className="cw-select"
              value={selectedEntry?.provider_id ?? ''}
              onChange={(e) => onSelectProvider(e.target.value)}
            >
              {overview.registry.map((r) => (
                <option key={r.provider_id} value={r.provider_id}>
                  {r.display_name} — [{r.current_rating}] ({r.observed_turns} turns)
                </option>
              ))}
            </select>
          </div>

          <div className="cw-field">
            <label htmlFor="cw-desk-chair">Committee Chair / Signatory</label>
            <input
              id="cw-desk-chair"
              className="cw-input"
              value={committeeChair}
              onChange={(e) => setCommitteeChair(e.target.value)}
            />
          </div>
        </div>

        {selectedEntry && (
          <div
            style={{
              marginTop: 14,
              padding: 14,
              borderRadius: 12,
              background: '#0d1221',
              border: '1px solid rgba(169, 185, 255, 0.16)',
              display: 'flex',
              flexWrap: 'wrap',
              alignItems: 'center',
              justifyContent: 'space-between',
              gap: 12,
            }}
          >
            <div style={{ display: 'flex', alignItems: 'center', gap: 10, flexWrap: 'wrap' }}>
              <CreditRatingBadge rating={selectedEntry.current_rating} />
              <strong>{selectedEntry.display_name}</strong>
              <OutlookBadge outlook={selectedEntry.outlook} />
              <CreditWatchPill direction={selectedEntry.creditwatch} />
              <AuthorityBadge authority={selectedEntry.authority} />
            </div>
            <div className="cw-mono" style={{ fontSize: '0.78rem', color: '#a8b7dc', display: 'flex', alignItems: 'center', gap: 10, flexWrap: 'wrap' }}>
              <span>
                Model Indicated: <strong>{selectedEntry.algorithmic_indicated_rating}</strong> ·{' '}
                {selectedEntry.observed_turns} turns · Sufficiency:{' '}
                {selectedEntry.evidence_sufficiency.toUpperCase()}
              </span>
              {selectedEntry.committee_override && (
                <button
                  type="button"
                  className="cw-btn cw-btn--sm"
                  disabled={mutating}
                  onClick={() => void handleReleaseOverrideClick()}
                >
                  Release Override → Algorithmic
                </button>
              )}
            </div>
          </div>
        )}
      </section>

      <div className="cw-two-col">
        {/* Form A: Convene Rating Committee Action */}
        <section className="cw-plate">
          <h3 className="cw-plate__title">Convene Rating Committee Action</h3>
          <p className="cw-plate__sub">
            Assign, Affirm, Upgrade, Downgrade, Revise Outlook, Suspend, or Withdraw.
          </p>
          <form onSubmit={(e) => void handleCommitteeSubmit(e)} style={{ marginTop: 14 }}>
            <div className="cw-form-grid">
              <div className="cw-field">
                <label htmlFor="cw-action-type">Action Type</label>
                <select
                  id="cw-action-type"
                  className="cw-select"
                  value={actionType}
                  onChange={(e) => setActionType(e.target.value as RatingActionType)}
                >
                  <option value="assigned">Assigned (Initial Rating)</option>
                  <option value="affirmed">Affirmed (Maintain Rating)</option>
                  <option value="upgraded">Upgraded</option>
                  <option value="downgraded">Downgraded</option>
                  <option value="outlook_changed">Outlook Revised</option>
                  <option value="suspended">Suspended</option>
                  <option value="withdrawn">Withdrawn (to NR)</option>
                </select>
              </div>

              <div className="cw-field">
                <label htmlFor="cw-target-rating">Target Rating</label>
                <select
                  id="cw-target-rating"
                  className="cw-select"
                  value={targetRating}
                  disabled={
                    actionType === 'affirmed' ||
                    actionType === 'outlook_changed' ||
                    actionType === 'withdrawn'
                  }
                  onChange={(e) => setTargetRating(e.target.value as CreditRatingCode)}
                >
                  {ALL_RATINGS.map((r) => (
                    <option key={r} value={r}>
                      {r}
                    </option>
                  ))}
                </select>
              </div>

              <div className="cw-field">
                <label htmlFor="cw-target-outlook">Forward Rating Outlook</label>
                <select
                  id="cw-target-outlook"
                  className="cw-select"
                  value={targetOutlook}
                  disabled={actionType === 'suspended' || actionType === 'withdrawn'}
                  onChange={(e) => setTargetOutlook(e.target.value as RatingOutlook)}
                >
                  <option value="positive">Positive</option>
                  <option value="stable">Stable</option>
                  <option value="negative">Negative</option>
                  <option value="not_meaningful">Not Meaningful</option>
                </select>
              </div>

              <div className="cw-field">
                <label htmlFor="cw-triggers">Triggering Events (comma-separated)</label>
                <input
                  id="cw-triggers"
                  className="cw-input"
                  value={triggerText}
                  onChange={(e) => setTriggerText(e.target.value)}
                />
              </div>

              <div className="cw-field cw-field--full">
                <label htmlFor="cw-rationale">Formal Analytical Rationale</label>
                <textarea
                  id="cw-rationale"
                  className="cw-textarea"
                  value={rationale}
                  onChange={(e) => setRationale(e.target.value)}
                  required
                  minLength={12}
                />
              </div>
            </div>

            {selectedEntry && (
              <div className="cw-decision-preview" aria-live="polite">
                <span className="cw-origin-tag">DECISION PREVIEW</span>
                <CreditRatingBadge rating={selectedEntry.current_rating} size="sm" />
                <span className="cw-mono">→</span>
                <CreditRatingBadge rating={previewNewRating} size="sm" />
                <span>
                  Action: <strong>{actionType.replace(/_/g, ' ').toUpperCase()}</strong> · Outlook:{' '}
                  <strong>
                    {actionType === 'withdrawn' || actionType === 'suspended'
                      ? 'Not Meaningful'
                      : targetOutlook}
                  </strong>
                </span>
                <span style={{ marginLeft: 'auto', color: '#9ba8cb', fontSize: '0.75rem' }}>
                  Emits 8-Paragraph Report + SHA-256 Digest
                </span>
              </div>
            )}

            <div style={{ marginTop: 14 }}>
              <button type="submit" className="cw-btn cw-btn--primary" disabled={mutating}>
                {mutating ? 'Publishing Action…' : 'Issue Rating Action & Publish 8-Paragraph Report'}
              </button>
            </div>
          </form>
        </section>

        {/* Form B: Independent CreditWatch Placement */}
        <section className="cw-plate">
          <h3 className="cw-plate__title">Place on CreditWatch Surveillance</h3>
          <p className="cw-plate__sub">
            Initiates active review without altering the current rating; emits a CreditWatch Bulletin.
          </p>
          <form onSubmit={(e) => void handlePlaceCw(e)} style={{ marginTop: 14 }}>
            <div className="cw-form-grid">
              <div className="cw-field">
                <label htmlFor="cw-direction">CreditWatch Designation</label>
                <select
                  id="cw-direction"
                  className="cw-select"
                  value={cwDirection}
                  onChange={(e) =>
                    setCwDirection(e.target.value as 'positive' | 'negative' | 'developing')
                  }
                >
                  <option value="negative">CreditWatch Negative</option>
                  <option value="positive">CreditWatch Positive</option>
                  <option value="developing">CreditWatch Developing</option>
                </select>
              </div>

              <div className="cw-field">
                <label htmlFor="cw-window">Expected Resolution Window</label>
                <input
                  id="cw-window"
                  className="cw-input"
                  value={cwWindow}
                  onChange={(e) => setCwWindow(e.target.value)}
                />
              </div>

              <div className="cw-field cw-field--full">
                <label htmlFor="cw-place-triggers">Surveillance Triggers (comma-separated)</label>
                <input
                  id="cw-place-triggers"
                  className="cw-input"
                  value={cwTriggers}
                  onChange={(e) => setCwTriggers(e.target.value)}
                />
              </div>

              <div className="cw-field cw-field--full">
                <label htmlFor="cw-basis">Analytical Basis for Active Review</label>
                <textarea
                  id="cw-basis"
                  className="cw-textarea"
                  value={cwBasis}
                  onChange={(e) => setCwBasis(e.target.value)}
                  required
                  minLength={10}
                />
              </div>
            </div>

            <div style={{ marginTop: 14 }}>
              <button type="submit" className="cw-btn" disabled={mutating}>
                {mutating ? 'Placing…' : 'Place on CreditWatch & Issue Bulletin'}
              </button>
            </div>
          </form>
        </section>
      </div>

      {/* Form C: File Verifiable External Evidence */}
      <section className="cw-plate">
        <h3 className="cw-plate__title">Log Verifiable External Evidence</h3>
        <p className="cw-plate__sub">
          Segregated strictly as External Evidence (never fabricated telemetry). Material commercial or governance filings trigger structural ceilings and surveillance alerts.
        </p>
        <form onSubmit={(e) => void handleEvidenceSubmit(e)} style={{ marginTop: 14 }}>
          <div className="cw-form-grid">
            <div className="cw-field">
              <label htmlFor="cw-ev-pillar">Analytical Pillar</label>
              <select
                id="cw-ev-pillar"
                className="cw-select"
                value={evPillar}
                onChange={(e) => setEvPillar(e.target.value as PillarId)}
              >
                <option value="commercial_integrity">IV. Commercial Integrity</option>
                <option value="platform_governance">V. Platform Governance</option>
                <option value="operational_reliability">I. Operational Reliability</option>
                <option value="execution_consistency">II. Execution Consistency</option>
                <option value="infrastructure_resilience">III. Infrastructure Resilience</option>
                <option value="behavioral_risk">VI. Behavioral Risk</option>
              </select>
            </div>

            <div className="cw-field">
              <label htmlFor="cw-ev-severity">Materiality Severity</label>
              <select
                id="cw-ev-severity"
                className="cw-select"
                value={evSeverity}
                onChange={(e) =>
                  setEvSeverity(e.target.value as 'low' | 'medium' | 'high' | 'critical')
                }
              >
                <option value="low">Low</option>
                <option value="medium">Medium</option>
                <option value="high">High (Triggers Structural Ceiling)</option>
                <option value="critical">Critical (Triggers Immediate Surveillance)</option>
              </select>
            </div>

            <div className="cw-field">
              <label htmlFor="cw-ev-cat">Evidence Category</label>
              <input
                id="cw-ev-cat"
                className="cw-input"
                value={evCategory}
                onChange={(e) => setEvCategory(e.target.value)}
                placeholder="e.g. Pricing Discrepancy, Undocumented Breaking API Change"
                required
              />
            </div>

            <div className="cw-field">
              <label htmlFor="cw-ev-src">Source Reference / Docket Citation</label>
              <input
                id="cw-ev-src"
                className="cw-input"
                value={evSource}
                onChange={(e) => setEvSource(e.target.value)}
                placeholder="e.g. Status Page Postmortem #412 / Invoice Reconciliation"
              />
            </div>

            <div className="cw-field cw-field--full">
              <label htmlFor="cw-ev-headline">Evidence Headline</label>
              <input
                id="cw-ev-headline"
                className="cw-input"
                value={evHeadline}
                onChange={(e) => setEvHeadline(e.target.value)}
                placeholder="Concise factual summary of observed external event"
                required
                minLength={6}
              />
            </div>

            <div className="cw-field cw-field--full">
              <label htmlFor="cw-ev-detail">Verified Evidence Detail</label>
              <textarea
                id="cw-ev-detail"
                className="cw-textarea"
                value={evDetail}
                onChange={(e) => setEvDetail(e.target.value)}
                placeholder="Document specific discrepancies, dates, endpoints, or billing evidence..."
                required
                minLength={10}
              />
            </div>
          </div>

          <div style={{ marginTop: 14 }}>
            <button type="submit" className="cw-btn" disabled={mutating}>
              File External Evidence to Docket
            </button>
          </div>
        </form>
      </section>

      {/* Active CreditWatch Resolution Queue */}
      {overview.active_creditwatch.length > 0 && (
        <section className="cw-plate">
          <h3 className="cw-plate__title">Active CreditWatch Resolution Queue</h3>
          <div style={{ display: 'flex', flexDirection: 'column', gap: 12, marginTop: 12 }}>
            {overview.active_creditwatch.map((cw) => (
              <div
                key={cw.case_id}
                style={{
                  padding: 14,
                  borderRadius: 12,
                  background: '#0d1221',
                  border: '1px solid rgba(169, 185, 255, 0.18)',
                }}
              >
                <div
                  style={{
                    display: 'flex',
                    flexWrap: 'wrap',
                    alignItems: 'center',
                    justifyContent: 'space-between',
                    gap: 10,
                  }}
                >
                  <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                    <strong>{cw.provider_display_name}</strong>
                    <CreditRatingBadge rating={cw.rating_at_placement} size="sm" />
                    <CreditWatchPill direction={cw.direction} />
                    <span className="cw-mono" style={{ fontSize: '0.74rem', color: '#9ba8cb' }}>
                      Placed {formatUtcTimestamp(cw.placed_at_ms)}
                    </span>
                  </div>
                  <button
                    type="button"
                    className="cw-btn cw-btn--sm"
                    onClick={() =>
                      setResolvingCaseId((cur) => (cur === cw.case_id ? null : cw.case_id))
                    }
                  >
                    {resolvingCaseId === cw.case_id ? 'Cancel' : 'Resolve Review'}
                  </button>
                </div>
                <p style={{ margin: '8px 0 0', fontSize: '0.84rem', color: '#cbd6f3' }}>
                  {cw.analytical_basis}
                </p>

                {resolvingCaseId === cw.case_id && (
                  <div
                    style={{
                      marginTop: 12,
                      paddingTop: 12,
                      borderTop: '1px solid rgba(169, 185, 255, 0.14)',
                    }}
                  >
                    <div className="cw-form-grid">
                      <div className="cw-field">
                        <label>Resulting Rating Action</label>
                        <select
                          className="cw-select"
                          value={resAction}
                          onChange={(e) => setResAction(e.target.value)}
                        >
                          <option value="none">Close Review Only (No Rating Change)</option>
                          <option value="affirmed">Affirm Current Rating</option>
                          <option value="downgraded">Downgrade Rating</option>
                          <option value="upgraded">Upgrade Rating</option>
                        </select>
                      </div>
                      <div className="cw-field">
                        <label>Resulting Rating (if Upgraded / Downgraded)</label>
                        <select
                          className="cw-select"
                          value={resRating}
                          disabled={resAction !== 'upgraded' && resAction !== 'downgraded'}
                          onChange={(e) => setResRating(e.target.value as CreditRatingCode)}
                        >
                          {ALL_RATINGS.map((r) => (
                            <option key={r} value={r}>
                              {r}
                            </option>
                          ))}
                        </select>
                      </div>
                      <div className="cw-field">
                        <label>Resulting Outlook</label>
                        <select
                          className="cw-select"
                          value={resOutlook}
                          disabled={resAction === 'none'}
                          onChange={(e) => setResOutlook(e.target.value as RatingOutlook)}
                        >
                          <option value="stable">Stable</option>
                          <option value="positive">Positive</option>
                          <option value="negative">Negative</option>
                        </select>
                      </div>
                      <div className="cw-field cw-field--full">
                        <label>Resolution Determination Summary</label>
                        <textarea
                          className="cw-textarea"
                          value={resSummary}
                          onChange={(e) => setResSummary(e.target.value)}
                        />
                      </div>
                    </div>
                    <div style={{ marginTop: 10 }}>
                      <button
                        type="button"
                        className="cw-btn cw-btn--primary"
                        disabled={mutating}
                        onClick={() => void handleResolveCase(cw)}
                      >
                        Confirm Resolution & Publish Bulletin
                      </button>
                    </div>
                  </div>
                )}
              </div>
            ))}
          </div>
        </section>
      )}
    </div>
  );
}
