// [LAYER: UI]
'use client';

import Link from 'next/link';
import { useEffect, useMemo, useState } from 'react';
import type { AccountTier } from '@/auth/types';
import { useAuthSession } from '@/auth/useAuthSession';
import {
  FALLBACK_BILLING_PLANS,
  formatUsdFromCents,
  getBillingPlans,
} from '@/billing/client';
import type { BillingInterval, BillingPlanCatalogItem } from '@/billing/types';
import { Icon } from '@/components/Icon';
import {
  HOME_FAQ_CATEGORIES,
  HOME_FAQ_ITEMS,
  type HomeFaqCategory,
} from './homeFaqData';

const PREV_TIER_LABEL: Partial<Record<AccountTier, string>> = {
  native: 'Everything in Classic (MEOWACC-VS), plus:',
  studio: 'Everything in Native Mac for up to 15 seats, plus:',
  enterprise: 'Everything in Small Studio, plus:',
};

const TEAM_SIZE_PRESETS: ReadonlyArray<{ seats: number; label: string }> = [
  { seats: 1, label: 'Native' },
  { seats: 5, label: 'Seed' },
  { seats: 15, label: 'Studio' },
  { seats: 50, label: 'Scale' },
  { seats: 100, label: 'Enterprise' },
];

const COMPARISON_ROWS: ReadonlyArray<{
  capability: string;
  meowacc: string;
  legacy: string;
}> = [
  {
    capability: 'Individual & Team Pricing',
    meowacc: '$0 Classic (VS Code) · $8/mo Native Mac · $39/mo Studio (15 seats) · $249/mo Ent (250)',
    legacy: '$20–$49 per seat every month ($585/mo for 15 seats; $12,250/mo for 250)',
  },
  {
    capability: 'BYOK & Subscription Markup',
    meowacc: '0% markup forever across 65+ providers, local models & your own ChatGPT/Claude plans',
    legacy: 'Hidden credit multipliers, bundled caps, or 5%–15% gateway surcharges',
  },
  {
    capability: 'Desktop Craft & Architecture',
    meowacc: 'Pure Rust (HEAV3NS-MICRO) + signed Swift/AppKit Mac cockpit — zero Electron bloat',
    legacy: 'Browser-tab Electron wrappers or cloud microVMs starting at $20–$200/mo',
  },
  {
    capability: 'Quarterly Accounting & FinOps',
    meowacc: 'Built-in GL cost centers, idle-seat reclaim & SHA-256 signed OPEX packets',
    legacy: 'Manual CSV wrangling across separate billing dashboards and spreadsheets',
  },
  {
    capability: 'Lock-In & Reversibility',
    meowacc: 'Cancel Native anytime and drop straight back into free MEOWACC-VS Classic with all history',
    legacy: 'Opaque sales demos, annual seat minimums, and proprietary cloud lock-in',
  },
];

export function HomePricingAndFaq() {
  const auth = useAuthSession();
  const [plans, setPlans] = useState<BillingPlanCatalogItem[]>(FALLBACK_BILLING_PLANS);
  const [interval, setInterval] = useState<BillingInterval>('annual');
  const [compareTab, setCompareTab] = useState<'matrix' | 'estimator'>('matrix');
  const [openTool, setOpenTool] = useState<'none' | 'onboarding'>('none');
  const [teamSeats, setTeamSeats] = useState<number>(15);
  const [faqCategory, setFaqCategory] = useState<'all' | HomeFaqCategory>('getting-started');
  const [openFaqId, setOpenFaqId] = useState<string | null>(HOME_FAQ_ITEMS[0]?.id ?? null);

  useEffect(() => {
    let active = true;
    void getBillingPlans()
      .then((res) => {
        if (active && Array.isArray(res.plans) && res.plans.length > 0) {
          setPlans(res.plans);
        }
      })
      .catch(() => {
        // Fallback plans already rendered cleanly
      });
    return () => {
      active = false;
    };
  }, []);

  const isSignedIn = auth.mode === 'live' && auth.session.authenticated;
  const onboardingIncomplete =
    isSignedIn &&
    auth.session.onboarding_stage &&
    auth.session.onboarding_stage !== 'complete';

  const buildTierHref = (tier: AccountTier): string => {
    const q = `plan=${encodeURIComponent(tier)}&interval=${interval}`;
    if (!isSignedIn) {
      return `/auth?mode=signup&${q}`;
    }
    if (onboardingIncomplete) {
      return `/onboarding/plan?${q}`;
    }
    return `/account/billing?${q}`;
  };

  const recommendedTier: AccountTier =
    teamSeats <= 1 ? 'native' : teamSeats <= 15 ? 'studio' : 'enterprise';

  const tco = useMemo(() => {
    const plan =
      plans.find((p) => p.tier === recommendedTier) ?? plans[1] ?? FALLBACK_BILLING_PLANS[1];
    const meowMonthlyCents =
      interval === 'annual' ? plan.annual_monthly_price_cents : plan.monthly_price_cents;
    const legacySeatCents =
      recommendedTier === 'native'
        ? 2000
        : recommendedTier === 'studio'
          ? 3900
          : 4900;
    const legacyMonthlyCents = legacySeatCents * teamSeats;
    const monthlySavingsCents = Math.max(0, legacyMonthlyCents - meowMonthlyCents);
    return {
      plan,
      meowMonthlyCents,
      legacyMonthlyCents,
      effectivePerSeatCents: Math.round(meowMonthlyCents / Math.max(1, teamSeats)),
      monthlySavingsCents,
      annualSavingsCents: monthlySavingsCents * 12,
    };
  }, [plans, interval, recommendedTier, teamSeats]);

  const primaryOnboardingHref = !isSignedIn
    ? `/auth?mode=signup&plan=solo&interval=${interval}`
    : onboardingIncomplete
      ? '/onboarding'
      : '/ops';

  return (
    <>
      {/* GALXAI-Strategy Unified Compare & Savings Studio */}
      <section id="comparison" className="home-compare" aria-labelledby="home-compare-title">
        <div className="section-inner">
          <div className="hp-head">
            <h2 id="home-compare-title" className="studio-h2">
              One sovereign engine. Zero per-seat tax or token markup.
            </h2>
            <p className="studio-sub hp-sub">
              Replace fragmented per-seat AI IDE subscriptions, guesswork spreadsheets, and opaque
              enterprise contracts with one verifiable system.
            </p>

            {/* 2-Second Visual Takeaway Strip (Capy-Inspired Radical Clarity) */}
            <div className="hp-takeaways" aria-label="At-a-glance economics">
              <div className="hp-takeaway">
                <strong>$0 Classic</strong>
                <span>MEOWACC-VS in VS Code · free forever</span>
              </div>
              <div className="hp-takeaway">
                <strong>$8/mo Native</strong>
                <span>Signed Mac cockpit · craft-funded</span>
              </div>
              <div className="hp-takeaway">
                <strong>0% Markup</strong>
                <span>65+ BYOK providers &amp; your subscriptions</span>
              </div>
            </div>

            {/* 2-Tab Switcher: Side-by-Side Matrix OR Team Savings Estimator */}
            <div className="hp-toggle" role="tablist" aria-label="Compare stack or estimate savings">
              <button
                type="button"
                role="tab"
                aria-selected={compareTab === 'matrix'}
                onClick={() => setCompareTab('matrix')}
              >
                MEOW/ACC vs. Per-Seat Stack
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={compareTab === 'estimator'}
                onClick={() => setCompareTab('estimator')}
              >
                Team Savings Estimator
              </button>
            </div>
          </div>

          {compareTab === 'matrix' ? (
            <div className="hp-cmp-wrap">
              <table className="hp-cmp-table">
                <thead>
                  <tr>
                    <th scope="col">Capability</th>
                    <th scope="col" className="is-meow">
                      MEOW/ACC Workspace
                    </th>
                    <th scope="col">Legacy Per-Seat AI IDE Stack</th>
                  </tr>
                </thead>
                <tbody>
                  {COMPARISON_ROWS.map((row) => (
                    <tr key={row.capability}>
                      <th scope="row">{row.capability}</th>
                      <td className="is-meow">
                        <span className="hp-check" aria-hidden="true">
                          <Icon name="check" size={14} />
                        </span>{' '}
                        {row.meowacc}
                      </td>
                      <td className="is-legacy">{row.legacy}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          ) : (
            <div className="hp-estimator-card">
              <div className="hp-tco-grid">
                <div>
                  <div className="hp-presets" role="group" aria-label="Team size presets">
                    {TEAM_SIZE_PRESETS.map((preset) => (
                      <button
                        key={preset.seats}
                        type="button"
                        aria-pressed={teamSeats === preset.seats}
                        onClick={() => setTeamSeats(preset.seats)}
                      >
                        <strong>{preset.seats}</strong>
                        <span>{preset.label}</span>
                      </button>
                    ))}
                  </div>
                  <label htmlFor="home-tco-seats" className="hp-tco-label" style={{ marginTop: 14 }}>
                    Team Size: <strong>{teamSeats} seat{teamSeats === 1 ? '' : 's'}</strong>
                  </label>
                  <input
                    id="home-tco-seats"
                    type="range"
                    min={1}
                    max={100}
                    value={teamSeats}
                    onChange={(e) => setTeamSeats(Number(e.target.value))}
                    className="hp-range"
                  />
                  <p className="hp-tco-note">
                    Recommended: <strong>{tco.plan.name}</strong> (
                    {formatUsdFromCents(tco.effectivePerSeatCents, true)}/seat/mo effective) vs.
                    legacy per-seat AI IDE contracts at $20–$49/seat/mo.
                  </p>
                  <div style={{ display: 'flex', gap: 10, flexWrap: 'wrap', marginTop: 14 }}>
                    <Link href={buildTierHref(tco.plan.tier)} className="btn btn--pink">
                      Start {tco.plan.name} <Icon name="arrow-right" />
                    </Link>
                    <Link href="/pricing" className="btn btn--ghost-plum">
                      Full Pricing Breakdown
                    </Link>
                  </div>
                </div>
                <div className="hp-tco-stats">
                  <div className="hp-stat">
                    <span>MEOW/ACC FLAT MONTHLY</span>
                    <strong>{formatUsdFromCents(tco.meowMonthlyCents)}</strong>
                  </div>
                  <div className="hp-stat">
                    <span>LEGACY PER-SEAT IDE</span>
                    <strong>{formatUsdFromCents(tco.legacyMonthlyCents)}</strong>
                  </div>
                  <div className="hp-stat hp-stat--ink">
                    <span>ESTIMATED ANNUAL SAVINGS</span>
                    <strong>{formatUsdFromCents(tco.annualSavingsCents)}/yr</strong>
                  </div>
                  <div className="hp-stat">
                    <span>EFFECTIVE PER SEAT</span>
                    <strong>{formatUsdFromCents(tco.effectivePerSeatCents, true)}</strong>
                  </div>
                </div>
              </div>
            </div>
          )}
        </div>
      </section>

      {/* GALXAI-Strategy Simple, Honest Flat-Org Pricing Section */}
      <section id="pricing" className="home-pricing" aria-labelledby="home-pricing-title">
        <div className="section-inner">
          <div className="hp-head">
            <h2 id="home-pricing-title" className="studio-h2">
              Free Classic in VS Code. $8/mo for the native macOS cockpit.
            </h2>
            <p className="studio-sub hp-sub">
              Run HEAV3NS-MICRO on your own silicon with 0% token markup. Upgrade to the signed
              Swift/AppKit Mac app to fund ongoing maintenance — or cover your whole team with one
              flat studio license.
            </p>

            {/* Monthly / Annual Pill Toggle */}
            <div className="hp-toggle" role="group" aria-label="Billing interval">
              <button
                type="button"
                aria-pressed={interval === 'monthly'}
                onClick={() => setInterval('monthly')}
              >
                Monthly
              </button>
              <button
                type="button"
                aria-pressed={interval === 'annual'}
                onClick={() => setInterval('annual')}
              >
                Annual <span className="hp-save-pill">Save 20%</span>
              </button>
            </div>

            <div className="hp-trust-pills" aria-label="Pricing guarantees">
              <span><Icon name="check" size={14} /> $0 Classic in VS Code forever</span>
              <span><Icon name="check" size={14} /> $8/mo annual Native Mac</span>
              <span><Icon name="check" size={14} /> 0% BYOK &amp; subscription markup</span>
            </div>
          </div>

          {/* 4-Tier Cards */}
          <div className="hp-grid">
            {plans.map((plan) => {
              const displayCents =
                interval === 'annual' ? plan.annual_monthly_price_cents : plan.monthly_price_cents;
              const perms = plan.native_permissions;
              const prevLabel = PREV_TIER_LABEL[plan.tier];
              const isClassic = plan.tier === 'solo';
              const perSeatAtCap =
                displayCents > 0 && perms.seat_limit > 1
                  ? formatUsdFromCents(Math.round(displayCents / perms.seat_limit), true)
                  : null;

              return (
                <article
                  key={plan.code}
                  className={`hp-card ${plan.highlighted ? 'hp-card--featured' : ''} ${isClassic ? 'hp-card--classic' : ''}`}
                >
                  <div>
                    <div className="hp-card__top">
                      <h3>{plan.name}</h3>
                      {plan.badge ? (
                        <span
                          className={`hp-badge ${plan.highlighted ? 'hp-badge--pink' : isClassic ? 'hp-badge--ultra' : ''}`}
                        >
                          {plan.badge}
                        </span>
                      ) : (
                        <span className="hp-badge">FREE FOREVER</span>
                      )}
                    </div>
                    <p className="hp-card__tagline">{plan.tagline}</p>

                    <div className="hp-price">
                      <span className="hp-price__val">{formatUsdFromCents(displayCents)}</span>
                      <span className="hp-price__unit">
                        /mo {interval === 'annual' && displayCents > 0 ? 'billed annually' : ''}
                      </span>
                    </div>

                    <div className="hp-price-sub">
                      {displayCents === 0 ? (
                        <span>No credit card required · Instant activation</span>
                      ) : interval === 'annual' ? (
                        <span>
                          {formatUsdFromCents(plan.annual_total_cents)}/yr · Save{' '}
                          {formatUsdFromCents(plan.annual_savings_cents)}/yr
                          {perSeatAtCap ? ` · ${perSeatAtCap}/seat at cap` : ''}
                        </span>
                      ) : (
                        <span>
                          Flat org license
                          {perSeatAtCap ? ` · ${perSeatAtCap}/seat at capacity` : ''}
                        </span>
                      )}
                    </div>
                    <p className="hp-card__compare">{plan.comparison_label}</p>

                    <div className="hp-specs">
                      <span>
                        {perms.seat_limit} seat{perms.seat_limit === 1 ? '' : 's'}
                      </span>
                      <span>
                        {isClassic ? 'VS Code + CLI' : `${perms.max_concurrent_workspaces} Mac Pods`}
                      </span>
                      <span>
                        {perms.critical_review_enabled
                          ? 'Swarm + Critical Review'
                          : perms.agent_swarm_enabled
                            ? 'Agent Swarm'
                            : 'Single-Agent'}
                      </span>
                    </div>

                    <div className="hp-feat-block">
                      {prevLabel && <p className="hp-prev-label">{prevLabel}</p>}
                      <ul className="hp-features">
                        {plan.features.map((feat) => (
                          <li key={feat}>
                            <span className="hp-check" aria-hidden="true">
                              <Icon name="check" size={14} />
                            </span>
                            <span>{feat}</span>
                          </li>
                        ))}
                      </ul>
                    </div>
                  </div>

                  <Link
                    href={buildTierHref(plan.tier)}
                    className={`hp-cta ${plan.highlighted ? 'hp-cta--primary' : ''}`}
                  >
                    <span>
                      {isSignedIn
                        ? onboardingIncomplete
                          ? `Activate ${plan.name}`
                          : `Manage ${plan.name}`
                        : plan.cta_label}
                    </span>
                    <Icon name="arrow-right" size={16} />
                  </Link>
                </article>
              );
            })}
          </div>

          {/* Editorial Craft Strip with Generated Still Life + Progressive Disclosure */}
          <div className="hp-disclosure">
            <div className="hp-disclosure__bar">
              <div className="hp-disclosure__pills">
                <span>Classic: $0 (VS Code)</span>
                <span>Native: $8/mo annual ($10/mo)</span>
                <span>Studio: $39/mo (15 seats)</span>
                <span>Enterprise: $249/mo (250 seats)</span>
                <span>Promos: MEOWFOUNDER · NATIVE20 · STUDIO20</span>
              </div>
              <div className="hp-disclosure__actions">
                <button
                  type="button"
                  aria-expanded={openTool === 'onboarding'}
                  className={openTool === 'onboarding' ? 'is-open' : ''}
                  onClick={() => setOpenTool(openTool === 'onboarding' ? 'none' : 'onboarding')}
                >
                  <span>How 3-Step Onboarding Works</span>
                  <Icon
                    name="chevron-down"
                    size={14}
                    style={{
                      transform: openTool === 'onboarding' ? 'rotate(180deg)' : undefined,
                      transition: 'transform 0.2s ease',
                    }}
                  />
                </button>
                <Link href="/pricing" className="hp-disclosure__link">
                  <span>Full Matrix &amp; Calculator</span>
                  <Icon name="arrow-right" size={14} />
                </Link>
              </div>
            </div>

            <div hidden={openTool !== 'onboarding'} className="hp-disclosure__panel">
              <div className="hp-onb-split">
                <ol className="hp-onb-steps">
                  <li>
                    <span className="hp-onb-num">1</span>
                    <div>
                      <strong>Create Account (/auth)</strong>
                      <p>
                        PBKDF2-salted signup with HttpOnly cookies. Your selected tier, billing
                        interval, and promo code carry straight into Stage 2.
                      </p>
                    </div>
                  </li>
                  <li>
                    <span className="hp-onb-num">2</span>
                    <div>
                      <strong>Activate Tier (/onboarding/plan)</strong>
                      <p>
                        Start free on Classic ($0 forever in MEOWACC-VS, no card), upgrade to
                        Native Mac ($8/mo annual), or activate flat-org Studio/Enterprise.
                      </p>
                    </div>
                  </li>
                  <li>
                    <span className="hp-onb-num">3</span>
                    <div>
                      <strong>Lock GL &amp; Sync Mac App (/onboarding/workspace)</strong>
                      <p>
                        Select an operating profile, configure optional GL cost centers &amp;
                        advisory spend alerts, and sync live seat &amp; posture permissions to
                        MEOWACC.
                      </p>
                    </div>
                  </li>
                </ol>
                <figure className="hp-still-frame">
                  <img
                    src="/studio/two-doors-classic-native.jpg"
                    alt="Architectural studio still life showing a cobalt ultramarine Classic stack and a machined aluminum Native Mac dial resting on a studio-pink plate, linked by one brushed-brass bar on travertine stone"
                    width={1344}
                    height={756}
                    loading="lazy"
                  />
                </figure>
              </div>
            </div>
          </div>
        </div>
      </section>

      {/* GALXAI-Strategy Categorized FAQ Section (100% DOM Parity with FAQPage JSON-LD) */}
      <section id="faq" className="home-faq" aria-labelledby="home-faq-title">
        <div className="section-inner">
          <div className="hp-head">
            <h2 id="home-faq-title" className="studio-h2">
              Frequently asked questions
            </h2>
            <p className="studio-sub hp-sub">
              Clear answers on flat-org pricing, 3-stage onboarding, FinOps accounting packets, and
              native Mac permissions.
            </p>

            <div className="hp-faq-tabs" role="tablist" aria-label="FAQ categories">
              {HOME_FAQ_CATEGORIES.map((cat) => (
                <button
                  key={cat.id}
                  type="button"
                  role="tab"
                  aria-selected={faqCategory === cat.id}
                  onClick={() => {
                    setFaqCategory(cat.id);
                    const first = HOME_FAQ_ITEMS.find(
                      (it) => cat.id === 'all' || it.category === cat.id,
                    );
                    setOpenFaqId(first?.id ?? null);
                  }}
                >
                  {cat.label}
                </button>
              ))}
            </div>
          </div>

          <div className="hp-faq-list">
            {HOME_FAQ_ITEMS.map((item) => {
              const matches = faqCategory === 'all' || item.category === faqCategory;
              const isOpen = openFaqId === item.id;
              const catLabel =
                HOME_FAQ_CATEGORIES.find((c) => c.id === item.category)?.label ?? '';

              return (
                <div key={item.id} hidden={!matches} className="hp-faq-item">
                  <button
                    id={`btn-${item.id}`}
                    type="button"
                    aria-expanded={isOpen}
                    aria-controls={`panel-${item.id}`}
                    className="hp-faq-q"
                    onClick={() => setOpenFaqId(isOpen ? null : item.id)}
                  >
                    <span className="hp-faq-q__text">
                      {faqCategory === 'all' && (
                        <span className="hp-faq-cat-pill">{catLabel}</span>
                      )}
                      <span>{item.q}</span>
                    </span>
                    <span className="hp-faq-chev" aria-hidden="true">
                      <Icon name="chevron-down" size={16} />
                    </span>
                  </button>
                  <div
                    id={`panel-${item.id}`}
                    role="region"
                    aria-labelledby={`btn-${item.id}`}
                    hidden={!isOpen}
                    className="hp-faq-a"
                  >
                    <div className="hp-faq-chips">
                      {item.takeaways.map((chip) => (
                        <span key={chip}><Icon name="check" size={12} /> {chip}</span>
                      ))}
                    </div>
                    <p>{item.a}</p>
                  </div>
                </div>
              );
            })}
          </div>

          {/* Warm Bottom Reassurance Bar (GALXAI Pattern) */}
          <div className="hp-reassure">
            <div>
              <p className="hp-reassure__title">
                Take your time — inspect the live benchmarks first, or start free whenever it feels
                right.
              </p>
              <p className="hp-reassure__sub">
                Free forever in VS Code (Classic · $0). Step up to Native Mac ($8/mo annual) or flat
                team plans anytime with zero lock-in.
              </p>
            </div>
            <div className="hp-reassure__actions">
              <Link href="/" className="btn btn--ghost-plum">
                Explore Tokenomics Rankings
              </Link>
              <Link href={primaryOnboardingHref} className="btn btn--pink">
                {isSignedIn
                  ? onboardingIncomplete
                    ? 'Resume Tier Onboarding'
                    : 'Open Intelligence Ops'
                  : 'Start Free Classic ($0)'}{' '}
                <Icon name="arrow-right" />
              </Link>
            </div>
          </div>

          {/* Split Visual Final CTA */}
          <div className="hp-split-cta">
            <div className="hp-split-cta__copy">
              <h3>Stop babysitting agents in a browser tab. Command them natively.</h3>
              <p>
                Begin free forever in VS Code with MEOWACC-VS Classic, upgrade to the signed Native
                Mac cockpit at $8/mo annual to fund zero-bloat craft, or cover your whole team on
                one flat Studio ledger.
              </p>
              <div className="hp-final-cta__actions" style={{ marginTop: 22 }}>
                <Link href={primaryOnboardingHref} className="btn btn--pink">
                  {isSignedIn
                    ? onboardingIncomplete
                      ? 'Continue Onboarding'
                      : 'Go to Intelligence Ops'
                    : 'Create Free Workspace'}{' '}
                  <Icon name="arrow-right" />
                </Link>
                <Link href="/harnesses" className="btn btn--ivory">
                  Explore Coding Harnesses
                </Link>
              </div>
            </div>
            <div className="hp-split-cta__media">
              <img
                src="/studio/studio-desk-cta.jpg"
                alt="Sunlit architectural studio desk with a silver MacBook Pro, blush ceramic cup, matte ultramarine notebook, and brass pen"
                width={1280}
                height={720}
                loading="lazy"
              />
            </div>
          </div>
        </div>
      </section>
    </>
  );
}
