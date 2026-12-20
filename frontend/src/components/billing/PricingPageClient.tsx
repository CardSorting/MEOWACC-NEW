// [LAYER: UI]
'use client';

import Link from 'next/link';
import { useRouter } from 'next/navigation';
import { useEffect, useMemo, useState } from 'react';
import type { AccountTier } from '@/auth/types';
import { useAuthSession } from '@/auth/useAuthSession';
import {
  FALLBACK_BILLING_PLANS,
  formatUsdFromCents,
  getBillingPlans,
  isSafeCheckoutRedirect,
  subscribeToPlan,
} from '@/billing/client';
import type { BillingInterval, BillingPlanCatalogItem } from '@/billing/types';
import { Icon } from '@/components/Icon';

const PRICING_FAQS: Array<{ question: string; answer: string }> = [
  {
    question: 'What is the difference between Classic (MEOWACC-VS, $0) and Native ($8/mo annual)?',
    answer:
      'Classic is MEOWACC-VS, our free-forever VS Code extension + CLI powered by the full HEAV3NS-MICRO Rust engine, built-in free models, and 0% BYOK markup. Native ($8/mo billed annually or $10/mo monthly) unlocks the signed, notarized Swift/AppKit macOS cockpit with zero Electron overhead, 4 concurrent Mac Pods, Agent Swarm (Legion), Auto-Review, Double-Wrapped Computer Use, Sparkle auto-updates, and Pro Desk live rankings.',
  },
  {
    question: 'Why $8/mo instead of $20/seat/mo + token markups?',
    answer:
      'Because HEAV3NS-MICRO runs locally on your own Apple Silicon — not rented cloud microVMs — and we never resell or mark up your LLM tokens. Your $8/mo annual ($10/mo monthly) membership directly funds Apple Developer notarization, 65+ provider dialect maintenance, Sparkle releases, and independent Rust/AppKit engineering.',
  },
  {
    question: 'What happens if I cancel Native? Do I lose my workflow or history?',
    answer:
      'Never. Both Classic (MEOWACC-VS) and Native (MEOWACC Mac) run the exact same HEAV3NS-MICRO Rust runtime. Your .heav3ns workspace history, REWIND checkpoints, BROCCOLI skills, and BYOK keys drop straight back into MEOWACC-VS Classic at $0 with zero lock-in.',
  },
  {
    question: 'Does MEOW/ACC charge any markup on OpenAI, Anthropic, Gemini, or personal subscriptions?',
    answer:
      'No—0% markup on every plan. Bring any of 65+ BYOK API keys, local $0/tok runtimes, built-in free models, or your existing ChatGPT, Claude, and Gemini subscriptions without MEOW/ACC ever taxing your tokens.',
  },
  {
    question: 'Why flat org-tier pricing for Small Studio & Enterprise instead of $39–$49/seat?',
    answer:
      'Per-seat AI IDE contracts penalize studios for giving engineers, leads, and finance auditors visibility. Small Studio ($39/mo annual) covers up to 15 seats flat ($2.60/seat at capacity) — including Native Mac for everyone — and Enterprise ($249/mo annual) covers up to 250 seats ($1.00/seat at capacity).',
  },
];

interface StackScenario {
  id: string;
  label: string;
  tier: AccountTier;
  meowTotal: string;
  meowSub: string;
  legacyTotal: string;
  legacySub: string;
  annualSavings: string;
  savingsSub: string;
  summary: string;
}

const STACK_SCENARIOS: ReadonlyArray<StackScenario> = [
  {
    id: 'classic',
    label: 'Classic Dev (VS Code)',
    tier: 'solo',
    meowTotal: '$20/mo',
    meowSub: 'Your Claude/ChatGPT ($20) + MEOWACC-VS ($0)',
    legacyTotal: '$40/mo',
    legacySub: 'Existing AI plan ($20) + Cursor Pro ($20)',
    annualSavings: '$240/yr',
    savingsSub: '$0 to MEOW/ACC forever · 0% BYOK markup',
    summary:
      'Keep your VS Code workflow and the model subscription or API keys you already pay for. MEOWACC-VS runs the full HEAV3NS-MICRO Rust engine locally with built-in free models at $0 forever.',
  },
  {
    id: 'native',
    label: 'Native Solo ($8/mo)',
    tier: 'native',
    meowTotal: '$28/mo',
    meowSub: 'Your Claude/ChatGPT ($20) + Native Mac ($8/mo annual)',
    legacyTotal: '$40/mo',
    legacySub: 'Existing AI plan ($20) + Cursor Pro / Capy Lite ($20)',
    annualSavings: '$144/yr',
    savingsSub: '60% less than $20/mo IDEs · zero Electron bloat',
    summary:
      'Add the signed Swift/AppKit macOS cockpit (4 Pods, Agent Swarm, Auto-Review, Computer Use) alongside the Claude, ChatGPT, or Gemini plan you already pay for — at half the cost of Electron AI IDEs.',
  },
  {
    id: 'seed5',
    label: '5-Seat Seed Team',
    tier: 'studio',
    meowTotal: '$39/mo',
    meowSub: 'Small Studio annual ($7.80/seat flat)',
    legacyTotal: '$195/mo',
    legacySub: '5 seats × $39/seat/mo per-seat AI IDE Business',
    annualSavings: '$1,872/yr',
    savingsSub: 'Native Mac + shared Swarm Radar for all 5 seats',
    summary:
      'One flat workspace license covers every engineer and technical founder without per-seat surprises, plus advisory spend visibility and 0% BYOK token markup.',
  },
  {
    id: 'studio15',
    label: '15-Seat Product Studio',
    tier: 'studio',
    meowTotal: '$39/mo',
    meowSub: 'Small Studio annual ($2.60/seat at capacity)',
    legacyTotal: '$585/mo',
    legacySub: '15 seats × $39/seat/mo per-seat AI IDE Business',
    annualSavings: '$6,552/yr',
    savingsSub: '93% lower license cost · SHA-256 GL packets included',
    summary:
      'Give engineers, leads, and finance stakeholders one shared ledger without punishing headcount growth. Upgrade to Enterprise ($249/mo annual) only when you pass 15 seats.',
  },
];

export function PricingPageClient() {
  const router = useRouter();
  const auth = useAuthSession();
  const [interval, setInterval] = useState<BillingInterval>('annual');
  const [plans, setPlans] = useState<BillingPlanCatalogItem[]>(FALLBACK_BILLING_PLANS);
  const [stripeMode, setStripeMode] = useState<string>('simulated');
  const [teamSeats, setTeamSeats] = useState<number>(10);
  const [stackScenarioId, setStackScenarioId] = useState<string>('native');
  const [openFaq, setOpenFaq] = useState<number | null>(0);
  const [busyTier, setBusyTier] = useState<AccountTier | null>(null);
  const [error, setError] = useState<string | null>(null);

  const activeScenario =
    STACK_SCENARIOS.find((s) => s.id === stackScenarioId) ?? STACK_SCENARIOS[1];

  useEffect(() => {
    let active = true;
    void getBillingPlans()
      .then((res) => {
        if (!active) return;
        if (Array.isArray(res.plans) && res.plans.length > 0) {
          setPlans(res.plans);
        }
        if (res.stripe?.mode) {
          setStripeMode(res.stripe.mode);
        }
      })
      .catch(() => {
        // Fallback plans already loaded cleanly
      });
    return () => {
      active = false;
    };
  }, []);

  const recommendedTcoTier: AccountTier =
    teamSeats <= 1 ? 'native' : teamSeats <= 15 ? 'studio' : 'enterprise';

  const tcoCalc = useMemo(() => {
    const plan = plans.find((p) => p.tier === recommendedTcoTier) ?? plans[1] ?? FALLBACK_BILLING_PLANS[1];
    const meowMonthlyCents =
      interval === 'annual' ? plan.annual_monthly_price_cents : plan.monthly_price_cents;
    const legacySeatCents =
      recommendedTcoTier === 'native'
        ? 2000
        : recommendedTcoTier === 'studio'
          ? 3900
          : 4900;
    const legacyMonthlyCents = legacySeatCents * teamSeats;
    const monthlySavingsCents = Math.max(0, legacyMonthlyCents - meowMonthlyCents);
    return {
      plan,
      meowMonthlyCents,
      effectivePerSeatCents: Math.round(meowMonthlyCents / Math.max(1, teamSeats)),
      legacyMonthlyCents,
      monthlySavingsCents,
      annualSavingsCents: monthlySavingsCents * 12,
    };
  }, [plans, recommendedTcoTier, interval, teamSeats]);

  const handleChoosePlan = async (tier: AccountTier) => {
    setError(null);
    if (!auth.session.authenticated || auth.mode !== 'live') {
      router.push(`/auth?mode=signup&plan=${tier}&interval=${interval}`);
      return;
    }
    if (auth.session.tier_subscribed === false) {
      router.push(`/onboarding/plan?plan=${tier}&interval=${interval}`);
      return;
    }

    setBusyTier(tier);
    try {
      const res = await subscribeToPlan({
        plan: tier,
        interval,
        success_url: '/account/billing?checkout=success&session_id={CHECKOUT_SESSION_ID}',
        cancel_url: '/pricing?checkout=canceled',
        skip_finops: tier === 'solo',
      });
      if (res.activated) {
        router.push(tier === 'solo' ? '/account/insights' : '/account/billing?activated=solo');
        return;
      }
      if (res.requires_checkout && res.checkout_url && isSafeCheckoutRedirect(res.checkout_url)) {
        if (res.checkout_url.startsWith('/')) {
          router.push(res.checkout_url);
        } else {
          window.location.assign(res.checkout_url);
        }
        return;
      }
      router.push('/account/billing');
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Unable to start checkout');
    } finally {
      setBusyTier(null);
    }
  };

  return (
    <div className="bill-main">
      {/* Editorial Hero Plate */}
      <section className="bill-hero" aria-label="Pricing overview">
        <div className="bill-hero__copy">
          <h1>Free on your own machine. $8/mo for the native macOS cockpit.</h1>
          <p>
            Two doors, one Rust engine. Start free forever in VS Code with{' '}
            <strong>MEOWACC-VS Classic</strong> (built-in free models &amp; 0% BYOK markup) — or
            step into the signed Swift/AppKit <strong>Native Mac Cockpit</strong> to unlock Agent
            Swarm, 4 Mac Pods, and Computer Use while directly funding ongoing craft &amp;
            maintenance.
          </p>
          <div className="bill-hero__controls">
            <div className="bill-interval-toggle" role="group" aria-label="Billing interval">
              <button
                type="button"
                className="bill-interval-btn"
                aria-pressed={interval === 'monthly'}
                onClick={() => setInterval('monthly')}
              >
                Monthly
              </button>
              <button
                type="button"
                className="bill-interval-btn"
                aria-pressed={interval === 'annual'}
                onClick={() => setInterval('annual')}
              >
                <span>Annual</span>
                <span className="bill-save-chip">Save 20%</span>
              </button>
            </div>
            <span className="bill-hero__caption">0% BYOK markup · Cancel anytime</span>
          </div>
        </div>

        <figure className="bill-hero__still-wrap">
          <div className="bill-hero__still-frame">
            <img
              src="/studio/two-doors-classic-native.jpg"
              alt="Architectural studio still life showing a cobalt ultramarine Classic card stack and a machined aluminum Native Mac dial resting on a studio-pink plate, linked by one brushed-brass bar on honed travertine stone"
              width={1344}
              height={756}
            />
          </div>
          <figcaption className="bill-hero__still-note">
            <span>MA-002 Classic · $0</span>
            <span>HEAV3NS-MICRO Rust Core</span>
            <span>MA-001 Native · $8/mo</span>
          </figcaption>
        </figure>
      </section>

      {error && (
        <div className="bill-banner bill-banner--error" role="alert">
          <span>{error}</span>
          <Link href="/account/billing" className="acct-action-btn">
            Open Account Billing <Icon name="arrow-right" size={14} />
          </Link>
        </div>
      )}

      {/* 4-Tier Cards */}
      <section className="bill-grid" aria-label="Subscription tiers">
        {plans.map((plan) => {
          const displayCents =
            interval === 'annual' ? plan.annual_monthly_price_cents : plan.monthly_price_cents;
          const isCurrent =
            auth.session.authenticated &&
            auth.session.workspaces.some(
              (w) => w.org_id === auth.session.active_org_id && w.tier === plan.tier,
            );
          const perms = plan.native_permissions;
          const isClassic = plan.tier === 'solo';

          return (
            <article
              key={plan.code}
              className={`bill-card ${plan.highlighted ? 'bill-card--featured' : ''} ${isClassic ? 'bill-card--classic' : ''}`}
            >
              <div>
                <div className="bill-card__head">
                  <h2>{plan.name}</h2>
                  {isCurrent ? (
                    <span className="bill-badge bill-badge--green">CURRENT PLAN</span>
                  ) : plan.badge ? (
                    <span
                      className={`bill-badge ${plan.highlighted ? 'bill-badge--pink' : isClassic ? 'bill-badge--ultra' : ''}`}
                    >
                      {plan.badge}
                    </span>
                  ) : (
                    <span className="bill-badge">0% BYOK MARKUP</span>
                  )}
                </div>

                <div className="bill-price-row">
                  <span className="bill-price-val">{formatUsdFromCents(displayCents)}</span>
                  <span className="bill-price-unit">/month</span>
                </div>

                <div className="bill-submeta">
                  {plan.monthly_price_cents === 0
                    ? 'Free forever · No credit card required'
                    : interval === 'annual'
                      ? `Billed ${formatUsdFromCents(plan.annual_total_cents)}/yr · Save ${formatUsdFromCents(plan.annual_savings_cents)}/yr`
                      : plan.tier === 'native'
                        ? `Craft-funded monthly · Or ${formatUsdFromCents(plan.annual_monthly_price_cents)}/mo billed annually`
                        : `Flat team license · Or ${formatUsdFromCents(plan.annual_monthly_price_cents)}/mo billed annually`}
                </div>

                <p className="bill-tagline">{plan.tagline}</p>
                <p className="bill-compare">{plan.comparison_label}</p>
                {plan.tier === 'native' && (
                  <span className="bill-founder-note">
                    <Icon name="sparkle" size={12} /> Founding rate lock · 96.8% funds direct craft
                  </span>
                )}

                <div className="bill-specs-strip" aria-label="Synced desktop capabilities">
                  <span className="bill-spec-pill">
                    {perms.seat_limit} seat{perms.seat_limit === 1 ? '' : 's'}
                  </span>
                  <span className="bill-spec-pill">
                    {isClassic ? 'VS Code + CLI' : `${perms.max_concurrent_workspaces} Mac Pods`}
                  </span>
                  <span className="bill-spec-pill">
                    {perms.allowed_postures.length} postures
                  </span>
                  {perms.agent_swarm_enabled && (
                    <span className="bill-spec-pill">Agent Swarm</span>
                  )}
                  {perms.critical_review_enabled && (
                    <span className="bill-spec-pill">Critical Review</span>
                  )}
                </div>

                <ul className="bill-features">
                  {plan.features.map((feat) => (
                    <li key={feat}>
                      <span className="bill-check" aria-hidden="true">
                        <Icon name="check" size={15} />
                      </span>
                      <span>{feat}</span>
                    </li>
                  ))}
                </ul>
              </div>

              <button
                type="button"
                disabled={busyTier !== null}
                onClick={() => void handleChoosePlan(plan.tier)}
                className={`bill-cta ${plan.highlighted ? 'bill-cta--primary' : ''}`}
              >
                <span>
                  {busyTier === plan.tier
                    ? 'Preparing Checkout…'
                    : isCurrent
                      ? `Manage ${plan.name}`
                      : auth.session.authenticated
                        ? plan.monthly_price_cents === 0
                          ? 'Switch to Classic ($0)'
                          : `Checkout ${plan.name}`
                        : plan.cta_label}
                </span>
                {busyTier !== plan.tier && <Icon name="arrow-right" size={15} />}
              </button>
            </article>
          );
        })}
      </section>

      {/* Interactive Stack Reality Check + Founding Member Maintenance Ledger */}
      <section className="bill-stack-spread" aria-labelledby="stack-reality-heading">
        <div>
          <h2
            id="stack-reality-heading"
            style={{
              fontFamily: 'var(--font-studio)',
              fontSize: 'clamp(22px, 2.5vw, 28px)',
              lineHeight: 1.12,
              letterSpacing: '-0.02em',
            }}
          >
            Compare your real monthly stack
          </h2>
          <p style={{ fontSize: 14, lineHeight: 1.58, color: 'rgba(51, 9, 31, 0.74)', marginTop: 8 }}>
            Most developers already pay $20/mo for Claude Pro, ChatGPT Plus, or API credits. Pick
            your setup to see how Classic ($0), Native ($8/mo), and flat Studio avoid stacking
            another $20–$39/seat tax on top.
          </p>

          <div className="bill-stack-tabs" role="tablist" aria-label="Developer stack scenarios">
            {STACK_SCENARIOS.map((sc) => (
              <button
                key={sc.id}
                type="button"
                role="tab"
                aria-selected={activeScenario.id === sc.id}
                className="bill-stack-tab"
                onClick={() => setStackScenarioId(sc.id)}
              >
                {sc.label}
              </button>
            ))}
          </div>

          <div className="bill-stack-compare">
            <div className="bill-stack-stat">
              <span className="bill-stack-stat__lbl">WITH MEOW/ACC</span>
              <span className="bill-stack-stat__val">{activeScenario.meowTotal}</span>
              <span className="bill-stack-stat__sub">{activeScenario.meowSub}</span>
            </div>
            <div className="bill-stack-stat">
              <span className="bill-stack-stat__lbl">TYPICAL AI IDE STACK</span>
              <span className="bill-stack-stat__val">{activeScenario.legacyTotal}</span>
              <span className="bill-stack-stat__sub">{activeScenario.legacySub}</span>
            </div>
            <div className="bill-stack-stat bill-stack-stat--save">
              <span className="bill-stack-stat__lbl">ANNUAL SAVINGS</span>
              <span className="bill-stack-stat__val">{activeScenario.annualSavings}</span>
              <span className="bill-stack-stat__sub">{activeScenario.savingsSub}</span>
            </div>
          </div>

          <p className="bill-stack-summary">{activeScenario.summary}</p>
          <div style={{ marginTop: 14 }}>
            <button
              type="button"
              className="acct-action-btn acct-action-btn--primary"
              onClick={() => void handleChoosePlan(activeScenario.tier)}
            >
              Choose {activeScenario.tier === 'solo' ? 'Classic ($0)' : activeScenario.tier === 'native' ? 'Native Mac ($8/mo)' : 'Small Studio ($39/mo)'}{' '}
              <Icon name="arrow-right" size={14} />
            </button>
          </div>
        </div>

        <div className="bill-pass-card">
          <figure className="bill-editorial-spread__media">
            <div className="bill-editorial-spread__frame">
              <img
                src="/studio/founding-member-pass.jpg"
                alt="Architectural studio still life of a chamfered matte obsidian aluminum monolith with a solid brushed-brass inlay beside a studio-pink glass block and cobalt and ivory archival cards on travertine"
                width={1344}
                height={756}
                loading="lazy"
              />
            </div>
            <figcaption className="bill-editorial-spread__caption">
              Founding Native Membership · Where every dollar of $96/yr goes
            </figcaption>
          </figure>

          <div className="bill-pass-bar" aria-label="96.8% direct craft and infrastructure, 3.2% Stripe processing">
            <span className="bill-pass-bar__craft" />
            <span className="bill-pass-bar__stripe" />
          </div>

          <div className="bill-pass-ledger">
            <div className="bill-pass-line">
              <span>Direct craft, notarization, Sparkle CDN &amp; 65-provider QA</span>
              <strong>$92.92/yr (96.8%)</strong>
            </div>
            <div className="bill-pass-line">
              <span>Stripe card processing ($0.30 + 2.9% annual)</span>
              <strong>$3.08/yr (3.2%)</strong>
            </div>
            <div className="bill-pass-line">
              <span>Cloud VM rent &amp; LLM token resale markup</span>
              <strong>$0.00 (0%)</strong>
            </div>
          </div>
        </div>
      </section>

      {/* Asymmetric Editorial Spread: "What You Pay For" (Craft-Funded Silicon) */}
      <section className="bill-editorial-spread" aria-labelledby="truth-heading">
        <figure className="bill-editorial-spread__media">
          <div className="bill-editorial-spread__frame">
            <img
              src="/studio/craft-funded-silicon.jpg"
              alt="Sculptural studio still life of a matte obsidian CNC-milled aluminum heatsink monolith, a rose-magenta optical glass prism casting caustic light, and a cobalt cylinder beside a brushed brass bar on warm travertine stone"
              width={1344}
              height={756}
              loading="lazy"
            />
          </div>
          <figcaption className="bill-editorial-spread__caption">
            Local Apple Silicon execution · 0% token resale · Direct craft funding
          </figcaption>
        </figure>

        <div>
          <h2 id="truth-heading" style={{ fontFamily: 'var(--font-studio)', fontSize: 'clamp(22px, 2.5vw, 28px)', lineHeight: 1.12, letterSpacing: '-0.02em', marginBottom: 14 }}>
            What you pay for — and what stays $0 forever
          </h2>
          <div className="bill-editorial-spread__rows">
            <div className="bill-truth-row">
              <span className="bill-truth-row__metric bill-truth-row__metric--ultra">$0 Classic</span>
              <div>
                <h3 className="bill-truth-row__title">Free forever in VS Code (MEOWACC-VS)</h3>
                <p className="bill-truth-row__body">
                  Same HEAV3NS-MICRO Rust runtime, LUMI sidebar, built-in free models, and REWIND
                  checkpoints on your own machine. Cancel Native anytime and drop straight back into
                  Classic with zero lock-in.
                </p>
              </div>
            </div>
            <div className="bill-truth-row">
              <span className="bill-truth-row__metric">0% markup</span>
              <div>
                <h3 className="bill-truth-row__title">Your keys &amp; subscriptions stay untouched</h3>
                <p className="bill-truth-row__body">
                  Connect 65+ API providers, local $0/tok runtimes, or your existing ChatGPT,
                  Claude, and Gemini subscriptions at exact provider list rates. Zero credit
                  multipliers or hidden token taxes.
                </p>
              </div>
            </div>
            <div className="bill-truth-row">
              <span className="bill-truth-row__metric">$8/mo Native</span>
              <div>
                <h3 className="bill-truth-row__title">Craft-funded Mac app, not cloud-VM rent</h3>
                <p className="bill-truth-row__body">
                  Because agents run on your Apple Silicon instead of rented VMs, $8/mo annual
                  ($10/mo monthly) directly funds Apple notarization, Sparkle updates, 65-provider
                  maintenance, and independent Swift/Rust craft — with flat team tiers ($0/seat
                  overage) when you grow.
                </p>
              </div>
            </div>
          </div>
        </div>
      </section>

      {/* Obsidian Architectural Blueprint Plate ("Two Doors, One Engine") */}
      <section className="bill-blueprint-plate" aria-labelledby="blueprint-heading">
        <div className="bill-blueprint-plate__copy">
          <h2 id="blueprint-heading">Two doors into one sovereign Rust engine.</h2>
          <p>
            Both <strong>MEOWACC-VS Classic</strong> ($0) and the signed{' '}
            <strong>MEOWACC Native Mac Cockpit</strong> ($8/mo annual) execute through the exact
            same <code>HEAV3NS-MICRO</code> runtime. Your <code>.heav3ns</code> workspace history,
            SHA-256 REWIND snapshots, BROCCOLI behavioral memory, and BYOK provider keys move cleanly
            between them with zero migration friction.
          </p>
          <div className="bill-blueprint-plate__tags">
            <span className="bill-blueprint-plate__tag">Shared .heav3ns WAL &amp; CAS</span>
            <span className="bill-blueprint-plate__tag">macOS Seatbelt Sandbox</span>
            <span className="bill-blueprint-plate__tag">65+ Providers · 0% Markup</span>
          </div>
        </div>
        <figure className="bill-blueprint-plate__media">
          <img
            src="/studio/two-doors-architecture-plate.jpg"
            alt="Obsidian isometric technical blueprint showing Classic ($0) and Native Mac ($8/mo) portals converging into the central HEAV3NS-MICRO Rust core feeding 65+ providers at 0% markup"
            width={1344}
            height={756}
            loading="lazy"
          />
        </figure>
      </section>

      {/* Interactive Team TCO Savings Calculator */}
      <section className="bill-panel" aria-labelledby="tco-heading">
        <div>
          <h2 id="tco-heading" style={{ fontFamily: 'var(--font-studio)', fontSize: 24 }}>
            Compare Craft-Funded &amp; Flat-Org Pricing vs. Legacy Per-Seat IDEs
          </h2>
        </div>

        <div className="bill-tco-grid">
          <div className="bill-slider-row">
            <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8, marginBottom: 4 }}>
              {[
                { seats: 1, label: '1 · Native' },
                { seats: 5, label: '5 · Seed' },
                { seats: 15, label: '15 · Studio' },
                { seats: 50, label: '50 · Scale' },
                { seats: 100, label: '100 · Enterprise' },
              ].map((preset) => (
                <button
                  key={preset.seats}
                  type="button"
                  onClick={() => setTeamSeats(preset.seats)}
                  className={`acct-action-btn ${teamSeats === preset.seats ? 'acct-action-btn--primary' : ''}`}
                  style={{ padding: '5px 11px', fontSize: 12 }}
                >
                  {preset.label}
                </button>
              ))}
            </div>
            <label htmlFor="team-seats-slider" style={{ fontWeight: 700, fontSize: 15 }}>
              Engineering + Finance Team Size:{' '}
              <span style={{ fontFamily: 'var(--font-mono)', color: 'var(--pink-600)' }}>
                {teamSeats} seat{teamSeats === 1 ? '' : 's'}
              </span>
            </label>
            <input
              id="team-seats-slider"
              type="range"
              min={1}
              max={100}
              value={teamSeats}
              onChange={(e) => setTeamSeats(Number(e.target.value))}
            />
            <p style={{ fontSize: 13, color: 'rgba(51, 9, 31, 0.72)', lineHeight: 1.55 }}>
              Recommended tier: <strong>{tcoCalc.plan.name}</strong> ({interval} billing,{' '}
              <strong>{formatUsdFromCents(tcoCalc.effectivePerSeatCents, true)}/seat/mo</strong>{' '}
              effective) with 0% BYOK API markup—compared to legacy per-seat licenses charging
              $20–$49/seat/mo before opaque enterprise overages.
            </p>
            <div style={{ display: 'flex', gap: 10, flexWrap: 'wrap', marginTop: 4 }}>
              <button
                type="button"
                className="acct-action-btn acct-action-btn--primary"
                onClick={() => void handleChoosePlan(tcoCalc.plan.tier)}
              >
                Start {tcoCalc.plan.name} ({formatUsdFromCents(tcoCalc.meowMonthlyCents)}/mo) <Icon name="arrow-right" size={14} />
              </button>
              <Link href="/ops/roi" className="acct-action-btn">
                Open CFO ROI Stress Test
              </Link>
            </div>
          </div>

          <div className="bill-tco-metrics">
            <div className="bill-metric-box">
              <div className="bill-metric-label">MEOW/ACC FLAT MONTHLY</div>
              <div className="bill-metric-val">
                {formatUsdFromCents(tcoCalc.meowMonthlyCents)}
              </div>
            </div>
            <div className="bill-metric-box">
              <div className="bill-metric-label">LEGACY PER-SEAT IDE</div>
              <div className="bill-metric-val">
                {formatUsdFromCents(tcoCalc.legacyMonthlyCents)}
              </div>
            </div>
            <div className="bill-metric-box bill-metric-box--highlight">
              <div className="bill-metric-label">ESTIMATED ANNUAL SAVINGS</div>
              <div className="bill-metric-val">
                {formatUsdFromCents(tcoCalc.annualSavingsCents)}
              </div>
            </div>
            <div className="bill-metric-box">
              <div className="bill-metric-label">EFFECTIVE PER SEAT</div>
              <div className="bill-metric-val">
                {formatUsdFromCents(tcoCalc.effectivePerSeatCents, true)}
              </div>
            </div>
          </div>
        </div>
      </section>

      {/* Canonical Synced Desktop + FinOps Permission Matrix */}
      <section className="bill-panel" aria-labelledby="matrix-heading">
        <div>
          <h2 id="matrix-heading" style={{ fontFamily: 'var(--font-studio)', fontSize: 22 }}>
            Exact MEOWACC &amp; FinOps Capabilities by Tier
          </h2>
        </div>

        <div className="bill-table-wrap">
          <table className="bill-table">
            <thead>
              <tr>
                <th>Capability</th>
                <th>Classic ($0)</th>
                <th className="is-native-col">Native ($8–$10)</th>
                <th>Small Studio ($39–$49)</th>
                <th>Enterprise ($249–$299)</th>
              </tr>
            </thead>
            <tbody>
              <tr>
                <td>Primary Surface</td>
                <td>MEOWACC-VS (VS Code) + CLI</td>
                <td className="is-native-col"><strong>Signed Native macOS AppKit Cockpit</strong></td>
                <td>Native Mac + Team FinOps</td>
                <td>Org-Wide Native + Governance</td>
              </tr>
              <tr>
                <td>Active Team Seats Included</td>
                <td className="mono">1 seat</td>
                <td className="mono is-native-col">1 seat</td>
                <td className="mono">Up to 15 seats</td>
                <td className="mono">Up to 250 seats</td>
              </tr>
              <tr>
                <td>Concurrent Native Mac Pods</td>
                <td className="mono">VS Code + CLI</td>
                <td className="mono is-native-col">4 Mac Pods</td>
                <td className="mono">6 Mac Pods / seat</td>
                <td className="mono">32 Mac Pods / seat</td>
              </tr>
              <tr>
                <td>Execution Postures</td>
                <td>Plan, Ask, Accept Edits</td>
                <td className="is-native-col">+ Auto-Review</td>
                <td>+ Auto-Review</td>
                <td>+ Full Access (cap-guarded)</td>
              </tr>
              <tr>
                <td>Agent Swarm, Computer Use &amp; Swarm Radar</td>
                <td>Single-Agent</td>
                <td className="is-native-col">Included (Legion + GUI)</td>
                <td>Included + Shared Teams</td>
                <td>Included + Critical Review</td>
              </tr>
              <tr>
                <td>BYOK &amp; Personal Subscription Markup</td>
                <td className="mono">0%</td>
                <td className="mono is-native-col">0%</td>
                <td className="mono">0%</td>
                <td className="mono">0%</td>
              </tr>
              <tr>
                <td>FinOps Guardrails, Finance Seats &amp; GL OPEX Statements</td>
                <td>Optional (zero GL setup)</td>
                <td className="is-native-col">Optional (zero GL setup)</td>
                <td>Quarterly &amp; Annual SHA-256</td>
                <td>Multi-Dept GL + Priority SLA</td>
              </tr>
            </tbody>
          </table>
        </div>
        <p style={{ fontSize: 12, color: 'rgba(51, 9, 31, 0.62)', fontFamily: 'var(--font-mono)' }}>
          Checkout engine mode: {stripeMode === 'live' ? 'Live Stripe Checkout' : 'Interactive Local / Stripe-Ready Checkout'} · Promo codes accepted at checkout (MEOWFOUNDER, NATIVE20, STUDIO20, HEAV3NSVIP).
        </p>
      </section>

      {/* FAQ Accordion */}
      <section aria-labelledby="faq-heading">
        <h2 id="faq-heading" style={{ fontFamily: 'var(--font-studio)', fontSize: 24, marginBottom: 14 }}>
          Pricing &amp; Checkout FAQ
        </h2>
        <div className="bill-faq">
          {PRICING_FAQS.map((item, idx) => {
            const expanded = openFaq === idx;
            return (
              <div key={item.question} className="bill-faq__item">
                <button
                  type="button"
                  className="bill-faq__btn"
                  aria-expanded={expanded}
                  onClick={() => setOpenFaq(expanded ? null : idx)}
                >
                  <span>{item.question}</span>
                  <span className="bill-faq__chev" aria-hidden="true">
                    <Icon name="chevron-down" size={16} />
                  </span>
                </button>
                <div className="bill-faq__ans" hidden={!expanded}>
                  {item.answer}
                </div>
              </div>
            );
          })}
        </div>
      </section>

      {/* Split Visual CTA */}
      <section className="bill-split-cta" aria-label="Start workspace onboarding">
        <div className="bill-split-cta__copy">
          <h2 style={{ fontFamily: 'var(--font-studio)', fontSize: 'clamp(22px, 3vw, 32px)', color: 'var(--ivory)', lineHeight: 1.1 }}>
            Start free in VS Code Classic, or step up to the Native Mac cockpit for $8/mo.
          </h2>
          <p style={{ fontSize: 14.5, lineHeight: 1.6, opacity: 0.82, marginTop: 10 }}>
            Both doors run the exact same HEAV3NS-MICRO Rust engine with 0% BYOK markup — switch
            between Classic, Native, and flat-org Studio anytime with zero lock-in.
          </p>
          <div style={{ display: 'flex', gap: 10, flexWrap: 'wrap', marginTop: 18 }}>
            <button
              type="button"
              className="acct-action-btn acct-action-btn--primary"
              onClick={() => void handleChoosePlan('native')}
            >
              Get Native Mac ($8/mo) <Icon name="arrow-right" size={14} />
            </button>
            <button
              type="button"
              className="acct-action-btn"
              onClick={() => void handleChoosePlan('solo')}
            >
              Start Free Classic ($0)
            </button>
          </div>
        </div>
        <div className="bill-split-cta__media">
          <img
            src="/studio/studio-desk-cta.jpg"
            alt="Sunlit architectural studio desk with a silver MacBook Pro, blush ceramic cup, and ultramarine notebook"
            width={1280}
            height={720}
            loading="lazy"
          />
        </div>
      </section>
    </div>
  );
}
