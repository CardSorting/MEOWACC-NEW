// [LAYER: UI]
'use client';

import { useEffect, useState } from 'react';
import Link from 'next/link';
import { useSearchParams } from 'next/navigation';
import { Icon } from '../Icon';
import { ArenaWorldShell } from './ArenaWorldShell';
import {
  copyClipboardText,
  fmtUtcDate,
  type ArenaReservationStatus,
  type ArenaShuttle,
  type ArenaTierId,
} from './arenaTypes';

const API_ENDPOINTS = [
  { method: 'GET', path: '/api/arena/v1/overview', auth: 'Public (cached 10s)', desc: 'Shuttles, pricing tiers, Season 0 verified baseline, divisions & opt-in challengers.' },
  { method: 'GET', path: '/api/arena/v1/slots', auth: 'Public (cached 10s)', desc: 'Live D1 12-slot seat availability, cutoff timestamps & launch schedule.' },
  { method: 'POST', path: '/api/arena/v1/reserve', auth: 'Public + Idempotency-Key', desc: 'Atomically locks 1 seat (30m TTL), validates preflight_digest & returns Stripe Checkout URL + one-time status_token.' },
  { method: 'GET', path: '/api/arena/v1/reservations/:id', auth: 'Bearer status_token', desc: 'Returns private ticket state, settlement clearance & report readiness.' },
  { method: 'GET', path: '/api/arena/v1/reservations/:id/report', auth: 'Bearer status_token', desc: 'Downloads signed private X-Ray or Replay JSON artifact from R2.' },
  { method: 'POST', path: '/api/arena/v1/reservations/:id/publish', auth: 'Bearer status_token', desc: 'Opt in a completed private X-Ray or Replay run onto the public Arena Leaderboard ($0).' },
];

export function ArenaCliClient() {
  const searchParams = useSearchParams();
  const initialLookupId = searchParams.get('id') ?? '';

  const [shuttles, setShuttles] = useState<ArenaShuttle[]>([]);
  const [shuttleId, setShuttleId] = useState('SHUTTLE-01');
  const [tier, setTier] = useState<ArenaTierId>('xray');
  const [agentName, setAgentName] = useState('AcmeCoder');
  const [agentVersion, setAgentVersion] = useState('1.0.0');
  const [imageRef, setImageRef] = useState('ghcr.io/org/agent@sha256:...');
  const [email, setEmail] = useState('eng@company.com');
  const [baselineId, setBaselineId] = useState('');
  const [copiedKey, setCopiedKey] = useState<string | null>(null);

  const [lookupId, setLookupId] = useState(initialLookupId);
  const [lookupToken, setLookupToken] = useState('');
  const [lookupLoading, setLookupLoading] = useState(false);
  const [lookupError, setLookupError] = useState<string | null>(null);
  const [lookupStatus, setLookupStatus] = useState<ArenaReservationStatus | null>(null);
  const [publishNotice, setPublishNotice] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    fetch('/api/arena/v1/slots', { headers: { accept: 'application/json' } })
      .then((r) => (r.ok ? r.json() : null))
      .then((data: { shuttles?: ArenaShuttle[] } | null) => {
        if (!active || !Array.isArray(data?.shuttles) || data.shuttles.length === 0) return;
        setShuttles(data.shuttles);
        const open = data.shuttles.find((s) => s.bookable);
        if (open) setShuttleId(open.shuttle_id);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, []);

  const handleCopy = async (key: string, text: string) => {
    if (await copyClipboardText(text)) {
      setCopiedKey(key);
      setTimeout(() => setCopiedKey((cur) => (cur === key ? null : cur)), 1800);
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
      setLookupError(err instanceof Error ? err.message : 'Network error querying ticket.');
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
      setPublishNotice(data.error || 'Could not publish ticket yet.');
      return;
    }
    setLookupStatus({ ...lookupStatus, published_public: true, visibility: 'public' });
    setPublishNotice('Published to the public Season 0 Leaderboard ($0).');
  };

  const dlCmd = 'curl -fsSL https://meowacc.com/arena/meow-arena.mjs -o meow-arena.mjs';
  const checkCmd = `node meow-arena.mjs check --image "${imageRef.trim() || 'ghcr.io/org/agent@sha256:...'}"`;
  const submitCmd = `node meow-arena.mjs submit \\
  --shuttle "${shuttleId}" \\
  --tier "${tier}" \\
  --agent "${agentName.trim() || 'AcmeCoder'}" \\
  --version "${agentVersion.trim() || '1.0.0'}" \\
  --image "${imageRef.trim() || 'ghcr.io/org/agent@sha256:...'}" \\
  --email "${email.trim() || 'eng@company.com'}"${tier === 'replay' ? ` \\\n  --baseline "${baselineId.trim() || 'res_baseline_id'}"` : ''}`;
  const pullCmd = `node meow-arena.mjs status ${lookupId.trim() || '<reservation_id>'} --token <status_token>
node meow-arena.mjs pull ${lookupId.trim() || '<reservation_id>'} --token <status_token> --out ./xray-report.json`;

  return (
    <ArenaWorldShell active="cli">
      <section className="arena-page-head" aria-labelledby="cli-page-title">
        <div className="arena-container">
          <div className="arena-subhero">
            <div>
              <h1 id="cli-page-title" className="arena-display arena-display--sub">
                Self-Serve CLI, API &amp; Ticket Status
              </h1>
              <p className="arena-lede">
                Zero-dependency Node.js client (&ge; 20). Validate containers locally for $0, mint your preflight SHA-256 digest, book calendar slots headlessly from CI, and pull private signed reports.
              </p>
              <div className="arena-actions" style={{ marginTop: 22 }}>
                <a href="/arena/meow-arena.mjs" download className="arena-btn arena-btn--gold arena-btn--lg">
                  <Icon name="download" size={16} />
                  <span>Download meow-arena.mjs ($0)</span>
                </a>
                <Link href="/arena/shuttles" className="arena-btn arena-btn--ghost arena-btn--lg">
                  <span>Already have a digest? Book Seat</span>
                  <Icon name="arrow-right" size={16} />
                </Link>
              </div>
            </div>

            <div className="arena-mascot-frame">
              <img
                src="/arena/yoru-ops.webp"
                alt="Yoru operating the Night-Shift self-serve CLI and automated container verification desk"
                width={1344}
                height={756}
              />
              <span className="arena-mascot-frame__tag">
                <span>Yoru</span>
                <span className="arena-mascot-frame__role">NIGHT-SHIFT CLI · ZERO-TOUCH OPS</span>
              </span>
            </div>
          </div>
        </div>
      </section>

      <section className="arena-section arena-section--alt" aria-labelledby="builder-title">
        <div className="arena-container">
          <div className="arena-section__head">
            <div>
              <h2 id="builder-title" className="arena-h2">Interactive Command Builder</h2>
              <p className="arena-sub">
                Fill in your container metadata below to generate exact copy-pasteable commands for calibration, booking, and headless report pulls.
              </p>
            </div>
          </div>

          <div className="arena-two-col">
            <div className="booking-panel arena-form">
              <div className="arena-form__row2">
                <div className="arena-field">
                  <label htmlFor="cli-shuttle">Target shuttle</label>
                  <select id="cli-shuttle" value={shuttleId} onChange={(e) => setShuttleId(e.target.value)}>
                    {(shuttles.length > 0 ? shuttles : [{ shuttle_id: 'SHUTTLE-01', remaining_slots: 12, capacity: 12 } as ArenaShuttle]).map((s) => (
                      <option key={s.shuttle_id} value={s.shuttle_id}>
                        {s.shuttle_id} ({s.remaining_slots}/{s.capacity} open)
                      </option>
                    ))}
                  </select>
                </div>
                <div className="arena-field">
                  <label htmlFor="cli-tier">Service tier</label>
                  <select id="cli-tier" value={tier} onChange={(e) => setTier(e.target.value as ArenaTierId)}>
                    <option value="xray">X-Ray ($99 · Private)</option>
                    <option value="replay">Replay ($59 · Private)</option>
                    <option value="arena">Arena ($49 · Public)</option>
                  </select>
                </div>
              </div>

              <div className="arena-form__row2">
                <div className="arena-field">
                  <label htmlFor="cli-agent">Agent name</label>
                  <input id="cli-agent" value={agentName} onChange={(e) => setAgentName(e.target.value)} />
                </div>
                <div className="arena-field">
                  <label htmlFor="cli-ver">Version</label>
                  <input id="cli-ver" value={agentVersion} onChange={(e) => setAgentVersion(e.target.value)} />
                </div>
              </div>

              <div className="arena-field">
                <label htmlFor="cli-image">OCI image reference</label>
                <input id="cli-image" value={imageRef} onChange={(e) => setImageRef(e.target.value)} />
              </div>

              <div className="arena-field">
                <label htmlFor="cli-email">Delivery email</label>
                <input id="cli-email" type="email" value={email} onChange={(e) => setEmail(e.target.value)} />
              </div>

              {tier === 'replay' && (
                <div className="arena-field">
                  <label htmlFor="cli-baseline">Baseline run ID (Release A)</label>
                  <input id="cli-baseline" placeholder="res_..." value={baselineId} onChange={(e) => setBaselineId(e.target.value)} />
                </div>
              )}
            </div>

            <div className="arena-form">
              {[
                { key: 'dl', title: '1. Download single-file CLI (zero npm install)', cmd: dlCmd },
                { key: 'chk', title: '2. Local $0 calibration (mints preflight_digest)', cmd: checkCmd },
                { key: 'sub', title: '3. Lock calendar slot & open Stripe Checkout', cmd: submitCmd },
                { key: 'pull', title: '4. Poll settlement status & pull signed report', cmd: pullCmd },
              ].map((block) => (
                <div key={block.key}>
                  <div className="arena-code__bar">
                    <span>{block.title}</span>
                    <button
                      type="button"
                      className="arena-btn arena-btn--ghost arena-btn--sm"
                      onClick={() => void handleCopy(block.key, block.cmd)}
                    >
                      <Icon name={copiedKey === block.key ? 'check' : 'copy'} size={13} />
                      <span>{copiedKey === block.key ? 'Copied' : 'Copy'}</span>
                    </button>
                  </div>
                  <pre className="arena-code">{block.cmd}</pre>
                </div>
              ))}
            </div>
          </div>
        </div>
      </section>

      <section id="status" className="arena-section" aria-labelledby="status-console-title">
        <div className="arena-container">
          <div className="arena-section__head">
            <div>
              <h2 id="status-console-title" className="arena-h2">Private Ticket Status &amp; Report Pull</h2>
              <p className="arena-sub">
                Present your reservation ID and SHA-256 bearer token to inspect settlement clearance, download completed private X-Ray JSON reports, or opt in to the public Season 0 Leaderboard at $0.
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
              <button type="submit" className="arena-btn arena-btn--gold" disabled={lookupLoading}>
                <Icon name="terminal" size={16} />
                <span>{lookupLoading ? 'Checking D1 ledger…' : 'Query Private Ticket'}</span>
              </button>
            </form>

            <div className="booking-panel">
              {!lookupStatus ? (
                <p className="arena-sub" style={{ marginTop: 0 }}>
                  Your status token is never stored in plaintext — only its SHA-256 digest lives in Cloudflare D1. Enter your reservation ID and token to inspect live state or pull completed artifacts.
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
                      <dd className="arena-mono">{lookupStatus.agent_name} {lookupStatus.agent_version} · {lookupStatus.shuttle_id}</dd>
                    </div>
                    <div className="boss-trait">
                      <dt>Tier &amp; Visibility</dt>
                      <dd className="arena-mono">{lookupStatus.tier.toUpperCase()} (${lookupStatus.amount_usd}) · {lookupStatus.visibility}</dd>
                    </div>
                    <div className="boss-trait">
                      <dt>Settlement Cleared</dt>
                      <dd className="arena-mono">{lookupStatus.settlement_cleared ? 'YES (payout.paid)' : 'Awaiting Stripe payout'}</dd>
                    </div>
                    <div className="boss-trait">
                      <dt>Scheduled Launch</dt>
                      <dd className="arena-mono">{fmtUtcDate(lookupStatus.shuttle?.launch_at_iso)}</dd>
                    </div>
                  </dl>
                  <div style={{ display: 'flex', flexWrap: 'wrap', gap: 10 }}>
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

      <section className="arena-section arena-section--alt" aria-labelledby="api-ref-title">
        <div className="arena-container">
          <div className="arena-section__head">
            <div>
              <h2 id="api-ref-title" className="arena-h2">REST API Reference</h2>
              <p className="arena-sub">
                Every workflow in the browser and CLI runs directly against the live Cloudflare Worker edge API at <code className="arena-mono">https://meowacc.com/api/arena/v1/*</code>.
              </p>
            </div>
            <a href="/api/arena/v1/slots" target="_blank" rel="noopener" className="arena-btn arena-btn--ghost arena-btn--sm">
              <span>Inspect Live /slots JSON</span>
              <Icon name="arrow-up-right" size={14} />
            </a>
          </div>

          <div className="arena-table-wrap">
            <table className="arena-table">
              <thead>
                <tr>
                  <th>Method</th>
                  <th>Endpoint</th>
                  <th>Auth</th>
                  <th>Behavior</th>
                </tr>
              </thead>
              <tbody>
                {API_ENDPOINTS.map((ep) => (
                  <tr key={`${ep.method}-${ep.path}`}>
                    <td className="arena-mono" style={{ color: 'var(--arena-field)', fontWeight: 700 }}>{ep.method}</td>
                    <td className="arena-mono">{ep.path}</td>
                    <td style={{ color: 'var(--arena-cyan)', whiteSpace: 'nowrap' }}>{ep.auth}</td>
                    <td style={{ color: 'var(--arena-muted)' }}>{ep.desc}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      </section>

      <section className="arena-next-strip" aria-label="Continue exploring Agent Arena">
        <div className="arena-container">
          <div className="arena-next-grid">
            <Link href="/arena/shuttles" className="arena-next-link">
              <div>
                <strong>Book a Calendar Shuttle</strong>
                <span>Reserve in the browser once you have your preflight_digest.</span>
              </div>
              <Icon name="arrow-right" size={18} />
            </Link>
            <Link href="/arena/leaderboard" className="arena-next-link">
              <div>
                <strong>Season 0 Leaderboard</strong>
                <span>Inspect MA-001 MEOWACC vs bare-swe-loop &amp; all 8 Divisions.</span>
              </div>
              <Icon name="arrow-right" size={18} />
            </Link>
            <Link href="/arena/methodology" className="arena-next-link">
              <div>
                <strong>How It Works</strong>
                <span>Zero-overdraft settlement rules, 44 kernel proofs &amp; COI firewall.</span>
              </div>
              <Icon name="arrow-right" size={18} />
            </Link>
          </div>
        </div>
      </section>
    </ArenaWorldShell>
  );
}
