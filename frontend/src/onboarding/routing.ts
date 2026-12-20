// [LAYER: UI]
//! GALXAI-ported 3-stage tier onboarding state machine, fail-closed subscription checks,
//! draft/promo sessionStorage persistence, and API client.

import type { AccountTier, AuthSessionState } from '@/auth/types';
import type {
  CompleteOnboardingPayload,
  OnboardingDraft,
  OnboardingStage,
  OnboardingStatusResponse,
  SignupAttribution,
  WorkspaceArchetypePreset,
} from './types';

export const ONBOARDING_ROUTES = {
  root: '/onboarding',
  plan: '/onboarding/plan',
  workspace: '/onboarding/workspace',
  authSignup: '/auth?mode=signup',
  consoleHome: '/ops',
  soloHome: '/account/insights',
} as const;

const DRAFT_STORAGE_KEY = 'meowacc.onboarding.draft.v1';
const PROMO_STORAGE_KEY = 'meowacc.onboarding.promo.v1';

export const ENTITLED_SUBSCRIPTION_STATUSES = new Set([
  'free',
  'active',
  'trialing',
  'past_due',
]);

export const DEFAULT_ARCHETYPES: WorkspaceArchetypePreset[] = [
  {
    id: 'solo_hacker',
    label: 'Classic Maker (VS Code)',
    tagline: 'Free forever in MEOWACC-VS & CLI with 0% BYOK markup — zero FinOps setup.',
    recommended_tier: 'solo',
    default_cost_center: 'PERSONAL',
    default_monthly_budget_usd: 0,
    default_department: 'Personal Engineering',
  },
  {
    id: 'native_pilot',
    label: 'Native Mac Pilot',
    tagline: 'Signed Swift/AppKit cockpit ($8/mo annual), 4 Mac Pods, Agent Swarm & Computer Use.',
    recommended_tier: 'native',
    default_cost_center: 'PERSONAL',
    default_monthly_budget_usd: 0,
    default_department: 'Personal Engineering',
  },
  {
    id: 'product_studio',
    label: 'Product Studio',
    tagline: 'Up to 15 engineers with Agent Swarm, Swarm Radar & quarterly GL statements.',
    recommended_tier: 'studio',
    default_cost_center: 'GL-6420-ENG',
    default_monthly_budget_usd: 2500,
    default_department: 'Core Product',
  },
  {
    id: 'ai_agency',
    label: 'AI Agency & Consultancy',
    tagline: 'Client cost-center chargebacks, idle-seat reclamation & model ROI tracking.',
    recommended_tier: 'studio',
    default_cost_center: 'GL-6450-CLIENT',
    default_monthly_budget_usd: 4000,
    default_department: 'Client Delivery',
  },
  {
    id: 'enterprise_org',
    label: 'Enterprise Engineering',
    tagline: 'Up to 250 seats, Critical Review, Finance auditor seats & audit chains.',
    recommended_tier: 'enterprise',
    default_cost_center: 'GL-6400-ENT',
    default_monthly_budget_usd: 18000,
    default_department: 'Platform Engineering',
  },
];

export function isEntitledSubscriptionStatus(status?: string | null): boolean {
  if (!status) return false;
  return ENTITLED_SUBSCRIPTION_STATUSES.has(status.trim().toLowerCase());
}

export function hasActiveTierSubscription(
  session?: Pick<AuthSessionState, 'authenticated' | 'tier_subscribed' | 'subscription_status'> | null,
): boolean {
  if (!session?.authenticated) return false;
  if (typeof session.tier_subscribed === 'boolean') return session.tier_subscribed;
  if (session.subscription_status) return isEntitledSubscriptionStatus(session.subscription_status);
  return true;
}

export function resolveOnboardingStage(
  session?: Pick<
    AuthSessionState,
    'authenticated' | 'tier_subscribed' | 'subscription_status' | 'onboarding_completed'
  > | null,
  forcePlanStep = false,
): OnboardingStage {
  if (!session?.authenticated) return 'account';
  if (forcePlanStep || !hasActiveTierSubscription(session)) return 'plan';
  if (session.onboarding_completed === false) return 'workspace';
  return 'complete';
}

export function resolveOnboardingRouteForStage(stage: OnboardingStage): string {
  switch (stage) {
    case 'account':
      return ONBOARDING_ROUTES.authSignup;
    case 'plan':
      return ONBOARDING_ROUTES.plan;
    case 'workspace':
      return ONBOARDING_ROUTES.workspace;
    case 'complete':
      return ONBOARDING_ROUTES.consoleHome;
  }
}

export function isSubscriptionRequiredError(err: unknown): boolean {
  const msg = err instanceof Error ? err.message : String(err ?? '');
  return /subscription_required|activate solo maker|before finishing workspace onboarding/i.test(
    msg,
  );
}

export function normalizePlanParam(
  raw?: string | null,
  fallback: AccountTier = 'solo',
): AccountTier {
  const clean = (raw ?? '').trim().toLowerCase();
  if (clean === 'solo' || clean === 'classic' || clean === 'vscode' || clean === 'free' || clean === 'starter') return 'solo';
  if (clean === 'native' || clean === 'mac' || clean === 'cockpit' || clean === 'pro' || clean === 'plus') return 'native';
  if (clean === 'studio' || clean === 'team') return 'studio';
  if (clean === 'enterprise' || clean === 'org' || clean === 'scale') return 'enterprise';
  return fallback;
}

export function sanitizeReturnTo(raw?: string | null, fallback = '/ops'): string {
  const trimmed = raw?.trim() ?? '';
  if (
    !trimmed ||
    !trimmed.startsWith('/') ||
    trimmed.startsWith('//') ||
    trimmed.startsWith('/\\') ||
    trimmed.includes('://') ||
    trimmed.startsWith('/auth')
  ) {
    return fallback;
  }
  return trimmed;
}

export function extractSignupAttribution(
  params: Pick<URLSearchParams, 'get'>,
): SignupAttribution | undefined {
  const clean = (v: string | null) =>
    v?.replace(/[\u0000-\u001F\u007F]/g, '').trim().slice(0, 128) || undefined;
  const out: SignupAttribution = {};
  const refCode = clean(params.get('ref'));
  const utmSource = clean(params.get('utm_source'));
  const utmMedium = clean(params.get('utm_medium'));
  const utmCampaign = clean(params.get('utm_campaign'));
  const utmContent = clean(params.get('utm_content'));
  const utmTerm = clean(params.get('utm_term'));
  if (refCode) out.ref_code = refCode;
  if (utmSource) out.utm_source = utmSource;
  if (utmMedium) out.utm_medium = utmMedium;
  if (utmCampaign) out.utm_campaign = utmCampaign;
  if (utmContent) out.utm_content = utmContent;
  if (utmTerm) out.utm_term = utmTerm;
  return Object.keys(out).length > 0 ? out : undefined;
}

export function loadOnboardingDraft(): OnboardingDraft | null {
  if (typeof window === 'undefined') return null;
  try {
    const raw = window.sessionStorage.getItem(DRAFT_STORAGE_KEY);
    if (!raw) return null;
    return JSON.parse(raw) as OnboardingDraft;
  } catch {
    return null;
  }
}

export function saveOnboardingDraft(draft: OnboardingDraft): void {
  if (typeof window === 'undefined') return;
  try {
    window.sessionStorage.setItem(DRAFT_STORAGE_KEY, JSON.stringify(draft));
  } catch {
    // ignore storage errors
  }
}

export function clearOnboardingDraft(): void {
  if (typeof window === 'undefined') return;
  try {
    window.sessionStorage.removeItem(DRAFT_STORAGE_KEY);
    window.sessionStorage.removeItem(PROMO_STORAGE_KEY);
  } catch {
    // ignore storage errors
  }
}

export function loadOnboardingPromo(initial?: string | null): string {
  const fromArg = (initial ?? '').trim().toUpperCase();
  if (fromArg) return fromArg;
  if (typeof window === 'undefined') return '';
  try {
    return (window.sessionStorage.getItem(PROMO_STORAGE_KEY) ?? '').trim().toUpperCase();
  } catch {
    return '';
  }
}

export function saveOnboardingPromo(code: string): void {
  if (typeof window === 'undefined') return;
  try {
    const clean = code.trim().toUpperCase();
    if (clean) window.sessionStorage.setItem(PROMO_STORAGE_KEY, clean);
    else window.sessionStorage.removeItem(PROMO_STORAGE_KEY);
  } catch {
    // ignore storage errors
  }
}

async function parseErr(res: Response, fallback: string): Promise<string> {
  try {
    const body = (await res.json()) as { message?: string; error?: string };
    return body.message ?? body.error ?? fallback;
  } catch {
    return fallback;
  }
}

export async function getOnboardingStatus(): Promise<OnboardingStatusResponse> {
  const res = await fetch('/api/onboarding/status', { credentials: 'include' });
  if (!res.ok) throw new Error(await parseErr(res, 'Unable to load onboarding status'));
  return (await res.json()) as OnboardingStatusResponse;
}

export async function completeOnboarding(
  payload: CompleteOnboardingPayload,
): Promise<OnboardingStatusResponse> {
  const res = await fetch('/api/onboarding/complete', {
    method: 'POST',
    credentials: 'include',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(payload),
  });
  if (!res.ok) throw new Error(await parseErr(res, 'Unable to complete workspace onboarding'));
  return (await res.json()) as OnboardingStatusResponse;
}
