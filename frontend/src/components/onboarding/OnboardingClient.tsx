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
  const [initialPlan, setInitialPlan] = useState<string>('solo');
  const [initialInterval, setInitialInterval] = useState<BillingInterval>('annual');
  const [initialPromo, setInitialPromo] = useState<string>('');
  const [postTierReturnTo, setPostTierReturnTo] = useState<string>('');

  // Stage 3 workspace setup form state
  const [archetypeId, setArchetypeId] = useState<string>('solo_hacker');
  const [workspaceName, setWorkspaceName] = useState<string>('');
  const [finopsEnabled, setFinopsEnabled] = useState<boolean>(false);
  const [costCenterCode, setCostCenterCode] = useState<string>('');
  const [monthlyBudget, setMonthlyBudget] = useState<string>('');
  const [teammateHandle, setTeammateHandle] = useState<string>('');
  const [teammateRole, setTeammateRole] = useState<SeatRole>('engineer');
  const [submitting, setSubmitting] = useState(false);

  // Hydrate URL params + sessionStorage draft on mount
  useEffect(() => {
    if (typeof window === 'undefined') return;
    const params = new URLSearchParams(window.location.search);
    const draft = loadOnboardingDraft();

    const qPlan = params.get('plan')?.trim() || draft?.intendedPlan || 'solo';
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

    const normalizedPlan = normalizePlanParam(qPlan, 'solo');
    setInitialPlan(normalizedPlan);
    setInitialInterval(qInterval);
    setInitialPromo(qPromo);
    if (draft?.workspaceName) setWorkspaceName(draft.workspaceName);
    if (typeof draft?.finopsEnabled === 'boolean') {
      setFinopsEnabled(draft.finopsEnabled);
    } else {
      setFinopsEnabled(normalizedPlan !== 'solo' && normalizedPlan !== 'native');
    }
    if (draft?.costCenterCode) setCostCenterCode(draft.costCenterCode);
    if (typeof draft?.monthlyBudgetUsd === 'number' && draft.monthlyBudgetUsd > 0) {
      setMonthlyBudget(String(draft.monthlyBudgetUsd));
    }
    if (draft?.archetype) {
      setArchetypeId(draft.archetype);
    } else if (normalizedPlan === 'enterprise') {
      setArchetypeId('enterprise_org');
    } else if (normalizedPlan === 'studio') {
      setArchetypeId('product_studio');
    } else {
      setArchetypeId('solo_hacker');
    }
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
          text: 'Tier activated! Finish your workspace FinOps & MEOWACC setup below.',
        });
        router.replace(ONBOARDING_ROUTES.workspace);
      }

      try {
        const st = await getOnboardingStatus();
        if (!active) return;
        setStatusData(st);
        if (st.archetypes?.length) setArchetypes(st.archetypes);
        setWorkspaceName((prev) => prev || st.org_name);
        const serverFinops =
          typeof st.finops_enabled === 'boolean'
            ? st.finops_enabled
            : st.plan_tier !== 'solo' && st.plan_tier !== 'native';
        setFinopsEnabled(serverFinops);
        if (st.plan_tier === 'solo' || st.plan_tier === 'native') {
          setArchetypeId(st.archetype || (st.plan_tier === 'native' ? 'native_pilot' : 'solo_hacker'));
          if (serverFinops) {
            setCostCenterCode((prev) => prev || (st.cost_center_code !== 'PERSONAL' ? st.cost_center_code : 'GL-6420-SOLO'));
            setMonthlyBudget((prev) => prev || (st.monthly_budget_usd > 0 ? String(Math.round(st.monthly_budget_usd)) : '150'));
          } else {
            setCostCenterCode('');
            setMonthlyBudget('');
          }
        } else {
          setCostCenterCode((prev) => prev || st.cost_center_code || 'GL-6420-ENG');
          setMonthlyBudget((prev) =>
            prev || (st.monthly_budget_usd > 0 ? String(Math.round(st.monthly_budget_usd)) : st.plan_tier === 'enterprise' ? '12000' : '2500'),
          );
          if (st.plan_tier === 'enterprise') {
            setArchetypeId(st.archetype || 'enterprise_org');
          } else {
            setArchetypeId(st.archetype || 'product_studio');
          }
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
    const parsedBudget = Number(monthlyBudget);
    saveOnboardingDraft({
      step: hasActiveTierSubscription(auth.session) ? 3 : 2,
      email: auth.session.account?.email,
      displayName: auth.session.account?.display_name,
      workspaceName,
      finopsEnabled,
      costCenterCode: finopsEnabled ? costCenterCode : undefined,
      monthlyBudgetUsd:
        finopsEnabled && Number.isFinite(parsedBudget) && parsedBudget >= 0
          ? parsedBudget
          : undefined,
      archetype: archetypeId,
      intendedPlan: normalizePlanParam(initialPlan, 'solo'),
      billingInterval: initialInterval,
      promoCode: initialPromo || undefined,
    });
  }, [
    auth.session,
    workspaceName,
    finopsEnabled,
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
    (activeStep === 2 ? normalizePlanParam(initialPlan, 'solo') : 'solo');
  const isSoloTier = effectiveTier === 'solo' || effectiveTier === 'native';
  const effectiveSeatLimit =
    statusData?.seat_limit ??
    (effectiveTier === 'enterprise' ? 250 : effectiveTier === 'studio' ? 15 : 1);
  const selectedArchetype =
    archetypes.find((a) => a.id === archetypeId) ?? archetypes[0] ?? DEFAULT_ARCHETYPES[0];

  const handleSelectArchetype = (preset: WorkspaceArchetypePreset) => {
    setArchetypeId(preset.id);
    if (preset.recommended_tier === 'solo' && isSoloTier) {
      setFinopsEnabled(false);
      setCostCenterCode('');
      setMonthlyBudget('');
    } else {
      setCostCenterCode(preset.default_cost_center);
      setMonthlyBudget(
        preset.default_monthly_budget_usd > 0 ? String(preset.default_monthly_budget_usd) : '',
      );
    }
  };

  const finishAndRoute = async (skipFinops: boolean) => {
    setBanner(null);
    setSubmitting(true);
    try {
      const parsedBudget = monthlyBudget.trim() === '' ? 0 : Number(monthlyBudget);
      const useFinops = !skipFinops && (!isSoloTier || finopsEnabled);
      const res = await completeOnboarding({
        workspace_name: workspaceName.trim() || undefined,
        archetype: archetypeId,
        finops_enabled: useFinops,
        skip_finops: !useFinops,
        cost_center_code: useFinops ? costCenterCode.trim() || undefined : undefined,
        monthly_budget_usd:
          useFinops && Number.isFinite(parsedBudget) && parsedBudget >= 0
            ? parsedBudget
            : 0,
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
      } else if (isSoloTier && !useFinops) {
        router.push(ONBOARDING_ROUTES.soloHome);
      } else {
        router.push(ONBOARDING_ROUTES.consoleHome);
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

  const handleCompleteWorkspace = async (e: FormEvent) => {
    e.preventDefault();
    await finishAndRoute(isSoloTier && !finopsEnabled);
  };

  if (auth.mode === 'loading' || syncingCheckout) {
    return (
      <div className="onb-main">
        <div className="onb-card">
          <span className="bill-eyebrow">MEOW/ACC ONBOARDING</span>
          <h1 style={{ fontSize: 24 }}>
            {syncingCheckout
              ? 'Reconciling subscription & syncing MEOWACC permissions…'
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
            <h1 style={{ fontSize: 28, marginTop: 2 }}>
              {activeStep === 2
                ? 'Choose your workspace tier'
                : isSoloTier
                  ? 'Name your personal desk'
                  : 'Configure workspace & FinOps'}
            </h1>
            <p style={{ fontSize: 13.5, color: 'rgba(51, 9, 31, 0.74)', marginTop: 4 }}>
              {activeStep === 2
                ? `Signed in as ${auth.session.account?.email ?? 'your account'}. Start immediately on Solo ($0/mo — FinOps optional) or unlock team seats & Agent Swarm.`
                : isSoloTier
                  ? 'Active plan: Solo Maker ($0/mo · 1 seat). FinOps budgets and GL codes are completely optional—jump straight to coding insights or enable personal caps below.'
                  : `Active plan: ${effectiveTier.toUpperCase()} (${effectiveSeatLimit} seats). Set your team workspace name, optional GL cost center, and monthly budget cap.`}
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
              onActivated={async (_res, opts) => {
                setCheckoutCanceled(false);
                setForcePlanStep(false);
                await auth.refresh();
                try {
                  const st = await getOnboardingStatus();
                  setStatusData(st);
                  if (st.plan_tier === 'solo') {
                    setArchetypeId('solo_hacker');
                    setFinopsEnabled(Boolean(st.finops_enabled));
                  }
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
                if (opts?.skippedFinops) {
                  clearOnboardingDraft();
                  router.replace(postTierReturnTo || ONBOARDING_ROUTES.soloHome);
                  return;
                }
                router.replace(ONBOARDING_ROUTES.workspace);
              }}
            />
          ) : (
            <form onSubmit={(e) => void handleCompleteWorkspace(e)} style={{ display: 'flex', flexDirection: 'column', gap: 18 }}>
              {!isSoloTier && (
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
              )}

              <div className="onb-form-grid">
                <div className="onb-field" style={isSoloTier ? { gridColumn: '1 / -1' } : undefined}>
                  <label htmlFor="onb-ws-name">Workspace Name</label>
                  <input
                    id="onb-ws-name"
                    type="text"
                    required
                    value={workspaceName}
                    onChange={(e) => setWorkspaceName(e.target.value)}
                    placeholder={isSoloTier ? 'Ada Personal Desk' : 'Northstar Product Studio'}
                  />
                </div>

                {isSoloTier && (
                  <div className="onb-finops-opt" style={{ gridColumn: '1 / -1' }}>
                    <div className="onb-finops-opt__head">
                      <div>
                        <strong style={{ fontSize: 14 }}>
                          Personal FinOps &amp; advisory spend alerts (Optional)
                        </strong>
                        <p style={{ fontSize: 12.5, color: 'rgba(51, 9, 31, 0.72)', marginTop: 2 }}>
                          Off by default on Solo Maker. Turn this on only if you want monthly API
                          spend alerts or a freelance GL cost center.
                        </p>
                      </div>
                      <button
                        type="button"
                        role="switch"
                        aria-checked={finopsEnabled}
                        aria-label="Enable optional personal FinOps"
                        className={`onb-switch ${finopsEnabled ? 'onb-switch--on' : ''}`}
                        onClick={() => {
                          const next = !finopsEnabled;
                          setFinopsEnabled(next);
                          if (next) {
                            setCostCenterCode((prev) => prev || 'GL-6420-SOLO');
                            setMonthlyBudget((prev) => prev || '150');
                          }
                        }}
                      >
                        <span className="onb-switch__thumb" />
                      </button>
                    </div>
                  </div>
                )}

                {(!isSoloTier || finopsEnabled) && (
                  <>
                    <div className="onb-field">
                      <label htmlFor="onb-gl">
                        GL Cost Center Code {!isSoloTier ? '(Optional)' : '(Optional)'}
                      </label>
                      <input
                        id="onb-gl"
                        type="text"
                        value={costCenterCode}
                        onChange={(e) => setCostCenterCode(e.target.value)}
                        placeholder={isSoloTier ? 'GL-6420-SOLO' : 'GL-6420-ENG'}
                      />
                    </div>
                    <div className="onb-field">
                      <label htmlFor="onb-budget">
                        Monthly Advisory Spend Alert (USD, 0 = none · non-blocking)
                      </label>
                      <input
                        id="onb-budget"
                        type="number"
                        min={0}
                        step={25}
                        value={monthlyBudget}
                        onChange={(e) => setMonthlyBudget(e.target.value)}
                        placeholder="0 (no alert)"
                      />
                    </div>
                  </>
                )}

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

                <div style={{ display: 'flex', gap: 10, alignItems: 'center', flexWrap: 'wrap' }}>
                  {isSoloTier && finopsEnabled && (
                    <button
                      type="button"
                      disabled={submitting}
                      className="acct-action-btn"
                      style={{ fontSize: 13, padding: '9px 14px' }}
                      onClick={() => void finishAndRoute(true)}
                    >
                      Skip FinOps
                    </button>
                  )}
                  <button
                    type="submit"
                    disabled={submitting}
                    className="bill-cta bill-cta--primary"
                    style={{ width: 'auto', padding: '11px 22px' }}
                  >
                    {submitting
                      ? 'Launching Workspace…'
                      : isSoloTier && !finopsEnabled
                        ? 'Open My Usage & Insights →'
                        : 'Launch Intelligence Ops →'}
                  </button>
                </div>
              </div>
            </form>
          )}
        </section>

        {/* Right: Sticky Live Split-Screen Preview */}
        <OnboardingLivePreview
          workspaceName={workspaceName || auth.session.account?.display_name || 'Your Workspace'}
          tier={effectiveTier}
          interval={statusData?.billing_interval ?? initialInterval}
          finopsEnabled={isSoloTier ? finopsEnabled : true}
          costCenterCode={costCenterCode}
          monthlyBudgetUsd={monthlyBudget.trim() ? Number(monthlyBudget) || 0 : 0}
          archetypeLabel={selectedArchetype.label}
          teammateHandle={teammateHandle}
          step={activeStep}
        />
      </div>
    </div>
  );
}
