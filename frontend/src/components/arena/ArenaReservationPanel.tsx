// [LAYER: UI]
'use client';

import { useState } from 'react';
import { Icon } from '../Icon';
import {
  fmtUtcDate,
  type ArenaReservationReceipt,
  type ArenaReservationStatus,
  type ArenaShuttle,
  type ArenaTierId,
  type ArenaTierInfo,
} from './arenaTypes';

interface ArenaReservationPanelProps {
  shuttles: ArenaShuttle[];
  tiers: ArenaTierInfo[];
  loading: boolean;
  onRefreshSlots: () => Promise<void>;
}

const FALLBACK_TIERS: ArenaTierInfo[] = [
  {
    id: 'xray',
    name: 'AGENT XRAY — Private Forensic Diagnostics',
    price_usd: 99,
    amount_cents: 9900,
    default_visibility: 'private',
    trials: 60,
    tagline: 'Private wire-level X-Ray report + optional $0 public Arena publish.',
    deliverables: [],
  },
  {
    id: 'replay',
    name: 'AGENT REPLAY — Release Regression Diff',
    price_usd: 59,
    amount_cents: 5900,
    default_visibility: 'private',
    trials: 60,
    tagline: 'Release A vs. B regression diff on pinned suite SHA-256.',
    deliverables: [],
  },
  {
    id: 'arena',
    name: 'AGENT ARENA — Public Challenge',
    price_usd: 49,
    amount_cents: 4900,
    default_visibility: 'public',
    trials: 60,
    tagline: 'Public seasonal ranking, Division badges & SVG Challenger Card.',
    deliverables: [],
  },
];

export function ArenaReservationPanel({
  shuttles,
  tiers,
  loading,
  onRefreshSlots,
}: ArenaReservationPanelProps) {
  const activeTiers = tiers.length > 0 ? tiers : FALLBACK_TIERS;
  const firstBookable = shuttles.find((s) => s.bookable)?.shuttle_id ?? shuttles[0]?.shuttle_id ?? 'SHUTTLE-01';
  const [selectedShuttleId, setSelectedShuttleId] = useState<string>('');
  const [mode, setMode] = useState<'web' | 'cli'>('web');
  const [tier, setTier] = useState<ArenaTierId>('xray');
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
  const [copiedKey, setCopiedKey] = useState<string | null>(null);

  // Private reservation status lookup
  const [lookupId, setLookupId] = useState('');
  const [lookupToken, setLookupToken] = useState('');
  const [lookupLoading, setLookupLoading] = useState(false);
  const [lookupError, setLookupError] = useState<string | null>(null);
  const [lookupStatus, setLookupStatus] = useState<ArenaReservationStatus | null>(null);
  const [publishNotice, setPublishNotice] = useState<string | null>(null);

  const effectiveShuttleId = selectedShuttleId || firstBookable;
  const currentShuttle = shuttles.find((s) => s.shuttle_id === effectiveShuttleId) ?? shuttles[0] ?? null;
  const currentTier = activeTiers.find((t) => t.id === tier) ?? activeTiers[0];

  const copyText = async (key: string, text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopiedKey(key);
      setTimeout(() => setCopiedKey((cur) => (cur === key ? null : cur)), 1800);
    } catch {
      // Clipboard unavailable in restricted browser context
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
      setLookupId(data.reservation_id);
      setLookupToken(data.status_token);
      await onRefreshSlots();
    } catch (err) {
      setSubmitError(err instanceof Error ? err.message : 'Network error reserving shuttle slot.');
    } finally {
      setSubmitting(false);
    }
  };

  const handleStatusLookup = async (e: React.FormEvent) => {
    e.preventDefault();
    setLookupError(null);
    setPublishNotice(null);
    setLookupLoading(true);
    try {
      const resp = await fetch(`/api/arena/v1/reservations/${encodeURIComponent(lookupId.trim())}`, {
        headers: { authorization: `Bearer ${lookupToken.trim()}`, accept: 'application/json' },
      });
      const data = await resp.json();
      if (!resp.ok) {
        setLookupStatus(null);
        setLookupError(data.detail || data.error || `Lookup failed (HTTP ${resp.status})`);
        return;
      }
      setLookupStatus(data as ArenaReservationStatus);
    } catch (err) {
      setLookupError(err instanceof Error ? err.message : 'Network error querying reservation.');
    } finally {
      setLookupLoading(false);
    }
  };

  const handlePublishPublic = async () => {
    if (!lookupStatus) return;
    setPublishNotice(null);
    const resp = await fetch(
      `/api/arena/v1/reservations/${encodeURIComponent(lookupStatus.reservation_id)}/publish`,
      {
        method: 'POST',
        headers: { authorization: `Bearer ${lookupToken.trim()}`, accept: 'application/json' },
      },
    );
    const data = await resp.json();
    if (!resp.ok) {
      setPublishNotice(data.error || 'Could not publish yet.');
      return;
    }
    setLookupStatus({ ...lookupStatus, published_public: true, visibility: 'public' });
    setPublishNotice('Published to the public Arena Leaderboard ($0).');
  };

  const cliDownloadCmd = 'curl -fsSL https://meowacc.com/arena/meow-arena.mjs -o meow-arena.mjs';
  const cliCheckCmd = `node meow-arena.mjs check --image ${imageRef.trim() || 'ghcr.io/org/agent@sha256:...'}`;
  const cliSubmitCmd = `node meow-arena.mjs submit \\
  --shuttle ${effectiveShuttleId} \\
  --tier ${tier} \\
  --agent "${agentName.trim() || 'MyAgent'}" \\
  --version "${agentVersion.trim() || '1.0.0'}" \\
  --image "${imageRef.trim() || 'ghcr.io/org/agent@sha256:...'}" \\
  --email "${contactEmail.trim() || 'you@org.com'}"${tier === 'replay' ? ` \\\n  --baseline "${baselineRunId.trim() || 'res_baseline_id'}"` : ''}`;

  return (
    <>
      <section id="shuttles" className="arena-section" aria-labelledby="shuttles-title">
        <div className="arena-container">
          <div className="arena-section__head">
            <div>
              <h2 id="shuttles-title" className="arena-h2">
                Fixed-Capacity Blackwell Verification Shuttles
              </h2>
              <p className="arena-sub">
                Every evaluation books an exact calendar slot. When a 12-slot shuttle fills, checkout closes until the next weekly window — guaranteeing isolated hardware parity and zero compute overdrafts.
              </p>
            </div>
            <button type="button" className="arena-btn arena-btn--ghost arena-btn--sm" onClick={() => void onRefreshSlots()}>
              <Icon name="activity" size={15} />
              <span>{loading ? 'Syncing D1…' : 'Refresh live slots'}</span>
            </button>
          </div>

          <div className="shuttle-layout">
            <div className="shuttle-list" role="radiogroup" aria-label="Available calendar shuttles">
              {shuttles.length === 0 && (
                <div className="shuttle-row">
                  <div className="shuttle-row__id">{loading ? 'Loading live calendar shuttles…' : 'No open shuttles seeded'}</div>
                  <p className="shuttle-row__title">
                    {loading
                      ? 'Querying Cloudflare D1 slot ledger.'
                      : 'Lab intake is currently paused between drops. Check back when the next shuttle opens.'}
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

            <div className="booking-panel">
              <div className="booking-tabs" role="tablist" aria-label="Booking interface">
                <button
                  type="button"
                  role="tab"
                  aria-selected={mode === 'web'}
                  className={`booking-tab${mode === 'web' ? ' is-active' : ''}`}
                  onClick={() => setMode('web')}
                >
                  Reserve in Browser
                </button>
                <button
                  type="button"
                  role="tab"
                  aria-selected={mode === 'cli'}
                  className={`booking-tab${mode === 'cli' ? ' is-active' : ''}`}
                  onClick={() => setMode('cli')}
                >
                  Self-Serve CLI &amp; API
                </button>
              </div>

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

              {mode === 'web' ? (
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
                      placeholder="Run `node meow-arena.mjs check --image ...` ($0)"
                      value={preflightDigest}
                      onChange={(e) => setPreflightDigest(e.target.value)}
                    />
                    <span className="arena-field__hint">
                      Mandatory local $0 calibration blocks broken Dockerfiles before checkout.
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

                  {submitError && (
                    <div className="arena-banner arena-banner--err" role="alert">
                      <span>{submitError}</span>
                    </div>
                  )}

                  <button
                    type="submit"
                    className="arena-btn arena-btn--gold"
                    disabled={submitting || !currentShuttle?.bookable}
                  >
                    <Icon name="lock" size={16} />
                    <span>
                      {submitting
                        ? 'Locking atomic D1 slot…'
                        : currentShuttle?.bookable
                          ? `Lock ${effectiveShuttleId} Slot — $${currentTier.price_usd}`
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
                      <div style={{ display: 'flex', flexWrap: 'wrap', gap: '10px' }}>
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
                          onClick={() => void copyText('token', receipt.status_token)}
                        >
                          <Icon name={copiedKey === 'token' ? 'check' : 'copy'} size={14} />
                          <span>{copiedKey === 'token' ? 'Token copied' : 'Copy status_token'}</span>
                        </button>
                      </div>
                    </div>
                  )}
                </form>
              ) : (
                <div className="arena-form">
                  <div>
                    <div className="arena-code__bar">
                      <span>1. Download zero-dependency CLI (Node.js &ge; 20)</span>
                      <button
                        type="button"
                        className="arena-btn arena-btn--ghost arena-btn--sm"
                        onClick={() => void copyText('dl', cliDownloadCmd)}
                      >
                        <Icon name={copiedKey === 'dl' ? 'check' : 'copy'} size={13} />
                        <span>{copiedKey === 'dl' ? 'Copied' : 'Copy'}</span>
                      </button>
                    </div>
                    <pre className="arena-code">{cliDownloadCmd}</pre>
                  </div>

                  <div>
                    <div className="arena-code__bar">
                      <span>2. Run local $0 calibration to mint preflight_digest</span>
                      <button
                        type="button"
                        className="arena-btn arena-btn--ghost arena-btn--sm"
                        onClick={() => void copyText('chk', cliCheckCmd)}
                      >
                        <Icon name={copiedKey === 'chk' ? 'check' : 'copy'} size={13} />
                        <span>{copiedKey === 'chk' ? 'Copied' : 'Copy'}</span>
                      </button>
                    </div>
                    <pre className="arena-code">{cliCheckCmd}</pre>
                  </div>

                  <div>
                    <div className="arena-code__bar">
                      <span>3. Lock atomic slot on {effectiveShuttleId} &amp; open Stripe Checkout</span>
                      <button
                        type="button"
                        className="arena-btn arena-btn--ghost arena-btn--sm"
                        onClick={() => void copyText('sub', cliSubmitCmd)}
                      >
                        <Icon name={copiedKey === 'sub' ? 'check' : 'copy'} size={13} />
                        <span>{copiedKey === 'sub' ? 'Copied' : 'Copy'}</span>
                      </button>
                    </div>
                    <pre className="arena-code">{cliSubmitCmd}</pre>
                  </div>

                  <div style={{ display: 'flex', flexWrap: 'wrap', gap: '10px' }}>
                    <a href="/arena/meow-arena.mjs" download className="arena-btn arena-btn--gold arena-btn--sm">
                      <Icon name="download" size={15} />
                      <span>Download meow-arena.mjs</span>
                    </a>
                    <a href="/api/arena/v1/slots" className="arena-btn arena-btn--ghost arena-btn--sm" target="_blank" rel="noopener">
                      Inspect GET /api/arena/v1/slots
                    </a>
                  </div>
                </div>
              )}
            </div>
          </div>
        </div>
      </section>

      <section id="status" className="arena-section" aria-labelledby="status-title">
        <div className="arena-container">
          <div className="arena-section__head">
            <div>
              <h2 id="status-title" className="arena-h2">Private Ticket Status &amp; Report Pull</h2>
              <p className="arena-sub">
                Private X-Ray and Replay reports remain strictly confidential by default. Present your reservation ID and SHA-256 bearer token to inspect settlement status, download completed JSON artifacts, or opt in to public ranking at $0.
              </p>
            </div>
          </div>

          <div className="status-lookup">
            <form className="booking-panel arena-form" onSubmit={handleStatusLookup}>
              <div className="arena-field">
                <label htmlFor="lookup-res-id">Reservation ID</label>
                <input
                  id="lookup-res-id"
                  required
                  placeholder="res_..."
                  value={lookupId}
                  onChange={(e) => setLookupId(e.target.value)}
                />
              </div>
              <div className="arena-field">
                <label htmlFor="lookup-token">Private status_token</label>
                <input
                  id="lookup-token"
                  type="password"
                  required
                  placeholder="arena_tok_..."
                  value={lookupToken}
                  onChange={(e) => setLookupToken(e.target.value)}
                />
              </div>
              {lookupError && (
                <div className="arena-banner arena-banner--err" role="alert">
                  <span>{lookupError}</span>
                </div>
              )}
              <button type="submit" className="arena-btn arena-btn--ghost" disabled={lookupLoading}>
                <Icon name="terminal" size={16} />
                <span>{lookupLoading ? 'Checking D1 ledger…' : 'Query Ticket Status'}</span>
              </button>
            </form>

            <div className="booking-panel">
              {!lookupStatus ? (
                <p className="arena-sub" style={{ marginTop: 0 }}>
                  Enter a reservation ID and status token on the left, or poll headlessly from CI using{' '}
                  <code className="arena-mono">node meow-arena.mjs status &lt;id&gt; --token &lt;tok&gt;</code>.
                </p>
              ) : (
                <div className="arena-form">
                  <div className="shuttle-row__top">
                    <span className="shuttle-row__id">{lookupStatus.reservation_id}</span>
                    <span className={`shuttle-status shuttle-status--${lookupStatus.settlement_cleared ? 'open' : 'sealed'}`}>
                      {lookupStatus.state}
                    </span>
                  </div>
                  <dl className="boss-plate__traits" style={{ marginTop: 0 }}>
                    <div className="boss-trait">
                      <dt>Agent &amp; Shuttle</dt>
                      <dd className="arena-mono">
                        {lookupStatus.agent_name} {lookupStatus.agent_version} · {lookupStatus.shuttle_id}
                      </dd>
                    </div>
                    <div className="boss-trait">
                      <dt>Service Tier &amp; Visibility</dt>
                      <dd className="arena-mono">
                        {lookupStatus.tier.toUpperCase()} (${lookupStatus.amount_usd}) · {lookupStatus.visibility}
                      </dd>
                    </div>
                    <div className="boss-trait">
                      <dt>Settlement Cleared</dt>
                      <dd className="arena-mono">{lookupStatus.settlement_cleared ? 'YES (payout.paid)' : 'Awaiting bank settlement'}</dd>
                    </div>
                    <div className="boss-trait">
                      <dt>Scheduled Launch</dt>
                      <dd className="arena-mono">{fmtUtcDate(lookupStatus.shuttle?.launch_at_iso)}</dd>
                    </div>
                  </dl>
                  <div style={{ display: 'flex', flexWrap: 'wrap', gap: '10px' }}>
                    {lookupStatus.report_ready && (
                      <a
                        href={`/api/arena/v1/reservations/${encodeURIComponent(lookupStatus.reservation_id)}/report?token=${encodeURIComponent(lookupToken.trim())}`}
                        className="arena-btn arena-btn--gold arena-btn--sm"
                      >
                        <Icon name="download" size={14} />
                        <span>Download Signed Report JSON</span>
                      </a>
                    )}
                    {lookupStatus.report_ready && !lookupStatus.published_public && (
                      <button
                        type="button"
                        className="arena-btn arena-btn--ghost arena-btn--sm"
                        onClick={() => void handlePublishPublic()}
                      >
                        Publish to Public Arena ($0)
                      </button>
                    )}
                  </div>
                  {publishNotice && <p className="arena-field__hint">{publishNotice}</p>}
                </div>
              )}
            </div>
          </div>
        </div>
      </section>
    </>
  );
}
