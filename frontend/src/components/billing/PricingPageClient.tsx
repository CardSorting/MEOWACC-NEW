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

const PRICING_FAQS: Array<{ question: string; answer: string }> = [
  {
    question: 'Is Solo Maker really $0/month with no FinOps or credit card required?',
    answer:
      'Yes. Sign in and launch MEOWACC on Solo Maker ($0/mo) with 1 seat, 2 concurrent workspaces, personal Usage & Insights, and 0% BYOK markup—no card, no GL cost center, and no spend cap required. Personal FinOps is completely opt-in if you ever want it.',
  },
  {
    question: 'Why flat org-tier pricing instead of $40/seat/month?',
    answer:
      'Per-seat AI IDE contracts penalize studios for giving engineers, leads, and finance auditors visibility. Small Studio ($39/mo annual) covers up to 15 seats flat ($2.60/seat at capacity) and Enterprise ($249/mo annual) covers up to 250 seats ($1.00/seat at capacity).',
  },
  {
    question: 'Does MEOW/ACC charge any markup on OpenAI, Anthropic, or Gemini BYOK keys?',
    answer:
      'No—0% markup on every plan. You pay providers directly while MEOW/ACC measures cost-per-completed-task, surfaces idle seats, and packages SHA-256-signed quarterly OPEX accounting statements.',
  },
  {
    question: 'How fast do plan upgrades unlock features inside the native MEOWACC Mac app?',
    answer:
      'Immediately upon checkout completion. MEOW/ACC updates your organization seat limit and canonical native permissions (concurrent windows, execution postures, Agent Swarm, Swarm Radar, and Critical Review), and your Mac app syncs live via its entitlement heartbeat.',
  },
  {
    question: 'Can we downgrade or cancel without calling enterprise sales?',
    answer:
      'Yes. Every plan—including Enterprise—is self-serve with zero lock-in contracts. Reclaim excess seats in /ops/seats if moving to a smaller seat ceiling, and switch plans or schedule cancellation anytime from /account/billing.',
  },
];

export function PricingPageClient() {
  const router = useRouter();
  const auth = useAuthSession();
  const [interval, setInterval] = useState<BillingInterval>('annual');
  const [plans, setPlans] = useState<BillingPlanCatalogItem[]>(FALLBACK_BILLING_PLANS);
  const [stripeMode, setStripeMode] = useState<string>('simulated');
  const [teamSeats, setTeamSeats] = useState<number>(10);
  const [openFaq, setOpenFaq] = useState<number | null>(0);
  const [busyTier, setBusyTier] = useState<AccountTier | null>(null);
  const [error, setError] = useState<string | null>(null);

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
    teamSeats <= 1 ? 'solo' : teamSeats <= 15 ? 'studio' : 'enterprise';

  const tcoCalc = useMemo(() => {
    const plan = plans.find((p) => p.tier === recommendedTcoTier) ?? plans[1] ?? FALLBACK_BILLING_PLANS[1];
    const meowMonthlyCents =
      interval === 'annual' ? plan.annual_monthly_price_cents : plan.monthly_price_cents;
    const legacySeatCents =
      recommendedTcoTier === 'solo' ? 2000 : recommendedTcoTier === 'studio' ? 3900 : 4900;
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
      {/* Hero */}
      <section className="bill-hero" aria-label="Pricing overview">
        <div className="bill-hero__copy">
          <span className="bill-eyebrow">
            TRANSPARENT FLAT-ORG PRICING · 0% BYOK MARKUP · ZERO ENTERPRISE LOCK-IN
          </span>
          <h1>Start at $0/month. Scale your entire studio without per-seat tax.</h1>
          <p>
            One flat workspace license unlocks synced MEOWACC desktop capabilities, Agent Swarm,
            brokered Pro Desk model rankings, and SHA-256-signed quarterly OPEX accounting
            packets—from 1 solo maker to 250-seat engineering organizations.
          </p>
        </div>

        <div className="bill-hero__right">
          <figure className="bill-hero__still">
            <img
              src="/studio/pricing-editorial-still.jpg"
              alt="Minimalist architectural studio still life representing transparent flat-org pricing"
              width={640}
              height={360}
            />
          </figure>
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
            Annual (Save ~20%)
          </button>
        </div>
        </div>
      </section>

      {error && (
        <div className="bill-banner bill-banner--error" role="alert">
          <span>{error}</span>
          <Link href="/account/billing" className="acct-action-btn">
            Open Account Billing →
          </Link>
        </div>
      )}

      {/* 3-Tier Cards */}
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

          return (
            <article
              key={plan.code}
              className={`bill-card ${plan.highlighted ? 'bill-card--featured' : ''}`}
            >
              <div>
                <div className="bill-card__head">
                  <h2>{plan.name}</h2>
                  {isCurrent ? (
                    <span className="bill-badge bill-badge--green">CURRENT PLAN</span>
                  ) : plan.badge ? (
                    <span
                      className={`bill-badge ${plan.highlighted ? 'bill-badge--pink' : ''}`}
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
                      : `Flat team license · Or ${formatUsdFromCents(plan.annual_monthly_price_cents)}/mo billed annually`}
                </div>

                <p className="bill-tagline">{plan.tagline}</p>
                <p className="bill-compare">{plan.comparison_label}</p>

                <div className="bill-specs-strip" aria-label="Synced desktop capabilities">
                  <span className="bill-spec-pill">
                    {perms.seat_limit} seat{perms.seat_limit === 1 ? '' : 's'}
                  </span>
                  <span className="bill-spec-pill">
                    {perms.max_concurrent_workspaces} windows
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
                        ✓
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
                {busyTier === plan.tier
                  ? 'Preparing Checkout…'
                  : isCurrent
                    ? `Manage ${plan.name} →`
                    : auth.session.authenticated
                      ? plan.monthly_price_cents === 0
                        ? 'Switch to Solo ($0/mo)'
                        : `Checkout ${plan.name} →`
                      : `${plan.cta_label} →`}
              </button>
            </article>
          );
        })}
      </section>

      {/* Interactive Team TCO Savings Calculator (GALXAI Strategy) */}
      <section className="bill-panel" aria-labelledby="tco-heading">
        <div>
          <span className="bill-eyebrow" style={{ color: 'var(--pink-600)' }}>
            INTERACTIVE TCO BENCHMARK
          </span>
          <h2 id="tco-heading" style={{ fontSize: 24, marginTop: 4 }}>
            Flat-Org Pricing vs. Legacy Per-Seat AI IDE Contracts
          </h2>
        </div>

        <div className="bill-tco-grid">
          <div className="bill-slider-row">
            <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8, marginBottom: 4 }}>
              {[
                { seats: 1, label: '1 · Solo' },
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
                Start {tcoCalc.plan.name} ({formatUsdFromCents(tcoCalc.meowMonthlyCents)}/mo) →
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
          <span className="bill-eyebrow" style={{ color: 'var(--pink-600)' }}>
            LIVE SYNCED PERMISSIONS MATRIX
          </span>
          <h2 id="matrix-heading" style={{ fontSize: 22, marginTop: 4 }}>
            Exact MEOWACC &amp; FinOps Capabilities by Tier
          </h2>
        </div>

        <div className="bill-table-wrap">
          <table className="bill-table">
            <thead>
              <tr>
                <th>Capability</th>
                <th>Solo Maker ($0)</th>
                <th>Small Studio ($39–$49)</th>
                <th>Enterprise ($249–$299)</th>
              </tr>
            </thead>
            <tbody>
              <tr>
                <td>Active Team Seats Included</td>
                <td className="mono">1 seat</td>
                <td className="mono">Up to 15 seats</td>
                <td className="mono">Up to 250 seats</td>
              </tr>
              <tr>
                <td>Concurrent MEOWACC Windows</td>
                <td className="mono">2 windows</td>
                <td className="mono">6 windows</td>
                <td className="mono">32 windows</td>
              </tr>
              <tr>
                <td>Execution Postures</td>
                <td>Plan, Ask, Accept Edits</td>
                <td>+ Auto-Review</td>
                <td>+ Full Access (cap-guarded)</td>
              </tr>
              <tr>
                <td>Agent Swarm, Specialists &amp; Swarm Radar</td>
                <td>Single-Agent</td>
                <td>Included</td>
                <td>Included + Critical Review</td>
              </tr>
              <tr>
                <td>BYOK LLM Token Markup</td>
                <td className="mono">0%</td>
                <td className="mono">0%</td>
                <td className="mono">0%</td>
              </tr>
              <tr>
                <td>FinOps Guardrails, Finance Seats &amp; GL OPEX Statements</td>
                <td>Optional (off by default — zero GL setup)</td>
                <td>Quarterly &amp; Annual SHA-256</td>
                <td>Multi-Dept GL + Priority SLA</td>
              </tr>
            </tbody>
          </table>
        </div>
        <p style={{ fontSize: 12, color: 'rgba(51, 9, 31, 0.62)', fontFamily: 'var(--font-mono)' }}>
          Checkout engine mode: {stripeMode === 'live' ? 'Live Stripe Checkout' : 'Interactive Local / Stripe-Ready Checkout'} · Promo codes accepted at checkout (MEOWFOUNDER, STUDIO20, HEAV3NSVIP).
        </p>
      </section>

      {/* FAQ Accordion */}
      <section aria-labelledby="faq-heading">
        <h2 id="faq-heading" style={{ fontSize: 24, marginBottom: 14 }}>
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
                  <span aria-hidden="true">{expanded ? '−' : '+'}</span>
                </button>
                <div className="bill-faq__ans" hidden={!expanded}>
                  {item.answer}
                </div>
              </div>
            );
          })}
        </div>
      </section>

      {/* Split Visual CTA (GALXAI Pattern) */}
      <section className="bill-split-cta" aria-label="Start workspace onboarding">
        <div className="bill-split-cta__copy">
          <span className="bill-eyebrow">WHENEVER YOU&apos;RE READY</span>
          <h2 style={{ fontSize: 'clamp(22px, 3vw, 32px)', marginTop: 6, color: 'var(--ivory)' }}>
            Start free on Solo ($0/mo) and scale on one flat org ledger.
          </h2>
          <p style={{ fontSize: 14.5, lineHeight: 1.6, opacity: 0.8, marginTop: 10 }}>
            Complete the 3-stage onboarding in under two minutes—zero credit card on Solo, zero
            BYOK markup, and instant permission sync to MEOWACC.
          </p>
          <div style={{ display: 'flex', gap: 10, flexWrap: 'wrap', marginTop: 18 }}>
            <button
              type="button"
              className="acct-action-btn acct-action-btn--primary"
              onClick={() => void handleChoosePlan('solo')}
            >
              Start Free on Solo ($0/mo) →
            </button>
            <Link href="/harnesses" className="acct-action-btn">
              Explore Coding Harnesses
            </Link>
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
