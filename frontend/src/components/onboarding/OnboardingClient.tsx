// [LAYER: UI]
'use client';

import Link from 'next/link';
import { useRouter } from 'next/navigation';
import { useEffect, useState, type FormEvent } from 'react';
import type { SeatRole } from '@/auth/types';
import { useAuthSession } from '@/auth/useAuthSession';
import { OnboardingLivePreview } from '@/components/onboarding/OnboardingLivePreview';
import { McpQuickConnect } from '@/components/mcp/McpQuickConnect';
import { sanitizeAuthReturnTo } from '@/components/auth/GoogleSignInButton';
import {
  clearOnboardingDraft,
  completeOnboarding,
  DEFAULT_ARCHETYPES,
  getOnboardingStatus,
  loadOnboardingDraft,
  ONBOARDING_ROUTES,
  saveOnboardingDraft,
} from '@/onboarding/routing';
import type { OnboardingStatusResponse, WorkspaceArchetypePreset } from '@/onboarding/types';

export function OnboardingClient() {
  const router = useRouter();
  const auth = useAuthSession();

  const [statusData, setStatusData] = useState<OnboardingStatusResponse | null>(null);
  const [archetypes, setArchetypes] = useState<WorkspaceArchetypePreset[]>(DEFAULT_ARCHETYPES);
  const [banner, setBanner] = useState<{ kind: 'success' | 'error' | 'info'; text: string } | null>(
    null,
  );
  const [returnTo, setReturnTo] = useState<string>('');
  const [stage, setStage] = useState<'workspace' | 'connect'>('workspace');
  const [completedDestination, setCompletedDestination] = useState<string>(
    ONBOARDING_ROUTES.soloHome,
  );
  const [mcpVerified, setMcpVerified] = useState<boolean>(false);

  // Workspace setup form state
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

    if (params.get('stage') === 'connect') {
      setStage('connect');
    }

    const rawReturnTo =
      params.get('return_to')?.trim() ||
      window.sessionStorage.getItem('meowacc.onboarding.return_to') ||
      '';
    const safeReturnTo = rawReturnTo ? sanitizeAuthReturnTo(rawReturnTo, '') : '';
    if (safeReturnTo) {
      window.sessionStorage.setItem('meowacc.onboarding.return_to', safeReturnTo);
      setReturnTo(safeReturnTo);
    }

    if (draft?.workspaceName) setWorkspaceName(draft.workspaceName);
    if (typeof draft?.finopsEnabled === 'boolean') {
      setFinopsEnabled(draft.finopsEnabled);
    }
    if (draft?.costCenterCode) setCostCenterCode(draft.costCenterCode);
    if (typeof draft?.monthlyBudgetUsd === 'number' && draft.monthlyBudgetUsd > 0) {
      setMonthlyBudget(String(draft.monthlyBudgetUsd));
    }
    if (draft?.archetype) {
      setArchetypeId(draft.archetype);
    }
  }, []);

  // Load live workspace status once authenticated
  useEffect(() => {
    if (auth.mode !== 'live' || !auth.session.authenticated) return;
    let active = true;
    const run = async () => {
      try {
        const st = await getOnboardingStatus();
        if (!active) return;
        setStatusData(st);
        if (st.archetypes?.length) setArchetypes(st.archetypes);
        setWorkspaceName((prev) => prev || st.org_name);
        const serverFinops = Boolean(st.finops_enabled);
        setFinopsEnabled(serverFinops);
        if (st.archetype) setArchetypeId(st.archetype);
        if (serverFinops) {
          setCostCenterCode((prev) => prev || (st.cost_center_code !== 'PERSONAL' ? st.cost_center_code : 'GL-6420-ENG'));
          setMonthlyBudget((prev) => prev || (st.monthly_budget_usd > 0 ? String(Math.round(st.monthly_budget_usd)) : '150'));
        }
      } catch {
        // Defaults already initialized
      }
    };
    void run();
    return () => {
      active = false;
    };
  }, [auth.mode, auth.session.authenticated]);

  // Redirect signed-out visitors to Signup carrying return_to
  useEffect(() => {
    if (auth.mode === 'live' && !auth.session.authenticated) {
      const q = new URLSearchParams({ mode: 'signup' });
      if (returnTo) q.set('return_to', returnTo);
      router.replace(`/auth?${q.toString()}`);
    }
  }, [auth.mode, auth.session.authenticated, returnTo, router]);

  // Persist draft as user edits
  useEffect(() => {
    if (!auth.session.authenticated) return;
    const parsedBudget = Number(monthlyBudget);
    saveOnboardingDraft({
      step: 2,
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
    });
  }, [auth.session, workspaceName, finopsEnabled, costCenterCode, monthlyBudget, archetypeId]);

  const selectedArchetype =
    archetypes.find((a) => a.id === archetypeId) ?? archetypes[0] ?? DEFAULT_ARCHETYPES[0];

  const handleSelectArchetype = (preset: WorkspaceArchetypePreset) => {
    setArchetypeId(preset.id);
    if (preset.id === 'solo_hacker') {
      setFinopsEnabled(false);
      setCostCenterCode('');
      setMonthlyBudget('');
    } else {
      setFinopsEnabled(true);
      setCostCenterCode(preset.default_cost_center);
      setMonthlyBudget(
        preset.default_monthly_budget_usd > 0 ? String(preset.default_monthly_budget_usd) : '',
      );
    }
  };

  const finishAndRoute = async (skipFinops: boolean, directExit = false) => {
    setBanner(null);
    setSubmitting(true);
    try {
      const parsedBudget = monthlyBudget.trim() === '' ? 0 : Number(monthlyBudget);
      const useFinops = !skipFinops && finopsEnabled;
      const res = await completeOnboarding({
        workspace_name: workspaceName.trim() || undefined,
        archetype: archetypeId,
        finops_enabled: useFinops,
        skip_finops: !useFinops,
        cost_center_code: useFinops ? costCenterCode.trim() || undefined : undefined,
        monthly_budget_usd:
          useFinops && Number.isFinite(parsedBudget) && parsedBudget >= 0 ? parsedBudget : 0,
        initial_teammate_handle: teammateHandle.trim() ? teammateHandle.trim() : undefined,
        initial_teammate_role: teammateHandle.trim() ? teammateRole : undefined,
        initial_teammate_department: selectedArchetype.default_department,
      });
      setStatusData(res);
      clearOnboardingDraft();
      await auth.refresh();
      const destination = !useFinops
        ? ONBOARDING_ROUTES.soloHome
        : ONBOARDING_ROUTES.consoleHome;
      setCompletedDestination(destination);
      if (returnTo) {
        if (typeof window !== 'undefined') {
          window.sessionStorage.removeItem('meowacc.onboarding.return_to');
        }
        router.push(returnTo);
      } else if (directExit) {
        router.push(destination);
      } else {
        setStage('connect');
        setBanner({
          kind: 'success',
          text: 'Workspace ready! Connect your coding harness now (30 seconds) or jump straight into your dashboard.',
        });
      }
    } catch (err) {
      setBanner({
        kind: 'error',
        text: err instanceof Error ? err.message : 'Could not complete onboarding',
      });
    } finally {
      setSubmitting(false);
    }
  };

  const handleCompleteWorkspace = async (e: FormEvent) => {
    e.preventDefault();
    await finishAndRoute(!finopsEnabled);
  };

  if (auth.mode === 'loading') {
    return (
      <div className="onb-main">
        <div className="onb-card">
          <span className="bill-eyebrow">MEOW/ACC ONBOARDING</span>
          <h1 style={{ fontSize: 24 }}>Loading your workspace onboarding state…</h1>
        </div>
      </div>
    );
  }

  return (
    <div className="onb-main">
      <div className={`onb-layout ${stage === 'connect' ? 'onb-layout--connect' : ''}`}>
        {/* Left / Main: 3-Stage Stepper + Workspace Setup or Connect Harness */}
        <section className="onb-card" aria-label="Workspace onboarding">
          <div>
            <h1 style={{ fontSize: 28, marginTop: 2 }}>
              {stage === 'connect'
                ? 'Connect your coding harness'
                : 'Set up your workspace'}
            </h1>
            <p style={{ fontSize: 13.5, color: 'rgba(51, 9, 31, 0.74)', marginTop: 4 }}>
              {stage === 'connect'
                ? 'Link Claude Code, Cursor, Codex CLI, VS Code, Windsurf, or Antigravity via MCP so your usage, sessions, and error fixes stream automatically — zero prompts or code ever leave your machine.'
                : `Signed in as ${auth.session.account?.email ?? 'your account'}. All native Mac, VS Code, CLI, Swarm, Projects, Bots, and Overlay capabilities are unlocked — name your workspace and connect your IDE.`}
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
              className={`onb-step ${stage === 'connect' ? 'onb-step--done' : 'onb-step--active'}`}
              aria-current={stage === 'workspace' ? 'step' : undefined}
            >
              <span className="onb-step__num" aria-hidden="true">
                {stage === 'connect' ? '✓' : '2'}
              </span>
              <span>2. Workspace</span>
            </div>
            <div
              className={`onb-step ${stage === 'connect' ? (mcpVerified ? 'onb-step--done' : 'onb-step--active') : ''}`}
              aria-current={stage === 'connect' ? 'step' : undefined}
            >
              <span className="onb-step__num" aria-hidden="true">
                {mcpVerified ? '✓' : '3'}
              </span>
              <span>3. Connect Harness</span>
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

          {stage === 'connect' ? (
            <div style={{ display: 'flex', flexDirection: 'column', gap: 18 }}>
              <McpQuickConnect
                variant="onboarding"
                returnToPath="/onboarding?stage=connect"
                onVerified={() => setMcpVerified(true)}
              />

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
                      setBanner(null);
                      setStage('workspace');
                    }}
                  >
                    ← Workspace Settings
                  </button>
                  <Link
                    href="/auth/device"
                    style={{ fontSize: 12.5, fontWeight: 700, color: 'var(--pink-600)' }}
                  >
                    Pair Mac App
                  </Link>
                </div>

                <div style={{ display: 'flex', gap: 10, alignItems: 'center', flexWrap: 'wrap' }}>
                  {!mcpVerified && (
                    <button
                      type="button"
                      className="acct-action-btn"
                      style={{ fontSize: 13, padding: '9px 14px' }}
                      onClick={() => router.push(completedDestination)}
                    >
                      Skip for now
                    </button>
                  )}
                  <button
                    type="button"
                    className="bill-cta bill-cta--primary"
                    style={{ width: 'auto', padding: '11px 22px' }}
                    onClick={() => router.push(completedDestination)}
                  >
                    {mcpVerified
                      ? 'Connected! Open My Dashboard →'
                      : completedDestination === ONBOARDING_ROUTES.consoleHome
                        ? 'Launch Intelligence Ops →'
                        : 'Open My Usage & Insights →'}
                  </button>
                </div>
              </div>
            </div>
          ) : (
            <form
              onSubmit={(e) => void handleCompleteWorkspace(e)}
              style={{ display: 'flex', flexDirection: 'column', gap: 18 }}
            >
            <div>
              <div style={{ fontSize: 12.5, fontWeight: 700, marginBottom: 8 }}>
                Workspace Profile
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
              <div className="onb-field" style={{ gridColumn: '1 / -1' }}>
                <label htmlFor="onb-ws-name">Workspace Name</label>
                <input
                  id="onb-ws-name"
                  type="text"
                  required
                  value={workspaceName}
                  onChange={(e) => setWorkspaceName(e.target.value)}
                  placeholder="Ada Personal Desk"
                />
              </div>

              <div className="onb-finops-opt" style={{ gridColumn: '1 / -1' }}>
                <div className="onb-finops-opt__head">
                  <div>
                    <strong style={{ fontSize: 14 }}>
                      FinOps &amp; advisory spend alerts (Optional)
                    </strong>
                    <p style={{ fontSize: 12.5, color: 'rgba(51, 9, 31, 0.72)', marginTop: 2 }}>
                      Off by default. Turn this on if you want monthly API spend alerts or a GL
                      cost center.
                    </p>
                  </div>
                  <button
                    type="button"
                    role="switch"
                    aria-checked={finopsEnabled}
                    aria-label="Enable optional FinOps"
                    className={`onb-switch ${finopsEnabled ? 'onb-switch--on' : ''}`}
                    onClick={() => {
                      const next = !finopsEnabled;
                      setFinopsEnabled(next);
                      if (next) {
                        setCostCenterCode((prev) => prev || 'GL-6420-ENG');
                        setMonthlyBudget((prev) => prev || '150');
                      }
                    }}
                  >
                    <span className="onb-switch__thumb" />
                  </button>
                </div>
              </div>

              {finopsEnabled && (
                <>
                  <div className="onb-field">
                    <label htmlFor="onb-gl">GL Cost Center Code (Optional)</label>
                    <input
                      id="onb-gl"
                      type="text"
                      value={costCenterCode}
                      onChange={(e) => setCostCenterCode(e.target.value)}
                      placeholder="GL-6420-ENG"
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

              <div className="onb-field" style={{ gridColumn: '1 / -1' }}>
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
                <Link href="/auth/device" style={{ fontSize: 12.5, fontWeight: 700, color: 'var(--pink-600)' }}>
                  Pair Mac App
                </Link>
                {statusData && (
                  <span style={{ fontSize: 12, color: 'rgba(51, 9, 31, 0.6)' }}>
                    {statusData.seats_used} active seat{statusData.seats_used === 1 ? '' : 's'}
                  </span>
                )}
              </div>

              <div style={{ display: 'flex', gap: 10, alignItems: 'center', flexWrap: 'wrap' }}>
                <button
                  type="button"
                  disabled={submitting}
                  className="acct-action-btn"
                  style={{ fontSize: 13, padding: '9px 14px' }}
                  onClick={() => void finishAndRoute(true, true)}
                >
                  Skip to Dashboard
                </button>
                <button
                  type="submit"
                  disabled={submitting}
                  className="bill-cta bill-cta--primary"
                  style={{ width: 'auto', padding: '11px 22px' }}
                >
                  {submitting
                    ? 'Saving Workspace…'
                    : returnTo
                      ? 'Save & Continue →'
                      : 'Save & Connect Harness →'}
                </button>
              </div>
            </div>
          </form>
          )}
        </section>

        {/* Right: Sticky Live Split-Screen Preview (visible on Workspace step) */}
        {stage === 'workspace' && (
          <OnboardingLivePreview
            workspaceName={workspaceName || auth.session.account?.display_name || 'Your Workspace'}
            finopsEnabled={finopsEnabled}
            costCenterCode={costCenterCode}
            monthlyBudgetUsd={monthlyBudget.trim() ? Number(monthlyBudget) || 0 : 0}
            archetypeLabel={selectedArchetype.label}
            teammateHandle={teammateHandle}
          />
        )}
      </div>
    </div>
  );
}
