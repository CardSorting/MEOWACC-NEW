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
    case 'native':
      return 1;
    case 'studio':
      return 2;
    case 'enterprise':
      return 3;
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
    name: 'Classic',
    tagline: 'MEOWACC-VS for VS Code & CLI — free forever on your own computer.',
    monthly_price_cents: 0,
    annual_monthly_price_cents: 0,
    annual_total_cents: 0,
    annual_savings_cents: 0,
    byok_markup_bps: 0,
    comparison_label: 'vs Restricted AI IDE trials — zero card, zero lock-in',
    badge: 'FREE FOREVER',
    highlighted: false,
    self_serve: true,
    cta_label: 'Start Free Classic ($0)',
    features: [
      'MEOWACC-VS extension (LUMI sidebar + 11-tab Sovereign Studio) & CLI',
      'Built-in free models + 0% markup on 65+ BYOK keys & your own subscriptions',
      'Full HEAV3NS-MICRO Rust engine: REWIND checkpoints, SPIDER & BROCCOLI',
      'Plan, Ask & Accept-Edits postures — zero GL or FinOps setup required',
    ],
    native_permissions: {
      tier: 'solo',
      tier_label: 'Classic',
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
    tier: 'native',
    code: 'native',
    name: 'Native',
    tagline: 'The signed Swift/AppKit macOS cockpit — craft-funded with 0% token markup.',
    monthly_price_cents: 1000,
    annual_monthly_price_cents: 800,
    annual_total_cents: 9600,
    annual_savings_cents: 2400,
    byok_markup_bps: 0,
    comparison_label: 'vs Cursor Pro ($20/mo) & Capy Lite ($20/mo) — save 50–60%',
    badge: 'MOST POPULAR',
    highlighted: true,
    self_serve: true,
    cta_label: 'Get Native Mac ($8/mo)',
    features: [
      'Signed, notarized macOS Swift/AppKit cockpit (MEOWACC) + Sparkle auto-updates',
      'Up to 4 concurrent native Mac Pods — zero Electron overhead',
      'Agent Swarm (Legion), Auto-Review posture & Double-Wrapped Computer Use',
      'Pro Desk live rankings + funds Apple notarization & 65-provider maintenance',
    ],
    native_permissions: {
      tier: 'native',
      tier_label: 'Native',
      seat_limit: 1,
      max_concurrent_workspaces: 4,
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
    tier: 'studio',
    code: 'studio',
    name: 'Small Studio',
    tagline: 'One flat org license for up to 15 seats — includes Native Mac for everyone.',
    monthly_price_cents: 4900,
    annual_monthly_price_cents: 3900,
    annual_total_cents: 46800,
    annual_savings_cents: 12000,
    byok_markup_bps: 0,
    comparison_label: 'vs Per-Seat AI IDE Teams ($39/seat/mo = $585/mo for 15 seats)',
    badge: 'FLAT TEAM',
    highlighted: false,
    self_serve: true,
    cta_label: 'Upgrade to Small Studio',
    features: [
      'Up to 15 seats ($2.60/seat/mo at capacity) & 6 concurrent Mac windows',
      'Shared Specialist Teams, Swarm Radar & Org Cost Analyzer',
      '0% BYOK markup across all 65+ providers & team subscriptions',
      'Advisory spend alerts, idle-seat reclaim & SHA-256 quarterly GL statements',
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
    tagline: 'Flat org-wide license for up to 250 seats — zero per-seat tax or sales lock-in.',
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
      'Up to 250 seats ($1.00/seat/mo at capacity) & 32 concurrent Mac workspaces',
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
