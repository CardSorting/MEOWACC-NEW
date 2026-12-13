// [LAYER: UI]
'use client';

import Link from 'next/link';
import { useRouter } from 'next/navigation';
import { useEffect, useState } from 'react';
import {
  FALLBACK_BILLING_PLANS,
  formatUsdFromCents,
  getCheckoutSession,
  isSafeCheckoutRedirect,
  syncCheckoutSession,
} from '@/billing/client';
import type { BillingCheckoutSession } from '@/billing/types';

export function CheckoutPageClient() {
  const router = useRouter();
  const [sessionId, setSessionId] = useState<string>('');
  const [session, setSession] = useState<BillingCheckoutSession | null>(null);
  const [loading, setLoading] = useState(true);
  const [confirming, setConfirming] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (typeof window === 'undefined') return;
    const params = new URLSearchParams(window.location.search);
    const sid = params.get('session_id')?.trim() ?? '';
    setSessionId(sid);
    if (!sid) {
      setLoading(false);
      setError('Missing checkout session_id. Start checkout from Pricing or Account Billing.');
      return;
    }
    let active = true;
    void getCheckoutSession(sid)
      .then((res) => {
        if (active) {
          setSession(res);
          setLoading(false);
        }
      })
      .catch((err) => {
        if (active) {
          setError(err instanceof Error ? err.message : 'Unable to load checkout session');
          setLoading(false);
        }
      });
    return () => {
      active = false;
    };
  }, []);

  const planInfo =
    FALLBACK_BILLING_PLANS.find((p) => p.tier === session?.target_tier) ??
    FALLBACK_BILLING_PLANS[1];

  const resolveRedirectPath = (rawUrl: string | undefined, fallback: string): string => {
    if (!rawUrl) return fallback;
    const replaced = rawUrl.replace('{CHECKOUT_SESSION_ID}', encodeURIComponent(sessionId));
    if (!isSafeCheckoutRedirect(replaced)) return fallback;
    if (replaced.startsWith('/')) return replaced;
    try {
      const parsed = new URL(replaced);
      if (typeof window !== 'undefined' && parsed.origin === window.location.origin) {
        return `${parsed.pathname}${parsed.search}${parsed.hash}`;
      }
    } catch {
      return fallback;
    }
    return fallback;
  };

  const handleConfirm = async () => {
    if (!sessionId) return;
    setConfirming(true);
    setError(null);
    try {
      await syncCheckoutSession(sessionId);
      const nextPath = resolveRedirectPath(
        session?.success_url,
        `/account/billing?checkout=success&session_id=${encodeURIComponent(sessionId)}`,
      );
      router.push(nextPath);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to complete checkout');
      setConfirming(false);
    }
  };

  return (
    <div className="bill-main">
      <div className="checkout-card">
        <div className="checkout-card__head">
          <div>
            <span className="bill-eyebrow">MEOW/ACC SUBSCRIPTION CHECKOUT</span>
            <h1 style={{ fontSize: 26, marginTop: 4 }}>Confirm Your Workspace Plan</h1>
          </div>
          <span className="bill-badge bill-badge--pink">
            {session?.mode === 'live'
              ? 'STRIPE LIVE'
              : session?.mode === 'local_sandbox'
                ? 'LOCAL CHECKOUT SANDBOX'
                : 'STRIPE CHECKOUT'}
          </span>
        </div>

        <div className="checkout-card__body">
          {loading ? (
            <p>Loading checkout order summary…</p>
          ) : error && !session ? (
            <div className="bill-banner bill-banner--error" role="alert">
              <span>{error}</span>
              <Link href="/pricing" className="acct-action-btn">
                Back to Pricing
              </Link>
            </div>
          ) : session ? (
            <>
              {error && (
                <div className="bill-banner bill-banner--error" role="alert">
                  <span>{error}</span>
                </div>
              )}

              <div>
                <div className="checkout-line">
                  <span>Plan</span>
                  <strong>{planInfo.name}</strong>
                </div>
                <div className="checkout-line">
                  <span>Billing Cycle</span>
                  <strong style={{ textTransform: 'capitalize' }}>
                    {session.billing_interval}
                  </strong>
                </div>
                <div className="checkout-line">
                  <span>Synced Desktop Entitlements</span>
                  <span style={{ fontFamily: 'var(--font-mono)', fontSize: 12 }}>
                    {planInfo.native_permissions.seat_limit} seats ·{' '}
                    {planInfo.native_permissions.max_concurrent_workspaces} windows ·{' '}
                    {planInfo.native_permissions.agent_swarm_enabled ? 'Swarm ON' : 'Single-Agent'}
                  </span>
                </div>
                <div className="checkout-line">
                  <span>Subtotal</span>
                  <span style={{ fontFamily: 'var(--font-mono)' }}>
                    {formatUsdFromCents(session.base_amount_cents, true)}
                  </span>
                </div>
                {session.discount_cents > 0 && (
                  <div className="checkout-line" style={{ color: '#0b6e42' }}>
                    <span>Promo Code ({session.promo_code})</span>
                    <span style={{ fontFamily: 'var(--font-mono)', fontWeight: 700 }}>
                      −{formatUsdFromCents(session.discount_cents, true)}
                    </span>
                  </div>
                )}
                <div className="checkout-line checkout-line--total">
                  <span>Total Due Today ({session.currency.toUpperCase()})</span>
                  <span style={{ fontFamily: 'var(--font-mono)' }}>
                    {formatUsdFromCents(session.final_amount_cents, true)}
                  </span>
                </div>
              </div>

              <div className="bill-banner bill-banner--info">
                <span>
                  Completing checkout immediately updates your organization tier, seat limit, and
                  HEAV3NS-CODE native Mac permissions, and generates a paid invoice receipt.
                </span>
              </div>

              <div style={{ display: 'flex', gap: 12, flexWrap: 'wrap' }}>
                <button
                  type="button"
                  className="bill-cta bill-cta--primary"
                  style={{ flex: 1 }}
                  disabled={confirming || session.status === 'complete'}
                  onClick={() => void handleConfirm()}
                >
                  {session.status === 'complete'
                    ? 'Subscription Already Activated'
                    : confirming
                      ? 'Activating Subscription & Syncing Permissions…'
                      : `Confirm & Pay ${formatUsdFromCents(session.final_amount_cents, true)} →`}
                </button>
                <Link
                  href={resolveRedirectPath(session.cancel_url, '/account/billing?checkout=canceled')}
                  className="bill-cta"
                  style={{ width: 'auto', minWidth: 140 }}
                >
                  Cancel
                </Link>
              </div>
            </>
          ) : null}
        </div>
      </div>
    </div>
  );
}
