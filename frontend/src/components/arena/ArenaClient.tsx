// [LAYER: UI]
'use client';

import { useCallback, useEffect, useState } from 'react';
import { useSearchParams } from 'next/navigation';
import { StudioHeader } from '../studio/StudioHeader';
import { StudioFooter } from '../studio/StudioFooter';
import { Icon } from '../Icon';
import { ArenaReservationPanel } from './ArenaReservationPanel';
import type { ArenaDivision, ArenaOverviewPayload, ArenaPublicChallenger, ArenaShuttle, ArenaTierInfo } from './arenaTypes';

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

export function ArenaClient() {
  const searchParams = useSearchParams();
  const bookedId = searchParams.get('booked');
  const bookedShuttle = searchParams.get('shuttle');
  const cancelledId = searchParams.get('cancelled');

  const [shuttles, setShuttles] = useState<ArenaShuttle[]>([]);
  const [tiers, setTiers] = useState<ArenaTierInfo[]>([]);
  const [divisions, setDivisions] = useState<ArenaDivision[]>(DEFAULT_DIVISIONS);
  const [publicChallengers, setPublicChallengers] = useState<ArenaPublicChallenger[]>([]);
  const [loading, setLoading] = useState(true);

  const loadOverview = useCallback(async () => {
    setLoading(true);
    try {
      const resp = await fetch('/api/arena/v1/overview', { headers: { accept: 'application/json' } });
      if (!resp.ok) return;
      const data = (await resp.json()) as ArenaOverviewPayload;
      if (Array.isArray(data.shuttles)) setShuttles(data.shuttles);
      if (Array.isArray(data.tiers)) setTiers(data.tiers);
      if (Array.isArray(data.divisions) && data.divisions.length > 0) setDivisions(data.divisions);
      if (Array.isArray(data.public_challengers)) setPublicChallengers(data.public_challengers);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadOverview();
  }, [loadOverview]);

  const totalOpenSeats = shuttles.reduce((sum, s) => sum + (s.bookable ? s.remaining_slots : 0), 0);

  return (
    <>
      <StudioHeader tone="blush" current="arena" />
      <main id="main" className="arena-world">
        <section className="arena-hero" aria-labelledby="arena-hero-title">
          <div className="arena-container">
            {bookedId && (
              <div className="arena-banner arena-banner--ok" role="status">
                <span>
                  Payment received for <strong className="arena-mono">{bookedId}</strong>
                  {bookedShuttle ? ` on ${bookedShuttle}` : ''}. Your slot is now{' '}
                  <strong className="arena-mono">BOOKED_PENDING_SETTLEMENT</strong> and advances automatically to{' '}
                  <strong className="arena-mono">CLEARED_FOR_LAUNCH</strong> once Stripe settles bank funds.
                </span>
                <a href="#status" className="arena-btn arena-btn--ghost arena-btn--sm">Track status</a>
              </div>
            )}
            {cancelledId && (
              <div className="arena-banner arena-banner--warn" role="status">
                <span>
                  Checkout cancelled for <strong className="arena-mono">{cancelledId}</strong>. Your temporary hold releases automatically back to the calendar.
                </span>
              </div>
            )}

            <div className="arena-hero__grid">
              <div>
                <h1 id="arena-hero-title" className="arena-hero__title">
                  GO, MEOWACC!{' '}
                  <span className="arena-hero__accent">PIERCE THE HEAV3NS.</span>
                </h1>
                <p className="arena-hero__lede">
                  HEAV3NS AGENT ARENA (<span className="arena-mono">MA-003</span>) is an independent AI agent performance testing laboratory presented as a competitive arcade. Fixed Blackwell GPUs. Air-gapped OS sandboxes. Calendar-only shuttles that run strictly after Stripe payouts settle — zero subscriptions, zero overdraft risk.
                </p>
                <div className="arena-hero__actions">
                  <a href="#shuttles" className="arena-btn arena-btn--gold">
                    <span>Reserve a Shuttle Slot</span>
                    <Icon name="arrow-right" size={16} />
                  </a>
                  <a href="/arena/meow-arena.mjs" download className="arena-btn arena-btn--ghost">
                    <Icon name="terminal" size={16} />
                    <span>Download Self-Serve CLI</span>
                  </a>
                </div>

                <div className="arena-hero__facts">
                  <div>
                    <span className="arena-fact__label">Open calendar seats</span>
                    <span className="arena-fact__val">{loading ? 'Syncing…' : `${totalOpenSeats} across ${shuttles.length} shuttles`}</span>
                  </div>
                  <div>
                    <span className="arena-fact__label">Hard GPU spend cap</span>
                    <span className="arena-fact__val">$150 / 12-slot shuttle</span>
                  </div>
                  <div>
                    <span className="arena-fact__label">Verified Season 0 suite</span>
                    <span className="arena-fact__val">60 trials · 44/44 proofs</span>
                  </div>
                </div>
              </div>

              <aside className="boss-plate" aria-labelledby="boss-name">
                <div className="boss-plate__head">
                  <div>
                    <h2 id="boss-name" className="boss-plate__name">MA-001 · MEOWACC</h2>
                    <p className="boss-plate__sub">Founding Resident Boss · heav3ns-micro v1.1.54 (Frozen Season 0)</p>
                  </div>
                  <span className="boss-plate__pill">4/4 PARETO</span>
                </div>

                <div className="boss-plate__stats">
                  <div className="boss-stat">
                    <span className="boss-stat__k">Hidden Accuracy</span>
                    <span className="boss-stat__v">93.3%</span>
                  </div>
                  <div className="boss-stat">
                    <span className="boss-stat__k">pass^3 Reliability</span>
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
                    <dt>Known weakness</dt>
                    <dd>Post-announcement regressions; 3/60 prefix drift &amp; 4 failover 403s caught live</dd>
                  </div>
                  <div className="boss-trait">
                    <dt>Current disposition</dt>
                    <dd>Attempting retirement</dd>
                  </div>
                </dl>

                <p className="boss-plate__digest">
                  Live Modal run ap-Iga4GiamcuspuVQEUUJY6H · DeepSeek-V4.1-Flash-1214 · SHA a25b9b03024c6623
                </p>
              </aside>
            </div>
          </div>
        </section>

        <ArenaReservationPanel
          shuttles={shuttles}
          tiers={tiers}
          loading={loading}
          onRefreshSlots={loadOverview}
        />

        <section className="arena-section" aria-labelledby="pipeline-title">
          <div className="arena-container">
            <div className="arena-section__head">
              <div>
                <h2 id="pipeline-title" className="arena-h2">Zero-Overdraft Cash-Cleared Execution Pipeline</h2>
                <p className="arena-sub">
                  Prepaid Blackwell compute never wakes on unsettled credit card holds. Every ticket moves cleanly through four verifiable D1 states without manual founder intervention.
                </p>
              </div>
            </div>
            <div className="pipeline-steps">
              <article className="pipeline-step">
                <span className="pipeline-step__state">STATE 1 · RESERVED</span>
                <h3>Atomic Slot Hold</h3>
                <p>
                  CLI or browser locks 1 seat in Cloudflare D1 (<code className="arena-mono">reserved + booked &lt; capacity</code>). Unpaid holds expire in 30 minutes and auto-release back to the calendar.
                </p>
              </article>
              <article className="pipeline-step">
                <span className="pipeline-step__state">STATE 2 · PENDING_SETTLEMENT</span>
                <h3>Paid &amp; Awaiting Bank Clear</h3>
                <p>
                  Stripe Checkout confirms payment, locking your seat on the shuttle calendar without launching GPUs prematurely. Inaugural Shuttle #01 clears the 14-day first payout; weekly shuttles settle T+2.
                </p>
              </article>
              <article className="pipeline-step">
                <span className="pipeline-step__state">STATE 3 · CLEARED_FOR_LAUNCH</span>
                <h3>Cash Verified · GPU Launch</h3>
                <p>
                  Stripe <code className="arena-mono">payout.paid</code> reconciles settled bank funds (<code className="arena-mono">&gt;= 2x</code> compute cap). Cron wakes Modal once for all 12 slots under a hard $150 Spend Limit; any unsettled ticket auto-rolls cleanly to the next shuttle.
                </p>
              </article>
              <article className="pipeline-step">
                <span className="pipeline-step__state">STATE 4 · REPORT_READY</span>
                <h3>Private Pull or Public Publish</h3>
                <p>
                  Signed X-Ray or Replay JSON uploads to R2 behind your SHA-256 status token. Download via <code className="arena-mono">meow-arena pull</code> — or opt in to the public Arena Leaderboard at $0.
                </p>
              </article>
            </div>
          </div>
        </section>

        <section className="arena-section" aria-labelledby="season0-title">
          <div className="arena-container">
            <div className="arena-section__head">
              <div>
                <h2 id="season0-title" className="arena-h2">Season 0 Verified Benchmark Record</h2>
                <p className="arena-sub">
                  Empirical head-to-head provenance from Modal run <span className="arena-mono">ap-Iga4GiamcuspuVQEUUJY6H</span> (120 live OS-sandboxed trials, 0 infra errors, paired 80%-power MDE 8.09 pp).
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
                      <div style={{ fontSize: '12.5px', color: 'var(--arena-muted)' }}>heav3ns-micro v1.1.54 · Rust</div>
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
                      <div style={{ fontSize: '12.5px', color: 'var(--arena-muted)' }}>v4.1.0 · 6-Tool Parallel Node.js</div>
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
                        <div style={{ fontSize: '12.5px', color: 'var(--arena-muted)' }}>{c.agent_version} · {c.shuttle_id}</div>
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

        <section className="arena-section" aria-labelledby="divisions-title">
          <div className="arena-container">
            <div className="arena-section__head">
              <div>
                <h2 id="divisions-title" className="arena-h2">Eight Anti-Gaming Championship Divisions</h2>
                <p className="arena-sub">
                  Every speed, economy, and memory division enforces a mandatory correctness floor (&ge; 80% hidden accuracy and 0 anti-cheat flags) so empty stubs can never game the scoreboard.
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

        <section className="arena-section" style={{ borderBottom: 0 }} aria-labelledby="firewall-title">
          <div className="arena-container">
            <h2 id="firewall-title" className="arena-h2" style={{ marginBottom: '20px' }}>
              Strict Honesty Fence &amp; Conflict-of-Interest Firewall
            </h2>
            <div className="honesty-fence">
              <div>
                <h3>Statistical Honesty Standard</h3>
                <ul>
                  <li>Stage 1 rankings cover 60 containerized trials (20 hidden tasks &times; 3 attempts) on fixed hardware — never equated to 195-task public leaderboards.</li>
                  <li>Pairs whose 95% bootstrap confidence interval spans zero or McNemar p &ge; 0.05 are reported explicitly as statistical ties (=Rank).</li>
                  <li>Paying an entry fee buys isolated compute and forensics — never preferential ranking, extra retries, or hidden prompt hints.</li>
                </ul>
              </div>
              <div>
                <h3>Resident Boss COI Disclosure</h3>
                <ul>
                  <li>HEAV3NS builds both founding resident challenger MA-001 MEOWACC and AGENT ARENA. MEOWACC runs the exact same air-gapped OCI sandbox with all caught bugs disclosed publicly.</li>
                  <li>Frozen Season boss records are never patched mid-season to reclaim #1 when an independent challenger legitimately surpasses them.</li>
                  <li>Private X-Ray and Replay evaluations remain strictly confidential by default; finished Season suites retire openly for community audit.</li>
                </ul>
              </div>
            </div>
          </div>
        </section>
      </main>
      <StudioFooter />
    </>
  );
}
