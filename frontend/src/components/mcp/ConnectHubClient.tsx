// [LAYER: UI]
'use client';

import Link from 'next/link';
import { useEffect, useState } from 'react';
import { useAuthSession } from '@/auth/useAuthSession';
import { formatTokensPlain } from '@/account/insightsTypes';
import { AccountShell } from '@/components/account/AccountShell';
import { McpQuickConnect } from '@/components/mcp/McpQuickConnect';

interface LiveInsightsSummary {
  total_sessions: number;
  total_turns: number;
  total_tokens: number;
  open_errors: number;
  harnesses: string[];
}

export function ConnectHubClient() {
  const auth = useAuthSession();
  const [summary, setSummary] = useState<LiveInsightsSummary | null>(null);
  const [reloadTick, setReloadTick] = useState(0);
  const [copiedCmd, setCopiedCmd] = useState<string | null>(null);

  const copyCli = async (key: string, cmd: string) => {
    try {
      await navigator.clipboard.writeText(cmd);
      setCopiedCmd(key);
      setTimeout(() => setCopiedCmd((c) => (c === key ? null : c)), 1600);
    } catch {
      // Ignore clipboard errors
    }
  };

  const isAuthed = Boolean(auth.session.authenticated && auth.session.account);
  const activeWs =
    auth.session.workspaces.find((w) => w.org_id === auth.session.active_org_id) ??
    auth.session.workspaces[0] ??
    null;

  useEffect(() => {
    if (!isAuthed) {
      setSummary(null);
      return;
    }
    let active = true;
    fetch('/api/account/insights?days=30&scope=personal', {
      credentials: 'include',
      cache: 'no-store',
    })
      .then((res) => (res.ok ? res.json() : null))
      .then(
        (
          data: {
            kpis?: {
              total_sessions?: number;
              total_turns?: number;
              total_tokens?: number;
              open_error_codes_count?: number;
            };
            harness_breakdown?: Array<{ harness?: string }>;
          } | null,
        ) => {
          if (!active || !data) return;
          setSummary({
            total_sessions: data.kpis?.total_sessions ?? 0,
            total_turns: data.kpis?.total_turns ?? 0,
            total_tokens: data.kpis?.total_tokens ?? 0,
            open_errors: data.kpis?.open_error_codes_count ?? 0,
            harnesses: (data.harness_breakdown ?? [])
              .map((h) => (h.harness || '').trim().toLowerCase())
              .filter(Boolean),
          });
        },
      )
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [isAuthed, auth.session.active_org_id, reloadTick]);

  return (
    <>
      <AccountShell
        current="connect"
        mode={auth.mode}
        session={auth.session}
        openErrorsBadge={summary?.open_errors ?? 0}
      />

      <div className="acct-main conn-main">
        <header className="conn-hero">
          <div>
            <h1>Connect your AI coding tools.</h1>
            <p className="conn-hero__sub">
              Link Claude Code, Cursor, Codex CLI, VS Code, Windsurf, Antigravity, or any MCP
              harness to <code>https://meowacc.com/mcp</code> in 30 seconds — track your coding
              usage, query sessions, resolve error codes, and sync zero-PII turns automatically.
            </p>
          </div>
          <div className="conn-hero__actions">
            <Link href="/account/insights" className="acct-action-btn acct-action-btn--primary">
              Open My Usage &amp; Insights →
            </Link>
            <Link href="/account/tokens" className="acct-action-btn">
              Manage Scoped Tokens
            </Link>
          </div>
        </header>

        {/* Live Account MCP Readiness Strip */}
        <section className="conn-status-rail" aria-label="Account MCP connection summary">
          <div className="conn-stat">
            <span className="conn-stat__label">Workspace &amp; Access</span>
            <strong className="conn-stat__value">
              {isAuthed ? activeWs?.name ?? 'Personal Desk' : 'Sign in to sync'}
            </strong>
            <span className="conn-stat__sub">
              {isAuthed ? (
                'Open Access · 100 turns/batch · 600 req/min'
              ) : (
                <Link href="/auth?mode=login&return_to=%2Fconnect" className="conn-stat__link">
                  Sign in or start free →
                </Link>
              )}
            </span>
          </div>

          <div className="conn-stat">
            <span className="conn-stat__label">Connected Harnesses (30d)</span>
            <strong className="conn-stat__value">
              {summary ? summary.harnesses.length : isAuthed ? '0' : '—'}
            </strong>
            <span className="conn-stat__sub">
              {summary && summary.harnesses.length > 0
                ? summary.harnesses.slice(0, 3).join(', ')
                : 'Awaiting your first synced turn'}
            </span>
          </div>

          <div className="conn-stat">
            <span className="conn-stat__label">Personal Usage (30d)</span>
            <strong className="conn-stat__value">
              {summary ? `${summary.total_sessions} sessions` : isAuthed ? '0 sessions' : '—'}
            </strong>
            <span className="conn-stat__sub">
              {summary
                ? `${formatTokensPlain(summary.total_tokens)} · ${summary.total_turns} turns`
                : 'Track time, tokens & KV-cache savings'}
            </span>
          </div>

          <div className="conn-stat">
            <span className="conn-stat__label">MCP Capabilities</span>
            <strong className="conn-stat__value">16 tools · 9 resources</strong>
            <span className="conn-stat__sub">
              13 read-only auto-approved · OAuth 2.1 · Zero-PII
            </span>
          </div>
        </section>

        {/* Main 1-Click / 1-Command Quick-Connect Studio */}
        <McpQuickConnect
          variant="studio"
          connectedHarnesses={summary?.harnesses}
          returnToPath="/connect"
          onVerified={() => setReloadTick((n) => n + 1)}
        />

        {/* What Your Coding Agent Can Read & Do */}
        <section className="conn-cap-grid" aria-label="MCP capabilities overview">
          <article className="conn-cap-card">
            <span className="conn-cap-card__eyebrow">Personal Usage &amp; Savings</span>
            <h2>Ask your IDE how you code</h2>
            <p>
              Pull your active coding time, token volume, KV-cache reuse percentage, estimated
              dollars saved, and top models/harnesses directly inside chat.
            </p>
            <div className="conn-tool-chips">
              <span className="conn-tool-chip">get_my_usage_insights</span>
              <span className="conn-tool-chip">meowacc://account/insights</span>
            </div>
          </article>

          <article className="conn-cap-card">
            <span className="conn-cap-card__eyebrow">Agentic Error Triage</span>
            <h2>Diagnose &amp; resolve errors in-loop</h2>
            <p>
              Inspect crashed sessions and recurring error codes in plain English, fix the issue in
              your repo, and have your agent mark the error code resolved with a note.
            </p>
            <div className="conn-tool-chips">
              <span className="conn-tool-chip">get_my_recent_sessions</span>
              <span className="conn-tool-chip">get_my_error_codes</span>
              <span className="conn-tool-chip">update_my_error_status</span>
            </div>
          </article>

          <article className="conn-cap-card">
            <span className="conn-cap-card__eyebrow">Zero-PII Sync &amp; Benchmarks</span>
            <h2>Benchmark models &amp; providers live</h2>
            <p>
              Sync structural-only turn metrics (never prompts, code, or file paths) and query live
              model tokenomics, harness rankings, and CreditWatch provider ratings.
            </p>
            <div className="conn-tool-chips">
              <span className="conn-tool-chip">report_turn_telemetry</span>
              <span className="conn-tool-chip">get_model_rankings</span>
              <span className="conn-tool-chip">get_provider_credit_rating</span>
            </div>
          </article>
        </section>

        {/* Zero-Dependency CLI Doctor & Auto-Installer */}
        <section className="conn-cli-card" aria-label="Terminal setup and doctor CLI">
          <div className="conn-cli-card__head">
            <div>
              <h2>Terminal Bridge, Auto-Installer &amp; Doctor CLI</h2>
              <p>
                Prefer the command line or using a stdio-only client like Claude Desktop? Use the
                zero-dependency MEOW/ACC MCP bridge script included in the workspace.
              </p>
            </div>
            <Link href="/harnesses#mcp-sync" className="mqc-mini-btn" style={{ textDecoration: 'none' }}>
              Harness Rankings &amp; Classifier →
            </Link>
          </div>
          <div className="conn-cli-grid">
            {(
              [
                [
                  'login',
                  '1. Browser Device Login (or shares native Mac app auth)',
                  'node scripts/meowacc-mcp-bridge.mjs --login',
                ],
                [
                  'install',
                  '2. Atomic Backup-Guarded IDE Install (or --inspect)',
                  'node scripts/meowacc-mcp-bridge.mjs --install cursor',
                ],
                [
                  'doctor',
                  '3. End-to-End MCP 2025-06-18 & Usage Diagnostics',
                  'node scripts/meowacc-mcp-bridge.mjs --doctor',
                ],
              ] as const
            ).map(([key, label, cmd]) => (
              <button
                key={key}
                type="button"
                className="conn-cli-cmd"
                title="Click to copy command"
                onClick={() => void copyCli(key, cmd)}
              >
                <strong>{copiedCmd === key ? '✓ Copied command' : label}</strong>
                <code>{cmd}</code>
              </button>
            ))}
          </div>
        </section>
      </div>
    </>
  );
}
