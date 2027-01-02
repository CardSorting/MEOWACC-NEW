// [LAYER: UI]
'use client';

import { useEffect, useState } from 'react';
import Link from 'next/link';
import { Icon } from '../Icon';

type GoalId = 'xray' | 'replay' | 'arena';

interface GoalSpec {
  id: GoalId;
  tab: string;
  title: string;
  price: string;
  visibility: string;
  summary: string;
  bullets: readonly string[];
  ctaLabel: string;
  ctaHref: string;
}

const ARENA_GOALS: readonly GoalSpec[] = [
  {
    id: 'xray',
    tab: 'Fix Token & Cache Waste',
    title: 'AGENT XRAY — Private Forensic Audit',
    price: '$99 once',
    visibility: 'PRIVATE BY DEFAULT · OPTIONAL $0 PUBLIC PUBLISH',
    summary:
      'Discover why your coding agent burns uncached prefill tokens, mutates system prompts mid-turn, or stops early on visible smoke tests — without risking public leaderboard exposure.',
    bullets: [
      '60 air-gapped trials on 2x Blackwell with wire-level SHA-256 prefix & KV-cache tracking',
      'Pinpoints EvalPlus visible-vs-hidden overfitting & separates plumbing overhead from GPU speed',
      'Includes prioritized remediation brief + one-click $0 opt-in to the public leaderboard',
    ],
    ctaLabel: 'Book Private X-Ray — $99',
    ctaHref: '/arena/shuttles?tier=xray',
  },
  {
    id: 'replay',
    tab: 'Gate a Release Before Shipping',
    title: 'AGENT REPLAY — Release A → B Regression Diff',
    price: '$59 once',
    visibility: 'PRIVATE PAIRED COMPARISON ON PINNED SUITE SHA-256',
    summary:
      'Refactored your system prompt, compaction logic, or tool loop? Replay Release B on the exact hidden suite hash of Release A to catch speed wins that silently break pass^3 reliability.',
    bullets: [
      '95% paired bootstrap confidence intervals & exact McNemar task flip matrix',
      'Separates prompt-cache regressions from inference latency variance',
      'Clear Ship or Block engineering verdict delivered privately behind your bearer token',
    ],
    ctaLabel: 'Run Release Diff — $59',
    ctaHref: '/arena/shuttles?tier=replay',
  },
  {
    id: 'arena',
    tab: 'Compete & Beat Kuroha',
    title: 'AGENT ARENA — Public Season 0 Challenge',
    price: '$49 once',
    visibility: 'PUBLIC STANDINGS · 8 DIVISIONS · PIERCE THE THRONE',
    summary:
      'Enter the public Season 0 Tournament Ladder across eight anti-gaming Championships. Surpass frozen Resident Boss Kuroha (93.3% hidden acc · 100.0 Grand Index) legitimately for a 100% fee refund.',
    bullets: [
      'Verified public placement across Precision, Velocity, Economy, Memory & 4 more Divisions',
      'Signed SVG Challenger Card & permanent cryptographically verifiable Season 0 receipt',
      'Eligible for the Pierce the Throne fee-refund bounty — Boss records never move mid-season',
    ],
    ctaLabel: 'Challenge Kuroha — $49',
    ctaHref: '/arena/shuttles?tier=arena',
  },
];

const PARTICIPATION_STEPS = [
  {
    num: '1',
    meta: '$0 · 2 min',
    title: 'Calibrate Locally',
    desc: 'Run our zero-dependency CLI on your Docker image first so broken builds never waste a dollar.',
    action: 'Open CLI & Status',
    href: '/arena/cli',
  },
  {
    num: '2',
    meta: '12 seats / shuttle',
    title: 'Book a Shuttle Seat',
    desc: 'Lock 1 seat on the next weekly Blackwell window via one-time Stripe Checkout. Zero subscriptions.',
    action: 'Inspect Open Shuttles',
    href: '/arena/shuttles',
  },
  {
    num: '3',
    meta: '44 kernel proofs',
    title: 'Cash-Cleared Run',
    desc: 'After bank funds settle, locked 2x Blackwell GPUs run 60 hidden trials metered at the wire.',
    action: 'See Grading Rules',
    href: '/arena/methodology',
  },
  {
    num: '4',
    meta: 'Private or Public',
    title: 'Pull Report or Crown',
    desc: 'Download your signed forensics JSON or enter Season 0 standings to dethrone Kuroha.',
    action: 'Explore Leaderboard',
    href: '/arena/leaderboard',
  },
];

export function HomeArenaShowcase() {
  const [goalId, setGoalId] = useState<GoalId>('xray');
  const [openSeats, setOpenSeats] = useState<number | null>(null);
  const [nextShuttle, setNextShuttle] = useState<string>('SHUTTLE-01');

  useEffect(() => {
    let active = true;
    fetch('/api/arena/v1/slots', { headers: { accept: 'application/json' } })
      .then((r) => (r.ok ? r.json() : null))
      .then((data: { shuttles?: Array<{ shuttle_id: string; bookable: boolean; remaining_slots: number }> } | null) => {
        if (!active || !Array.isArray(data?.shuttles)) return;
        const seats = data.shuttles.reduce((acc, s) => acc + (s.bookable ? s.remaining_slots : 0), 0);
        const first = data.shuttles.find((s) => s.bookable) ?? data.shuttles[0];
        setOpenSeats(seats);
        if (first?.shuttle_id) setNextShuttle(first.shuttle_id);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, []);

  const currentGoal = ARENA_GOALS.find((g) => g.id === goalId) ?? ARENA_GOALS[0];

  return (
    <section className="ha-showcase" aria-labelledby="home-arena-heading">
      <div className="ha-inner">
        <div className="ha-hero">
          <div>
            <h2 id="home-arena-heading" className="ha-title">
              Models are only half the score. Test your coding agent in{' '}
              <span className="ha-title__gold">AGENT ARENA.</span>
            </h2>
            <p className="ha-lede">
              The live table above measures which AI models ship code fastest. Yet the{' '}
              <strong>exact same model weights</strong> swing wildly depending on how your agent
              harness manages prompts, KV cache, tools, and retries. Submit your Linux container to
              our air-gapped Blackwell lab for a private engineering X-Ray — or challenge Resident
              Boss Kuroha publicly.
            </p>

            <div className="ha-stats">
              <span className="ha-stat-pill ha-stat-pill--live">
                {openSeats !== null ? `${openSeats} calendar seats open · ${nextShuttle}` : 'SHUTTLE-01 open · 12 seats / wake'}
              </span>
              <span className="ha-stat-pill">60 air-gapped trials · 44/44 proofs</span>
              <span className="ha-stat-pill">Pay once · Zero subscriptions</span>
            </div>

            <div className="ha-actions">
              <Link href="/arena" className="ha-btn ha-btn--gold">
                <span>Explore Agent Arena</span>
                <Icon name="arrow-right" size={16} />
              </Link>
              <Link href="/arena/shuttles?tier=xray" className="ha-btn ha-btn--ghost">
                <span>Book Private X-Ray — $99</span>
              </Link>
              <Link href="/arena/leaderboard" className="ha-inline-link">
                See Season 0 Boss Leaderboard →
              </Link>
            </div>
          </div>

          <div className="ha-art-frame">
            <img
              src="/home/home-arena-ensemble.webp"
              alt="Kuroha, Haku, and Mikan welcoming challengers to the MA-003 HEAV3NS Agent Arena Blackwell testing lab and arcade"
              width={1344}
              height={756}
              loading="lazy"
            />
            <div className="ha-art-caption">
              <span className="ha-art-tag">
                <span className="ha-art-tag__gold">MA-003</span>
                Kuroha · Haku · Mikan
              </span>
              <span className="ha-art-tag">2x 600W Blackwell · DeepSeek-V4.1-Flash</span>
            </div>
          </div>
        </div>

        <div className="ha-pedagogy">
          <div>
            <div className="ha-art-frame">
              <img
                src="/home/home-arena-pedagogy.webp"
                alt="Visual pedagogy diagram showing one identical AI model engine feeding a leaky broken harness above versus a golden KV-cached audited harness passing through an X-Ray gate below"
                width={1344}
                height={756}
                loading="lazy"
              />
              <div className="ha-art-caption">
                <span className="ha-art-tag">Same AI Engine · Smarter Agent Cockpit</span>
              </div>
            </div>
            <p className="ha-ped-caption">
              <strong>Why teams test the harness, not just the model:</strong> In Season 0 on identical weights (<span className="ha-mono">ap-Iga4GiamcuspuVQEUUJY6H</span>), harness architecture alone cut cost <span className="ha-mono">-20.2%</span> (<span className="ha-mono">p=0.032</span>), wall latency <span className="ha-mono">-22.5%</span> (<span className="ha-mono">p=0.010</span>), and non-model plumbing tax by <span className="ha-mono">6.8x</span>.
            </p>
          </div>

          <div>
            <div className="ha-goal-tabs" role="tablist" aria-label="Choose why to participate in Agent Arena">
              {ARENA_GOALS.map((g) => (
                <button
                  key={g.id}
                  type="button"
                  role="tab"
                  aria-selected={goalId === g.id}
                  className={`ha-goal-tab${goalId === g.id ? ' is-active' : ''}`}
                  onClick={() => setGoalId(g.id)}
                >
                  {g.tab}
                </button>
              ))}
            </div>

            <div className="ha-goal-card" role="tabpanel">
              <div className="ha-goal-head">
                <h3>{currentGoal.title}</h3>
                <span className="ha-goal-price">{currentGoal.price}</span>
              </div>
              <div className="ha-goal-vis">{currentGoal.visibility}</div>
              <p className="ha-goal-copy">{currentGoal.summary}</p>
              <ul className="ha-goal-list">
                {currentGoal.bullets.map((b) => (
                  <li key={b}>{b}</li>
                ))}
              </ul>
              <div style={{ display: 'flex', flexWrap: 'wrap', gap: 10 }}>
                <Link href={currentGoal.ctaHref} className="ha-btn ha-btn--gold ha-btn--sm">
                  <span>{currentGoal.ctaLabel}</span>
                  <Icon name="arrow-right" size={14} />
                </Link>
                <Link href="/arena/cli" className="ha-btn ha-btn--ghost ha-btn--sm">
                  <Icon name="terminal" size={14} />
                  <span>Try Free $0 Local Check</span>
                </Link>
              </div>
            </div>
          </div>
        </div>

        <div className="ha-steps" aria-label="Four steps to participate in Agent Arena">
          {PARTICIPATION_STEPS.map((st) => (
            <Link key={st.num} href={st.href} className="ha-step-link">
              <div>
                <div className="ha-step-top">
                  <span className="ha-step-num">{st.num}</span>
                  <span className="ha-step-meta">{st.meta}</span>
                </div>
                <strong style={{ display: 'block', marginTop: 8 }}>{st.title}</strong>
                <p style={{ marginTop: 5 }}>{st.desc}</p>
              </div>
              <span className="ha-step-go">
                <span>{st.action}</span>
                <Icon name="arrow-right" size={13} />
              </span>
            </Link>
          ))}
        </div>
      </div>
    </section>
  );
}
