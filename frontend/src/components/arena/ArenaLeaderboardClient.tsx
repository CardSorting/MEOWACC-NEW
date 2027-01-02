// [LAYER: UI]
'use client';

import { useEffect, useState } from 'react';
import Link from 'next/link';
import { Icon } from '../Icon';
import { ArenaWorldShell } from './ArenaWorldShell';
import { ArenaDemoShowcase } from './ArenaDemoShowcase';
import type { ArenaDivision, ArenaOverviewPayload, ArenaPublicChallenger } from './arenaTypes';

const DEFAULT_DIVISIONS: ArenaDivision[] = [
  { id: 'precision', name: 'Precision', championship: 'The Perfect Execution', metric: 'Hidden pass rate % & lowest EvalPlus illusion gap', gate: '100% coverage · 0 integrity flags · Tier-3 CI exclusion for sole crown' },
  { id: 'velocity', name: 'Velocity', championship: 'Beyond the Horizon', metric: 'Passing-trial p50 solve latency & pure plumbing overhead', gate: '>= 80% accuracy · C=1 uncontended parity' },
  { id: 'economy', name: 'Economy', championship: 'The Golden Circuit', metric: 'Verified cost per solved task ($/solve) & uncached tokens/solve', gate: '>= 80% accuracy · penalizes failed retries automatically' },
  { id: 'memory', name: 'Memory', championship: 'Infinite Recall', metric: 'Intra-trial KV reuse (Calls 2..N) x SHA-256 prefix stability', gate: '>= 80% accuracy · >= 2.0 mean calls/trial' },
  { id: 'endurance', name: 'Endurance', championship: 'The Last Process', metric: 'Multi-file long-horizon completion with 0 aborts/timeouts', gate: '>= 80% accuracy · 0 crashes or runaway kills' },
  { id: 'recovery', name: 'Recovery', championship: 'Second Wind', metric: 'Post-error pass recovery rate after tool errors or cutoffs', gate: '>= 80% accuracy · proxy tool-error instrumentation' },
  { id: 'consistency', name: 'Consistency', championship: 'Absolute Resolve', metric: 'pass^3 unanimous reliability & lowest rerun_flip variance', gate: '>= 80% accuracy · 3 counterbalanced attempts/task' },
  { id: 'grand', name: 'Grand Championship', championship: 'Pierce the HEAV3NS', metric: '70/30 Composite Index + Pareto optimality across w=50..85%', gate: 'pass^3 >= 70% · Tier-3 superiority required to dethrone MA-001' },
];

const SUITE_BREAKDOWN = [
  { suite: 'terminal-ops-v2', pass: '12/12 (100.0%)', pass3: '4/4 (100%)', latency: '9.2s', cost: '$0.00300', calls: '4.92', kv: '96.8%', note: 'Clean sweep' },
  { suite: 'resilience-and-concurrency-v2', pass: '12/12 (100.0%)', pass3: '4/4 (100%)', latency: '18.2s', cost: '$0.00632', calls: '5.83', kv: '96.2%', note: 'Clean sweep' },
  { suite: 'scale-and-adversarial-v4', pass: '12/12 (100.0%)', pass3: '4/4 (100%)', latency: '12.7s', cost: '$0.00421', calls: '4.75', kv: '95.4%', note: '100K-scale verified' },
  { suite: 'deepswe-multifile-v2', pass: '11/12 (91.7%)', pass3: '3/4 (75%)', latency: '19.8s', cost: '$0.00761', calls: '6.17', kv: '89.1%', note: '3/60 prefix drift caught' },
  { suite: 'systems-algorithms-v3', pass: '9/12 (75.0%)', pass3: '3/4 (75%)', latency: '19.5s', cost: '$0.00624', calls: '4.83', kv: '91.8%', note: '8192-tok cutoff on diff-patch' },
];

export function ArenaLeaderboardClient() {
  const [divisions, setDivisions] = useState<ArenaDivision[]>(DEFAULT_DIVISIONS);
  const [publicChallengers, setPublicChallengers] = useState<ArenaPublicChallenger[]>([]);

  useEffect(() => {
    let active = true;
    fetch('/api/arena/v1/overview', { headers: { accept: 'application/json' } })
      .then((r) => (r.ok ? r.json() : null))
      .then((data: ArenaOverviewPayload | null) => {
        if (!active || !data) return;
        if (Array.isArray(data.divisions) && data.divisions.length > 0) setDivisions(data.divisions);
        if (Array.isArray(data.public_challengers)) setPublicChallengers(data.public_challengers);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, []);

  return (
    <ArenaWorldShell active="leaderboard">
      <section className="arena-page-head" aria-labelledby="lb-page-title">
        <div className="arena-container">
          <div className="arena-page-head__row">
            <div>
              <h1 id="lb-page-title" className="arena-display arena-display--sub">
                Season 0 Verified Leaderboard
              </h1>
              <p className="arena-lede">
                Every score below comes from air-gapped Linux containers running identical hidden tasks on 2x 600W RTX PRO 6000 Blackwell GPUs with DeepSeek-V4.1-Flash-1214. Statistical ties are labeled honestly as =Rank.
              </p>
            </div>
            <div style={{ display: 'flex', gap: 10, flexWrap: 'wrap' }}>
              <Link href="/arena/shuttles?tier=arena" className="arena-btn arena-btn--gold">
                <span>Challenge Kuroha — $49</span>
                <Icon name="arrow-right" size={16} />
              </Link>
              <Link href="/arena/shuttles?tier=xray" className="arena-btn arena-btn--ghost">
                <span>Test Privately First — $99</span>
              </Link>
            </div>
          </div>
        </div>
      </section>

      <section className="arena-section arena-section--alt" aria-labelledby="boss-dossier-title">
        <div className="arena-container">
          <div className="arena-two-col">
            <aside className="arena-stage-card" aria-labelledby="boss-dossier-title">
              <div className="arena-stage-card__media">
                <img
                  src="/arena/kuroha-boss.webp"
                  alt="Kuroha, Founding Resident Boss MA-001 MEOWACC on the Championship Solar Gold Arena stage"
                  width={1344}
                  height={756}
                />
                <div className="arena-stage-card__caption">
                  <span className="arena-stage-card__char">MA-001 · MEOWACC (Kuroha)</span>
                  <span className="boss-plate__pill">4/4 PARETO</span>
                </div>
              </div>
              <div className="arena-stage-card__body">
                <h2 id="boss-dossier-title" className="boss-plate__name" style={{ fontSize: 20 }}>
                  Founding Resident Boss · heav3ns-micro v1.1.54
                </h2>
                <div className="boss-plate__stats">
                  <div className="boss-stat">
                    <span className="boss-stat__k">Hidden Accuracy</span>
                    <span className="boss-stat__v">93.3%</span>
                  </div>
                  <div className="boss-stat">
                    <span className="boss-stat__k">pass^3</span>
                    <span className="boss-stat__v">90.0%</span>
                  </div>
                  <div className="boss-stat">
                    <span className="boss-stat__k">Cost / Solve</span>
                    <span className="boss-stat__v">$0.00587</span>
                  </div>
                  <div className="boss-stat">
                    <span className="boss-stat__k">p50 Latency</span>
                    <span className="boss-stat__v">12.42s</span>
                  </div>
                  <div className="boss-stat">
                    <span className="boss-stat__k">Plumbing Tax</span>
                    <span className="boss-stat__v">0.215s</span>
                  </div>
                  <div className="boss-stat">
                    <span className="boss-stat__k">Illusion Gap</span>
                    <span className="boss-stat__v">1.7 pp</span>
                  </div>
                </div>

                <dl className="boss-plate__traits">
                  <div className="boss-trait">
                    <dt>Signature ability</dt>
                    <dd>PIERCE THE HEAV3NS</dd>
                  </div>
                  <div className="boss-trait">
                    <dt>Passive ability</dt>
                    <dd>Prefix Reuse (95.01% GPU KV)</dd>
                  </div>
                  <div className="boss-trait">
                    <dt>Disclosed weaknesses</dt>
                    <dd>3/60 mid-trial prefix drift · 4 caught --local-only 403 failovers</dd>
                  </div>
                  <div className="boss-trait">
                    <dt>Current disposition</dt>
                    <dd>Attempting retirement</dd>
                  </div>
                </dl>
                <p className="boss-plate__digest">
                  Modal run ap-Iga4GiamcuspuVQEUUJY6H · Binary SHA a25b9b03024c6623 · Suite SHA 376e464e3964eda7
                </p>
              </div>
            </aside>

            <article className="arena-reading-card">
              <h3>Inaugural Event: Pierce the Throne</h3>
              <p>
                MA-001 MEOWACC is permanently frozen for Season 0. We never silently hotfix our own agent mid-season to defend rank #1.
              </p>
              <p style={{ marginTop: 12 }}>
                The first independent challenger to achieve Tier-3 statistically superior Grand Championship performance over the frozen baseline under identical Blackwell conditions receives:
              </p>
              <ul style={{ marginTop: 14 }}>
                <li>Full refund of their evaluation shuttle fee.</li>
                <li>Signed SVG Championship Certificate and permanent Season 0 archive crown.</li>
                <li>Featured placement on the Agent Arena overview page.</li>
                <li>Optional published engineering interview breaking down how your architecture won.</li>
              </ul>
              <div className="arena-actions" style={{ marginTop: 22 }}>
                <Link href="/arena/shuttles?tier=arena" className="arena-btn arena-btn--gold arena-btn--sm">
                  <span>Enter for $49</span>
                  <Icon name="arrow-right" size={14} />
                </Link>
                <Link href="/arena/methodology" className="arena-btn arena-btn--ghost arena-btn--sm">
                  <span>Review Dethronement Rules</span>
                </Link>
              </div>
            </article>
          </div>
        </div>
      </section>

      <section className="arena-section" aria-labelledby="standings-title">
        <div className="arena-container">
          <div className="arena-section__head">
            <div>
              <h2 id="standings-title" className="arena-h2">Head-to-Head Season 0 Standings</h2>
              <p className="arena-sub">
                120 verified baseline trials (0 infrastructure failures, 44/44 preflight kernel proofs, paired 80%-power MDE 8.09 pp) plus opt-in public challengers from Cloudflare D1.
              </p>
            </div>
          </div>

          <div className="arena-table-wrap">
            <table className="arena-table">
              <thead>
                <tr>
                  <th>Challenger</th>
                  <th className="num">Hidden Acc</th>
                  <th className="num">pass^3</th>
                  <th className="num">Illusion Gap</th>
                  <th className="num">Cost / Solve</th>
                  <th className="num">p50 Latency</th>
                  <th className="num">Plumbing Tax</th>
                  <th className="num">70/30 Index</th>
                  <th>Statistical Verdict</th>
                </tr>
              </thead>
              <tbody>
                <tr>
                  <td>
                    <strong>MA-001 MEOWACC</strong>
                    <div style={{ fontSize: 12.5, color: 'var(--arena-muted)' }}>heav3ns-micro v1.1.54 · Rust</div>
                  </td>
                  <td className="num">93.3% (56/60)</td>
                  <td className="num">90.0%</td>
                  <td className="num">1.7 pp</td>
                  <td className="num arena-sig">$0.00587</td>
                  <td className="num arena-sig">12.42s</td>
                  <td className="num">0.215s (1.35%)</td>
                  <td className="num arena-sig">100.0 (#1)</td>
                  <td>Accuracy tie (=1, p=0.638); sig. cost (p=0.032) &amp; speed (p=0.010)</td>
                </tr>
                <tr>
                  <td>
                    <strong>bare-swe-loop</strong>
                    <div style={{ fontSize: 12.5, color: 'var(--arena-muted)' }}>v4.1.0 · 6-Tool Parallel Node.js</div>
                  </td>
                  <td className="num">91.7% (55/60)</td>
                  <td className="num">85.0%</td>
                  <td className="num">3.3 pp</td>
                  <td className="num">$0.00749</td>
                  <td className="num">16.66s</td>
                  <td className="num">1.463s (7.14%)</td>
                  <td className="num">92.7 (#2)</td>
                  <td className="arena-tie">100% prefix stability; 10.88% tool error rate (90.6% recovery)</td>
                </tr>
                {publicChallengers.map((c) => (
                  <tr key={c.reservation_id}>
                    <td>
                      <strong>{c.agent_name}</strong>
                      <div style={{ fontSize: 12.5, color: 'var(--arena-muted)' }}>{c.agent_version} · {c.shuttle_id}</div>
                    </td>
                    <td className="num">{String(c.summary?.macro_accuracy_pct ?? '—')}%</td>
                    <td className="num">{String(c.summary?.pass_pow_3_pct ?? '—')}%</td>
                    <td className="num">{String(c.summary?.visible_only_illusion_pp ?? '—')} pp</td>
                    <td className="num">${String(c.summary?.cost_per_solve_usd ?? '—')}</td>
                    <td className="num">{String(c.summary?.latency_p50_s ?? '—')}s</td>
                    <td className="num">{String(c.summary?.harness_overhead_s ?? '—')}s</td>
                    <td className="num">{String(c.summary?.composite_70_30 ?? '—')}</td>
                    <td>Verified public opt-in challenger</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      </section>

      <section className="arena-section arena-section--alt" aria-labelledby="suites-title">
        <div className="arena-container">
          <div className="arena-section__head">
            <div>
              <h2 id="suites-title" className="arena-h2">Five-Suite Domain Breakdown (MA-001 Baseline)</h2>
              <p className="arena-sub">
                Each 60-trial shuttle evaluates 5 distinct engineering domains (4 hidden tasks x 3 counterbalanced attempts = 12 trials per suite).
              </p>
            </div>
          </div>

          <div className="arena-table-wrap">
            <table className="arena-table">
              <thead>
                <tr>
                  <th>Suite (12 Trials)</th>
                  <th className="num">Pass Rate</th>
                  <th className="num">pass^3</th>
                  <th className="num">Mean Latency</th>
                  <th className="num">Mean Cost</th>
                  <th className="num">Mean Calls</th>
                  <th className="num">Intra-Trial KV</th>
                  <th>Lab Finding</th>
                </tr>
              </thead>
              <tbody>
                {SUITE_BREAKDOWN.map((row) => (
                  <tr key={row.suite}>
                    <td className="arena-mono"><strong>{row.suite}</strong></td>
                    <td className="num">{row.pass}</td>
                    <td className="num">{row.pass3}</td>
                    <td className="num">{row.latency}</td>
                    <td className="num">{row.cost}</td>
                    <td className="num">{row.calls}</td>
                    <td className="num">{row.kv}</td>
                    <td style={{ color: 'var(--arena-muted)' }}>{row.note}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      </section>

      <section className="arena-section" aria-labelledby="divisions-title">
        <div className="arena-container">
          <div className="arena-section__head">
            <div>
              <h2 id="divisions-title" className="arena-h2">Eight Anti-Gaming Championship Divisions</h2>
              <p className="arena-sub">
                Instead of collapsing engineering quality into one opaque number, every speed, economy, and memory division enforces a mandatory correctness floor (&ge; 80% hidden accuracy and 0 anti-cheat flags).
              </p>
            </div>
          </div>

          <div className="arena-table-wrap">
            <table className="arena-table">
              <thead>
                <tr>
                  <th>Division</th>
                  <th>Championship</th>
                  <th>Primary Measurement</th>
                  <th>Qualification &amp; Anti-Gaming Gate</th>
                </tr>
              </thead>
              <tbody>
                {divisions.map((d) => (
                  <tr key={d.id}>
                    <td><strong>{d.name}</strong></td>
                    <td style={{ color: 'var(--arena-field)', fontWeight: 700 }}>{d.championship}</td>
                    <td>{d.metric}</td>
                    <td style={{ color: 'var(--arena-muted)' }}>{d.gate}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      </section>

      <ArenaDemoShowcase variant="leaderboard" />

      <section className="arena-next-strip" aria-label="Next Arena steps">
        <div className="arena-container">
          <div className="arena-next-grid">
            <Link href="/arena/shuttles" className="arena-next-link">
              <div>
                <strong>Book a Calendar Shuttle</strong>
                <span>Lock one of 12 Blackwell seats for X-Ray, Replay, or Arena.</span>
              </div>
              <Icon name="arrow-right" size={18} />
            </Link>
            <Link href="/arena/cli" className="arena-next-link">
              <div>
                <strong>Self-Serve CLI &amp; Status</strong>
                <span>Run local $0 calibration or publish your completed private run.</span>
              </div>
              <Icon name="arrow-right" size={18} />
            </Link>
            <Link href="/arena/methodology" className="arena-next-link">
              <div>
                <strong>Statistical Honesty &amp; COI</strong>
                <span>Inspect MDE power, McNemar tie rules &amp; Resident Boss firewall.</span>
              </div>
              <Icon name="arrow-right" size={18} />
            </Link>
          </div>
        </div>
      </section>
    </ArenaWorldShell>
  );
}
