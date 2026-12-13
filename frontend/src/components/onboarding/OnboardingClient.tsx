// [LAYER: UI]
'use client';

import Link from 'next/link';
import { useRouter } from 'next/navigation';
import { useEffect, useState, type FormEvent } from 'react';
import type { AccountTier, SeatRole } from '@/auth/types';
import { useAuthSession } from '@/auth/useAuthSession';
import { syncCheckoutSession } from '@/billing/client';
import type { BillingInterval } from '@/billing/types';
import { OnboardingLivePreview } from '@/components/onboarding/OnboardingLivePreview';
import { TierSelectionPanel } from '@/components/onboarding/TierSelectionPanel';
import { sanitizeAuthReturnTo } from '@/components/auth/GoogleSignInButton';
import {
  isAnalyticsReturnPath,
  resolveAnalyticsRouteMeta,
} from '@/components/rankings/AnalyticsAuthGate';
import {
  clearOnboardingDraft,
  completeOnboarding,
  DEFAULT_ARCHETYPES,
  getOnboardingStatus,
  hasActiveTierSubscription,
  isSubscriptionRequiredError,
  loadOnboardingDraft,
  normalizePlanParam,
  ONBOARDING_ROUTES,
  saveOnboardingDraft,
} from '@/onboarding/routing';
import type { OnboardingStatusResponse, WorkspaceArchetypePreset } from '@/onboarding/types';

export function OnboardingClient({
  preferredStep,
}: {
  preferredStep?: 'auto' | 'plan' | 'workspace';
}) {
  const router = useRouter();
  const auth = useAuthSession();

  const [statusData, setStatusData] = useState<OnboardingStatusResponse | null>(null);
  const [archetypes, setArchetypes] = useState<WorkspaceArchetypePreset[]>(DEFAULT_ARCHETYPES);
  const [syncingCheckout, setSyncingCheckout] = useState(false);
  const [checkoutCanceled, setCheckoutCanceled] = useState(false);
  const [forcePlanStep, setForcePlanStep] = useState(preferredStep === 'plan');
  const [banner, setBanner] = useState<{ kind: 'success' | 'error' | 'info'; text: string } | null>(
    null,
  );

  // Stage 2 query/draft seed
  const [initialPlan, setInitialPlan] = useState<string>('studio');
  const [initialInterval, setInitialInterval] = useState<BillingInterval>('annual');
  const [initialPromo, setInitialPromo] = useState<string>('');
  const [postTierReturnTo, setPostTierReturnTo] = useState<string>('');

  // Stage 3 workspace setup form state
  const [archetypeId, setArchetypeId] = useState<string>('product_studio');
  const [workspaceName, setWorkspaceName] = useState<string>('');
  const [costCenterCode, setCostCenterCode] = useState<string>('GL-6420-ENG');
  const [monthlyBudget, setMonthlyBudget] = useState<string>('2500');
  const [teammateHandle, setTeammateHandle] = useState<string>('');
  const [teammateRole, setTeammateRole] = useState<SeatRole>('engineer');
  const [submitting, setSubmitting] = useState(false);

  // Hydrate URL params + sessionStorage draft on mount
  useEffect(() => {
    if (typeof window === 'undefined') return;
    const params = new URLSearchParams(window.location.search);
    const draft = loadOnboardingDraft();

    const qPlan = params.get('plan')?.trim() || draft?.intendedPlan || 'studio';
    const qInterval =
      (params.get('interval') ?? params.get('billing'))?.trim().toLowerCase() === 'monthly'
        ? 'monthly'
        : draft?.billingInterval === 'monthly'
          ? 'monthly'
          : 'annual';
    const qPromo = (params.get('promo') ?? params.get('coupon') ?? draft?.promoCode ?? '')
      .trim()
      .toUpperCase();
    const rawReturnTo =
      params.get('return_to')?.trim() ||
      window.sessionStorage.getItem('meowacc.onboarding.return_to') ||
      '';
    const safeReturnTo = rawReturnTo ? sanitizeAuthReturnTo(rawReturnTo, '') : '';
    if (safeReturnTo) {
      window.sessionStorage.setItem('meowacc.onboarding.return_to', safeReturnTo);
      setPostTierReturnTo(safeReturnTo);
    }

    setInitialPlan(qPlan);
    setInitialInterval(qInterval);
    setInitialPromo(qPromo);
    if (draft?.workspaceName) setWorkspaceName(draft.workspaceName);
    if (draft?.costCenterCode) setCostCenterCode(draft.costCenterCode);
    if (draft?.monthlyBudgetUsd) setMonthlyBudget(String(draft.monthlyBudgetUsd));
    if (draft?.archetype) setArchetypeId(draft.archetype);
  }, []);

  // Reconcile `?checkout=success&session_id=...` on return from Stripe / `/checkout`
  useEffect(() => {
    if (auth.mode !== 'live' || !auth.session.authenticated || typeof window === 'undefined') {
      return;
    }
    const params = new URLSearchParams(window.location.search);
    const checkoutParam = params.get('checkout')?.trim() ?? '';
    const sessionIdParam = params.get('session_id')?.trim() ?? '';

    let active = true;
    const run = async () => {
      if (checkoutParam === 'canceled') {
        setCheckoutCanceled(true);
        setForcePlanStep(true);
        router.replace(ONBOARDING_ROUTES.plan);
      } else if (checkoutParam === 'success') {
        setSyncingCheckout(true);
        if (sessionIdParam && sessionIdParam !== '{CHECKOUT_SESSION_ID}') {
          try {
            await syncCheckoutSession(sessionIdParam);
          } catch {
            // Webhook may already have reconciled it
          }
        }
        await auth.refresh();
        if (!active) return;
        setSyncingCheckout(false);
        setForcePlanStep(false);
        const savedReturn =
          params.get('return_to')?.trim() ||
          window.sessionStorage.getItem('meowacc.onboarding.return_to') ||
          '';
        const resumeTarget = savedReturn ? sanitizeAuthReturnTo(savedReturn, '') : '';
        if (
          resumeTarget &&
          (resumeTarget.startsWith('/auth/mcp') ||
            resumeTarget.startsWith('/auth/device') ||
            resumeTarget.startsWith('/harnesses') ||
            isAnalyticsReturnPath(resumeTarget))
        ) {
          window.sessionStorage.removeItem('meowacc.onboarding.return_to');
          router.replace(resumeTarget);
          return;
        }
        setBanner({
          kind: 'success',
          text: 'Tier activated! Finish your workspace FinOps & HEAV3NS-CODE setup below.',
        });
        router.replace(ONBOARDING_ROUTES.workspace);
      }

      try {
        const st = await getOnboardingStatus();
        if (!active) return;
        setStatusData(st);
        if (st.archetypes?.length) setArchetypes(st.archetypes);
        setWorkspaceName((prev) => prev || st.org_name);
        setCostCenterCode((prev) => prev || st.cost_center_code);
        if (!monthlyBudget && st.monthly_budget_usd > 0) {
          setMonthlyBudget(String(Math.round(st.monthly_budget_usd)));
        }
        if (st.plan_tier === 'solo') {
          setArchetypeId('solo_hacker');
        } else if (st.plan_tier === 'enterprise') {
          setArchetypeId('enterprise_org');
        }
      } catch {
        // Fallback already initialized
      }
    };

    void run();
    return () => {
      active = false;
    };
  }, [auth.mode, auth.session.authenticated, auth.refresh, router]);

  // Redirect signed-out visitors to Stage 1 Signup carrying plan/interval/promo
  useEffect(() => {
    if (auth.mode === 'live' && !auth.session.authenticated) {
      const q = new URLSearchParams({ mode: 'signup' });
      if (initialPlan) q.set('plan', initialPlan);
      if (initialInterval) q.set('interval', initialInterval);
      if (initialPromo) q.set('promo', initialPromo);
      if (postTierReturnTo) q.set('return_to', postTierReturnTo);
      router.replace(`/auth?${q.toString()}`);
    }
  }, [auth.mode, auth.session.authenticated, initialPlan, initialInterval, initialPromo, postTierReturnTo, router]);

  // Persist Stage 3 draft as user edits
  useEffect(() => {
    if (!auth.session.authenticated) return;
    saveOnboardingDraft({
      step: hasActiveTierSubscription(auth.session) ? 3 : 2,
      email: auth.session.account?.email,
      displayName: auth.session.account?.display_name,
      workspaceName,
      costCenterCode,
      monthlyBudgetUsd: Number(monthlyBudget) || 2500,
      archetype: archetypeId,
      intendedPlan: normalizePlanParam(initialPlan),
      billingInterval: initialInterval,
      promoCode: initialPromo || undefined,
    });
  }, [
    auth.session,
    workspaceName,
    costCenterCode,
    monthlyBudget,
    archetypeId,
    initialPlan,
    initialInterval,
    initialPromo,
  ]);

  const subscribed =
    (statusData ? statusData.tier_subscribed : hasActiveTierSubscription(auth.session)) &&
    !forcePlanStep;
  const activeStep: 2 | 3 = subscribed ? 3 : 2;
  const effectiveTier: AccountTier =
    statusData?.plan_tier ??
    (activeStep === 2 ? normalizePlanParam(initialPlan) : 'studio');
  const effectiveSeatLimit =
    statusData?.seat_limit ??
    (effectiveTier === 'enterprise' ? 250 : effectiveTier === 'studio' ? 15 : 1);
  const selectedArchetype =
    archetypes.find((a) => a.id === archetypeId) ?? archetypes[1] ?? DEFAULT_ARCHETYPES[1];

  const handleSelectArchetype = (preset: WorkspaceArchetypePreset) => {
    setArchetypeId(preset.id);
    setCostCenterCode(preset.default_cost_center);
    setMonthlyBudget(String(preset.default_monthly_budget_usd));
  };

  const handleCompleteWorkspace = async (e: FormEvent) => {
    e.preventDefault();
    setBanner(null);
    setSubmitting(true);
    try {
      const parsedBudget = Number(monthlyBudget);
      const res = await completeOnboarding({
        workspace_name: workspaceName.trim() || undefined,
        archetype: archetypeId,
        cost_center_code: costCenterCode.trim() || undefined,
        monthly_budget_usd:
          Number.isFinite(parsedBudget) && parsedBudget > 0 ? parsedBudget : undefined,
        initial_teammate_handle:
          effectiveSeatLimit > 1 && teammateHandle.trim() ? teammateHandle.trim() : undefined,
        initial_teammate_role:
          effectiveSeatLimit > 1 && teammateHandle.trim() ? teammateRole : undefined,
        initial_teammate_department: selectedArchetype.default_department,
      });
      setStatusData(res);
      clearOnboardingDraft();
      await auth.refresh();
      if (postTierReturnTo) {
        if (typeof window !== 'undefined') {
          window.sessionStorage.removeItem('meowacc.onboarding.return_to');
        }
        router.push(postTierReturnTo);
      } else {
        router.push('/ops');
      }
    } catch (err) {
      if (isSubscriptionRequiredError(err)) {
        setForcePlanStep(true);
        setBanner({
          kind: 'info',
          text: 'Activate Solo Maker ($0/mo) or complete paid checkout first before finalizing your workspace.',
        });
        router.replace(ONBOARDING_ROUTES.plan);
      } else {
        setBanner({
          kind: 'error',
          text: err instanceof Error ? err.message : 'Could not complete onboarding',
        });
      }
    } finally {
      setSubmitting(false);
    }
  };

  if (auth.mode === 'loading' || syncingCheckout) {
    return (
      <div className="onb-main">
        <div className="onb-card">
          <span className="bill-eyebrow">MEOW/ACC ONBOARDING</span>
          <h1 style={{ fontSize: 24 }}>
            {syncingCheckout
              ? 'Reconciling subscription & syncing HEAV3NS-CODE permissions…'
              : 'Loading your workspace onboarding state…'}
          </h1>
        </div>
      </div>
    );
  }

  return (
    <div className="onb-main">
      <div className="onb-layout">
        {/* Left: 3-Stage Stepper + Active Stage Card */}
        <section className="onb-card" aria-label="Workspace tier onboarding">
          <div>
            <span className="bill-eyebrow">GUIDED 3-STAGE WORKSPACE SETUP</span>
            <h1 style={{ fontSize: 28, marginTop: 4 }}>
              {activeStep === 2
                ? 'Choose your workspace tier'
                : 'Configure FinOps & launch HEAV3NS-CODE'}
            </h1>
            <p style={{ fontSize: 13.5, color: 'rgba(51, 9, 31, 0.72)', marginTop: 4 }}>
              {activeStep === 2
                ? `Signed in as ${auth.session.account?.email ?? 'your account'}. Start free on Solo ($0/mo) or unlock team seats & Agent Swarm.`
                : `Active plan: ${effectiveTier.toUpperCase()} (${effectiveSeatLimit} seat${effectiveSeatLimit === 1 ? '' : 's'}). Lock in your GL cost center and budget cap.`}
            </p>
          </div>

          <nav className="onb-stepper" aria-label="Onboarding progress">
            <div className="onb-step onb-step--done">
              <span className="onb-step__num" aria-hidden="true">
                ✓
              </span>
              <span>1. Account</span>
            </div>
            <div
              className={`onb-step ${activeStep === 2 ? 'onb-step--active' : 'onb-step--done'}`}
              aria-current={activeStep === 2 ? 'step' : undefined}
            >
              <span className="onb-step__num" aria-hidden="true">
                {activeStep > 2 ? '✓' : '2'}
              </span>
              <span>2. Plan &amp; Tier</span>
            </div>
            <div
              className={`onb-step ${activeStep === 3 ? 'onb-step--active' : ''}`}
              aria-current={activeStep === 3 ? 'step' : undefined}
            >
              <span className="onb-step__num" aria-hidden="true">
                3
              </span>
              <span>3. Workspace</span>
            </div>
          </nav>

          {banner && (
            <div
              className={`bill-banner bill-banner--${banner.kind}`}
              role={banner.kind === 'error' ? 'alert' : 'status'}
            >
              <span>{banner.text}</span>
            </div>
          )}

          {postTierReturnTo &&
            (postTierReturnTo.startsWith('/auth/mcp') ||
              postTierReturnTo.startsWith('/auth/device') ||
              postTierReturnTo.startsWith('/harnesses')) && (
              <div className="bill-banner bill-banner--info" role="status">
                <span>
                  Attach a workspace tier below (Solo $0, Studio, or Enterprise) — we will take you
                  straight back to finish connecting your MCP coding harness.
                </span>
              </div>
            )}

          {postTierReturnTo && isAnalyticsReturnPath(postTierReturnTo) && (
            <div className="bill-banner bill-banner--info" role="status">
              <span>
                Choose a workspace tier below (Solo $0, Studio, or Enterprise) — we will take you
                straight back to{' '}
                <strong>
                  {resolveAnalyticsRouteMeta(postTierReturnTo)?.label ?? 'Telemetry Analytics'}
                </strong>
                .
              </span>
            </div>
          )}

          {activeStep === 2 ? (
            <TierSelectionPanel
              initialPlan={initialPlan}
              initialInterval={initialInterval}
              initialPromoCode={initialPromo}
              checkoutReturnPath={
                postTierReturnTo
                  ? `${ONBOARDING_ROUTES.plan}?return_to=${encodeURIComponent(postTierReturnTo)}`
                  : ONBOARDING_ROUTES.plan
              }
              checkoutCanceled={checkoutCanceled}
              onActivated={async () => {
                setCheckoutCanceled(false);
                setForcePlanStep(false);
                await auth.refresh();
                try {
                  const st = await getOnboardingStatus();
                  setStatusData(st);
                } catch {
                  // ignore
                }
                if (
                  postTierReturnTo &&
                  (postTierReturnTo.startsWith('/auth/mcp') ||
                    postTierReturnTo.startsWith('/auth/device') ||
                    postTierReturnTo.startsWith('/harnesses') ||
                    isAnalyticsReturnPath(postTierReturnTo))
                ) {
                  if (typeof window !== 'undefined') {
                    window.sessionStorage.removeItem('meowacc.onboarding.return_to');
                  }
                  router.replace(postTierReturnTo);
                  return;
                }
                router.replace(ONBOARDING_ROUTES.workspace);
              }}
            />
          ) : (
            <form onSubmit={(e) => void handleCompleteWorkspace(e)} style={{ display: 'flex', flexDirection: 'column', gap: 18 }}>
              <div>
                <div style={{ fontSize: 12.5, fontWeight: 700, marginBottom: 8 }}>
                  Workspace Operating Profile
                </div>
                <div className="onb-arch-grid">
                  {archetypes.map((preset) => (
                    <button
                      key={preset.id}
                      type="button"
                      onClick={() => handleSelectArchetype(preset)}
                      className={`onb-arch-btn ${archetypeId === preset.id ? 'onb-arch-btn--active' : ''}`}
                    >
                      <strong style={{ fontSize: 13.5 }}>{preset.label}</strong>
                      <span style={{ fontSize: 12, opacity: 0.72, lineHeight: 1.4 }}>
                        {preset.tagline}
                      </span>
                    </button>
                  ))}
                </div>
              </div>

              <div className="onb-form-grid">
                <div className="onb-field">
                  <label htmlFor="onb-ws-name">Workspace Name</label>
                  <input
                    id="onb-ws-name"
                    type="text"
                    required
                    value={workspaceName}
                    onChange={(e) => setWorkspaceName(e.target.value)}
                    placeholder="Northstar Product Studio"
                  />
                </div>
                <div className="onb-field">
                  <label htmlFor="onb-gl">GL Cost Center Code</label>
                  <input
                    id="onb-gl"
                    type="text"
                    required
                    value={costCenterCode}
                    onChange={(e) => setCostCenterCode(e.target.value)}
                    placeholder="GL-6420-AI"
                  />
                </div>
                <div className="onb-field">
                  <label htmlFor="onb-budget">Monthly API Spend Cap (USD)</label>
                  <input
                    id="onb-budget"
                    type="number"
                    min={10}
                    step={50}
                    required
                    value={monthlyBudget}
                    onChange={(e) => setMonthlyBudget(e.target.value)}
                  />
                </div>
                {effectiveSeatLimit > 1 && (
                  <div className="onb-field">
                    <label htmlFor="onb-teammate">Invite First Teammate (Optional)</label>
                    <div style={{ display: 'flex', gap: 6 }}>
                      <input
                        id="onb-teammate"
                        type="text"
                        style={{ flex: 1, minWidth: 0 }}
                        value={teammateHandle}
                        onChange={(e) => setTeammateHandle(e.target.value)}
                        placeholder="grace-core"
                      />
                      <select
                        aria-label="Teammate role"
                        value={teammateRole}
                        onChange={(e) => setTeammateRole(e.target.value as SeatRole)}
                      >
                        <option value="engineer">Engineer</option>
                        <option value="lead">Lead</option>
                        <option value="finance">Finance</option>
                      </select>
                    </div>
                  </div>
                )}
              </div>

              <div
                style={{
                  display: 'flex',
                  alignItems: 'center',
                  justifyContent: 'space-between',
                  gap: 12,
                  flexWrap: 'wrap',
                  borderTop: '1px solid rgba(51, 9, 31, 0.1)',
                  paddingTop: 16,
                }}
              >
                <div style={{ display: 'flex', gap: 12, alignItems: 'center', flexWrap: 'wrap' }}>
                  <button
                    type="button"
                    className="acct-action-btn"
                    style={{ fontSize: 12.5, padding: '7px 12px' }}
                    onClick={() => {
                      setForcePlanStep(true);
                      router.replace(ONBOARDING_ROUTES.plan);
                    }}
                  >
                    ← Change Tier
                  </button>
                  <Link href="/auth/device" style={{ fontSize: 12.5, fontWeight: 700, color: 'var(--pink-600)' }}>
                    Pair Mac App
                  </Link>
                </div>

                <button
                  type="submit"
                  disabled={submitting}
                  className="bill-cta bill-cta--primary"
                  style={{ width: 'auto', padding: '11px 22px' }}
                >
                  {submitting ? 'Finalizing Workspace…' : 'Launch Intelligence Ops →'}
                </button>
              </div>
            </form>
          )}
        </section>

        {/* Right: Sticky Live Split-Screen Preview */}
        <OnboardingLivePreview
          workspaceName={workspaceName || auth.session.account?.display_name || 'Your Workspace'}
          tier={effectiveTier}
          interval={statusData?.billing_interval ?? initialInterval}
          costCenterCode={costCenterCode}
          monthlyBudgetUsd={Number(monthlyBudget) || 2500}
          archetypeLabel={selectedArchetype.label}
          teammateHandle={teammateHandle}
          step={activeStep}
        />
      </div>
    </div>
  );
}
