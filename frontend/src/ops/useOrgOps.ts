// [LAYER: UI]
'use client';

import { useCallback, useEffect, useState } from 'react';
import {
  DEFAULT_ACCOUNT_SETTINGS,
  type AccountSettings,
  type WorkspaceSummary,
} from '@/auth/types';
import {
  AUTH_SESSION_EVENT,
  fetchAuthSessionSnapshot,
  notifyAuthSessionChanged,
  readCachedAccountSettings,
} from '@/auth/useAuthSession';
import {
  DEMO_WORKSPACES,
  synthesizeDemoStatement,
  type AccountingPeriod,
  type AccountTier,
  type OrgAccount,
  type OrgAuditEntry,
  type QuarterlyOpsStatement,
  type SeatRole,
  type SeatStatus,
  type SeatUtilizationEntry,
  type TeamSeat,
} from './types';

export interface OpsFeedback {
  tone: 'ok' | 'warn' | 'info';
  message: string;
}

const SESSION_ORG_KEY = 'meowacc.ops.session.v1';
const OPS_CONTEXT_KEY = 'meowacc.ops.context.v2';

interface LiveOrgSession {
  orgId: string;
  authMode: 'cookie' | 'desk_key';
  deskKey?: string;
  ownerInstallHash?: string;
}

interface DemoOrgOverride {
  monthly_budget_usd?: number;
  cost_center_code?: string;
  accounting_category?: string;
}

interface PersistedOpsContext {
  period: AccountingPeriod;
  demoTier: AccountTier;
  demoSeatsByTier: Record<AccountTier, SeatUtilizationEntry[]>;
  demoAuditByTier: Record<AccountTier, OrgAuditEntry[]>;
  demoOverridesByTier?: Partial<Record<AccountTier, DemoOrgOverride>>;
}

function defaultDemoSeats(): Record<AccountTier, SeatUtilizationEntry[]> {
  return {
    solo: DEMO_WORKSPACES.solo.seats,
    native: DEMO_WORKSPACES.native.seats,
    studio: DEMO_WORKSPACES.studio.seats,
    enterprise: DEMO_WORKSPACES.enterprise.seats,
  };
}

function defaultDemoAudit(): Record<AccountTier, OrgAuditEntry[]> {
  return {
    solo: DEMO_WORKSPACES.solo.auditSeed,
    native: DEMO_WORKSPACES.native.auditSeed,
    studio: DEMO_WORKSPACES.studio.auditSeed,
    enterprise: DEMO_WORKSPACES.enterprise.auditSeed,
  };
}

function buildOrgHeaders(session: LiveOrgSession, jsonBody = false): Record<string, string> {
  const headers: Record<string, string> = { Accept: 'application/json' };
  if (jsonBody) headers['Content-Type'] = 'application/json';
  if (session.deskKey) headers['X-MEOWACC-Desk-Key'] = session.deskKey;
  return headers;
}

export function useOrgOps() {
  const [period, setPeriodState] = useState<AccountingPeriod>('Q4');
  const [demoTier, setDemoTierState] = useState<AccountTier>('studio');
  const [accountSettings, setAccountSettings] =
    useState<AccountSettings>(DEFAULT_ACCOUNT_SETTINGS);
  const [demoSeatsByTier, setDemoSeatsByTier] =
    useState<Record<AccountTier, SeatUtilizationEntry[]>>(defaultDemoSeats);
  const [demoAuditByTier, setDemoAuditByTier] =
    useState<Record<AccountTier, OrgAuditEntry[]>>(defaultDemoAudit);
  const [demoOverridesByTier, setDemoOverridesByTier] = useState<
    Partial<Record<AccountTier, DemoOrgOverride>>
  >({});

  const [liveSession, setLiveSession] = useState<LiveOrgSession | null>(null);
  const [authChecked, setAuthChecked] = useState(false);
  const [authWorkspaces, setAuthWorkspaces] = useState<WorkspaceSummary[]>([]);
  const [liveOrg, setLiveOrg] = useState<OrgAccount | null>(null);
  const [liveStatement, setLiveStatement] = useState<QuarterlyOpsStatement | null>(null);
  const [liveAudit, setLiveAudit] = useState<OrgAuditEntry[]>([]);
  const [mintedKey, setMintedKey] = useState<string | null>(null);
  const [mintedInstallHash, setMintedInstallHash] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [feedback, setFeedback] = useState<OpsFeedback | null>(null);

  const persistContext = useCallback((next: PersistedOpsContext) => {
    if (typeof window === 'undefined') return;
    try {
      window.sessionStorage.setItem(OPS_CONTEXT_KEY, JSON.stringify(next));
    } catch {
      // ignore storage errors
    }
  }, []);

  // Hydrate shared cross-route context + auto-detect HttpOnly auth cookie or saved desk key
  useEffect(() => {
    if (typeof window === 'undefined') return;
    let hydratedPeriod: AccountingPeriod = 'Q4';
    const cachedSettings = readCachedAccountSettings();
    setAccountSettings(cachedSettings);
    if (
      cachedSettings.default_accounting_period === 'Q1' ||
      cachedSettings.default_accounting_period === 'Q2' ||
      cachedSettings.default_accounting_period === 'Q3' ||
      cachedSettings.default_accounting_period === 'Q4' ||
      cachedSettings.default_accounting_period === 'FY'
    ) {
      hydratedPeriod = cachedSettings.default_accounting_period;
    }

    try {
      const rawCtx = window.sessionStorage.getItem(OPS_CONTEXT_KEY);
      if (rawCtx) {
        const parsed = JSON.parse(rawCtx) as Partial<PersistedOpsContext>;
        if (parsed.period) hydratedPeriod = parsed.period;
        if (parsed.demoTier) setDemoTierState(parsed.demoTier);
        if (parsed.demoSeatsByTier) setDemoSeatsByTier(parsed.demoSeatsByTier);
        if (parsed.demoAuditByTier) setDemoAuditByTier(parsed.demoAuditByTier);
        if (parsed.demoOverridesByTier) setDemoOverridesByTier(parsed.demoOverridesByTier);
      }
    } catch {
      // ignore storage errors
    }
    setPeriodState(hydratedPeriod);

    let cancelled = false;
    const hydrateLiveAuth = async () => {
      // 1. Prefer live HttpOnly cookie session (deduplicated with StudioHeader)
      const data = await fetchAuthSessionSnapshot();
      if (!cancelled && data?.authenticated && data.active_org_id) {
        setAuthWorkspaces(data.workspaces ?? []);
        setLiveSession({ orgId: data.active_org_id, authMode: 'cookie' });
        setAuthChecked(true);
        return;
      }

      // 2. Fallback to explicit Desk Key session if provisioned directly
      try {
        const raw = window.sessionStorage.getItem(SESSION_ORG_KEY);
        if (!cancelled && raw) {
          const parsed = JSON.parse(raw) as {
            orgId?: string;
            deskKey?: string;
            ownerInstallHash?: string;
          };
          if (parsed.orgId && parsed.deskKey) {
            setLiveSession({
              orgId: parsed.orgId,
              authMode: 'desk_key',
              deskKey: parsed.deskKey,
              ownerInstallHash: parsed.ownerInstallHash,
            });
            setAuthChecked(true);
            return;
          }
        }
      } catch {
        // Ignore storage errors
      }
      if (!cancelled) {
        setLiveSession(null);
        setLiveOrg(null);
        setLiveStatement(null);
        setLiveAudit([]);
        setAuthWorkspaces([]);
        setAuthChecked(true);
      }
    };

    void hydrateLiveAuth();
    const onAuthChanged = () => {
      void hydrateLiveAuth();
    };
    window.addEventListener(AUTH_SESSION_EVENT, onAuthChanged);
    return () => {
      cancelled = true;
      window.removeEventListener(AUTH_SESSION_EVENT, onAuthChanged);
    };
  }, []);

  const setPeriod = useCallback(
    (nextPeriod: AccountingPeriod) => {
      setPeriodState(nextPeriod);
      persistContext({
        period: nextPeriod,
        demoTier,
        demoSeatsByTier,
        demoAuditByTier,
        demoOverridesByTier,
      });
    },
    [demoAuditByTier, demoOverridesByTier, demoSeatsByTier, demoTier, persistContext],
  );

  const setDemoTier = useCallback(
    (nextTier: AccountTier) => {
      setDemoTierState(nextTier);
      persistContext({
        period,
        demoTier: nextTier,
        demoSeatsByTier,
        demoAuditByTier,
        demoOverridesByTier,
      });
    },
    [demoAuditByTier, demoOverridesByTier, demoSeatsByTier, period, persistContext],
  );

  const fetchLiveOrg = useCallback(
    async (session: LiveOrgSession) => {
      try {
        const headers = buildOrgHeaders(session, false);
        const activeYear = new Date().getUTCFullYear();
        const [orgRes, stmtRes, audRes] = await Promise.all([
          fetch(`/api/orgs/${encodeURIComponent(session.orgId)}`, {
            credentials: 'include',
            headers,
          }),
          fetch(
            `/api/orgs/${encodeURIComponent(session.orgId)}/statement?period=${encodeURIComponent(period)}&year=${activeYear}`,
            { credentials: 'include', headers },
          ),
          fetch(`/api/orgs/${encodeURIComponent(session.orgId)}/audit?limit=40`, {
            credentials: 'include',
            headers,
          }),
        ]);
        if (!orgRes.ok || !stmtRes.ok) return false;
        const orgJson = (await orgRes.json()) as { org: OrgAccount; seats: TeamSeat[] };
        const stmtJson = (await stmtRes.json()) as QuarterlyOpsStatement;
        const audJson = audRes.ok ? ((await audRes.json()) as { events?: OrgAuditEntry[] }) : null;
        setLiveOrg(orgJson.org);
        setLiveStatement(stmtJson);
        setLiveAudit(Array.isArray(audJson?.events) ? audJson.events : []);
        if (!session.ownerInstallHash && orgJson.seats[0]?.install_hash) {
          setMintedInstallHash(orgJson.seats[0].install_hash);
        }
        return true;
      } catch {
        return false;
      }
    },
    [period],
  );

  useEffect(() => {
    if (liveSession) void fetchLiveOrg(liveSession);
  }, [liveSession, fetchLiveOrg]);

  const isLive = Boolean(liveSession && liveStatement && liveOrg);
  const rawDemoSeed = DEMO_WORKSPACES[demoTier];
  const demoOverride = demoOverridesByTier[demoTier];
  const demoSeed = demoOverride
    ? {
        ...rawDemoSeed,
        org: {
          ...rawDemoSeed.org,
          monthly_budget_usd: demoOverride.monthly_budget_usd ?? rawDemoSeed.org.monthly_budget_usd,
          cost_center_code: demoOverride.cost_center_code ?? rawDemoSeed.org.cost_center_code,
          accounting_category:
            demoOverride.accounting_category ?? rawDemoSeed.org.accounting_category,
        },
      }
    : rawDemoSeed;
  const statement: QuarterlyOpsStatement =
    isLive && liveStatement
      ? liveStatement
      : synthesizeDemoStatement(demoSeed, demoSeatsByTier[demoTier], period);
  const monthlyBudgetUsd = isLive && liveOrg ? liveOrg.monthly_budget_usd : demoSeed.org.monthly_budget_usd;
  const auditEvents: OrgAuditEntry[] = isLive ? liveAudit : demoAuditByTier[demoTier];
  const quarterHistory = demoSeed.quarterHistory;

  const updateDemoState = useCallback(
    (
      nextSeats: Record<AccountTier, SeatUtilizationEntry[]>,
      nextAudit: Record<AccountTier, OrgAuditEntry[]>,
    ) => {
      setDemoSeatsByTier(nextSeats);
      setDemoAuditByTier(nextAudit);
      persistContext({
        period,
        demoTier,
        demoSeatsByTier: nextSeats,
        demoAuditByTier: nextAudit,
        demoOverridesByTier,
      });
    },
    [demoOverridesByTier, demoTier, period, persistContext],
  );

  const switchAuthWorkspace = useCallback(
    async (orgId: string) => {
      if (!liveSession || liveSession.authMode !== 'cookie') return;
      setBusy(true);
      setFeedback(null);
      try {
        const res = await fetch('/api/auth/switch-workspace', {
          method: 'POST',
          credentials: 'include',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ org_id: orgId }),
        });
        if (!res.ok) {
          setFeedback({ tone: 'warn', message: 'Could not switch active workspace.' });
          return;
        }
        const data = (await res.json()) as { workspaces?: WorkspaceSummary[] };
        if (data.workspaces) setAuthWorkspaces(data.workspaces);
        const nextSess: LiveOrgSession = { orgId, authMode: 'cookie' };
        setLiveSession(nextSess);
        await fetchLiveOrg(nextSess);
        setFeedback({ tone: 'ok', message: 'Switched active workspace across all Ops views.' });
      } finally {
        setBusy(false);
      }
    },
    [fetchLiveOrg, liveSession],
  );

  const rotateLiveDeskKey = useCallback(async () => {
    if (!liveSession) return;
    setBusy(true);
    setFeedback(null);
    try {
      const res = await fetch(`/api/orgs/${encodeURIComponent(liveSession.orgId)}/rotate-key`, {
        method: 'POST',
        credentials: 'include',
        headers: buildOrgHeaders(liveSession, false),
      });
      if (!res.ok) {
        setFeedback({ tone: 'warn', message: 'Key rotation failed — verify active session.' });
        return;
      }
      const rotated = (await res.json()) as { desk_key: string };
      const nextSession: LiveOrgSession =
        liveSession.authMode === 'desk_key'
          ? { ...liveSession, deskKey: rotated.desk_key }
          : liveSession;
      setLiveSession(nextSession);
      setMintedKey(rotated.desk_key);
      if (liveSession.authMode === 'desk_key') {
        try {
          window.sessionStorage.setItem(SESSION_ORG_KEY, JSON.stringify(nextSession));
        } catch {
          // ignore
        }
      }
      await fetchLiveOrg(nextSession);
      setFeedback({
        tone: 'ok',
        message: 'Org Desk Key rotated immediately. Prior key is revoked and logged in audit trail.',
      });
    } finally {
      setBusy(false);
    }
  }, [liveSession, fetchLiveOrg]);

  const recordSampleAttributedTurn = useCallback(async () => {
    if (!liveSession) return;
    const installHash = liveSession.ownerInstallHash ?? mintedInstallHash;
    if (!installHash) return;
    setBusy(true);
    setFeedback(null);
    try {
      const now = Date.now();
      const suffix = Math.random().toString(16).slice(2, 8);
      const batch = [
        {
          schema: 'heav3ns.telemetry/v2',
          eventId: `org-live-ship-${now}-${suffix}`,
          turnId: `turn-ship-${suffix}`,
          frameIndex: 1,
          timestampMs: now,
          provider: 'anthropic',
          model: 'claude-sonnet-4',
          runtimeVersion: '1.1.2',
          appVersion: '16.4.9',
          arch: 'arm64',
          osFamily: 'macos',
          clientInstallHash: installHash,
          sessionHash: `sess-${suffix}`,
          privacyClass: 'structural_only',
          execution: {
            outcome: 'completed',
            turnKind: 'interactive',
            durationMs: 2450,
            ttftMs: 280,
            llmRounds: 2,
            llmWaitMs: 1620,
            toolExecMs: 560,
            casMs: 85,
            approvalWaitMs: 0,
          },
          dag: {
            toolsRun: 3,
            parallelToolRounds: 1,
            maxParallelTools: 3,
            coalescedReads: 1,
            serializedEdges: 1,
            retries: 0,
            toolSummaries: [],
          },
          tokens: {
            promptTokens: 12800,
            cachedPromptTokens: 10600,
            completionTokens: 640,
            reasoningTokens: 180,
            tokensExact: true,
            billingKind: 'metered',
            estimatedUsd: 0.018,
            prefixStatus: 'stable',
            compactionTriggered: false,
            compactionInputTokens: 0,
            compactionOutputTokens: 0,
          },
          ergonomics: {},
          safety: {
            filesChangedCount: 2,
            linesAdded: 44,
            linesRemoved: 12,
            casSnapshotCreated: true,
            casUndoInvoked: false,
            commandsRun: 1,
            commandsSandboxed: 1,
            commandsFailed: 0,
            ciGateRan: true,
            ciGatePassed: true,
            ciGateBlockingCount: 0,
            ciGateDurationMs: 320,
          },
        },
        {
          schema: 'heav3ns.telemetry/v2',
          eventId: `org-live-local-${now}-${suffix}`,
          turnId: `turn-local-${suffix}`,
          frameIndex: 1,
          timestampMs: now + 500,
          provider: 'ollama',
          model: 'qwen3-coder:local',
          runtimeVersion: '1.1.2',
          appVersion: '16.4.9',
          arch: 'arm64',
          osFamily: 'macos',
          clientInstallHash: installHash,
          sessionHash: `sess-loc-${suffix}`,
          privacyClass: 'structural_only',
          execution: {
            outcome: 'completed',
            turnKind: 'interactive',
            durationMs: 3900,
            ttftMs: 160,
            llmRounds: 2,
            llmWaitMs: 2600,
            toolExecMs: 920,
            casMs: 85,
            approvalWaitMs: 0,
          },
          dag: {
            toolsRun: 2,
            parallelToolRounds: 1,
            maxParallelTools: 2,
            coalescedReads: 1,
            serializedEdges: 0,
            retries: 0,
            toolSummaries: [],
          },
          tokens: {
            promptTokens: 9600,
            cachedPromptTokens: 7100,
            completionTokens: 480,
            reasoningTokens: 0,
            tokensExact: true,
            billingKind: 'local_no_bill',
            estimatedUsd: null,
            prefixStatus: 'stable',
            compactionTriggered: false,
            compactionInputTokens: 0,
            compactionOutputTokens: 0,
          },
          ergonomics: {},
          safety: {
            filesChangedCount: 1,
            linesAdded: 28,
            linesRemoved: 6,
            casSnapshotCreated: true,
            casUndoInvoked: false,
            commandsRun: 1,
            commandsSandboxed: 1,
            commandsFailed: 0,
            ciGateRan: true,
            ciGatePassed: true,
            ciGateBlockingCount: 0,
            ciGateDurationMs: 280,
          },
        },
      ];
      const res = await fetch('/api/telemetry/ingest', {
        method: 'POST',
        credentials: 'include',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(batch),
      });
      if (res.ok) {
        await fetchLiveOrg(liveSession);
        setFeedback({
          tone: 'ok',
          message:
            'Attributed 2 live verified turns ($0.018 metered + $0.0000 local) — statement reconciled and SHA-256 recomputed.',
        });
      }
    } finally {
      setBusy(false);
    }
  }, [liveSession, mintedInstallHash, fetchLiveOrg]);

  const addSeat = useCallback(
    async (input: {
      handle: string;
      role: SeatRole;
      department: string;
      monthlyCap: number | null;
    }) => {
      const handle = input.handle.trim();
      if (!handle) {
        setFeedback({ tone: 'warn', message: 'Enter a seat handle (e.g. "jordan-backend").' });
        return;
      }
      setBusy(true);
      setFeedback(null);
      try {
        if (liveSession) {
          const res = await fetch(`/api/orgs/${encodeURIComponent(liveSession.orgId)}/seats`, {
            method: 'POST',
            credentials: 'include',
            headers: buildOrgHeaders(liveSession, true),
            body: JSON.stringify({
              display_handle: handle,
              role: input.role,
              department: input.department.trim() || 'Engineering',
              monthly_budget_cap_usd: input.monthlyCap,
            }),
          });
          if (!res.ok) {
            const err = (await res.json().catch(() => ({}))) as { message?: string };
            setFeedback({
              tone: 'warn',
              message: err.message ?? 'Could not add seat (check duplicate handle or seat limit).',
            });
            return;
          }
          const seat = (await res.json()) as TeamSeat;
          await fetchLiveOrg(liveSession);
          setFeedback({
            tone: 'ok',
            message: `Provisioned seat "${seat.display_handle}" (install hash: ${seat.install_hash}).`,
          });
          return;
        }

        const currentSeats = demoSeatsByTier[demoTier];
        if (currentSeats.some((s) => s.display_handle.toLowerCase() === handle.toLowerCase())) {
          setFeedback({ tone: 'warn', message: `Seat handle "${handle}" already exists.` });
          return;
        }
        const activeCount = currentSeats.filter((s) => s.status !== 'suspended').length;
        if (activeCount >= demoSeed.org.seat_limit) {
          setFeedback({
            tone: 'warn',
            message: `Seat limit reached (${activeCount}/${demoSeed.org.seat_limit}) on ${demoSeed.label}.`,
          });
          return;
        }
        const newSeat: SeatUtilizationEntry = {
          seat_id: `seat_demo_${Date.now()}`,
          display_handle: handle,
          role: input.role,
          department: input.department.trim() || 'Engineering',
          status: 'active',
          turns: 0,
          verified_ship_rate: 0,
          metered_usd: 0,
          monthly_budget_cap_usd: input.monthlyCap,
          budget_utilization_pct: 0,
          cap_breached: false,
          reclamation_recommended: false,
        };
        const nextSeats = {
          ...demoSeatsByTier,
          [demoTier]: [...demoSeatsByTier[demoTier], newSeat],
        };
        const auditEntry: OrgAuditEntry = {
          id: `aud_${Date.now()}`,
          org_id: demoSeed.org.org_id,
          action: 'seat_provisioned',
          actor: 'org-admin',
          detail: `Provisioned seat '${handle}' (${input.role}, dept ${newSeat.department})`,
          created_at: new Date().toISOString(),
        };
        const nextAudit = {
          ...demoAuditByTier,
          [demoTier]: [auditEntry, ...demoAuditByTier[demoTier]].slice(0, 30),
        };
        updateDemoState(nextSeats, nextAudit);
        setFeedback({
          tone: 'ok',
          message: `Provisioned seat "${handle}" in ${demoSeed.org.name}.`,
        });
      } finally {
        setBusy(false);
      }
    },
    [liveSession, fetchLiveOrg, demoSeatsByTier, demoAuditByTier, demoTier, demoSeed, updateDemoState],
  );

  const toggleSeatStatus = useCallback(
    async (seatId: string, nextStatus: SeatStatus) => {
      setBusy(true);
      setFeedback(null);
      try {
        if (liveSession) {
          const res = await fetch(
            `/api/orgs/${encodeURIComponent(liveSession.orgId)}/seats/${encodeURIComponent(seatId)}`,
            {
              method: 'PATCH',
              credentials: 'include',
              headers: buildOrgHeaders(liveSession, true),
              body: JSON.stringify({ status: nextStatus }),
            },
          );
          if (!res.ok) {
            const err = (await res.json().catch(() => ({}))) as { message?: string };
            setFeedback({ tone: 'warn', message: err.message ?? 'Seat update rejected.' });
            return;
          }
          await fetchLiveOrg(liveSession);
          setFeedback({
            tone: 'ok',
            message:
              nextStatus === 'suspended'
                ? 'Seat reclaimed and suspended — audit log and utilization updated.'
                : 'Seat reactivated.',
          });
          return;
        }

        const target = demoSeatsByTier[demoTier].find((s) => s.seat_id === seatId);
        const nextSeats = {
          ...demoSeatsByTier,
          [demoTier]: demoSeatsByTier[demoTier].map((s) =>
            s.seat_id === seatId
              ? {
                  ...s,
                  status: nextStatus,
                  reclamation_recommended:
                    nextStatus === 'suspended' ? false : s.reclamation_recommended,
                }
              : s,
          ),
        };
        const nextAudit = target
          ? {
              ...demoAuditByTier,
              [demoTier]: [
                {
                  id: `aud_${Date.now()}`,
                  org_id: demoSeed.org.org_id,
                  action: nextStatus === 'suspended' ? 'seat_reclaimed' : 'seat_updated',
                  actor: 'org-admin',
                  detail: `Seat '${target.display_handle}': status=${nextStatus}`,
                  created_at: new Date().toISOString(),
                },
                ...demoAuditByTier[demoTier],
              ].slice(0, 30),
            }
          : demoAuditByTier;
        updateDemoState(nextSeats, nextAudit);
        setFeedback({
          tone: 'ok',
          message:
            nextStatus === 'suspended'
              ? 'Reclaimed idle seat — utilization and audit trail updated.'
              : 'Reactivated team seat.',
        });
      } finally {
        setBusy(false);
      }
    },
    [liveSession, fetchLiveOrg, demoSeatsByTier, demoAuditByTier, demoTier, demoSeed.org.org_id, updateDemoState],
  );

  const updateSeatCap = useCallback(
    async (seatId: string, newCapUsd: number | null) => {
      if (newCapUsd !== null && (!Number.isFinite(newCapUsd) || newCapUsd < 0)) return;
      const normalizedCap = newCapUsd !== null && newCapUsd > 0 ? newCapUsd : null;
      setBusy(true);
      setFeedback(null);
      try {
        if (liveSession) {
          const res = await fetch(
            `/api/orgs/${encodeURIComponent(liveSession.orgId)}/seats/${encodeURIComponent(seatId)}`,
            {
              method: 'PATCH',
              credentials: 'include',
              headers: buildOrgHeaders(liveSession, true),
              body: JSON.stringify({ monthly_budget_cap_usd: normalizedCap }),
            },
          );
          if (res.ok) {
            await fetchLiveOrg(liveSession);
            setFeedback({
              tone: 'ok',
              message:
                normalizedCap !== null
                  ? `Updated advisory monthly spend alert target to $${normalizedCap.toFixed(0)}/mo (observability only, never blocks execution).`
                  : 'Cleared seat monthly spend alert target.',
            });
          }
          return;
        }

        const target = demoSeatsByTier[demoTier].find((s) => s.seat_id === seatId);
        const nextSeats = {
          ...demoSeatsByTier,
          [demoTier]: demoSeatsByTier[demoTier].map((s) =>
            s.seat_id === seatId ? { ...s, monthly_budget_cap_usd: normalizedCap } : s,
          ),
        };
        const nextAudit = target
          ? {
              ...demoAuditByTier,
              [demoTier]: [
                {
                  id: `aud_${Date.now()}`,
                  org_id: demoSeed.org.org_id,
                  action: 'seat_updated',
                  actor: 'org-admin',
                  detail:
                    normalizedCap !== null
                      ? `Seat '${target.display_handle}': advisory alert target updated to $${normalizedCap.toFixed(0)}/mo`
                      : `Seat '${target.display_handle}': advisory alert target cleared`,
                  created_at: new Date().toISOString(),
                },
                ...demoAuditByTier[demoTier],
              ].slice(0, 30),
            }
          : demoAuditByTier;
        updateDemoState(nextSeats, nextAudit);
        setFeedback({
          tone: 'ok',
          message:
            normalizedCap !== null
              ? `Updated advisory spend alert target to $${normalizedCap.toFixed(0)}/mo — observability recalculated.`
              : 'Cleared seat spend alert target — observability recalculated.',
        });
      } finally {
        setBusy(false);
      }
    },
    [liveSession, fetchLiveOrg, demoSeatsByTier, demoAuditByTier, demoTier, demoSeed.org.org_id, updateDemoState],
  );

  const reclaimAllIdleSeats = useCallback(async () => {
    setBusy(true);
    setFeedback(null);
    try {
      if (liveSession) {
        const res = await fetch(
          `/api/orgs/${encodeURIComponent(liveSession.orgId)}/seats/reclaim-idle`,
          {
            method: 'POST',
            credentials: 'include',
            headers: buildOrgHeaders(liveSession, false),
          },
        );
        if (!res.ok) {
          const err = (await res.json().catch(() => ({}))) as { message?: string };
          setFeedback({ tone: 'warn', message: err.message ?? 'Batch reclamation failed.' });
          return;
        }
        const data = (await res.json()) as {
          reclaimed_count: number;
          freed_monthly_cap_usd: number;
        };
        await fetchLiveOrg(liveSession);
        setFeedback({
          tone: 'ok',
          message:
            data.reclaimed_count > 0
              ? `Reclaimed ${data.reclaimed_count} idle seat(s), freeing $${data.freed_monthly_cap_usd.toFixed(0)}/mo in monthly caps.`
              : 'No idle non-owner seats needed reclamation.',
        });
        return;
      }

      const idleSeats = demoSeatsByTier[demoTier].filter(
        (s) => s.status === 'idle' && s.role !== 'owner',
      );
      if (idleSeats.length === 0) {
        setFeedback({ tone: 'info', message: 'All non-owner seats are already active or reclaimed.' });
        return;
      }
      const freedCap = idleSeats.reduce((acc, s) => acc + (s.monthly_budget_cap_usd ?? 0), 0);
      const handles = idleSeats.map((s) => s.display_handle);
      const nextSeats = {
        ...demoSeatsByTier,
        [demoTier]: demoSeatsByTier[demoTier].map((s) =>
          s.status === 'idle' && s.role !== 'owner'
            ? { ...s, status: 'suspended' as SeatStatus, reclamation_recommended: false }
            : s,
        ),
      };
      const nextAudit = {
        ...demoAuditByTier,
        [demoTier]: [
          {
            id: `aud_${Date.now()}`,
            org_id: demoSeed.org.org_id,
            action: 'batch_idle_seats_reclaimed',
            actor: 'org-admin',
            detail: `Reclaimed ${idleSeats.length} idle seat(s) [${handles.join(', ')}] freeing $${freedCap.toFixed(2)}/mo in caps`,
            created_at: new Date().toISOString(),
          },
          ...demoAuditByTier[demoTier],
        ].slice(0, 30),
      };
      updateDemoState(nextSeats, nextAudit);
      setFeedback({
        tone: 'ok',
        message: `Reclaimed ${idleSeats.length} idle seat(s), freeing $${freedCap.toFixed(0)}/mo in caps — logged to Audit Trail.`,
      });
    } finally {
      setBusy(false);
    }
  }, [liveSession, fetchLiveOrg, demoSeatsByTier, demoAuditByTier, demoTier, demoSeed.org.org_id, updateDemoState]);

  const updateOrgFinops = useCallback(
    async (input: {
      monthlyBudgetUsd?: number;
      costCenterCode?: string;
      accountingCategory?: string;
      finopsEnabled?: boolean;
    }) => {
      setBusy(true);
      setFeedback(null);
      try {
        if (liveSession) {
          const res = await fetch(`/api/orgs/${encodeURIComponent(liveSession.orgId)}`, {
            method: 'PATCH',
            credentials: 'include',
            headers: buildOrgHeaders(liveSession, true),
            body: JSON.stringify({
              monthly_budget_usd: input.monthlyBudgetUsd,
              cost_center_code: input.costCenterCode,
              accounting_category: input.accountingCategory,
              finops_enabled: input.finopsEnabled,
            }),
          });
          if (!res.ok) {
            const err = (await res.json().catch(() => ({}))) as { message?: string };
            setFeedback({ tone: 'warn', message: err.message ?? 'Could not update FinOps controls.' });
            return;
          }
          await fetchLiveOrg(liveSession);
          notifyAuthSessionChanged();
          setFeedback({
            tone: 'ok',
            message:
              input.finopsEnabled === false
                ? 'Optional personal FinOps turned off. Budget caps cleared — your coding insights stay active.'
                : input.finopsEnabled === true
                  ? 'Personal FinOps enabled. Configure optional spend caps or GL codes anytime.'
                  : 'Updated monthly budget and GL classification — logged to Audit Trail.',
          });
          return;
        }

        const nextOverrides: Partial<Record<AccountTier, DemoOrgOverride>> = {
          ...demoOverridesByTier,
          [demoTier]: {
            ...demoOverridesByTier[demoTier],
            ...(input.monthlyBudgetUsd !== undefined
              ? { monthly_budget_usd: input.monthlyBudgetUsd }
              : {}),
            ...(input.costCenterCode ? { cost_center_code: input.costCenterCode.trim() } : {}),
            ...(input.accountingCategory
              ? { accounting_category: input.accountingCategory.trim() }
              : {}),
          },
        };
        const nextAudit = {
          ...demoAuditByTier,
          [demoTier]: [
            {
              id: `aud_${Date.now()}`,
              org_id: demoSeed.org.org_id,
              action: 'org_finops_updated',
              actor: 'org-admin',
              detail: `Updated FinOps controls: budget=$${(input.monthlyBudgetUsd ?? demoSeed.org.monthly_budget_usd).toFixed(2)}/mo, cost_center=${input.costCenterCode ?? demoSeed.org.cost_center_code}`,
              created_at: new Date().toISOString(),
            },
            ...demoAuditByTier[demoTier],
          ].slice(0, 30),
        };
        setDemoOverridesByTier(nextOverrides);
        setDemoAuditByTier(nextAudit);
        persistContext({
          period,
          demoTier,
          demoSeatsByTier,
          demoAuditByTier: nextAudit,
          demoOverridesByTier: nextOverrides,
        });
        setFeedback({
          tone: 'ok',
          message: 'FinOps budget and GL controls updated across all Intelligence Ops views.',
        });
      } finally {
        setBusy(false);
      }
    },
    [
      liveSession,
      fetchLiveOrg,
      demoOverridesByTier,
      demoTier,
      demoAuditByTier,
      demoSeed.org.org_id,
      demoSeed.org.monthly_budget_usd,
      demoSeed.org.cost_center_code,
      persistContext,
      period,
      demoSeatsByTier,
    ],
  );

  const resetPreviewData = useCallback(() => {
    const freshSeats = defaultDemoSeats();
    const freshAudit = defaultDemoAudit();
    setDemoOverridesByTier({});
    setDemoSeatsByTier(freshSeats);
    setDemoAuditByTier(freshAudit);
    persistContext({
      period,
      demoTier,
      demoSeatsByTier: freshSeats,
      demoAuditByTier: freshAudit,
      demoOverridesByTier: {},
    });
    setFeedback({ tone: 'info', message: 'Reference workspace reset to initial snapshot.' });
  }, [demoTier, period, persistContext]);

  const disconnectLiveOrg = useCallback(() => {
    setLiveSession(null);
    setLiveOrg(null);
    setLiveStatement(null);
    setLiveAudit([]);
    setMintedKey(null);
    setMintedInstallHash(null);
    try {
      window.sessionStorage.removeItem(SESSION_ORG_KEY);
    } catch {
      // ignore
    }
    setFeedback({ tone: 'info', message: 'Disconnected from live workspace.' });
  }, []);

  return {
    isLive,
    authChecked,
    authMode: liveSession?.authMode ?? null,
    authWorkspaces,
    accountSettings,
    period,
    setPeriod,
    demoTier,
    setDemoTier,
    statement,
    monthlyBudgetUsd,
    auditEvents,
    quarterHistory,
    mintedKey,
    mintedInstallHash,
    busy,
    feedback,
    switchAuthWorkspace,
    updateOrgFinops,
    rotateLiveDeskKey,
    recordSampleAttributedTurn,
    addSeat,
    toggleSeatStatus,
    updateSeatCap,
    reclaimAllIdleSeats,
    resetPreviewData,
    disconnectLiveOrg,
  };
}
