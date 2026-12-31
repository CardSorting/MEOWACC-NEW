// [LAYER: UI]
'use client';

import Link from 'next/link';
import { CHESS_ARENA_SCHEMA, CHESS_LEAGUE_TIERS } from '../../chess/schemas/arena';
import {
  CHESS_API_ENDPOINTS,
  CHESS_RULES_SCHEMA,
  FIDE_AND_ENGINE_GUARANTEES,
  GLICKO2_CONSTANTS,
  MATCHMAKING_WINDOW_STEPS,
} from '../../chess/schemas/rules';
import { ShieldCheckIcon } from './ChessEmblems';
import { ChessWorldShell } from './ChessWorldShell';

export function ChessCodexClient() {
  return (
    <ChessWorldShell active="codex">
      <section className="cw-hero cw-hero--library">
        <div className="cw-shell cw-banner-head">
          <div className="cw-heading-row" style={{ marginBottom: 0 }}>
            <div>
              <h1 className="cw-h1" style={{ fontSize: 'clamp(1.95rem, 3.4vw, 2.85rem)' }}>
                Astral Codex — Rules &amp; Schemas
              </h1>
              <p className="cw-lead" style={{ marginTop: 10 }}>
                Complete technical specification for the Mark Glickman Glicko-2 rating engine,
                automated matchmaking windows, server-authoritative FIDE adjudication, and public
                API contracts.
              </p>
            </div>
            <span className="cw-mono" style={{ fontSize: 12, color: '#e8c987' }}>
              {CHESS_ARENA_SCHEMA} · {CHESS_RULES_SCHEMA}
            </span>
          </div>
        </div>
      </section>

      <section className="cw-section" style={{ paddingTop: 28 }}>
        <div className="cw-shell">

          <h2 className="cw-h2" style={{ fontSize: '1.3rem', marginBottom: 14 }}>
            Glicko-2 Rating Parameters
          </h2>
          <div className="cw-table-wrap" style={{ marginBottom: 34 }}>
            <table className="cw-table">
              <thead>
                <tr>
                  <th>Symbol</th>
                  <th>Parameter</th>
                  <th>Server Value</th>
                  <th>Operational Role</th>
                </tr>
              </thead>
              <tbody>
                {GLICKO2_CONSTANTS.map((row) => (
                  <tr key={row.name}>
                    <td className="cw-mono" style={{ color: '#e8c987', fontWeight: 700 }}>{row.symbol}</td>
                    <td style={{ color: '#f6f2ff', fontWeight: 700 }}>{row.name}</td>
                    <td className="cw-mono" style={{ color: '#a78bfa' }}>{row.value}</td>
                    <td>{row.role}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <h2 className="cw-h2" style={{ fontSize: '1.3rem', marginBottom: 14 }}>
            Automated Expanding-Window Matchmaking
          </h2>
          <div className="cw-table-wrap" style={{ marginBottom: 34 }}>
            <table className="cw-table">
              <thead>
                <tr>
                  <th>Queue Wait</th>
                  <th>ELO Spread</th>
                  <th>Pairing Policy</th>
                </tr>
              </thead>
              <tbody>
                {MATCHMAKING_WINDOW_STEPS.map((step) => (
                  <tr key={step.waitRange}>
                    <td className="cw-mono" style={{ color: '#e8c987', fontWeight: 700 }}>{step.waitRange}</td>
                    <td className="cw-mono" style={{ color: '#34d399', fontWeight: 700 }}>{step.spread}</td>
                    <td>{step.behavior}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <h2 className="cw-h2" style={{ fontSize: '1.3rem', marginBottom: 14 }}>
            Server-Authoritative FIDE &amp; Concurrency Guarantees
          </h2>
          <div className="cw-dossier-grid" style={{ marginBottom: 34 }}>
            {FIDE_AND_ENGINE_GUARANTEES.map((item) => (
              <div key={item.code} className="cw-astral-panel" style={{ padding: 18 }}>
                <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 10, marginBottom: 8 }}>
                  <h3 className="cw-h3">{item.title}</h3>
                  <span className="cw-mono" style={{ display: 'inline-flex', alignItems: 'center', gap: 6, fontSize: 11.5, color: '#e8c987', fontWeight: 700, flexShrink: 0 }}>
                    <ShieldCheckIcon size={14} color="#34d399" />
                    {item.code}
                  </span>
                </div>
                <p style={{ margin: 0, fontSize: 13.5, lineHeight: 1.58, color: '#c5bedb' }}>
                  {item.specification}
                </p>
              </div>
            ))}
          </div>

          <h2 className="cw-h2" style={{ fontSize: '1.3rem', marginBottom: 14 }}>
            League Progression Thresholds
          </h2>
          <div className="cw-league-strip" style={{ marginBottom: 34 }}>
            {CHESS_LEAGUE_TIERS.map((tier) => (
              <div key={tier.id} className="cw-league-pill">
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                  <span style={{ fontWeight: 700, fontSize: 13.5, color: tier.color }}>{tier.label}</span>
                  <span className="cw-mono" style={{ fontSize: 11.5, color: '#c5bedb' }}>{tier.rangeLabel}</span>
                </div>
                <span style={{ fontSize: 12, color: '#8e86ab' }}>{tier.motto}</span>
              </div>
            ))}
          </div>

          <h2 className="cw-h2" style={{ fontSize: '1.3rem', marginBottom: 14 }}>
            Live API Contract ({CHESS_ARENA_SCHEMA})
          </h2>
          <div className="cw-table-wrap">
            <table className="cw-table">
              <thead>
                <tr>
                  <th>Method</th>
                  <th>Endpoint</th>
                  <th>Access</th>
                  <th>Behavior</th>
                </tr>
              </thead>
              <tbody>
                {CHESS_API_ENDPOINTS.map((ep) => (
                  <tr key={`${ep.method}-${ep.path}`}>
                    <td
                      className="cw-mono"
                      style={{
                        fontWeight: 700,
                        color: ep.method === 'GET' ? '#34d399' : '#fb923c',
                      }}
                    >
                      {ep.method}
                    </td>
                    <td className="cw-mono" style={{ color: '#f6f2ff' }}>{ep.path}</td>
                    <td style={{ fontSize: 12.5, color: '#e8c987' }}>{ep.auth}</td>
                    <td>{ep.summary}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <div style={{ marginTop: 28, display: 'flex', gap: 12, flexWrap: 'wrap' }}>
            <Link href="/chess/leaderboard" className="cw-btn-primary">
              Inspect Live Hall of Ranks →
            </Link>
            <Link href="/chess/characters" className="cw-btn-secondary">
              Meet the Order of Six
            </Link>
          </div>
        </div>
      </section>
    </ChessWorldShell>
  );
}
