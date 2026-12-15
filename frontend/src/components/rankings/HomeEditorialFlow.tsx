// [LAYER: UI]
'use client';

import { useMemo, useState } from 'react';
import Link from 'next/link';
import type { MarketSnapshotResponse } from '@/rankings/marketTypes';
import { formatCompactTokens, formatLatencyMs, formatUsdPrice } from '@/rankings/tokenomics';
import { useCreditWatchData } from '@/creditwatch/useCreditWatchData';
import { GRADE_CHARACTER_TIERS, type GradeVisualTierId } from '@/creditwatch/pedagogy';

type PlaybookRoleId = 'solo' | 'lead' | 'finops';
type SpotlightTabId = 'tokenomics' | 'creditwatch' | 'arbitrage' | 'mcp';
type FaqCategory = 'all' | 'getting-started' | 'creditwatch' | 'privacy' | 'pricing';

interface OperatingPlaybook {
  id: PlaybookRoleId;
  tabLabel: string;
  planBadge: string;
  headline: string;
  thesis: string;
  steps: Array<{ lane: string; title: string; detail: string }>;
  outcomeLabel: string;
  outcomeValue: string;
  primaryCta: { href: string; label: string };
  secondaryCta: { href: string; label: string };
}

const OPERATING_PLAYBOOKS: OperatingPlaybook[] = [
  {
    id: 'solo',
    tabLabel: 'Solo Builder',
    planBadge: '$0/mo Forever',
    headline: 'Stop losing hours to silent provider slowdowns.',
    thesis:
      'Use live CreditWatch grades before starting a coding sprint, pair volatile seats with a verified fallback, and pay $0 platform fees with direct BYOK keys.',
    steps: [
      {
        lane: 'PRIMARY',
        title: 'Pick by Verified Ship Rate, not hype',
        detail: 'Check which model + venue actually lands compiling diffs with lowest p50 wait.',
      },
      {
        lane: 'GUARDRAIL',
        title: 'Pair CCC/Speculative seats with a backup',
        detail: 'Route around 3× tail-latency spikes using CreditWatch predictability warnings.',
      },
      {
        lane: 'PROOF',
        title: 'Keep 100% of code & prompts local',
        detail: 'Connect MEOWACC or Claude Code via MCP with zero-PII structural receipts.',
      },
    ],
    outcomeLabel: 'Solo Stack Cost',
    outcomeValue: '$0/mo · 0% BYOK markup',
    primaryCta: { href: '/auth', label: 'Start Free Solo' },
    secondaryCta: { href: '/creditwatch', label: 'Check Provider Grades' },
  },
  {
    id: 'lead',
    tabLabel: 'Engineering Lead',
    planBadge: '$39/mo · 15 Seats',
    headline: 'Replace $585/mo per-seat IDE taxes with verified fleet routing.',
    thesis:
      'Give up to 15 engineers live multi-provider arbitrage, CreditWatch downgrade alerts, and Swarm Radar without locking the team into one vendor IDE.',
    steps: [
      {
        lane: 'PRIMARY',
        title: 'Standardize on top-yield model @ venue pairs',
        detail: 'Compare direct labs, Codex seats, fast routers, and local $0 runtimes live.',
      },
      {
        lane: 'GUARDRAIL',
        title: 'Auto-flag failing primaries, not rescuers',
        detail: 'Failover attribution blames the dropped primary so vendor reviews stay honest.',
      },
      {
        lane: 'PROOF',
        title: 'Reclaim idle seats & track real ship velocity',
        detail: 'Measure Velocity Sentiment (0–100) and KV-cache reuse across every active harness.',
      },
    ],
    outcomeLabel: '15-Seat Studio Savings',
    outcomeValue: '~$6,552/yr vs $39/seat IDEs',
    primaryCta: { href: '/pricing', label: 'Upgrade to Small Studio' },
    secondaryCta: { href: '/providers', label: 'Compare 65 Providers' },
  },
  {
    id: 'finops',
    tabLabel: 'FinOps & Platform',
    planBadge: '$249/mo · 250 Seats',
    headline: 'Audit 250-seat AI spend without uploading a single line of code.',
    thesis:
      'Unify multi-department BYOK observability, monitor advisory spend alerts without blocking engineers, and export SHA-256 verifiable GL accounting statements backed by GLXB v2 shards.',
    steps: [
      {
        lane: 'PRIMARY',
        title: 'Zero-PII telemetry firewall at ingest',
        detail: 'Structural counts only — prompts, diffs, emails & file paths are strictly rejected.',
      },
      {
        lane: 'OBSERVABILITY',
        title: 'Monitor CreditWatch & advisory spend alerts',
        detail: 'Surface provider Watch Negative events and monthly spend pacing without ever interrupting active coding sessions.',
      },
      {
        lane: 'PROOF',
        title: 'Pull quarterly SHA-256 GL statements',
        detail: 'Give finance auditor seats verifiable cost-per-ship math across 65 tracked providers.',
      },
    ],
    outcomeLabel: 'Enterprise Capacity Rate',
    outcomeValue: '$1.00/seat at 250 seats',
    primaryCta: { href: '/pricing', label: 'Explore Enterprise' },
    secondaryCta: { href: '/methodology', label: 'Inspect Governance Spec' },
  },
];

const TCO_PRESETS = [
  { label: 'Solo Indie (1)', seats: 1, turns: 30 },
  { label: 'Seed Team (8)', seats: 8, turns: 35 },
  { label: 'Growth Studio (15)', seats: 15, turns: 40 },
  { label: 'Scale Org (40)', seats: 40, turns: 45 },
];

interface ComparisonRow {
  capability: string;
  meowacc: string;
  legacy: string;
  legacyNote: string;
}

const COMPARISON_ROWS: ComparisonRow[] = [
  {
    capability: 'Ranking Foundation',
    meowacc: 'Real verified coding diffs, ship rates & wall-clock latency from live runs',
    legacy: 'Static academic benchmarks & crowd-voted chat arena guesses',
    legacyNote: 'Easily gamed by benchmark contamination',
  },
  {
    capability: 'Provider Creditworthiness',
    meowacc: 'Independent AAA–D CreditWatch agency with volatility penalties & NR gate',
    legacy: 'No ongoing reliability surveillance or behavioral swing tracking',
    legacyNote: 'Status pages hide tail-latency spikes',
  },
  {
    capability: 'Cross-Provider Arbitrage',
    meowacc: 'Same canonical model compared across 65 labs, routers, seats & local $0',
    legacy: 'Single-vendor price tables with zero cache-reuse or failure-tax math',
    legacyNote: 'List $/1M tokens ignores retry waste',
  },
  {
    capability: 'Privacy Architecture',
    meowacc: 'Zero-PII structural receipts only — prompts, diffs & secrets stay local',
    legacy: 'Full prompt-logging proxies that capture proprietary source code',
    legacyNote: 'Requires sending code to third-party loggers',
  },
  {
    capability: 'Team Pricing Model',
    meowacc: 'Flat workspace pricing ($0 Solo · $39/mo for 15 seats · 0% BYOK markup)',
    legacy: 'Punishing $39–$49/seat/mo IDE tax plus opaque token markups',
    legacyNote: '$585/mo for 15 engineers on per-seat tools',
  },
];

interface FaqItem {
  id: string;
  category: Exclude<FaqCategory, 'all'>;
  q: string;
  a: string;
  takeaways: string[];
}

const FAQ_ITEMS: FaqItem[] = [
  {
    id: 'what-is-vtok',
    category: 'getting-started',
    q: 'What is Verified Token Cap (vTOK) and why not rank by raw tokens?',
    a: 'Raw token leaderboards reward broken retry loops and verbose chatter. Verified Token Cap weights observed token volume by verified ship rate and execution velocity so models that actually finish compiling, passing work rise to the top.',
    takeaways: ['Vol × Ship% × Velocity', 'Penalizes failed retry loops', 'Updated from real turns'],
  },
  {
    id: 'how-start',
    category: 'getting-started',
    q: 'Do I need to rewrite my codebase or switch IDEs to use MEOW/ACC?',
    a: 'No. You can browse every live ranking, 65-provider exchange profile, and CreditWatch rating for free with zero account, or connect Claude Code, Cursor, Codex CLI, or MEOWACC over Streamable HTTP MCP in under a minute.',
    takeaways: ['Zero SDK rewrite', '45+ coding harnesses supported', 'Free public tape'],
  },
  {
    id: 'how-creditwatch-works',
    category: 'creditwatch',
    q: 'How does MEOW/ACC CreditWatch assign ratings like AAA, BBB, CCC, or NR?',
    a: 'CreditWatch evaluates six non-linear pillars (completion, speed consistency, load resilience, billing integrity, API stability, and day-to-day predictability). Unpredictable swings incur explicit rating deductions, and providers with fewer than 5 observed runs stay strictly NR (Not Rated).',
    takeaways: ['No unearned grades (NR < 5 runs)', 'Volatility deductions', 'Independent of vTOK'],
  },
  {
    id: 'why-ccc-strong-reliability',
    category: 'creditwatch',
    q: 'Why can a provider with strong task completion still receive a CCC rating?',
    a: 'Average performance hides painful tail swings. If a provider completes most tasks on good days but suffers 3.6× worst-case slowdowns or 60%+ reliability swings between time windows, predictability penalties pull its rating down so teams know to pair it with a fallback.',
    takeaways: ['Predictability premium', 'Flags tail-latency whipsaws', 'Actionable fallback guidance'],
  },
  {
    id: 'zero-pii-privacy',
    category: 'privacy',
    q: 'Does MEOW/ACC ever see my prompts, source code, file paths, or API keys?',
    a: 'Never. The telemetry privacy firewall rejects any payload containing filesystem paths, secrets, emails, prompt text, or command strings. Only structural counts (token totals, latency milliseconds, cache hit ratios, HTTP status codes) are accepted.',
    takeaways: ['0% prompt text', '0% file paths or secrets', 'Enforced at ingest firewall'],
  },
  {
    id: 'flat-pricing',
    category: 'pricing',
    q: 'How does MEOW/ACC flat team pricing compare to per-seat AI coding tools?',
    a: 'Solo is $0/mo forever. Small Studio is a flat $39/mo (annual) or $49/mo (monthly) for up to 15 seats with 0% BYOK API markup — roughly $2.60/seat at capacity compared to $585/mo on $39/seat IDEs.',
    takeaways: ['$0/mo Solo forever', '$39/mo flat for 15 seats', '0% BYOK key markup'],
  },
];

const FAQ_TABS: Array<{ id: FaqCategory; label: string }> = [
  { id: 'getting-started', label: 'Getting Started' },
  { id: 'creditwatch', label: 'CreditWatch' },
  { id: 'privacy', label: 'Privacy & MCP' },
  { id: 'pricing', label: 'Pricing' },
  { id: 'all', label: 'All' },
];

const HARNESS_BADGES = [
  'MEOWACC',
  'Claude Code',
  'Cursor',
  'Codex CLI',
  'Windsurf',
  'Cline',
  'Roo Code',
  'Aider',
  'Zed AI',
  'OpenCode',
];

function CheckSvg() {
  return (
    <svg width="14" height="14" viewBox="0 0 16 16" fill="none" aria-hidden="true">
      <path
        d="M3.2 8.4 6.5 11.7 13 4.8"
        stroke="currentColor"
        strokeWidth="2"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

function CrossSvg() {
  return (
    <svg width="13" height="13" viewBox="0 0 16 16" fill="none" aria-hidden="true">
      <path
        d="M4 4l8 8m0-8-8 8"
        stroke="currentColor"
        strokeWidth="1.8"
        strokeLinecap="round"
      />
    </svg>
  );
}

function ChevronSvg({ open }: { open: boolean }) {
  return (
    <svg
      width="15"
      height="15"
      viewBox="0 0 16 16"
      fill="none"
      aria-hidden="true"
      style={{
        transform: open ? 'rotate(180deg)' : 'rotate(0deg)',
        transition: 'transform 160ms ease',
        flexShrink: 0,
      }}
    >
      <path
        d="M4 6.2 8 10.2 12 6.2"
        stroke="currentColor"
        strokeWidth="1.8"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

export function HomeEditorialFlow({ data }: { data: MarketSnapshotResponse }) {
  const { overview: creditOverview } = useCreditWatchData();

  // Operating Playbook state
  const [playbookRole, setPlaybookRole] = useState<PlaybookRoleId>('lead');

  // Spotlight state
  const [spotlightTab, setSpotlightTab] = useState<SpotlightTabId>('tokenomics');
  const [selectedSlug, setSelectedSlug] = useState<string>('');
  const [turnsPerDay, setTurnsPerDay] = useState<number>(40);
  const [activeChibiTier, setActiveChibiTier] = useState<GradeVisualTierId>('high_risk');
  const [copiedMcp, setCopiedMcp] = useState(false);

  // Compare vs ROI Estimator state
  const [compareTab, setCompareTab] = useState<'matrix' | 'estimator'>('matrix');
  const [teamSeats, setTeamSeats] = useState<number>(15);
  const [dailyTurnsPerSeat, setDailyTurnsPerSeat] = useState<number>(40);

  // Pricing state
  const [annualBilling, setAnnualBilling] = useState<boolean>(true);

  // FAQ state
  const [faqCategory, setFaqCategory] = useState<FaqCategory>('getting-started');
  const [openFaqId, setOpenFaqId] = useState<string | null>('what-is-vtok');

  const activePlaybook =
    OPERATING_PLAYBOOKS.find((p) => p.id === playbookRole) ?? OPERATING_PLAYBOOKS[1];

  const spotlightAsset = useMemo(() => {
    if (selectedSlug) {
      const hit = data.assets.find((a) => a.slug === selectedSlug);
      if (hit) return hit;
    }
    return data.assets[0] ?? null;
  }, [data.assets, selectedSlug]);

  // Top ship-efficiency benchmark leader for actionable Workday Verdict comparison
  const topShipLeader = useMemo(() => {
    if (data.assets.length === 0) return null;
    return [...data.assets].sort(
      (a, b) =>
        b.verified_ship_rate - a.verified_ship_rate ||
        a.p50_ms - b.p50_ms,
    )[0];
  }, [data.assets]);

  const activeTierObj =
    GRADE_CHARACTER_TIERS.find((t) => t.id === activeChibiTier) ?? GRADE_CHARACTER_TIERS[3];

  const tierProviderCount = useMemo(() => {
    const counts: Record<GradeVisualTierId, number> = {
      prime: 0,
      solid: 0,
      speculative: 0,
      high_risk: 0,
      nr: 0,
    };
    for (const r of creditOverview.registry) {
      if (r.current_rating === 'AAA' || r.current_rating === 'AA') counts.prime += 1;
      else if (r.current_rating === 'A' || r.current_rating === 'BBB') counts.solid += 1;
      else if (r.current_rating === 'BB' || r.current_rating === 'B') counts.speculative += 1;
      else if (r.current_rating === 'NR') counts.nr += 1;
      else counts.high_risk += 1;
    }
    return counts;
  }, [creditOverview.registry]);

  // Live Fleet TCO math (strictly grounded in src/domain/billing.rs canonical pricing)
  const meowPlanMonthly =
    teamSeats <= 1 ? 0 : teamSeats <= 15 ? (annualBilling ? 39 : 49) : annualBilling ? 249 : 299;
  const legacyPerSeatMonthly = teamSeats * 39;
  const monthlyLicenseSavings = Math.max(0, legacyPerSeatMonthly - meowPlanMonthly);
  const savingsPct =
    legacyPerSeatMonthly > 0
      ? Math.round((monthlyLicenseSavings / legacyPerSeatMonthly) * 100)
      : 0;
  const effectivePerSeat = teamSeats > 0 ? meowPlanMonthly / teamSeats : 0;
  const meowBarPct =
    legacyPerSeatMonthly > 0
      ? Math.max(4, Math.min(100, Math.round((meowPlanMonthly / legacyPerSeatMonthly) * 100)))
      : 4;
  const monthlyFleetTurns = teamSeats * dailyTurnsPerSeat * 22;

  const mcpSnippet = `{
  "mcpServers": {
    "meowacc": {
      "url": "https://meowacc.com/mcp"
    }
  }
}`;

  const copyMcpSnippet = () => {
    if (typeof navigator === 'undefined' || !navigator.clipboard) return;
    void navigator.clipboard.writeText(mcpSnippet).then(() => {
      setCopiedMcp(true);
      setTimeout(() => setCopiedMcp(false), 1800);
    });
  };

  return (
    <div className="ge-flow">
      {/* =====================================================================
          1. OPERATOR READINESS — 3 BESPOKE ILLUSTRATED MENTAL MODEL CARDS
          ===================================================================== */}
      <section className="ge-section" aria-labelledby="ge-readiness-heading">
        <div className="ge-head">
          <h2 id="ge-readiness-heading" className="ge-title">
            Start with real numbers. Go at your own pace.
          </h2>
          <p className="ge-sub">
            Whether you are picking one coding model or governing a 65-provider fleet, MEOW/ACC
            gives you verified ground truth with zero prompt-logging bloat.
          </p>
        </div>

        <div className="ge-grid-3">
          {/* Card 1: Zero Setup Friction */}
          <article className="ge-card">
            <div className="ge-card__media">
              <img
                src="/home/readiness-zero-friction.webp"
                alt="MEOW/ACC nekomimi engineer working at a sunlit studio desk with verified emerald checkmarks and an MCP connector HUD"
                width={640}
                height={360}
                loading="lazy"
              />
              <span className="ge-media-pill">1 · ZERO FRICTION</span>
            </div>
            <div className="ge-card__body">
              <h3 className="ge-card__title">Start just as you are.</h3>
              <p className="ge-card__lead">
                Keep your favorite editor, keys, and providers — plug in live telemetry only when
                ready.
              </p>

              <div className="ge-not-needed">
                <div className="ge-mini-label">Not needed to start</div>
                <div className="ge-chip-row">
                  {['Synthetic Evals', 'Prompt Uploads', 'SDK Rewrites', 'Vendor Lock-in'].map(
                    (item) => (
                      <span key={item} className="ge-strike-chip">
                        <CrossSvg />
                        <span>{item}</span>
                      </span>
                    ),
                  )}
                </div>
              </div>

              <div className="ge-all-takes">
                <div className="ge-mini-label ge-mini-label--good">All it takes</div>
                <div className="ge-take-item">
                  <strong>Browse public live tape</strong>
                  <span>
                    {data.global.total_turns.toLocaleString()} observed turns across{' '}
                    {creditOverview.stats.total_providers} tracked providers
                  </span>
                </div>
                <div className="ge-take-item">
                  <strong>Optional MCP or MEOWACC</strong>
                  <span>Sync zero-PII structural turn counts in 60 seconds</span>
                </div>
                <div className="ge-take-item">
                  <strong>Bring your own keys (0% markup)</strong>
                  <span>Direct billing with OpenAI, Anthropic, Gemini, or local $0</span>
                </div>
              </div>
            </div>
          </article>

          {/* Card 2: Private Local Runs + Live Exchange */}
          <article className="ge-card">
            <div className="ge-card__media">
              <img
                src="/home/readiness-local-vault.webp"
                alt="Split editorial illustration showing a sealed local code vault linked by a thin zero-PII spark stream to the live MEOW/ACC financial exchange dome"
                width={640}
                height={360}
                loading="lazy"
              />
              <span className="ge-media-pill">2 · LOCAL VAULT + EXCHANGE</span>
            </div>
            <div className="ge-card__body">
              <h3 className="ge-card__title">Your workspace first. Live ratings on tap.</h3>
              <p className="ge-card__lead">
                Keep code and diffs strictly on disk while benchmarking against 65 tracked venues.
              </p>

              <div className="ge-channel-stack">
                <div className="ge-channel ge-channel--primary">
                  <div>
                    <strong>Your Private Workspace</strong>
                    <span className="ge-mono">Local CAS diffs · 0% prompt uploads</span>
                  </div>
                  <span className="ge-channel__badge">0% PII</span>
                </div>
                <div className="ge-channel-divider">+ structural receipts only</div>
                <div className="ge-channel">
                  <div>
                    <strong>MEOW/ACC Exchange &amp; CreditWatch</strong>
                    <span className="ge-mono">
                      {creditOverview.stats.total_providers} providers · AAA–D &amp; NR grades
                    </span>
                  </div>
                  <span className="ge-channel__badge">LIVE</span>
                </div>
              </div>

              <div className="ge-guarantee">
                <span className="ge-check-dot">
                  <CheckSvg />
                </span>
                <span>Your keys · Your repo · Zero prompt logging ever</span>
              </div>
            </div>
          </article>

          {/* Card 3: 4-Step Launch Strip */}
          <article className="ge-card">
            <div className="ge-card__media">
              <img
                src="/home/readiness-60s-launch.webp"
                alt="MEOW/ACC nekomimi analyst snapping an ultramarine MCP cable into a brushed-silver studio console lighting up live emerald telemetry waveforms"
                width={640}
                height={360}
                loading="lazy"
              />
              <span className="ge-media-pill">3 · 60-SECOND SETUP</span>
            </div>
            <div className="ge-card__body">
              <h3 className="ge-card__title">From curiosity to live fleet proof.</h3>
              <p className="ge-card__lead">
                Four clean steps with zero credit card required for Solo workspaces.
              </p>

              <div className="ge-steps-grid">
                {[
                  { n: '1', t: '$0 Solo', s: 'Browse or sign in free' },
                  { n: '2', t: 'Connect MCP', s: 'Claude, Cursor, Codex' },
                  { n: '3', t: 'Ship Turns', s: 'Zero-PII proof emitted' },
                  { n: '4', t: 'Cut Waste', s: 'Pick steady providers' },
                ].map((st) => (
                  <div key={st.n} className="ge-step-box">
                    <span className="ge-step-num">{st.n}</span>
                    <strong>{st.t}</strong>
                    <span>{st.s}</span>
                  </div>
                ))}
              </div>

              <div className="ge-card__actions">
                <Link href="/creditwatch" className="ge-btn ge-btn--primary">
                  Open CreditWatch
                </Link>
                <Link href="/harnesses" className="ge-btn">
                  Connect Harness
                </Link>
              </div>
            </div>
          </article>
        </div>
      </section>

      {/* =====================================================================
          2. STRATEGIC OPERATING PLAYBOOK — ROLE-BASED ROUTING ARCHITECTURE
          ===================================================================== */}
      <section className="ge-section" aria-labelledby="ge-playbook-heading">
        <div className="ge-head">
          <h2 id="ge-playbook-heading" className="ge-title">
            Choose Your Operating Playbook
          </h2>
          <p className="ge-sub">
            Switch roles to see how teams pair Verified Token Cap, CreditWatch failover guardrails,
            and flat workspace pricing to cut AI inference waste.
          </p>
        </div>

        <div className="ge-seg-wrap">
          <div className="ge-seg" role="tablist" aria-label="Operating role playbook">
            {OPERATING_PLAYBOOKS.map((pb) => (
              <button
                key={pb.id}
                type="button"
                role="tab"
                aria-selected={playbookRole === pb.id}
                className={playbookRole === pb.id ? 'is-active' : ''}
                onClick={() => setPlaybookRole(pb.id)}
              >
                {pb.tabLabel}
              </button>
            ))}
          </div>
        </div>

        <div className="ge-playbook-plate" role="tabpanel">
          <div className="ge-playbook-visual">
            <img
              src="/home/strategy-routing-spine.webp"
              alt="Isometric MEOW/ACC routing architecture showing a nekomimi analyst splitting inference traffic across Direct Lab, Subscription Seat, and Local $0 lanes with automatic amber-to-emerald failover"
              width={640}
              height={360}
              loading="lazy"
            />
            <div className="ge-playbook-legend">
              <span className="ge-leg-dot ge-leg-dot--green">Direct Lab Express</span>
              <span className="ge-leg-dot ge-leg-dot--pink">Subscription Seat</span>
              <span className="ge-leg-dot ge-leg-dot--blue">Local $0 Sovereign</span>
              <span className="ge-leg-dot ge-leg-dot--amber">Auto-Failover Bridge</span>
            </div>
          </div>

          <div className="ge-playbook-copy">
            <div className="ge-playbook-headrow">
              <span className="ge-plan__tag ge-plan__tag--pink">{activePlaybook.planBadge}</span>
              <span className="ge-mono ge-playbook-stat">
                {activePlaybook.outcomeLabel}: <strong>{activePlaybook.outcomeValue}</strong>
              </span>
            </div>
            <h3>{activePlaybook.headline}</h3>
            <p>{activePlaybook.thesis}</p>

            <div className="ge-playbook-steps">
              {activePlaybook.steps.map((st) => (
                <div key={st.lane} className="ge-playbook-step">
                  <span className="ge-lane-tag ge-mono">{st.lane}</span>
                  <div>
                    <strong>{st.title}</strong>
                    <span>{st.detail}</span>
                  </div>
                </div>
              ))}
            </div>

            <div className="ge-spot-cta-row">
              <Link href={activePlaybook.primaryCta.href} className="ge-btn ge-btn--pink">
                {activePlaybook.primaryCta.label}
              </Link>
              <Link href={activePlaybook.secondaryCta.href} className="ge-btn">
                {activePlaybook.secondaryCta.label}
              </Link>
            </div>
          </div>
        </div>
      </section>

      {/* =====================================================================
          3. 4-PILLAR INTERACTIVE CAPABILITY SPOTLIGHT STUDIO
          ===================================================================== */}
      <section className="ge-section" aria-labelledby="ge-spotlight-heading">
        <div className="ge-head">
          <h2 id="ge-spotlight-heading" className="ge-title">
            Four Built-In Intelligence Desks. One Live Spine.
          </h2>
          <p className="ge-sub">
            Switch tabs below to test each engine against real observed MEOW/ACC market data.
          </p>
        </div>

        <div className="ge-spot-tabs" role="tablist" aria-label="MEOW/ACC core capabilities">
          {(
            [
              { id: 'tokenomics', num: '01', label: 'Verified Tokenomics' },
              { id: 'creditwatch', num: '02', label: 'CreditWatch Grades' },
              { id: 'arbitrage', num: '03', label: 'Provider Arbitrage' },
              { id: 'mcp', num: '04', label: 'Zero-PII MCP & Harnesses' },
            ] as Array<{ id: SpotlightTabId; num: string; label: string }>
          ).map((t) => (
            <button
              key={t.id}
              type="button"
              role="tab"
              aria-selected={spotlightTab === t.id}
              className={`ge-spot-tab ${spotlightTab === t.id ? 'is-active' : ''}`}
              onClick={() => setSpotlightTab(t.id)}
            >
              <span className="ge-spot-tab__num">{t.num}</span>
              <span className="ge-spot-tab__label">{t.label}</span>
            </button>
          ))}
        </div>

        <div className="ge-spot-panel" role="tabpanel">
          {spotlightTab === 'tokenomics' && (
            <div className="ge-spot-grid">
              <div className="ge-spot-copy">
                <h3>Measure what actually ships — not token burn.</h3>
                <p>
                  Every run is verified against real execution outcomes, prompt-cache reuse, and
                  wall-clock latency so teams stop overpaying for flaky retry loops.
                </p>
                <ul className="ge-check-list">
                  <li>
                    <CheckSvg /> Verified Token Cap discounts failed and rolled-back runs
                  </li>
                  <li>
                    <CheckSvg /> Honest Billing separates metered USD, subscription seats, and $0
                    local models
                  </li>
                  <li>
                    <CheckSvg /> Workday projections convert raw latency into real minutes saved
                  </li>
                </ul>
                <div className="ge-spot-cta-row">
                  <Link href="/converter" className="ge-btn ge-btn--primary">
                    Open Workload Converter
                  </Link>
                  <Link href="/charts" className="ge-btn">
                    Global Charts
                  </Link>
                </div>
              </div>

              <div className="ge-spot-lab">
                <div className="ge-spot-lab__head">
                  <strong>Live Workday Ship Simulator</strong>
                  <span className="ge-mono">Real observed data</span>
                </div>

                {spotlightAsset ? (
                  <>
                    <div className="ge-lab-row">
                      <label htmlFor="ge-sim-model">Model</label>
                      <select
                        id="ge-sim-model"
                        value={spotlightAsset.slug}
                        onChange={(e) => setSelectedSlug(e.target.value)}
                        className="ge-select"
                      >
                        {data.assets.map((a) => (
                          <option key={a.slug} value={a.slug}>
                            {a.display_name} ({a.ticker})
                          </option>
                        ))}
                      </select>
                    </div>
                    <div className="ge-lab-row">
                      <label htmlFor="ge-sim-turns">
                        Daily coding runs: <strong className="ge-mono">{turnsPerDay}/day</strong>
                      </label>
                      <input
                        id="ge-sim-turns"
                        type="range"
                        min={10}
                        max={120}
                        step={5}
                        value={turnsPerDay}
                        onChange={(e) => setTurnsPerDay(Number(e.target.value))}
                        className="ge-range"
                      />
                    </div>
                    <div className="ge-lab-stats">
                      <div>
                        <span>Expected Ships / Day</span>
                        <strong className="ge-mono">
                          {Math.round(turnsPerDay * spotlightAsset.verified_ship_rate)} /{' '}
                          {turnsPerDay}
                        </strong>
                      </div>
                      <div>
                        <span>Median Wait / Day</span>
                        <strong className="ge-mono">
                          {((turnsPerDay * spotlightAsset.p50_ms) / 60_000).toFixed(1)} min
                        </strong>
                      </div>
                      <div>
                        <span>KV Cache Reuse</span>
                        <strong className="ge-mono">
                          {Math.round(spotlightAsset.kv_cache_hit_rate * 100)}%
                        </strong>
                      </div>
                      <div>
                        <span>Est. Cost / Ship</span>
                        <strong className="ge-mono">
                          {spotlightAsset.is_local
                            ? '$0.00'
                            : spotlightAsset.best_unit_ship_cost_usd != null
                              ? formatUsdPrice(
                                  spotlightAsset.best_unit_ship_cost_usd,
                                  spotlightAsset.billing_mode,
                                )
                              : spotlightAsset.billing_badge}
                        </strong>
                      </div>
                    </div>

                    {topShipLeader && (
                      <div className="ge-verdict-box">
                        {topShipLeader.slug === spotlightAsset.slug ? (
                          <span>
                            <strong>Leader Signal:</strong> {spotlightAsset.display_name} currently
                            holds the highest verified ship rate on the live tape (
                            {Math.round(spotlightAsset.verified_ship_rate * 100)}%).
                          </span>
                        ) : (
                          <span>
                            <strong>Routing Delta:</strong> Switching to{' '}
                            <Link href={`/models/${topShipLeader.slug}`}>
                              {topShipLeader.display_name}
                            </Link>{' '}
                            adds{' '}
                            <strong className="ge-mono">
                              +
                              {Math.max(
                                0,
                                Math.round(
                                  turnsPerDay *
                                    (topShipLeader.verified_ship_rate -
                                      spotlightAsset.verified_ship_rate),
                                ),
                              )}{' '}
                              ships/day
                            </strong>{' '}
                            at {Math.round(topShipLeader.verified_ship_rate * 100)}% verified ship
                            efficiency.
                          </span>
                        )}
                      </div>
                    )}
                  </>
                ) : (
                  <p className="ge-lab-empty">
                    Live model telemetry is hydrating from GLXB shards…
                  </p>
                )}
              </div>
            </div>
          )}

          {spotlightTab === 'creditwatch' && (
            <div className="ge-spot-grid">
              <div className="ge-spot-copy">
                <h3>Plain-English Credit Ratings — Not Telemetry Soup.</h3>
                <p>
                  MEOW/ACC CreditWatch rates all {creditOverview.stats.total_providers} AI
                  inference providers on an institutional AAA–D &amp; NR scale with visual chibi
                  grades so anyone can tell in 3 seconds whether a provider is safe to rely on
                  alone.
                </p>
                <ul className="ge-check-list">
                  <li>
                    <CheckSvg /> Predictability penalties drop erratic providers below steadier
                    peers
                  </li>
                  <li>
                    <CheckSvg /> Strict NR gate refuses to guess grades with fewer than 5 real runs
                  </li>
                  <li>
                    <CheckSvg /> Primary-provider failover attribution charges failed primaries, not
                    rescuers
                  </li>
                </ul>
                <div className="ge-spot-cta-row">
                  <Link href="/creditwatch" className="ge-btn ge-btn--primary">
                    Explore Ratings Registry
                  </Link>
                  <Link
                    href="/creditwatch?tab=opinions&provider=openai-codex"
                    className="ge-btn"
                  >
                    Inspect OpenAI Codex [CCC]
                  </Link>
                </div>
              </div>

              <div className="ge-spot-lab">
                <div className="ge-spot-lab__head">
                  <strong>Interactive Chibi Grade Guide</strong>
                  <span className="ge-mono">Click any tier</span>
                </div>
                <div className="ge-tier-pills">
                  {GRADE_CHARACTER_TIERS.map((tier) => (
                    <button
                      key={tier.id}
                      type="button"
                      className={`ge-tier-pill ${activeChibiTier === tier.id ? 'is-active' : ''}`}
                      onClick={() => setActiveChibiTier(tier.id)}
                    >
                      {tier.grades}
                    </button>
                  ))}
                </div>
                <div className="ge-chibi-showcase">
                  <img
                    src={activeTierObj.src}
                    alt={activeTierObj.alt}
                    width={128}
                    height={128}
                    className="ge-chibi-showcase__img"
                  />
                  <div>
                    <div className="ge-chibi-showcase__title">
                      {activeTierObj.grades} · {activeTierObj.title}
                    </div>
                    <p className="ge-chibi-showcase__desc">{activeTierObj.moodCaption}</p>
                    <div className="ge-mono" style={{ fontSize: '0.76rem', color: '#a9b9ff' }}>
                      {tierProviderCount[activeTierObj.id]} provider
                      {tierProviderCount[activeTierObj.id] === 1 ? '' : 's'} currently in this tier
                    </div>
                  </div>
                </div>
              </div>
            </div>
          )}

          {spotlightTab === 'arbitrage' && (
            <div className="ge-spot-grid">
              <div className="ge-spot-copy">
                <h3>Same Model. Very Different Speed, Cache &amp; Cost.</h3>
                <p>
                  Compare Direct Labs, Subscription Transports, Fast Routers, and Sovereign Local
                  $0 runtimes side-by-side so you route each workload to the highest-yield venue.
                </p>
                <ul className="ge-check-list">
                  <li>
                    <CheckSvg /> 65 canonical providers tracked under one unified wire catalog
                  </li>
                  <li>
                    <CheckSvg /> Live KV-cache prefix stability &amp; failure waste-tax visibility
                  </li>
                  <li>
                    <CheckSvg /> Instant head-to-head comparison and quantitative arbitrage signals
                  </li>
                </ul>
                <div className="ge-spot-cta-row">
                  <Link href="/providers" className="ge-btn ge-btn--primary">
                    Browse 65 Providers
                  </Link>
                  <Link href="/signals" className="ge-btn">
                    Arbitrage Signals
                  </Link>
                </div>
              </div>

              <div className="ge-spot-lab">
                <div className="ge-spot-lab__head">
                  <strong>Live Observed Venue Spread</strong>
                  <span className="ge-mono">{data.venues.length} live venues</span>
                </div>
                <div className="ge-venue-list">
                  {data.venues.slice(0, 5).map((v) => (
                    <Link key={v.key} href={`/providers/${v.provider}`} className="ge-venue-row">
                      <div>
                        <strong>{v.display_name}</strong>
                        <span className="ge-mono">{v.provider_display_name}</span>
                      </div>
                      <div className="ge-venue-row__metrics ge-mono">
                        <span>{Math.round(v.verified_ship_rate * 100)}% ship</span>
                        <span>{formatLatencyMs(v.p50_ms)}</span>
                        <span>{Math.round(v.kv_cache_hit_rate * 100)}% KV</span>
                      </div>
                    </Link>
                  ))}
                  {data.venues.length === 0 && (
                    <div className="ge-lab-empty">Loading live provider venue spreads…</div>
                  )}
                </div>
              </div>
            </div>
          )}

          {spotlightTab === 'mcp' && (
            <div className="ge-spot-grid">
              <div className="ge-spot-copy">
                <h3>Connect Any Coding Harness Over Streamable HTTP MCP.</h3>
                <p>
                  Point your AI coding agent at MEOW/ACC&rsquo;s MCP endpoint to query live
                  rankings, check CreditWatch ratings before routing, and contribute zero-PII
                  verified turns automatically.
                </p>
                <ul className="ge-check-list">
                  <li>
                    <CheckSvg /> Auto-classifies 45+ harnesses (Claude Code, Cursor, Codex CLI,
                    MEOWACC)
                  </li>
                  <li>
                    <CheckSvg /> Built-in <code>get_provider_credit_rating</code> &amp;{' '}
                    <code>get_harness_trends</code> MCP tools
                  </li>
                  <li>
                    <CheckSvg /> Strict OAuth 2.1 + PKCE and zero-PII structural ingest firewall
                  </li>
                </ul>
                <div className="ge-spot-cta-row">
                  <Link href="/harnesses" className="ge-btn ge-btn--primary">
                    Explore 45 Harnesses
                  </Link>
                  <Link href="/harnesses/trends" className="ge-btn">
                    Pareto Frontier Trends
                  </Link>
                </div>
              </div>

              <div className="ge-spot-lab">
                <div className="ge-spot-lab__head">
                  <strong>MCP Endpoint Config</strong>
                  <button type="button" className="ge-btn ge-btn--sm" onClick={copyMcpSnippet}>
                    {copiedMcp ? 'Copied JSON' : 'Copy Config'}
                  </button>
                </div>
                <pre className="ge-code-box">{mcpSnippet}</pre>
                <div className="ge-chip-row" style={{ marginTop: 10 }}>
                  {HARNESS_BADGES.map((h) => (
                    <span key={h} className="ge-harness-chip">
                      {h}
                    </span>
                  ))}
                </div>
              </div>
            </div>
          )}
        </div>
      </section>

      {/* =====================================================================
          4. UNIFIED COMPARE & FLEET TCO SAVINGS STUDIO
          ===================================================================== */}
      <section className="ge-section" aria-labelledby="ge-compare-heading">
        <div className="ge-head">
          <h2 id="ge-compare-heading" className="ge-title">
            Proof of Telemetry vs. Synthetic Leaderboards
          </h2>
          <p className="ge-sub">
            Compare how MEOW/ACC replaces guesswork — or model your team&rsquo;s flat-rate savings
            against per-seat AI IDE tools below.
          </p>
        </div>

        <div className="ge-takeaway-strip">
          <div className="ge-takeaway-card">
            <strong className="ge-mono">$0/mo</strong>
            <span>Solo tier forever · public live tape</span>
          </div>
          <div className="ge-takeaway-card">
            <strong className="ge-mono">0% Markup</strong>
            <span>Direct BYOK keys across 65 providers</span>
          </div>
          <div className="ge-takeaway-card">
            <strong className="ge-mono">0% PII</strong>
            <span>Prompts &amp; source code never leave disk</span>
          </div>
        </div>

        <div className="ge-seg-wrap">
          <div className="ge-seg" role="tablist" aria-label="Comparison or TCO estimator">
            <button
              type="button"
              role="tab"
              aria-selected={compareTab === 'matrix'}
              className={compareTab === 'matrix' ? 'is-active' : ''}
              onClick={() => setCompareTab('matrix')}
            >
              MEOW/ACC vs. Legacy Benchmarks
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={compareTab === 'estimator'}
              className={compareTab === 'estimator' ? 'is-active' : ''}
              onClick={() => setCompareTab('estimator')}
            >
              Team Flat-Rate TCO Estimator
            </button>
          </div>
        </div>

        {compareTab === 'matrix' ? (
          <div className="ge-matrix-plate">
            <div className="ge-matrix-desktop">
              <table className="ge-matrix-table">
                <thead>
                  <tr>
                    <th>Capability</th>
                    <th className="is-accent">MEOW/ACC Studio</th>
                    <th>Legacy Benchmarks &amp; Per-Seat Stacks</th>
                  </tr>
                </thead>
                <tbody>
                  {COMPARISON_ROWS.map((row) => (
                    <tr key={row.capability}>
                      <th>{row.capability}</th>
                      <td>
                        <span className="ge-cell-ok">
                          <CheckSvg />
                          <span>{row.meowacc}</span>
                        </span>
                      </td>
                      <td>
                        <span className="ge-cell-no">
                          <CrossSvg />
                          <span>
                            {row.legacy}
                            <small>{row.legacyNote}</small>
                          </span>
                        </span>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>

            <div className="ge-matrix-mobile">
              {COMPARISON_ROWS.map((row) => (
                <div key={row.capability} className="ge-matrix-mcard">
                  <strong>{row.capability}</strong>
                  <div className="ge-cell-ok">
                    <CheckSvg />
                    <span>{row.meowacc}</span>
                  </div>
                  <div className="ge-cell-no">
                    <CrossSvg />
                    <span>{row.legacy}</span>
                  </div>
                </div>
              ))}
            </div>
          </div>
        ) : (
          <div className="ge-estimator-plate">
            <div className="ge-preset-row">
              <span className="ge-mini-label" style={{ margin: 0 }}>
                Team presets:
              </span>
              {TCO_PRESETS.map((preset) => (
                <button
                  key={preset.label}
                  type="button"
                  className={`ge-preset-btn ${teamSeats === preset.seats ? 'is-active' : ''}`}
                  onClick={() => {
                    setTeamSeats(preset.seats);
                    setDailyTurnsPerSeat(preset.turns);
                  }}
                >
                  {preset.label}
                </button>
              ))}
            </div>

            <div className="ge-estimator-controls">
              <div className="ge-lab-row">
                <label htmlFor="ge-tco-seats">
                  Engineering team size: <strong className="ge-mono">{teamSeats} seats</strong>
                </label>
                <input
                  id="ge-tco-seats"
                  type="range"
                  min={1}
                  max={60}
                  value={teamSeats}
                  onChange={(e) => setTeamSeats(Number(e.target.value))}
                  className="ge-range"
                />
              </div>
              <div className="ge-lab-row">
                <label htmlFor="ge-tco-turns">
                  Avg runs per engineer/day:{' '}
                  <strong className="ge-mono">{dailyTurnsPerSeat} runs</strong>
                </label>
                <input
                  id="ge-tco-turns"
                  type="range"
                  min={10}
                  max={80}
                  step={5}
                  value={dailyTurnsPerSeat}
                  onChange={(e) => setDailyTurnsPerSeat(Number(e.target.value))}
                  className="ge-range"
                />
              </div>
            </div>

            <div className="ge-tco-bars" aria-label="Visual monthly license comparison">
              <div className="ge-tco-bar-row">
                <div className="ge-tco-bar-meta">
                  <span>MEOW/ACC Flat License ({effectivePerSeat.toFixed(2)}/seat)</span>
                  <strong className="ge-mono">${meowPlanMonthly}/mo</strong>
                </div>
                <div className="ge-tco-track">
                  <div
                    className="ge-tco-fill ge-tco-fill--good"
                    style={{ width: `${meowBarPct}%` }}
                  />
                </div>
              </div>
              <div className="ge-tco-bar-row">
                <div className="ge-tco-bar-meta">
                  <span>Per-Seat AI IDE Stack ($39.00/seat)</span>
                  <strong className="ge-mono">${legacyPerSeatMonthly.toLocaleString()}/mo</strong>
                </div>
                <div className="ge-tco-track">
                  <div className="ge-tco-fill ge-tco-fill--legacy" style={{ width: '100%' }} />
                </div>
              </div>
            </div>

            <div className="ge-estimator-results">
              <div className="ge-est-kpi">
                <span>MEOW/ACC Flat Plan</span>
                <strong className="ge-mono">${meowPlanMonthly}/mo</strong>
                <small>
                  {teamSeats <= 1
                    ? 'Solo ($0 forever)'
                    : teamSeats <= 15
                      ? `Small Studio ($${effectivePerSeat.toFixed(2)}/seat)`
                      : `Enterprise ($${effectivePerSeat.toFixed(2)}/seat)`}
                </small>
              </div>
              <div className="ge-est-kpi">
                <span>Per-Seat AI IDE ($39/seat)</span>
                <strong className="ge-mono">${legacyPerSeatMonthly.toLocaleString()}/mo</strong>
                <small>Before hidden token markups</small>
              </div>
              <div className="ge-est-kpi ge-est-kpi--good">
                <span>Estimated Annual Savings ({savingsPct}% less)</span>
                <strong className="ge-mono">
                  ${(monthlyLicenseSavings * 12).toLocaleString()}/yr
                </strong>
                <small>
                  Across ~{formatCompactTokens(monthlyFleetTurns)} verified turns/mo
                </small>
              </div>
            </div>
          </div>
        )}
      </section>

      {/* =====================================================================
          5. HONEST FLAT-RATE PLANS PREVIEW (CANONICAL billing.rs PRICES)
          ===================================================================== */}
      <section className="ge-section" aria-labelledby="ge-pricing-heading">
        <div className="ge-head">
          <h2 id="ge-pricing-heading" className="ge-title">
            Flat Team Pricing. Zero Per-Seat Tax.
          </h2>
          <p className="ge-sub">
            Start free on Solo forever — upgrade to flat workspace pricing only when your team needs
            Swarm Radar, Pro Desk rankings, and FinOps guardrails.
          </p>

          <div className="ge-seg-wrap" style={{ marginTop: 14 }}>
            <div className="ge-seg" role="group" aria-label="Billing interval">
              <button
                type="button"
                aria-pressed={!annualBilling}
                className={!annualBilling ? 'is-active' : ''}
                onClick={() => setAnnualBilling(false)}
              >
                Monthly
              </button>
              <button
                type="button"
                aria-pressed={annualBilling}
                className={annualBilling ? 'is-active' : ''}
                onClick={() => setAnnualBilling(true)}
              >
                Annual (Save 20%)
              </button>
            </div>
          </div>
        </div>

        <div className="ge-pricing-grid">
          <article className="ge-plan">
            <div className="ge-plan__top">
              <h3>Solo</h3>
              <span className="ge-plan__tag">FREE FOREVER</span>
            </div>
            <div className="ge-plan__price ge-mono">
              $0<span>/mo</span>
            </div>
            <p className="ge-plan__desc">
              1 active seat &amp; 2 concurrent MEOWACC workspaces with 0% BYOK markup.
            </p>
            <ul className="ge-check-list">
              <li>
                <CheckSvg /> Public Tokenomics Tape &amp; CreditWatch access
              </li>
              <li>
                <CheckSvg /> Plan, Ask &amp; Accept-Edits with Turn Undo
              </li>
              <li>
                <CheckSvg /> Personal monthly spend ledger
              </li>
            </ul>
            <Link href="/auth" className="ge-btn">
              Start Free Solo
            </Link>
          </article>

          <article className="ge-plan ge-plan--featured">
            <div className="ge-plan__top">
              <h3>Small Studio</h3>
              <span className="ge-plan__tag ge-plan__tag--pink">MOST POPULAR</span>
            </div>
            <div className="ge-plan__price ge-mono">
              ${annualBilling ? 39 : 49}
              <span>/mo</span>
            </div>
            <p className="ge-plan__desc">
              Flat price for up to 15 seats ({annualBilling ? '$2.60' : '$3.27'}/seat at capacity vs
              $585/mo on per-seat IDEs).
            </p>
            <ul className="ge-check-list">
              <li>
                <CheckSvg /> Up to 15 team seats &amp; 6 concurrent workspaces
              </li>
              <li>
                <CheckSvg /> Agent Swarm, Swarm Radar &amp; Pro Desk rankings
              </li>
              <li>
                <CheckSvg /> Budget caps, idle-seat reclaim &amp; SHA-256 GL statements
              </li>
            </ul>
            <Link href="/pricing" className="ge-btn ge-btn--pink">
              Upgrade to Small Studio
            </Link>
          </article>

          <article className="ge-plan">
            <div className="ge-plan__top">
              <h3>Enterprise</h3>
              <span className="ge-plan__tag">FULL GOVERNANCE</span>
            </div>
            <div className="ge-plan__price ge-mono">
              ${annualBilling ? 249 : 299}
              <span>/mo</span>
            </div>
            <p className="ge-plan__desc">
              Flat org-wide license for up to 250 seats (
              {annualBilling ? '$1.00' : '$1.20'}/seat at capacity) with zero sales lock-in.
            </p>
            <ul className="ge-check-list">
              <li>
                <CheckSvg /> Up to 250 seats &amp; 32 concurrent workspaces
              </li>
              <li>
                <CheckSvg /> Finance auditor seats &amp; multi-department GL codes
              </li>
              <li>
                <CheckSvg /> Signed quarterly accounting packets &amp; priority SLA
              </li>
            </ul>
            <Link href="/pricing" className="ge-btn">
              Launch Enterprise
            </Link>
          </article>
        </div>

        <div className="ge-trust-row">
          <span className="ge-trust-pill">
            <CheckSvg /> No credit card for Solo
          </span>
          <span className="ge-trust-pill">
            <CheckSvg /> 0% BYOK API markup
          </span>
          <span className="ge-trust-pill">
            <CheckSvg /> Instant Stripe self-serve
          </span>
          <span className="ge-trust-pill">
            <CheckSvg /> Cancel or downgrade anytime
          </span>
        </div>
      </section>

      {/* =====================================================================
          6. FILTERABLE PLATFORM & CREDITWATCH FAQ
          ===================================================================== */}
      <section className="ge-section ge-section--narrow" aria-labelledby="ge-faq-heading">
        <div className="ge-head">
          <h2 id="ge-faq-heading" className="ge-title">
            Frequently Asked Questions
          </h2>
          <p className="ge-sub">
            Plain answers on Verified Token Cap, CreditWatch ratings, privacy, and flat team
            pricing.
          </p>
        </div>

        <div className="ge-faq-filters" role="group" aria-label="Filter FAQ by topic">
          {FAQ_TABS.map((tab) => {
            const count =
              tab.id === 'all'
                ? FAQ_ITEMS.length
                : FAQ_ITEMS.filter((i) => i.category === tab.id).length;
            return (
              <button
                key={tab.id}
                type="button"
                aria-pressed={faqCategory === tab.id}
                className={`ge-faq-filter ${faqCategory === tab.id ? 'is-active' : ''}`}
                onClick={() => {
                  setFaqCategory(tab.id);
                  const first =
                    tab.id === 'all'
                      ? FAQ_ITEMS[0]
                      : FAQ_ITEMS.find((i) => i.category === tab.id);
                  setOpenFaqId(first?.id ?? null);
                }}
              >
                <span>{tab.label}</span>
                <span className="ge-mono">{count}</span>
              </button>
            );
          })}
        </div>

        <div className="ge-faq-list">
          {FAQ_ITEMS.filter((item) => faqCategory === 'all' || item.category === faqCategory).map(
            (item) => {
              const isOpen = openFaqId === item.id;
              return (
                <div key={item.id} className="ge-faq-item">
                  <button
                    type="button"
                    aria-expanded={isOpen}
                    className="ge-faq-q"
                    onClick={() => setOpenFaqId(isOpen ? null : item.id)}
                  >
                    <span>{item.q}</span>
                    <ChevronSvg open={isOpen} />
                  </button>
                  {isOpen && (
                    <div className="ge-faq-a">
                      <div className="ge-chip-row" style={{ marginBottom: 10 }}>
                        {item.takeaways.map((chip) => (
                          <span key={chip} className="ge-takeaway-chip">
                            <CheckSvg />
                            {chip}
                          </span>
                        ))}
                      </div>
                      <p>{item.a}</p>
                    </div>
                  )}
                </div>
              );
            },
          )}
        </div>
      </section>

      {/* =====================================================================
          7. COMPACT TOOL DIRECTORY RAIL + FLAGSHIP TRADING FLOOR SPLIT CTA
          ===================================================================== */}
      <section className="ge-section" aria-label="Explore MEOW/ACC tools and studio releases">
        <div className="ge-tool-rail">
          <div className="ge-tool-rail__head">
            <strong>Explore More MEOW/ACC Desks &amp; Tools</strong>
            <Link href="/widgets">Embeddable SVG Badges →</Link>
          </div>
          <div className="ge-tool-rail__grid">
            {[
              { href: '/creditwatch', title: 'CreditWatch Agency', sub: 'AAA–D & NR ratings' },
              { href: '/providers', title: '65 Provider Exchanges', sub: 'Labs, routers & local $0' },
              { href: '/converter', title: 'Workload Converter', sub: 'Cost & workday math' },
              { href: '/signals', title: 'Arbitrage Signals', sub: 'Live flips & spreads' },
              { href: '/harnesses', title: 'Coding Harnesses', sub: 'MEOWACC & MCP ecosystem' },
            ].map((tool) => (
              <Link key={tool.href} href={tool.href} className="ge-tool-tile">
                <strong>{tool.title}</strong>
                <span>{tool.sub}</span>
              </Link>
            ))}
          </div>
        </div>

        <div className="ge-final-cta">
          <div className="ge-final-cta__copy">
            <h2>Stop guessing which AI provider delivers.</h2>
            <p>
              Start free on Solo, inspect live CreditWatch standings across{' '}
              {creditOverview.stats.total_providers} providers, or connect your coding harness over
              MCP whenever you&rsquo;re ready.
            </p>
            <div className="ge-spot-cta-row">
              <Link href="/auth" className="ge-btn ge-btn--pink">
                Start Free Solo Account
              </Link>
              <Link href="/creditwatch" className="ge-btn">
                Explore CreditWatch Ratings
              </Link>
            </div>
          </div>
          <div className="ge-final-cta__media">
            <img
              src="/home/final-trading-floor-cta.webp"
              alt="MEOW/ACC Chief Cat Economist standing on an elevated balcony overlooking a glowing futuristic AI inference trading floor"
              width={640}
              height={360}
              loading="lazy"
            />
            <span className="ge-media-pill">
              LIVE TAPE · {data.global.total_turns.toLocaleString()} TURNS ·{' '}
              {creditOverview.stats.total_providers} PROVIDERS
            </span>
          </div>
        </div>
      </section>
    </div>
  );
}
