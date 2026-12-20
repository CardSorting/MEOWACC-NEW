// [LAYER: UI]
'use client';

import Link from 'next/link';
import { useRouter } from 'next/navigation';
import { useCallback, useEffect, useState } from 'react';
import type { AccountTier } from '@/auth/types';
import { useAuthSession } from '@/auth/useAuthSession';
import {
  changeSubscriptionPlan,
  createBillingPortalSession,
  FALLBACK_BILLING_PLANS,
  formatUsdFromCents,
  getBillingPlans,
  getBillingSummary,
  isSafeCheckoutRedirect,
  subscribeToPlan,
  syncCheckoutSession,
  syncLiveSubscription,
  tierOrder,
} from '@/billing/client';
import type {
  BillingInterval,
  BillingPlanCatalogItem,
  OrgBillingSummary,
} from '@/billing/types';
import { AccountShell } from '@/components/account/AccountShell';

const PROMO_STORAGE_KEY = 'meowacc_billing_promo';

export function AccountBillingClient() {
  const router = useRouter();
  const auth = useAuthSession();
  const [plans, setPlans] = useState<BillingPlanCatalogItem[]>(FALLBACK_BILLING_PLANS);
  const [summary, setSummary] = useState<OrgBillingSummary | null>(null);
  const [interval, setInterval] = useState<BillingInterval>('annual');
  const [requestedTier, setRequestedTier] = useState<AccountTier | null>(null);
  const [intervalExplicitlyRequested, setIntervalExplicitlyRequested] = useState(false);
  const [promoInput, setPromoInput] = useState('');
  const [promoApplied, setPromoApplied] = useState('');
  const [busyKey, setBusyKey] = useState<string | null>(null);
  const [banner, setBanner] = useState<{ kind: 'success' | 'error' | 'info'; text: string } | null>(
    null,
  );

  const loadBilling = useCallback(async (preserveRequestedInterval = false) => {
    try {
      const [plansRes, summaryRes] = await Promise.all([
        getBillingPlans().catch(() => null),
        getBillingSummary().catch(() => null),
      ]);
      if (plansRes?.plans?.length) setPlans(plansRes.plans);
      if (summaryRes) {
        setSummary(summaryRes);
        if (!preserveRequestedInterval) {
          setInterval(summaryRes.billing.billing_interval);
        }
      }
    } catch {
      // ignore offline errors
    }
  }, []);

  useEffect(() => {
    if (typeof window === 'undefined') return;
    const params = new URLSearchParams(window.location.search);
    const reqPlan = (params.get('plan') ?? '').trim().toLowerCase();
    if (reqPlan === 'solo' || reqPlan === 'native' || reqPlan === 'studio' || reqPlan === 'enterprise') {
      setRequestedTier(reqPlan);
    }
    const reqInterval = (params.get('interval') ?? params.get('billing') ?? '').trim().toLowerCase();
    if (reqInterval === 'monthly' || reqInterval === 'annual') {
      setInterval(reqInterval);
      setIntervalExplicitlyRequested(true);
    }
    try {
      const savedPromo = window.sessionStorage.getItem(PROMO_STORAGE_KEY) ?? '';
      if (savedPromo) {
        setPromoInput(savedPromo);
        setPromoApplied(savedPromo);
      }
    } catch {
      // ignore storage errors
    }
  }, []);

  // Post-checkout return reconciliation (GALXAI checkout-session/sync pattern)
  useEffect(() => {
    if (auth.mode !== 'live' || !auth.session.authenticated) return;
    let active = true;
    const params =
      typeof window !== 'undefined' ? new URLSearchParams(window.location.search) : null;
    const checkoutState = params?.get('checkout');
    const sessionId = params?.get('session_id');
    const activatedParam = params?.get('activated');

    const run = async () => {
      if (checkoutState === 'success' && sessionId) {
        setBusyKey('sync');
        try {
          const synced = await syncCheckoutSession(sessionId);
          if (!active) return;
          setSummary(synced);
          setInterval(synced.billing.billing_interval);
          setBanner({
            kind: 'success',
            text: `Subscription active on ${synced.plan.name} (${synced.billing.billing_interval}). MEOWACC native permissions synced (${synced.native_permissions.seat_limit} seats · ${synced.native_permissions.max_concurrent_workspaces} windows).`,
          });
          await auth.refresh();
          router.replace('/account/billing');
          return;
        } catch (err) {
          if (active) {
            setBanner({
              kind: 'error',
              text: err instanceof Error ? err.message : 'Checkout sync failed',
            });
          }
        } finally {
          if (active) setBusyKey(null);
        }
      } else if (checkoutState === 'canceled') {
        setBanner({
          kind: 'info',
          text: 'Checkout was canceled before charging. Your current plan has not changed.',
        });
      } else if (activatedParam === 'solo') {
        setBanner({
          kind: 'success',
          text: 'Solo Maker ($0/mo) activated immediately.',
        });
      }
      await loadBilling(intervalExplicitlyRequested);
    };

    void run();
    return () => {
      active = false;
    };
  }, [
    auth.mode,
    auth.session.authenticated,
    auth.refresh,
    intervalExplicitlyRequested,
    loadBilling,
    router,
  ]);

  const handleApplyPromo = () => {
    const clean = promoInput.trim().toUpperCase();
    if (!clean) return;
    if (!/^[A-Z0-9_-]{3,32}$/.test(clean)) {
      setBanner({
        kind: 'error',
        text: 'Promo codes may only contain letters, numbers, hyphens, or underscores.',
      });
      return;
    }
    setPromoApplied(clean);
    setPromoInput(clean);
    try {
      window.sessionStorage.setItem(PROMO_STORAGE_KEY, clean);
    } catch {
      // ignore
    }
    setBanner({
      kind: 'success',
      text: `Promo code ${clean} attached — it will apply automatically at checkout.`,
    });
  };

  const handleClearPromo = () => {
    setPromoApplied('');
    setPromoInput('');
    try {
      window.sessionStorage.removeItem(PROMO_STORAGE_KEY);
    } catch {
      // ignore
    }
  };

  const handleCheckout = async (tier: AccountTier) => {
    setBanner(null);
    setBusyKey(`checkout:${tier}`);
    try {
      const res = await subscribeToPlan({
        plan: tier,
        interval,
        promo_code: promoApplied || undefined,
        success_url: '/account/billing?checkout=success&session_id={CHECKOUT_SESSION_ID}',
        cancel_url: '/account/billing?checkout=canceled',
        skip_finops: tier === 'solo',
      });
      if (res.activated && res.summary) {
        setSummary(res.summary);
        setBanner({
          kind: 'success',
          text: `Workspace activated on ${res.summary.plan.name}.`,
        });
        await auth.refresh();
        return;
      }
      if (res.checkout_url && isSafeCheckoutRedirect(res.checkout_url)) {
        if (res.checkout_url.startsWith('/')) {
          router.push(res.checkout_url);
        } else {
          window.location.assign(res.checkout_url);
        }
      }
    } catch (err) {
      setBanner({
        kind: 'error',
        text: err instanceof Error ? err.message : 'Unable to start checkout',
      });
    } finally {
      setBusyKey(null);
    }
  };

  const handleInPlaceSwitch = async (tier: AccountTier, nextInterval: BillingInterval) => {
    setBanner(null);
    setBusyKey(`switch:${tier}`);
    try {
      const updated = await changeSubscriptionPlan({
        plan: tier,
        interval: nextInterval,
        promo_code: promoApplied || undefined,
      });
      setSummary(updated);
      setInterval(updated.billing.billing_interval);
      setBanner({
        kind: 'success',
        text: `Plan updated to ${updated.plan.name} (${updated.billing.billing_interval}). Native Mac permissions updated live.`,
      });
      await auth.refresh();
    } catch (err) {
      setBanner({
        kind: 'error',
        text: err instanceof Error ? err.message : 'Unable to switch plan',
      });
    } finally {
      setBusyKey(null);
    }
  };

  const handlePortal = async (
    flow?: 'subscription_cancel' | 'subscription_resume' | 'payment_method_update',
  ) => {
    setBanner(null);
    setBusyKey(`portal:${flow ?? 'manage'}`);
    try {
      const res = await createBillingPortalSession({
        return_url: '/account/billing',
        flow,
      });
      if (res.mode !== 'simulated' && isSafeCheckoutRedirect(res.url)) {
        window.location.assign(res.url);
        return;
      }
      if (res.summary) {
        setSummary(res.summary);
      }
      setBanner({
        kind: 'info',
        text:
          flow === 'subscription_cancel'
            ? 'Subscription scheduled to cancel at the end of the current billing period.'
            : flow === 'subscription_resume'
              ? 'Subscription auto-renewal resumed.'
              : 'Billing portal preferences synced.',
      });
    } catch (err) {
      setBanner({
        kind: 'error',
        text: err instanceof Error ? err.message : 'Could not open billing portal',
      });
    } finally {
      setBusyKey(null);
    }
  };

  const handleSyncLive = async () => {
    setBanner(null);
    setBusyKey('sync-live');
    try {
      const synced = await syncLiveSubscription();
      setSummary(synced);
      setInterval(synced.billing.billing_interval);
      await auth.refresh();
      setBanner({
        kind: 'success',
        text: `Subscription & invoices reconciled (${synced.plan.name} · ${synced.billing.subscription_status.toUpperCase()}).`,
      });
    } catch (err) {
      setBanner({
        kind: 'error',
        text: err instanceof Error ? err.message : 'Unable to sync subscription with Stripe',
      });
    } finally {
      setBusyKey(null);
    }
  };

  const activeWs =
    auth.session.workspaces.find((w) => w.org_id === auth.session.active_org_id) ??
    auth.session.workspaces[0] ??
    null;
  const activeTier: AccountTier = summary?.billing.plan_tier ?? activeWs?.tier ?? 'solo';
  const hasPaidSub =
    summary?.billing.subscription_status === 'active' ||
    summary?.billing.subscription_status === 'trialing';
  const activeFinopsEnabled =
    typeof activeWs?.finops_enabled === 'boolean' ? activeWs.finops_enabled : activeTier !== 'solo';

  return (
    <>
      <AccountShell current="billing" mode={auth.mode} session={auth.session} />

      <div className="bill-main">
        {!auth.session.authenticated && auth.mode !== 'loading' ? (
          <div className="bill-panel">
            <h1>Sign in to manage workspace billing</h1>
            <p>
              Authenticate to subscribe, switch plans, apply launch promo codes, and view paid
              invoices synced to your organization GL.
            </p>
            <div style={{ display: 'flex', gap: 10, flexWrap: 'wrap' }}>
              <Link href="/auth" className="acct-action-btn acct-action-btn--primary">
                Sign In to MEOW/ACC →
              </Link>
              <Link href="/pricing" className="acct-action-btn">
                Compare Plans &amp; TCO
              </Link>
            </div>
          </div>
        ) : (
          <>
            {banner && (
              <div
                className={`bill-banner bill-banner--${banner.kind}`}
                role={banner.kind === 'error' ? 'alert' : 'status'}
              >
                <span>{banner.text}</span>
                <button
                  type="button"
                  onClick={() => setBanner(null)}
                  className="acct-action-btn"
                  style={{ padding: '4px 10px', fontSize: 12 }}
                >
                  Dismiss
                </button>
              </div>
            )}

            {/* Live Subscription Overview Plate */}
            <section className="bill-hero" aria-label="Active subscription overview">
              <div className="bill-hero__copy">
                <span className="bill-eyebrow">
                  {summary?.org_name ?? activeWs?.name ?? 'LOADING WORKSPACE…'}
                  {activeFinopsEnabled && (summary?.cost_center_code ?? activeWs?.cost_center_code)
                    ? ` · ${summary?.cost_center_code ?? activeWs?.cost_center_code}`
                    : activeTier === 'solo'
                      ? ' · FINOPS OPTIONAL'
                      : ''}
                </span>
                <h1>
                  {summary
                    ? summary.plan.name
                    : activeTier === 'solo'
                      ? 'Classic'
                      : activeTier === 'native'
                        ? 'Native'
                        : activeTier === 'enterprise'
                          ? 'Enterprise'
                          : 'Small Studio'}
                </h1>
                <p>
                  {summary ? (
                    <>
                      Status:{' '}
                      <strong style={{ textTransform: 'uppercase' }}>
                        {summary.billing.subscription_status}
                      </strong>{' '}
                      · {summary.seats_used} / {summary.seat_limit} seat
                      {summary.seat_limit === 1 ? '' : 's'} active ·{' '}
                      {summary.native_permissions.max_concurrent_workspaces} concurrent Mac windows
                      {' · '}
                      {summary.billing.cancel_at_period_end
                        ? 'Cancels at period end'
                        : summary.billing.current_period_end
                          ? `Renews ${new Date(summary.billing.current_period_end).toLocaleDateString()}`
                          : activeTier === 'solo'
                            ? 'Free forever · FinOps optional'
                            : 'No card lock-in'}
                    </>
                  ) : (
                    'Loading live workspace subscription details…'
                  )}
                </p>
              </div>

              <div style={{ display: 'flex', gap: 10, flexWrap: 'wrap', alignItems: 'center' }}>
                <span className="bill-badge bill-badge--pink">
                  {summary?.stripe.mode === 'live'
                    ? 'STRIPE LIVE'
                    : summary?.stripe.mode === 'test'
                      ? 'STRIPE TEST'
                      : 'CHECKOUT SANDBOX'}
                </span>
                <button
                  type="button"
                  className="acct-action-btn"
                  disabled={busyKey !== null}
                  onClick={() => void handleSyncLive()}
                >
                  {busyKey === 'sync-live' ? 'Syncing…' : 'Sync with Stripe'}
                </button>
                {hasPaidSub && !summary?.billing.cancel_at_period_end && (
                  <button
                    type="button"
                    className="acct-action-btn"
                    disabled={busyKey !== null}
                    onClick={() => void handlePortal('subscription_cancel')}
                  >
                    Schedule Cancel
                  </button>
                )}
                {summary?.billing.cancel_at_period_end && (
                  <button
                    type="button"
                    className="acct-action-btn acct-action-btn--primary"
                    disabled={busyKey !== null}
                    onClick={() => void handlePortal('subscription_resume')}
                  >
                    Resume Renewal
                  </button>
                )}
                <Link href="/ops/statements" className="acct-action-btn">
                  Quarterly GL Statements →
                </Link>
              </div>
            </section>

            {/* Promo Code Bar (GALXAI TierSelectionPanel Strategy) */}
            <div className="bill-promo-bar">
              <strong style={{ fontSize: 13 }}>Promo Code:</strong>
              <input
                type="text"
                className="bill-input"
                placeholder="MEOWFOUNDER · STUDIO20"
                value={promoInput}
                onChange={(e) => setPromoInput(e.target.value)}
                aria-label="Promotional code"
              />
              <button
                type="button"
                className="acct-action-btn"
                onClick={handleApplyPromo}
              >
                Apply Code
              </button>
              {promoApplied && (
                <>
                  <span className="bill-badge bill-badge--green">
                    ACTIVE: {promoApplied}
                  </span>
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
              <div
                className="bill-interval-toggle bill-interval-toggle--light"
                style={{ marginLeft: 'auto' }}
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
            </div>

            {/* Plan Switcher Grid */}
            <section className="bill-grid" aria-label="Manage subscription plan">
              {plans.map((plan) => {
                const isCurrentTier = activeTier === plan.tier;
                const isRequested = requestedTier === plan.tier && !isCurrentTier;
                const isSameInterval = summary?.billing.billing_interval === interval;
                const displayCents =
                  interval === 'annual'
                    ? plan.annual_monthly_price_cents
                    : plan.monthly_price_cents;

                return (
                  <article
                    key={plan.code}
                    className={`bill-card ${isRequested || isCurrentTier || plan.highlighted ? 'bill-card--featured' : ''}`}
                  >
                    <div>
                      <div className="bill-card__head">
                        <h2>{plan.name}</h2>
                        {isCurrentTier ? (
                          <span className="bill-badge bill-badge--green">ACTIVE</span>
                        ) : isRequested ? (
                          <span className="bill-badge bill-badge--pink">SELECTED</span>
                        ) : plan.badge ? (
                          <span className="bill-badge bill-badge--pink">{plan.badge}</span>
                        ) : null}
                      </div>

                      <div className="bill-price-row">
                        <span className="bill-price-val">
                          {formatUsdFromCents(displayCents)}
                        </span>
                        <span className="bill-price-unit">/mo</span>
                      </div>

                      <p className="bill-tagline">{plan.tagline}</p>

                      <div className="bill-specs-strip">
                        <span className="bill-spec-pill">
                          {plan.native_permissions.seat_limit} seats
                        </span>
                        <span className="bill-spec-pill">
                          {plan.native_permissions.max_concurrent_workspaces} windows
                        </span>
                        <span className="bill-spec-pill">
                          {plan.native_permissions.agent_swarm_enabled ? 'Swarm ON' : 'Single-Agent'}
                        </span>
                      </div>

                      <ul className="bill-features">
                        {plan.features.map((f) => (
                          <li key={f}>
                            <span className="bill-check" aria-hidden="true">
                              ✓
                            </span>
                            <span>{f}</span>
                          </li>
                        ))}
                      </ul>
                    </div>

                    {isCurrentTier && (plan.monthly_price_cents === 0 || isSameInterval) ? (
                      <button type="button" className="bill-cta" disabled>
                        Current Plan ({interval})
                      </button>
                    ) : isCurrentTier && !isSameInterval ? (
                      <button
                        type="button"
                        className="bill-cta bill-cta--primary"
                        disabled={busyKey !== null}
                        onClick={() => void handleInPlaceSwitch(plan.tier, interval)}
                      >
                        {busyKey === `switch:${plan.tier}`
                          ? 'Switching Interval…'
                          : `Switch to ${interval === 'annual' ? 'Annual (Save ~20%)' : 'Monthly'}`}
                      </button>
                    ) : plan.monthly_price_cents === 0 ? (
                      <button
                        type="button"
                        className="bill-cta"
                        disabled={busyKey !== null}
                        onClick={() => void handleCheckout('solo')}
                      >
                        {busyKey === 'checkout:solo'
                          ? 'Activating Solo…'
                          : 'Switch to Solo Maker ($0)'}
                      </button>
                    ) : hasPaidSub && tierOrder(plan.tier) !== tierOrder(activeTier) ? (
                      <button
                        type="button"
                        className="bill-cta bill-cta--primary"
                        disabled={busyKey !== null}
                        onClick={() => void handleInPlaceSwitch(plan.tier, interval)}
                      >
                        {busyKey === `switch:${plan.tier}`
                          ? 'Updating Plan…'
                          : tierOrder(plan.tier) > tierOrder(activeTier)
                            ? `Upgrade to ${plan.name} →`
                            : `Switch to ${plan.name}`}
                      </button>
                    ) : (
                      <button
                        type="button"
                        className="bill-cta bill-cta--primary"
                        disabled={busyKey !== null}
                        onClick={() => void handleCheckout(plan.tier)}
                      >
                        {busyKey === `checkout:${plan.tier}`
                          ? 'Opening Checkout…'
                          : `Subscribe to ${plan.name} →`}
                      </button>
                    )}
                  </article>
                );
              })}
            </section>

            {/* Invoices & Receipts Table */}
            <section className="bill-panel" aria-labelledby="invoices-heading">
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 12 }}>
                <div>
                  <span className="bill-eyebrow" style={{ color: 'var(--pink-600)' }}>
                    SUBSCRIPTION LEDGER
                  </span>
                  <h2 id="invoices-heading" style={{ fontSize: 22, marginTop: 4 }}>
                    Invoices &amp; Subscription Receipts
                  </h2>
                </div>
                <Link href="/pricing" className="acct-action-btn">
                  View Full Pricing Matrix
                </Link>
              </div>

              {!summary?.invoices?.length ? (
                <p style={{ fontSize: 13.5, color: 'rgba(51, 9, 31, 0.7)' }}>
                  No paid invoices yet. Upgrade to Small Studio or Enterprise to generate immutable
                  subscription receipts linked to your workspace GL cost center.
                </p>
              ) : (
                <div className="bill-table-wrap">
                  <table className="bill-table">
                    <thead>
                      <tr>
                        <th>Invoice ID</th>
                        <th>Description</th>
                        <th>Status</th>
                        <th>Paid</th>
                        <th>Date</th>
                        <th>Receipt</th>
                      </tr>
                    </thead>
                    <tbody>
                      {summary.invoices.map((inv) => (
                        <tr key={inv.invoice_id}>
                          <td className="mono">{inv.invoice_id}</td>
                          <td>{inv.description ?? `${inv.plan_tier} (${inv.billing_interval})`}</td>
                          <td>
                            <span className="bill-badge bill-badge--green">{inv.status}</span>
                          </td>
                          <td className="mono">
                            {formatUsdFromCents(inv.amount_paid_cents, true)}{' '}
                            {inv.currency.toUpperCase()}
                          </td>
                          <td className="mono">
                            {new Date(inv.created_at).toLocaleDateString()}
                          </td>
                          <td>
                            {inv.hosted_invoice_url &&
                            inv.hosted_invoice_url.startsWith('https://') ? (
                              <a
                                href={inv.hosted_invoice_url}
                                target="_blank"
                                rel="noreferrer"
                                className="acct-action-btn"
                                style={{ padding: '4px 10px', fontSize: 12 }}
                              >
                                View Receipt ↗
                              </a>
                            ) : (
                              <span style={{ opacity: 0.55, fontSize: 12 }}>Ledger Record</span>
                            )}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </section>
          </>
        )}
      </div>
    </>
  );
}
