// [LAYER: UI]
import type { AccountTier } from '@/auth/types';
import type {
  BillingCheckoutSession,
  BillingInterval,
  BillingPlanCatalogItem,
  BillingPlansResponse,
  BillingSessionUrlResponse,
  OrgBillingSummary,
  SubscribePlanResponse,
} from './types';

export const ALLOWED_STRIPE_HOSTS = new Set([
  'checkout.stripe.com',
  'billing.stripe.com',
  'connect.stripe.com',
]);

export function isTrustedStripeUrl(raw: string): boolean {
  try {
    const parsed = new URL(raw);
    return parsed.protocol === 'https:' && ALLOWED_STRIPE_HOSTS.has(parsed.hostname.toLowerCase());
  } catch {
    return false;
  }
}

export function isSafeCheckoutRedirect(raw: string): boolean {
  const trimmed = raw.trim();
  if (!trimmed) return false;
  if (trimmed.startsWith('/') && !trimmed.startsWith('//')) return true;
  if (isTrustedStripeUrl(trimmed)) return true;
  if (typeof window !== 'undefined') {
    try {
      const parsed = new URL(trimmed);
      return parsed.origin === window.location.origin;
    } catch {
      return false;
    }
  }
  return false;
}

export function tierOrder(tier?: AccountTier | null): number {
  switch (tier) {
    case 'solo':
      return 0;
    case 'studio':
      return 1;
    case 'enterprise':
      return 2;
    default:
      return 0;
  }
}

export function formatUsdFromCents(cents: number, showDecimals = false): string {
  const dollars = cents / 100;
  return new Intl.NumberFormat('en-US', {
    style: 'currency',
    currency: 'USD',
    minimumFractionDigits: showDecimals ? 2 : cents % 100 === 0 ? 0 : 2,
    maximumFractionDigits: 2,
  }).format(dollars);
}

export const FALLBACK_BILLING_PLANS: BillingPlanCatalogItem[] = [
  {
    tier: 'solo',
    code: 'solo',
    name: 'Solo Maker',
    tagline: 'Start free with zero card required — 0% BYOK token markup forever.',
    monthly_price_cents: 0,
    annual_monthly_price_cents: 0,
    annual_total_cents: 0,
    annual_savings_cents: 0,
    byok_markup_bps: 0,
    comparison_label: 'vs Cursor Pro ($20/mo) & Copilot Pro ($19/mo)',
    badge: null,
    highlighted: false,
    self_serve: true,
    cta_label: 'Start Free ($0/mo)',
    features: [
      '1 active seat & 2 concurrent MEOWACC workspaces',
      '0% markup on OpenAI, Anthropic, and Gemini BYOK keys',
      'Plan, Ask & Accept-Edits execution postures with Turn Undo',
      'Personal Usage & Insights — FinOps observability & alerts optional (zero GL setup)',
    ],
    native_permissions: {
      tier: 'solo',
      tier_label: 'Solo Maker',
      seat_limit: 1,
      max_concurrent_workspaces: 2,
      allowed_postures: ['plan', 'ask', 'accept_edits'],
      agent_swarm_enabled: false,
      specialist_teams_enabled: false,
      critical_review_enabled: false,
      swarm_radar_enabled: false,
      pro_desk_rankings: true,
      can_manage_seats: true,
      can_manage_budgets: true,
      can_view_statements: true,
      can_rotate_desk_key: true,
      org_guardrails_enforced: false,
    },
  },
  {
    tier: 'studio',
    code: 'studio',
    name: 'Small Studio',
    tagline: 'Flat team pricing for up to 15 seats — unlock Agent Swarm & FinOps.',
    monthly_price_cents: 4900,
    annual_monthly_price_cents: 3900,
    annual_total_cents: 46800,
    annual_savings_cents: 12000,
    byok_markup_bps: 0,
    comparison_label: 'vs Per-Seat AI IDE Teams ($39/seat/mo = $585/mo for 15 seats)',
    badge: 'MOST POPULAR',
    highlighted: true,
    self_serve: true,
    cta_label: 'Upgrade to Small Studio',
    features: [
      'Up to 15 team seats & 6 concurrent workspaces ($2.60/seat/mo at capacity)',
      'Agent Swarm, Specialist Teams, Swarm Radar & Auto-Review posture',
      'Pro Desk brokered model rankings & Org Cost Analyzer',
      'Advisory spend alerts, idle-seat reclamation & SHA-256 quarterly GL statements',
    ],
    native_permissions: {
      tier: 'studio',
      tier_label: 'Small Studio',
      seat_limit: 15,
      max_concurrent_workspaces: 6,
      allowed_postures: ['plan', 'ask', 'accept_edits', 'auto_review'],
      agent_swarm_enabled: true,
      specialist_teams_enabled: true,
      critical_review_enabled: false,
      swarm_radar_enabled: true,
      pro_desk_rankings: true,
      can_manage_seats: true,
      can_manage_budgets: true,
      can_view_statements: true,
      can_rotate_desk_key: true,
      org_guardrails_enforced: false,
    },
  },
  {
    tier: 'enterprise',
    code: 'enterprise',
    name: 'Enterprise',
    tagline: 'Flat org-wide license for up to 250 seats—zero per-seat tax or sales lock-in.',
    monthly_price_cents: 29900,
    annual_monthly_price_cents: 24900,
    annual_total_cents: 298800,
    annual_savings_cents: 60000,
    byok_markup_bps: 0,
    comparison_label: 'vs Legacy Enterprise AI Contracts ($49/seat/mo = $12,250/mo)',
    badge: 'FULL GOVERNANCE',
    highlighted: false,
    self_serve: true,
    cta_label: 'Launch Enterprise',
    features: [
      'Up to 250 team seats & 32 concurrent workspaces ($1.00/seat/mo at capacity)',
      'All 5 execution postures including Full Access + Critical Review',
      'Read-only Finance auditor seats & multi-department GL cost centers',
      'Cryptographically signed annual/quarterly accounting packets & priority SLA',
    ],
    native_permissions: {
      tier: 'enterprise',
      tier_label: 'Enterprise',
      seat_limit: 250,
      max_concurrent_workspaces: 32,
      allowed_postures: ['plan', 'ask', 'accept_edits', 'auto_review', 'full_access'],
      agent_swarm_enabled: true,
      specialist_teams_enabled: true,
      critical_review_enabled: true,
      swarm_radar_enabled: true,
      pro_desk_rankings: true,
      can_manage_seats: true,
      can_manage_budgets: true,
      can_view_statements: true,
      can_rotate_desk_key: true,
      org_guardrails_enforced: false,
    },
  },
];

async function parseErrorMessage(res: Response, fallback: string): Promise<string> {
  try {
    const body = (await res.json()) as { error?: string; message?: string };
    return body.message ?? body.error ?? fallback;
  } catch {
    return fallback;
  }
}

export async function getBillingPlans(): Promise<BillingPlansResponse> {
  const res = await fetch('/api/billing/plans', { credentials: 'include' });
  if (!res.ok) {
    throw new Error(await parseErrorMessage(res, 'Failed to load billing plans'));
  }
  return (await res.json()) as BillingPlansResponse;
}

export async function getBillingSummary(): Promise<OrgBillingSummary> {
  const res = await fetch('/api/billing/summary', { credentials: 'include' });
  if (!res.ok) {
    throw new Error(await parseErrorMessage(res, 'Failed to load billing summary'));
  }
  return (await res.json()) as OrgBillingSummary;
}

export async function subscribeToPlan(req: {
  plan: AccountTier;
  interval: BillingInterval;
  promo_code?: string;
  success_url?: string;
  cancel_url?: string;
  skip_finops?: boolean;
}): Promise<SubscribePlanResponse> {
  const res = await fetch('/api/billing/subscribe', {
    method: 'POST',
    credentials: 'include',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(req),
  });
  if (!res.ok) {
    throw new Error(await parseErrorMessage(res, 'Could not start plan checkout'));
  }
  return (await res.json()) as SubscribePlanResponse;
}

export async function getCheckoutSession(sessionId: string): Promise<BillingCheckoutSession> {
  const res = await fetch(`/api/billing/checkout-session/${encodeURIComponent(sessionId)}`, {
    credentials: 'include',
  });
  if (!res.ok) {
    throw new Error(await parseErrorMessage(res, 'Checkout session not found'));
  }
  return (await res.json()) as BillingCheckoutSession;
}

export async function syncCheckoutSession(sessionId: string): Promise<OrgBillingSummary> {
  const res = await fetch('/api/billing/checkout-session/sync', {
    method: 'POST',
    credentials: 'include',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ session_id: sessionId }),
  });
  if (!res.ok) {
    throw new Error(await parseErrorMessage(res, 'Could not complete checkout reconciliation'));
  }
  return (await res.json()) as OrgBillingSummary;
}

export async function changeSubscriptionPlan(req: {
  plan: AccountTier;
  interval: BillingInterval;
  promo_code?: string;
}): Promise<OrgBillingSummary> {
  const res = await fetch('/api/billing/subscription/change', {
    method: 'POST',
    credentials: 'include',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(req),
  });
  if (!res.ok) {
    throw new Error(await parseErrorMessage(res, 'Could not update subscription plan'));
  }
  return (await res.json()) as OrgBillingSummary;
}

export async function createBillingPortalSession(req: {
  return_url?: string;
  flow?: 'subscription_cancel' | 'subscription_resume' | 'payment_method_update';
}): Promise<BillingSessionUrlResponse> {
  const res = await fetch('/api/billing/portal-session', {
    method: 'POST',
    credentials: 'include',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(req),
  });
  if (!res.ok) {
    throw new Error(await parseErrorMessage(res, 'Could not open billing portal'));
  }
  return (await res.json()) as BillingSessionUrlResponse;
}

export async function syncLiveSubscription(): Promise<OrgBillingSummary> {
  const res = await fetch('/api/billing/sync', {
    method: 'POST',
    credentials: 'include',
  });
  if (!res.ok) {
    throw new Error(await parseErrorMessage(res, 'Could not reconcile subscription with Stripe'));
  }
  return (await res.json()) as OrgBillingSummary;
}
