// [LAYER: UI]
'use client';

import { useRouter } from 'next/navigation';
import { useEffect, useState } from 'react';
import type { AccountTier } from '@/auth/types';
import {
  FALLBACK_BILLING_PLANS,
  formatUsdFromCents,
  getBillingPlans,
  isSafeCheckoutRedirect,
  subscribeToPlan,
} from '@/billing/client';
import type {
  BillingInterval,
  BillingPlanCatalogItem,
  SubscribePlanResponse,
} from '@/billing/types';
import {
  loadOnboardingPromo,
  normalizePlanParam,
  ONBOARDING_ROUTES,
  saveOnboardingPromo,
} from '@/onboarding/routing';

export interface TierSelectionPanelProps {
  initialPlan?: string | null;
  initialInterval?: BillingInterval;
  initialPromoCode?: string | null;
  checkoutReturnPath?: string;
  checkoutCanceled?: boolean;
  onActivated: (res: SubscribePlanResponse, opts?: { skippedFinops?: boolean }) => void;
}

export function TierSelectionPanel({
  initialPlan,
  initialInterval = 'annual',
  initialPromoCode,
  checkoutReturnPath = ONBOARDING_ROUTES.plan,
  checkoutCanceled = false,
  onActivated,
}: TierSelectionPanelProps) {
  const router = useRouter();
  const [plans, setPlans] = useState<BillingPlanCatalogItem[]>(FALLBACK_BILLING_PLANS);
  const [interval, setInterval] = useState<BillingInterval>(initialInterval);
  const [selectedTier, setSelectedTier] = useState<AccountTier>(() =>
    normalizePlanParam(initialPlan),
  );
  const [promoCode, setPromoCode] = useState<string>(() => loadOnboardingPromo(initialPromoCode));
  const [promoApplied, setPromoApplied] = useState<string>(() =>
    loadOnboardingPromo(initialPromoCode),
  );
  const [promoOpen, setPromoOpen] = useState<boolean>(() =>
    Boolean(loadOnboardingPromo(initialPromoCode)),
  );
  const [busyTier, setBusyTier] = useState<AccountTier | null>(null);
  const [error, setError] = useState<string | null>(null);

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

  const handleApplyPromo = () => {
    const clean = promoCode.trim().toUpperCase();
    if (!clean) return;
    if (!/^[A-Z0-9_-]{3,32}$/.test(clean)) {
      setError('Promo codes may only contain letters, numbers, hyphens, or underscores.');
      return;
    }
    setError(null);
    setPromoApplied(clean);
    setPromoCode(clean);
    saveOnboardingPromo(clean);
    if (clean === 'STUDIO20') {
      setSelectedTier('studio');
    } else if (clean === 'NATIVE20') {
      setSelectedTier('native');
    }
  };

  const handleClearPromo = () => {
    setPromoApplied('');
    setPromoCode('');
    saveOnboardingPromo('');
  };

  const handleActivate = async (tier: AccountTier, skipFinops = false) => {
    setError(null);
    setBusyTier(tier);
    setSelectedTier(tier);
    try {
      const sep = checkoutReturnPath.includes('?') ? '&' : '?';
      const successUrl = `${checkoutReturnPath}${sep}checkout=success&session_id={CHECKOUT_SESSION_ID}`;
      const cancelUrl = `${checkoutReturnPath}${sep}checkout=canceled`;
      const res = await subscribeToPlan({
        plan: tier,
        interval,
        promo_code: tier === 'solo' ? undefined : promoApplied || undefined,
        success_url: successUrl,
        cancel_url: cancelUrl,
        skip_finops: tier === 'solo' ? skipFinops : false,
      });

      if (res.activated) {
        onActivated(res, { skippedFinops: tier === 'solo' && skipFinops });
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
      onActivated(res, { skippedFinops: tier === 'solo' && skipFinops });
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Unable to activate selected tier');
    } finally {
      setBusyTier(null);
    }
  };

  return (
    <div className="onb-tier-panel">
      {checkoutCanceled && (
        <div className="bill-banner bill-banner--info" role="status">
          <span>
            Checkout was canceled before charging. Choose a paid plan again or start immediately on
            Classic ($0 forever in MEOWACC-VS — no card required).
          </span>
        </div>
      )}

      {error && (
        <div className="bill-banner bill-banner--error" role="alert">
          <span>{error}</span>
        </div>
      )}

      {/* Billing interval + collapsible promo drawer */}
      <div className="onb-controls-row">
        <div
          className="bill-interval-toggle bill-interval-toggle--light"
          role="group"
          aria-label="Billing interval"
        >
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

        <button
          type="button"
          className="acct-action-btn"
          style={{ padding: '7px 12px', fontSize: 12 }}
          onClick={() => setPromoOpen((v) => !v)}
        >
          {promoApplied ? `Promo: ${promoApplied}` : promoOpen ? 'Hide Promo Code' : 'Have a Promo Code?'}
        </button>
      </div>

      {promoOpen && (
        <div className="bill-promo-bar">
          <input
            type="text"
            className="bill-input"
            placeholder="MEOWFOUNDER · NATIVE20 · STUDIO20"
            value={promoCode}
            onChange={(e) => setPromoCode(e.target.value)}
            aria-label="Onboarding promo code"
          />
          <button type="button" className="acct-action-btn" onClick={handleApplyPromo}>
            Apply
          </button>
          {promoApplied && (
            <>
              <span className="bill-badge bill-badge--green">{promoApplied} READY</span>
              <button
                type="button"
                className="acct-action-btn"
                style={{ padding: '4px 10px', fontSize: 12 }}
                onClick={handleClearPromo}
              >
                Clear
              </button>
            </>
          )}
        </div>
      )}

      {/* Tier selection cards */}
      <div className="onb-tier-list" role="list" aria-label="Available MEOW/ACC tiers">
        {plans.map((plan) => {
          const isSelected = selectedTier === plan.tier;
          const displayCents =
            interval === 'annual' ? plan.annual_monthly_price_cents : plan.monthly_price_cents;
          const perms = plan.native_permissions;

          return (
            <div
              key={plan.code}
              role="listitem"
              className={`onb-tier-card ${isSelected ? 'onb-tier-card--selected' : ''}`}
              onClick={() => setSelectedTier(plan.tier)}
            >
              <div className="onb-tier-card__top">
                <div>
                  <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                    <h3 style={{ fontSize: 17, fontWeight: 700 }}>{plan.name}</h3>
                    {plan.badge && (
                      <span
                        className={`bill-badge ${plan.highlighted ? 'bill-badge--pink' : ''}`}
                      >
                        {plan.badge}
                      </span>
                    )}
                  </div>
                  <p style={{ fontSize: 12.5, color: 'rgba(51, 9, 31, 0.72)', marginTop: 4 }}>
                    {plan.tagline}
                  </p>
                </div>

                <div style={{ textAlign: 'right', flexShrink: 0 }}>
                  <div
                    style={{
                      fontFamily: 'var(--font-studio)',
                      fontSize: 26,
                      fontWeight: 800,
                      fontVariantNumeric: 'tabular-nums',
                    }}
                  >
                    {formatUsdFromCents(displayCents)}
                    <span style={{ fontSize: 12, fontWeight: 500, opacity: 0.7 }}>/mo</span>
                  </div>
                  <div
                    style={{
                      fontFamily: 'var(--font-mono)',
                      fontSize: 11,
                      color: 'var(--pink-600)',
                    }}
                  >
                    {plan.monthly_price_cents === 0
                      ? 'No card required'
                      : interval === 'annual'
                        ? `${formatUsdFromCents(plan.annual_total_cents)}/yr`
                        : 'Billed monthly'}
                  </div>
                </div>
              </div>

              <div className="bill-specs-strip" style={{ marginTop: 10 }}>
                <span className="bill-spec-pill">
                  {perms.seat_limit} seat{perms.seat_limit === 1 ? '' : 's'}
                </span>
                <span className="bill-spec-pill">
                  {perms.max_concurrent_workspaces} Mac windows
                </span>
                <span className="bill-spec-pill">
                  {perms.agent_swarm_enabled ? 'Agent Swarm ON' : 'Single-Agent'}
                </span>
                {perms.critical_review_enabled && (
                  <span className="bill-spec-pill">Critical Review</span>
                )}
                <span className="bill-spec-pill">
                  {plan.tier === 'solo' || plan.tier === 'native' ? 'FinOps optional' : 'Team FinOps & GL'}
                </span>
                <span className="bill-spec-pill">0% BYOK markup</span>
              </div>

              <div style={{ marginTop: 14, display: 'flex', flexDirection: 'column', gap: 8 }}>
                <button
                  type="button"
                  disabled={busyTier !== null}
                  onClick={(e) => {
                    e.stopPropagation();
                    void handleActivate(plan.tier, plan.tier === 'solo');
                  }}
                  className={`bill-cta ${isSelected || plan.highlighted ? 'bill-cta--primary' : ''}`}
                >
                  {busyTier === plan.tier
                    ? plan.monthly_price_cents === 0
                      ? 'Starting Solo Workspace…'
                      : 'Opening Checkout…'
                    : plan.monthly_price_cents === 0
                      ? 'Start Coding Free ($0/mo) — Skip FinOps →'
                      : `Continue with ${plan.name} →`}
                </button>
                {plan.tier === 'solo' && (
                  <button
                    type="button"
                    disabled={busyTier !== null}
                    className="onb-tier-secondary-btn"
                    onClick={(e) => {
                      e.stopPropagation();
                      void handleActivate('solo', false);
                    }}
                  >
                    Or activate Solo &amp; configure optional personal FinOps →
                  </button>
                )}
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}
