// [LAYER: UI]
'use client';

import { useCallback, useEffect, useState } from 'react';
import Link from 'next/link';
import { useSearchParams } from 'next/navigation';
import { Icon } from '../Icon';
import { ArenaWorldShell } from './ArenaWorldShell';
import {
  copyClipboardText,
  fmtUtcDate,
  type ArenaOverviewPayload,
  type ArenaReservationReceipt,
  type ArenaShuttle,
  type ArenaTierId,
  type ArenaTierInfo,
} from './arenaTypes';

const FALLBACK_TIERS: ArenaTierInfo[] = [
  {
    id: 'xray',
    name: 'AGENT XRAY — Private Forensic Diagnostics',
    price_usd: 99,
    amount_cents: 9900,
    default_visibility: 'private',
    trials: 60,
    tagline: 'Private wire-level X-Ray report + optional $0 public Arena publish.',
    deliverables: [
      '60 air-gapped hidden trials (20 tasks x 3 attempts) on 2x Blackwell with 44/44 kernel proofs',
      'SHA-256 prefix-cache mutation audit, Call-1 vs. 2..N KV split & EvalPlus overfitting trace',
      'Private P0/P1/P2 remediation brief behind your bearer token + optional $0 public publish',
    ],
  },
  {
    id: 'replay',
    name: 'AGENT REPLAY — Release Regression Diff',
    price_usd: 59,
    amount_cents: 5900,
    default_visibility: 'private',
    trials: 60,
    tagline: 'Release A vs. B regression diff on pinned suite SHA-256.',
    deliverables: [
      '60 paired trials on the exact pinned suite_sha256 of your baseline Release A run',
      '95% bootstrap confidence intervals, exact McNemar flip matrix & pass^3 stability delta',
      'Objective Ship / Block verdict separating plumbing overhead from GPU decode latency',
    ],
  },
  {
    id: 'arena',
    name: 'AGENT ARENA — Public Challenge',
    price_usd: 49,
    amount_cents: 4900,
    default_visibility: 'public',
    trials: 60,
    tagline: 'Public seasonal ranking, Division badges & SVG Challenger Card.',
    deliverables: [
      '60 air-gapped hidden trials on identical Season 0 hardware & DeepSeek-V4.1-Flash weights',
      'Public ranking across all 8 anti-gaming Divisions + signed verifiable SVG Challenger Card',
      'Eligible for the Pierce the Throne full fee-refund crown if you surpass frozen MA-001',
    ],
  },
];

function parseTierParam(raw: string | null): ArenaTierId {
  if (raw === 'replay' || raw === 'arena' || raw === 'xray') return raw;
  return 'xray';
}

export function ArenaShuttlesClient() {
  const searchParams = useSearchParams();
  const bookedId = searchParams.get('booked');
  const bookedShuttle = searchParams.get('shuttle');
  const cancelledId = searchParams.get('cancelled');
  const initialTier = parseTierParam(searchParams.get('tier'));

  const [shuttles, setShuttles] = useState<ArenaShuttle[]>([]);
  const [tiers, setTiers] = useState<ArenaTierInfo[]>([]);
  const [loading, setLoading] = useState(true);
  const [selectedShuttleId, setSelectedShuttleId] = useState('');
  const [tier, setTier] = useState<ArenaTierId>(initialTier);
  const [agentName, setAgentName] = useState('');
  const [agentVersion, setAgentVersion] = useState('1.0.0');
  const [imageRef, setImageRef] = useState('');
  const [preflightDigest, setPreflightDigest] = useState('');
  const [contactEmail, setContactEmail] = useState('');
  const [orgName, setOrgName] = useState('');
  const [baselineRunId, setBaselineRunId] = useState('');
  const [acceptTerms, setAcceptTerms] = useState(true);
  const [submitting, setSubmitting] = useState(false);
  const [submitError, setSubmitError] = useState<string | null>(null);
  const [receipt, setReceipt] = useState<ArenaReservationReceipt | null>(null);
  const [copiedToken, setCopiedToken] = useState(false);

  const loadShuttles = useCallback(async () => {
    setLoading(true);
    try {
      const resp = await fetch('/api/arena/v1/overview', { headers: { accept: 'application/json' } });
      if (!resp.ok) return;
      const data = (await resp.json()) as ArenaOverviewPayload;
      if (Array.isArray(data.shuttles)) setShuttles(data.shuttles);
      if (Array.isArray(data.tiers)) setTiers(data.tiers);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadShuttles();
  }, [loadShuttles]);

  const activeTiers = tiers.length > 0 ? tiers : FALLBACK_TIERS;
  const firstBookable = shuttles.find((s) => s.bookable)?.shuttle_id ?? shuttles[0]?.shuttle_id ?? 'SHUTTLE-01';
  const effectiveShuttleId = selectedShuttleId || firstBookable;
  const currentShuttle = shuttles.find((s) => s.shuttle_id === effectiveShuttleId) ?? shuttles[0] ?? null;
  const currentTier = activeTiers.find((t) => t.id === tier) ?? activeTiers[0];

  const handleCopyToken = async (token: string) => {
    if (await copyClipboardText(token)) {
      setCopiedToken(true);
      setTimeout(() => setCopiedToken(false), 1800);
    }
  };

  const handleReserve = async (e: React.FormEvent) => {
    e.preventDefault();
    if (submitting) return;
    setSubmitError(null);
    setReceipt(null);
    setSubmitting(true);
    try {
      const idemKey = `web_${effectiveShuttleId}_${tier}_${contactEmail.trim().toLowerCase()}_${preflightDigest.trim().toLowerCase().slice(0, 16)}`;
      const resp = await fetch('/api/arena/v1/reserve', {
        method: 'POST',
        headers: {
          'content-type': 'application/json',
          accept: 'application/json',
          'idempotency-key': idemKey,
        },
        body: JSON.stringify({
          shuttle_id: effectiveShuttleId,
          tier,
          agent_name: agentName.trim(),
          agent_version: agentVersion.trim(),
          image_ref: imageRef.trim(),
          preflight_digest: preflightDigest.trim().toLowerCase(),
          contact_email: contactEmail.trim(),
          org_name: orgName.trim() || undefined,
          baseline_run_id: tier === 'replay' ? baselineRunId.trim() : undefined,
          accept_zero_overdraft_terms: acceptTerms,
        }),
      });
      const data = await resp.json();
      if (!resp.ok) {
        setSubmitError(data.detail || data.error || `Reservation failed (HTTP ${resp.status})`);
        return;
      }
      if (data.idempotent && !data.checkout_url) {
        setSubmitError(data.detail || 'An active slot hold already exists for this agent on this shuttle.');
        return;
      }
      if (data.checkout_mode === 'stripe_live') {
        let trusted = false;
        try {
          const parsedUrl = new URL(String(data.checkout_url || ''));
          const host = parsedUrl.hostname.toLowerCase();
          trusted = parsedUrl.protocol === 'https:' && (host === 'checkout.stripe.com' || host === 'billing.stripe.com');
        } catch {
          trusted = false;
        }
        if (!trusted) {
          setSubmitError('Refused untrusted Stripe checkout redirect URL.');
          return;
        }
      }
      setReceipt(data as ArenaReservationReceipt);
      await loadShuttles();
    } catch (err) {
      setSubmitError(err instanceof Error ? err.message : 'Network error reserving shuttle slot.');
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <ArenaWorldShell active="shuttles">
      <section className="arena-page-head" aria-labelledby="shuttles-page-title">
        <div className="arena-container">
          {bookedId && (
            <div className="arena-banner arena-banner--ok" role="status">
              <span>
                Payment confirmed for <strong className="arena-mono">{bookedId}</strong>
                {bookedShuttle ? ` on ${bookedShuttle}` : ''}. Your slot is locked in{' '}
                <strong className="arena-mono">BOOKED_PENDING_SETTLEMENT</strong> and advances automatically to{' '}
                <strong className="arena-mono">CLEARED_FOR_LAUNCH</strong> once Stripe settles bank funds.
              </span>
              <Link href={`/arena/cli?id=${encodeURIComponent(bookedId)}#status`} className="arena-btn arena-btn--ghost arena-btn--sm">
                Track Ticket Status
              </Link>
            </div>
          )}
          {cancelledId && (
            <div className="arena-banner arena-banner--warn" role="status">
              <span>
                Checkout cancelled for <strong className="arena-mono">{cancelledId}</strong>. Your temporary hold releases back to the calendar automatically.
              </span>
            </div>
          )}

          <div className="arena-subhero">
            <div>
              <h1 id="shuttles-page-title" className="arena-display arena-display--sub">
                Book a Calendar Shuttle
              </h1>
              <p className="arena-lede">
                Lock 1 of 12 fixed seats on a scheduled NVIDIA Blackwell run. Select your launch window on the left, pick your diagnostic tier on the right, and complete one-time Stripe Checkout.
              </p>
              <div className="arena-guarantees">
                <span><Icon name="check" size={15} /> Pay once · Zero subscriptions</span>
                <span><Icon name="check" size={15} /> Launches strictly after bank clear</span>
                <span><Icon name="check" size={15} /> Auto-rolls if settlement delays</span>
              </div>
              <div style={{ display: 'flex', gap: 10, flexWrap: 'wrap', marginTop: 20 }}>
                <button type="button" className="arena-btn arena-btn--ghost arena-btn--sm" onClick={() => void loadShuttles()}>
                  <Icon name="activity" size={14} />
                  <span>{loading ? 'Syncing D1…' : 'Refresh Live Seats'}</span>
                </button>
                <Link href="/arena/cli" className="arena-btn arena-btn--ghost arena-btn--sm">
                  <Icon name="terminal" size={14} />
                  <span>Need a $0 preflight_digest first?</span>
                </Link>
              </div>
            </div>

            <div className="arena-mascot-frame">
              <img
                src="/arena/mikan-shuttle.webp"
                alt="Mikan directing the 12-bay Blackwell verification shuttle launch deck"
                width={1344}
                height={756}
              />
              <span className="arena-mascot-frame__tag">
                <span>Mikan</span>
                <span className="arena-mascot-frame__role">SHUTTLE DIRECTOR · 12 SEATS / WAKE</span>
              </span>
            </div>
          </div>
        </div>
      </section>

      <section className="arena-section" aria-label="Shuttle selection and reservation form">
        <div className="arena-container">
          <div className="shuttle-layout">
            <div>
              <div className="shuttle-list" role="radiogroup" aria-label="Available calendar shuttles">
                {shuttles.length === 0 && (
                  <div className="shuttle-row">
                    <div className="shuttle-row__id">{loading ? 'Syncing live D1 calendar…' : 'No open shuttles right now'}</div>
                    <p className="shuttle-row__title">
                      {loading
                        ? 'Fetching live 12-slot seat availability.'
                        : 'Intake is temporarily sealed between shuttle windows.'}
                    </p>
                  </div>
                )}
                {shuttles.map((s) => {
                  const used = s.capacity - s.remaining_slots;
                  const fillPct = Math.min(100, Math.round((used / Math.max(1, s.capacity)) * 100));
                  const isSelected = s.shuttle_id === effectiveShuttleId;
                  return (
                    <button
                      key={s.shuttle_id}
                      type="button"
                      role="radio"
                      aria-checked={isSelected}
                      className={`shuttle-row${isSelected ? ' is-selected' : ''}`}
                      onClick={() => setSelectedShuttleId(s.shuttle_id)}
                    >
                      <div className="shuttle-row__top">
                        <span className="shuttle-row__id">{s.shuttle_id}</span>
                        <span className={`shuttle-status shuttle-status--${s.bookable ? 'open' : 'sealed'}`}>
                          {s.bookable ? `${s.remaining_slots}/${s.capacity} seats open` : s.status.replace(/_/g, ' ')}
                        </span>
                      </div>
                      <p className="shuttle-row__title">{s.title}</p>
                      <div className="shuttle-bar" aria-hidden="true">
                        <div className="shuttle-bar__fill" style={{ width: `${fillPct}%` }} />
                      </div>
                      <div className="shuttle-dates">
                        <div>
                          <span>Booking cutoff</span>
                          <strong>{fmtUtcDate(s.cutoff_at_iso)}</strong>
                        </div>
                        <div>
                          <span>Payout settles</span>
                          <strong>{fmtUtcDate(s.settlement_target_at_iso)}</strong>
                        </div>
                        <div>
                          <span>GPU launch</span>
                          <strong>{fmtUtcDate(s.launch_at_iso)}</strong>
                        </div>
                      </div>
                    </button>
                  );
                })}
              </div>

              <div className="arena-step-list" aria-label="Cash-cleared execution lifecycle">
                <div className="arena-step-row">
                  <strong>1. Atomic Seat Hold</strong>
                  <span>RESERVED · 30 min TTL</span>
                </div>
                <div className="arena-step-row">
                  <strong>2. Stripe Checkout Paid</strong>
                  <span>BOOKED_PENDING_SETTLEMENT</span>
                </div>
                <div className="arena-step-row">
                  <strong>3. Bank Payout Reconciled</strong>
                  <span>CLEARED_FOR_LAUNCH · payout.paid</span>
                </div>
                <div className="arena-step-row">
                  <strong>4. Private Report Uploaded</strong>
                  <span>REPORT_READY · Bearer pull</span>
                </div>
              </div>
              <p className="arena-field__hint" style={{ marginTop: 12 }}>
                Unsettled tickets roll cleanly to the next open shuttle automatically.{' '}
                <Link href="/arena/methodology" className="arena-inline-link">Read zero-overdraft rules</Link>.
              </p>
            </div>

            <div className="booking-panel">
              <div className="tier-picker" role="radiogroup" aria-label="Evaluation service tier">
                {(['xray', 'replay', 'arena'] as ArenaTierId[]).map((tid) => {
                  const info = activeTiers.find((t) => t.id === tid);
                  if (!info) return null;
                  const shortLabel = tid === 'xray' ? 'Agent X-Ray' : tid === 'replay' ? 'Agent Replay' : 'Agent Arena';
                  return (
                    <button
                      key={tid}
                      type="button"
                      role="radio"
                      aria-checked={tier === tid}
                      className={`tier-opt${tier === tid ? ' is-active' : ''}`}
                      onClick={() => setTier(tid)}
                    >
                      <span className="tier-opt__name">{shortLabel}</span>
                      <span className="tier-opt__price">${info.price_usd}</span>
                      <span className="tier-opt__vis">
                        {info.default_visibility === 'private' ? 'Private by default' : 'Public leaderboard'}
                      </span>
                    </button>
                  );
                })}
              </div>

              <div className="tier-manifest" aria-live="polite">
                <div className="tier-manifest__title">
                  <span>Included in {currentTier.name.split('—')[0].trim()}</span>
                  <span className="tier-manifest__vis">
                    {currentTier.default_visibility === 'private' ? 'PRIVATE BY DEFAULT' : 'PUBLIC LEADERBOARD'}
                  </span>
                </div>
                <ul>
                  {(currentTier.deliverables.length > 0
                    ? currentTier.deliverables
                    : FALLBACK_TIERS.find((f) => f.id === currentTier.id)?.deliverables ?? []
                  ).map((item) => (
                    <li key={item}>{item}</li>
                  ))}
                </ul>
              </div>

              <form className="arena-form" onSubmit={handleReserve}>
                <div className="arena-form__row2">
                  <div className="arena-field">
                    <label htmlFor="arena-agent-name">Agent name</label>
                    <input
                      id="arena-agent-name"
                      required
                      minLength={2}
                      maxLength={64}
                      placeholder="AcmeCoder"
                      value={agentName}
                      onChange={(e) => setAgentName(e.target.value)}
                    />
                  </div>
                  <div className="arena-field">
                    <label htmlFor="arena-agent-ver">Release version</label>
                    <input
                      id="arena-agent-ver"
                      required
                      maxLength={32}
                      placeholder="1.0.0"
                      value={agentVersion}
                      onChange={(e) => setAgentVersion(e.target.value)}
                    />
                  </div>
                </div>

                <div className="arena-field">
                  <label htmlFor="arena-image-ref">OCI container image reference</label>
                  <input
                    id="arena-image-ref"
                    required
                    placeholder="ghcr.io/org/agent@sha256:..."
                    value={imageRef}
                    onChange={(e) => setImageRef(e.target.value)}
                  />
                  <span className="arena-field__hint">
                    Linux amd64 non-root container honoring OPENAI_BASE_URL, OPENAI_API_KEY, ARENA_MODEL &amp; ARENA_CWD.
                  </span>
                </div>

                <div className="arena-field">
                  <label htmlFor="arena-preflight">Local calibration preflight_digest (64-hex SHA-256)</label>
                  <input
                    id="arena-preflight"
                    required
                    pattern="[a-fA-F0-9]{64}"
                    placeholder="64-character SHA-256 from local check"
                    value={preflightDigest}
                    onChange={(e) => setPreflightDigest(e.target.value)}
                  />
                  <span className="arena-field__hint">
                    Need a digest? Run the free local check from{' '}
                    <Link href="/arena/cli" className="arena-inline-link">CLI &amp; Status</Link> before checkout.
                  </span>
                </div>

                {tier === 'replay' && (
                  <div className="arena-field">
                    <label htmlFor="arena-baseline">Baseline run ID (Release A)</label>
                    <input
                      id="arena-baseline"
                      required
                      placeholder="res_..."
                      value={baselineRunId}
                      onChange={(e) => setBaselineRunId(e.target.value)}
                    />
                  </div>
                )}

                <div className="arena-form__row2">
                  <div className="arena-field">
                    <label htmlFor="arena-email">Report delivery email</label>
                    <input
                      id="arena-email"
                      type="email"
                      required
                      placeholder="eng@company.com"
                      value={contactEmail}
                      onChange={(e) => setContactEmail(e.target.value)}
                    />
                  </div>
                  <div className="arena-field">
                    <label htmlFor="arena-org">Organization (optional)</label>
                    <input
                      id="arena-org"
                      maxLength={80}
                      placeholder="Acme Lab"
                      value={orgName}
                      onChange={(e) => setOrgName(e.target.value)}
                    />
                  </div>
                </div>

                <label className="arena-check">
                  <input
                    type="checkbox"
                    checked={acceptTerms}
                    onChange={(e) => setAcceptTerms(e.target.checked)}
                  />
                  <span>
                    I accept that compute runs strictly on scheduled shuttle{' '}
                    <strong className="arena-mono">{effectiveShuttleId}</strong> after Stripe payout settles (
                    {fmtUtcDate(currentShuttle?.launch_at_iso)}), with crash logs + 1 automated retry and zero custom Dockerfile debugging.
                  </span>
                </label>

                <div className="booking-summary" aria-label="Selected shuttle summary">
                  <span>
                    Booking <strong>{currentTier.id.toUpperCase()}</strong> ({currentTier.default_visibility}) on{' '}
                    <strong className="arena-mono">{effectiveShuttleId}</strong> · Launches{' '}
                    <strong className="arena-mono">{fmtUtcDate(currentShuttle?.launch_at_iso)}</strong>
                  </span>
                  <span className="booking-summary__price">${currentTier.price_usd} once</span>
                </div>

                {submitError && (
                  <div className="arena-banner arena-banner--err" role="alert">
                    <span>{submitError}</span>
                  </div>
                )}

                <button
                  type="submit"
                  className="arena-btn arena-btn--gold arena-btn--lg"
                  disabled={submitting || !currentShuttle?.bookable}
                >
                  <Icon name="lock" size={16} />
                  <span>
                    {submitting
                      ? 'Locking atomic D1 slot…'
                      : currentShuttle?.bookable
                        ? `Lock ${effectiveShuttleId} Seat & Proceed to Stripe — $${currentTier.price_usd}`
                        : `${effectiveShuttleId} Not Open for Booking`}
                  </span>
                </button>

                {receipt && (
                  <div className="receipt-box" role="status">
                    <strong>Slot locked for 30 minutes on {receipt.shuttle_id}</strong>
                    <div className="receipt-kv">
                      <span>reservation_id: {receipt.reservation_id}</span>
                      <span>status_token: {receipt.status_token}</span>
                      <span>scheduled_launch: {fmtUtcDate(receipt.launch_at_iso)}</span>
                    </div>
                    <p className="arena-field__hint">
                      Save your status_token now — it is SHA-256 hashed at rest and cannot be recovered.
                    </p>
                    <div style={{ display: 'flex', flexWrap: 'wrap', gap: 10 }}>
                      <a
                        href={receipt.checkout_url}
                        className="arena-btn arena-btn--gold arena-btn--sm"
                        rel="noopener"
                      >
                        Complete Stripe Payment (${receipt.amount_usd})
                        <Icon name="arrow-up-right" size={15} />
                      </a>
                      <button
                        type="button"
                        className="arena-btn arena-btn--ghost arena-btn--sm"
                        onClick={() => void handleCopyToken(receipt.status_token)}
                      >
                        <Icon name={copiedToken ? 'check' : 'copy'} size={14} />
                        <span>{copiedToken ? 'Token copied' : 'Copy status_token'}</span>
                      </button>
                      <Link
                        href={`/arena/cli?id=${encodeURIComponent(receipt.reservation_id)}#status`}
                        className="arena-btn arena-btn--ghost arena-btn--sm"
                      >
                        Open Status Console
                      </Link>
                    </div>
                  </div>
                )}
              </form>
            </div>
          </div>
        </div>
      </section>
    </ArenaWorldShell>
  );
}
