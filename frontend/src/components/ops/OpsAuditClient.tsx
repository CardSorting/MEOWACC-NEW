// [LAYER: UI]
'use client';

import Link from 'next/link';
import { useState } from 'react';
import { Icon } from '@/components/Icon';
import { useOrgOps } from '@/ops/useOrgOps';
import { OpsAuthGate } from './OpsAuthGate';
import { OpsShell } from './OpsShell';

type AuditFilter = 'all' | 'seat' | 'key' | 'token';

export function OpsAuditClient() {
  const ops = useOrgOps();
  const { statement, auditEvents, isLive, busy, feedback, mintedKey, mintedInstallHash } = ops;
  const [filter, setFilter] = useState<AuditFilter>('all');
  const [copiedKey, setCopiedKey] = useState(false);

  const filtered = auditEvents.filter((ev) => {
    if (filter === 'all') return true;
    const act = ev.action.toLowerCase();
    if (filter === 'seat') return act.includes('seat');
    if (filter === 'key') return act.includes('key') || act.includes('org');
    if (filter === 'token') return act.includes('token');
    return true;
  });

  const copyKey = async () => {
    if (!mintedKey || typeof navigator === 'undefined') return;
    try {
      await navigator.clipboard.writeText(mintedKey);
      setCopiedKey(true);
      setTimeout(() => setCopiedKey(false), 2000);
    } catch {
      setCopiedKey(false);
    }
  };

  if (!ops.isLive) {
    return <OpsAuthGate section="audit" checking={!ops.authChecked} />;
  }

  return (
    <main id="main">
      <OpsShell
        current="audit"
        isLive={isLive}
        authMode={ops.authMode}
        authWorkspaces={ops.authWorkspaces}
        statement={statement}
        period={ops.period}
        onPeriodChange={ops.setPeriod}
        demoTier={ops.demoTier}
        onDemoTierChange={ops.setDemoTier}
        onSwitchWorkspace={ops.switchAuthWorkspace}
        busy={busy}
      />

      <div className="ops-subpage-head">
        <div>
          <h1>Governance audit log &amp; desk keys.</h1>
          <p>
            Every seat cap edit, idle reclamation, key rotation, and scoped token event is recorded
            chronologically for security and finance review.
          </p>
        </div>
        <div className="ops-hero__actions" style={{ marginTop: 0 }}>
          {isLive ? (
            <>
              <button
                type="button"
                className="btn btn--pink"
                disabled={busy}
                onClick={() => void ops.rotateLiveDeskKey()}
              >
                Rotate Org Desk Key
              </button>
              <button
                type="button"
                className="btn btn--ghost-plum"
                disabled={busy}
                onClick={() => void ops.recordSampleAttributedTurn()}
              >
                + Attribute Live Turn
              </button>
            </>
          ) : (
            <Link href="/auth?mode=signup" className="btn btn--pink">
              Provision Live Workspace
            </Link>
          )}
        </div>
      </div>

      <section className="seats-section" style={{ paddingTop: 12 }} aria-label="Governance log">
        <div className="section-inner">
          {mintedKey && (
            <div className="ink-plate" style={{ padding: 20, marginBottom: 20 }}>
              <div className="minted-box__head">
                <strong>One-Time Rotated Org Desk Key (save now)</strong>
                <button type="button" className="minted-copy" onClick={() => void copyKey()}>
                  <Icon name={copiedKey ? 'check' : 'copy'} size={13} />
                  <span>{copiedKey ? 'Copied' : 'Copy key'}</span>
                </button>
              </div>
              <code className="minted-key" style={{ display: 'block', marginTop: 8 }}>
                {mintedKey}
              </code>
              {mintedInstallHash && (
                <p className="minted-hint" style={{ marginTop: 8 }}>
                  Owner install hash: <code>{mintedInstallHash}</code>
                </p>
              )}
            </div>
          )}

          {feedback && (
            <p className={`ops-feedback ops-feedback--${feedback.tone}`} role="status" style={{ marginBottom: 16 }}>
              {feedback.message}
            </p>
          )}

          <div className="ops-filter-bar">
            <div className="ws-seg" role="tablist" aria-label="Filter audit actions">
              {(
                [
                  { id: 'all', label: `All Events (${auditEvents.length})` },
                  { id: 'seat', label: 'Seat Changes' },
                  { id: 'key', label: 'Workspace & Keys' },
                  { id: 'token', label: 'Scoped Tokens' },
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

            <Link href="/account/tokens" className="seat-action-btn" style={{ textDecoration: 'none' }}>
              Manage Scoped API Tokens →
            </Link>
          </div>

          <div className="ops-table-wrap">
            <table className="ops-table">
              <thead>
                <tr>
                  <th scope="col">Action</th>
                  <th scope="col">Actor</th>
                  <th scope="col">Detail</th>
                  <th scope="col" className="num">Timestamp (UTC)</th>
                </tr>
              </thead>
              <tbody>
                {filtered.length === 0 ? (
                  <tr>
                    <td colSpan={4} className="ops-empty-cell">
                      No governance events match this filter yet.
                    </td>
                  </tr>
                ) : (
                  filtered.map((ev) => (
                    <tr key={ev.id}>
                      <td>
                        <code className="cell-strong">{ev.action}</code>
                      </td>
                      <td>
                        <code>{ev.actor}</code>
                      </td>
                      <td>{ev.detail}</td>
                      <td className="num mono-cell">{ev.created_at.slice(0, 16).replace('T', ' ')}</td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>
        </div>
      </section>
    </main>
  );
}
