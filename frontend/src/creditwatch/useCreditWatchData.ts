// [LAYER: UI]
'use client';

import {
  startTransition,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from 'react';
import { loadCuratedJsonbShard } from '@/rankings/heav3nsShards';
import { useMarketData } from '@/rankings/useMarketData';
import type {
  CommitteeActionPayload,
  CreditPublication,
  CreditWatchOverviewResponse,
  PlaceCreditWatchPayload,
  ProviderCreditProfileResponse,
  ReleaseOverridePayload,
  ResolveCreditWatchPayload,
  ResolveExternalEvidencePayload,
  RunPeriodicReviewPayload,
  SubmitExternalEvidencePayload,
} from './types';
import {
  applyLocalCommitteeAction,
  applyLocalExternalEvidence,
  applyLocalPeriodicReview,
  applyLocalPlaceCreditWatch,
  applyLocalPublishComparative,
  applyLocalReleaseOverride,
  applyLocalResolveCreditWatch,
  applyLocalResolveExternalEvidence,
  emptyLocalOverlay,
  synthesizeLocalCreditWatchOverview,
  type LocalCreditWatchOverlay,
} from './fallbackEngine';

const LOCAL_OVERLAY_KEY = 'meowacc.creditwatch.local_overlay.v1';
const CREDITWATCH_LOCAL_CACHE_KEY = 'meowacc.creditwatch.overview.v2';
const CREDITWATCH_LOCAL_TTL_MS = 24 * 60 * 60 * 1000;
const CREDITWATCH_REVALIDATE_MS = 15_000;
const CREDITWATCH_SHARD_RACE_MS = 140;

interface CreditWatchStoreState {
  liveOverview: CreditWatchOverviewResponse | null;
  shardOverview: CreditWatchOverviewResponse | null;
  liveReachable: boolean;
  loading: boolean;
  error: string | null;
  fetchedAtMs: number;
  hasHydrated: boolean;
  profilesById: Record<string, ProviderCreditProfileResponse>;
}

const SERVER_CW_STATE: CreditWatchStoreState = {
  liveOverview: null,
  shardOverview: null,
  liveReachable: false,
  loading: true,
  error: null,
  fetchedAtMs: 0,
  hasHydrated: false,
  profilesById: {},
};

// Module-level singleton store: deduplicates fetches across NasdaqFloorTickers,
// HomeEditorialFlow, ProviderDetailClient, and CreditWatchTerminalClient.
let cwState: CreditWatchStoreState = { ...SERVER_CW_STATE };
const cwListeners = new Set<() => void>();
let inFlightOverview: Promise<void> | null = null;
let cwLifecycleAttached = false;

function emitCw(): void {
  for (const l of cwListeners) l();
}

function setCwState(updater: (prev: CreditWatchStoreState) => CreditWatchStoreState): void {
  cwState = updater(cwState);
  emitCw();
}

function subscribeCw(listener: () => void): () => void {
  cwListeners.add(listener);
  return () => {
    cwListeners.delete(listener);
  };
}

function getClientCwSnapshot(): CreditWatchStoreState {
  return cwState;
}

function getServerCwSnapshot(): CreditWatchStoreState {
  return SERVER_CW_STATE;
}

function readCachedCreditWatchOverview(): CreditWatchOverviewResponse | null {
  if (typeof window === 'undefined') return null;
  try {
    const raw = window.localStorage.getItem(CREDITWATCH_LOCAL_CACHE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as {
      savedAtMs?: number;
      data?: CreditWatchOverviewResponse;
    };
    if (
      typeof parsed?.savedAtMs !== 'number' ||
      Date.now() - parsed.savedAtMs > CREDITWATCH_LOCAL_TTL_MS ||
      !parsed.data ||
      !Array.isArray(parsed.data.registry) ||
      (parsed.data.observed_turns_total ?? 0) === 0
    ) {
      window.localStorage.removeItem(CREDITWATCH_LOCAL_CACHE_KEY);
      return null;
    }
    return parsed.data;
  } catch {
    return null;
  }
}

function writeCachedCreditWatchOverview(overview: CreditWatchOverviewResponse): void {
  if (typeof window === 'undefined' || (overview.observed_turns_total ?? 0) === 0) return;
  try {
    window.localStorage.setItem(
      CREDITWATCH_LOCAL_CACHE_KEY,
      JSON.stringify({ savedAtMs: Date.now(), data: overview }),
    );
  } catch {
    // Ignore storage quota errors
  }
}

function consumeEarlyBootCreditWatch(): Promise<CreditWatchOverviewResponse | null> | null {
  if (typeof window === 'undefined') return null;
  const boot = (
    window as unknown as {
      __MEOWACC_BOOT__?: { creditwatch?: Promise<CreditWatchOverviewResponse | null> };
    }
  ).__MEOWACC_BOOT__;
  if (!boot?.creditwatch) return null;
  const p = boot.creditwatch;
  delete boot.creditwatch;
  return p;
}

function hydrateCwOnce(): void {
  if (typeof window === 'undefined' || cwState.hasHydrated) return;
  const cached = readCachedCreditWatchOverview();
  cwState = {
    ...cwState,
    hasHydrated: true,
    ...(cached ? { shardOverview: cwState.shardOverview ?? cached, loading: false } : {}),
  };
  if (!cwLifecycleAttached) {
    cwLifecycleAttached = true;
    const onResume = () => {
      if (document.visibilityState === 'hidden') return;
      if (Date.now() - cwState.fetchedAtMs >= CREDITWATCH_REVALIDATE_MS) {
        void fetchCreditWatchOverview(false);
      }
    };
    document.addEventListener('visibilitychange', onResume);
    window.addEventListener('online', onResume);
  }
  emitCw();
}

async function loadCwShard(): Promise<void> {
  if (cwState.shardOverview && (cwState.shardOverview.observed_turns_total ?? 0) > 0) return;
  try {
    const decoded = await loadCuratedJsonbShard<CreditWatchOverviewResponse>('creditwatch');
    if (decoded?.payload && Array.isArray(decoded.payload.registry)) {
      setCwState((prev) => ({
        ...prev,
        shardOverview: prev.shardOverview ?? decoded.payload,
        loading: false,
      }));
    }
  } catch {
    // Fall back cleanly to local deterministic synthesis
  }
}

async function fetchCreditWatchOverview(force = false): Promise<void> {
  if (typeof window === 'undefined') return;
  if (
    !force &&
    cwState.liveOverview &&
    Date.now() - cwState.fetchedAtMs < CREDITWATCH_REVALIDATE_MS
  ) {
    return;
  }
  if (inFlightOverview) return inFlightOverview;

  const needsShardRace = !cwState.liveOverview && !cwState.shardOverview;
  let shardTimer: ReturnType<typeof setTimeout> | null = needsShardRace
    ? setTimeout(() => {
        shardTimer = null;
        if (!cwState.liveOverview && !cwState.shardOverview) {
          void loadCwShard();
        }
      }, CREDITWATCH_SHARD_RACE_MS)
    : null;

  inFlightOverview = (async () => {
    try {
      let json: CreditWatchOverviewResponse | null = null;

      if (!force) {
        const bootPromise = consumeEarlyBootCreditWatch();
        if (bootPromise) {
          json = await bootPromise;
        }
      }

      if (!json) {
        const res = await fetch('/api/creditwatch/v1/overview', {
          headers: { Accept: 'application/json' },
          ...(force ? { cache: 'no-store' as const } : {}),
        });
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
        json = (await res.json()) as CreditWatchOverviewResponse;
      }

      if (json && Array.isArray(json.registry)) {
        const hasObserved = (json.observed_turns_total ?? 0) > 0;
        if (hasObserved) {
          if (shardTimer) {
            clearTimeout(shardTimer);
            shardTimer = null;
          }
          writeCachedCreditWatchOverview(json);
          startTransition(() => {
            setCwState((prev) => ({
              ...prev,
              liveOverview: json,
              liveReachable: true,
              error: null,
              fetchedAtMs: Date.now(),
              loading: false,
            }));
          });
        } else {
          await loadCwShard();
        }
      }
    } catch {
      setCwState((prev) => ({ ...prev, liveReachable: false }));
      await loadCwShard();
    } finally {
      if (shardTimer) {
        clearTimeout(shardTimer);
        shardTimer = null;
      }
      inFlightOverview = null;
      setCwState((prev) => ({ ...prev, loading: false }));
    }
  })();

  return inFlightOverview;
}

function readLocalOverlay(): LocalCreditWatchOverlay {
  if (typeof window === 'undefined') return emptyLocalOverlay();
  try {
    const raw = window.sessionStorage.getItem(LOCAL_OVERLAY_KEY);
    if (!raw) return emptyLocalOverlay();
    const parsed = JSON.parse(raw) as Partial<LocalCreditWatchOverlay>;
    return {
      states: parsed.states ?? {},
      actions: Array.isArray(parsed.actions) ? parsed.actions : [],
      cases: Array.isArray(parsed.cases) ? parsed.cases : [],
      publications: Array.isArray(parsed.publications) ? parsed.publications : [],
      externalEvidence: Array.isArray(parsed.externalEvidence) ? parsed.externalEvidence : [],
    };
  } catch {
    return emptyLocalOverlay();
  }
}

function writeLocalOverlay(overlay: LocalCreditWatchOverlay): void {
  if (typeof window === 'undefined') return;
  try {
    window.sessionStorage.setItem(LOCAL_OVERLAY_KEY, JSON.stringify(overlay));
  } catch {
    // Ignore storage quota errors
  }
}

export function useCreditWatchData() {
  const { data: marketData } = useMarketData('all');
  const snap = useSyncExternalStore(subscribeCw, getClientCwSnapshot, getServerCwSnapshot);
  const [mutating, setMutating] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);
  const [localOverlay, setLocalOverlay] = useState<LocalCreditWatchOverlay>(() =>
    emptyLocalOverlay(),
  );
  const profilesRef = useRef<Record<string, ProviderCreditProfileResponse>>(snap.profilesById);
  profilesRef.current = snap.profilesById;

  useEffect(() => {
    setLocalOverlay(readLocalOverlay());
    hydrateCwOnce();
    void fetchCreditWatchOverview(false);
  }, []);

  const refresh = useCallback(async () => {
    await fetchCreditWatchOverview(true);
  }, []);

  const synthesized = useMemo(
    () => synthesizeLocalCreditWatchOverview(marketData, localOverlay),
    [marketData, localOverlay],
  );

  // Merge local session overlay onto authoritative static shard when user runs local desk actions
  const hasLocalSessionOverlay =
    Object.keys(localOverlay.states).length > 0 ||
    localOverlay.actions.length > 0 ||
    localOverlay.cases.length > 0 ||
    localOverlay.publications.length > 0 ||
    localOverlay.externalEvidence.length > 0;

  const overview =
    snap.liveOverview ??
    (hasLocalSessionOverlay
      ? synthesized.overview
      : (snap.shardOverview ?? synthesized.overview));
  const liveReachable = snap.liveReachable;
  const error = actionError ?? snap.error;

  const fetchProviderProfile = useCallback(
    async (providerId: string): Promise<ProviderCreditProfileResponse | null> => {
      if (liveReachable) {
        try {
          const res = await fetch(
            `/api/creditwatch/v1/providers/${encodeURIComponent(providerId)}`,
            {
              headers: { Accept: 'application/json' },
              cache: 'no-store',
            },
          );
          if (res.ok) {
            const prof = (await res.json()) as ProviderCreditProfileResponse;
            setCwState((prev) => ({
              ...prev,
              profilesById: { ...prev.profilesById, [providerId]: prof },
            }));
            return prof;
          }
        } catch {
          // Fall through to synthesized profile
        }
      }
      return synthesized.profilesById[providerId] ?? null;
    },
    [liveReachable, synthesized.profilesById],
  );

  const getProfileSync = useCallback(
    (providerId: string): ProviderCreditProfileResponse | null => {
      return profilesRef.current[providerId] ?? synthesized.profilesById[providerId] ?? null;
    },
    [synthesized.profilesById],
  );

  const submitCommitteeAction = useCallback(
    async (
      payload: CommitteeActionPayload,
    ): Promise<{ ok: boolean; publication?: CreditPublication; message?: string }> => {
      setMutating(true);
      setActionError(null);
      try {
        if (liveReachable) {
          const res = await fetch('/api/creditwatch/v1/committee/action', {
            method: 'POST',
            headers: { 'content-type': 'application/json', Accept: 'application/json' },
            body: JSON.stringify(payload),
          });
          const body = await res.json().catch(() => ({}));
          if (!res.ok) {
            const msg = body?.error || body?.message || `Action failed (HTTP ${res.status})`;
            setActionError(msg);
            return { ok: false, message: msg };
          }
          await refresh();
          void fetchProviderProfile(payload.provider_id);
          return { ok: true, publication: body.publication as CreditPublication };
        }

        const profile = synthesized.profilesById[payload.provider_id];
        if (!profile) return { ok: false, message: 'Unknown provider identifier.' };
        const result = applyLocalCommitteeAction(localOverlay, profile, payload);
        setLocalOverlay(result.next);
        writeLocalOverlay(result.next);
        return { ok: true, publication: result.publication };
      } catch (e) {
        const msg = e instanceof Error ? e.message : 'Committee action failed.';
        setActionError(msg);
        return { ok: false, message: msg };
      } finally {
        setMutating(false);
      }
    },
    [liveReachable, refresh, fetchProviderProfile, synthesized.profilesById, localOverlay],
  );

  const placeOnCreditWatch = useCallback(
    async (
      payload: PlaceCreditWatchPayload,
    ): Promise<{ ok: boolean; bulletin?: CreditPublication; message?: string }> => {
      setMutating(true);
      setActionError(null);
      try {
        if (liveReachable) {
          const res = await fetch('/api/creditwatch/v1/creditwatch/place', {
            method: 'POST',
            headers: { 'content-type': 'application/json', Accept: 'application/json' },
            body: JSON.stringify(payload),
          });
          const body = await res.json().catch(() => ({}));
          if (!res.ok) {
            const msg = body?.error || body?.message || `Placement failed (HTTP ${res.status})`;
            setActionError(msg);
            return { ok: false, message: msg };
          }
          await refresh();
          void fetchProviderProfile(payload.provider_id);
          return { ok: true, bulletin: body.bulletin as CreditPublication };
        }

        const profile = synthesized.profilesById[payload.provider_id];
        if (!profile) return { ok: false, message: 'Unknown provider identifier.' };
        const result = applyLocalPlaceCreditWatch(localOverlay, profile, payload);
        setLocalOverlay(result.next);
        writeLocalOverlay(result.next);
        return { ok: true, bulletin: result.bulletin };
      } catch (e) {
        const msg = e instanceof Error ? e.message : 'CreditWatch placement failed.';
        setActionError(msg);
        return { ok: false, message: msg };
      } finally {
        setMutating(false);
      }
    },
    [liveReachable, refresh, fetchProviderProfile, synthesized.profilesById, localOverlay],
  );

  const resolveCreditWatchCase = useCallback(
    async (
      caseId: string,
      providerId: string,
      payload: ResolveCreditWatchPayload,
    ): Promise<{ ok: boolean; bulletin?: CreditPublication; message?: string }> => {
      setMutating(true);
      setActionError(null);
      try {
        if (liveReachable) {
          const res = await fetch(
            `/api/creditwatch/v1/creditwatch/${encodeURIComponent(caseId)}/resolve`,
            {
              method: 'POST',
              headers: { 'content-type': 'application/json', Accept: 'application/json' },
              body: JSON.stringify(payload),
            },
          );
          const body = await res.json().catch(() => ({}));
          if (!res.ok) {
            const msg = body?.error || body?.message || `Resolution failed (HTTP ${res.status})`;
            setActionError(msg);
            return { ok: false, message: msg };
          }
          await refresh();
          void fetchProviderProfile(providerId);
          return { ok: true, bulletin: body.bulletin as CreditPublication };
        }

        const profile = synthesized.profilesById[providerId];
        if (!profile) return { ok: false, message: 'Unknown provider identifier.' };
        const result = applyLocalResolveCreditWatch(localOverlay, caseId, profile, payload);
        setLocalOverlay(result.next);
        writeLocalOverlay(result.next);
        return { ok: true, bulletin: result.bulletin };
      } catch (e) {
        const msg = e instanceof Error ? e.message : 'Resolution failed.';
        setActionError(msg);
        return { ok: false, message: msg };
      } finally {
        setMutating(false);
      }
    },
    [liveReachable, refresh, fetchProviderProfile, synthesized.profilesById, localOverlay],
  );

  const submitExternalEvidence = useCallback(
    async (
      payload: SubmitExternalEvidencePayload,
    ): Promise<{ ok: boolean; message?: string }> => {
      setMutating(true);
      setActionError(null);
      try {
        if (liveReachable) {
          const res = await fetch('/api/creditwatch/v1/evidence', {
            method: 'POST',
            headers: { 'content-type': 'application/json', Accept: 'application/json' },
            body: JSON.stringify(payload),
          });
          const body = await res.json().catch(() => ({}));
          if (!res.ok) {
            const msg = body?.error || body?.message || `Submission failed (HTTP ${res.status})`;
            setActionError(msg);
            return { ok: false, message: msg };
          }
          await refresh();
          void fetchProviderProfile(payload.provider_id);
          return { ok: true };
        }

        const result = applyLocalExternalEvidence(localOverlay, payload);
        setLocalOverlay(result.next);
        writeLocalOverlay(result.next);
        return { ok: true };
      } catch (e) {
        const msg = e instanceof Error ? e.message : 'Evidence submission failed.';
        setActionError(msg);
        return { ok: false, message: msg };
      } finally {
        setMutating(false);
      }
    },
    [liveReachable, refresh, fetchProviderProfile, localOverlay],
  );

  const runPeriodicReview = useCallback(
    async (
      payload: RunPeriodicReviewPayload,
    ): Promise<{ ok: boolean; publication?: CreditPublication; message?: string }> => {
      setMutating(true);
      setActionError(null);
      try {
        if (liveReachable) {
          const res = await fetch('/api/creditwatch/v1/reviews/run', {
            method: 'POST',
            headers: { 'content-type': 'application/json', Accept: 'application/json' },
            body: JSON.stringify(payload),
          });
          const body = await res.json().catch(() => ({}));
          if (!res.ok) {
            const msg = body?.error || body?.message || `Review failed (HTTP ${res.status})`;
            setActionError(msg);
            return { ok: false, message: msg };
          }
          await refresh();
          return { ok: true, publication: body.publication as CreditPublication };
        }

        const result = applyLocalPeriodicReview(localOverlay, overview, payload);
        setLocalOverlay(result.next);
        writeLocalOverlay(result.next);
        return { ok: true, publication: result.publication };
      } catch (e) {
        const msg = e instanceof Error ? e.message : 'Periodic review failed.';
        setActionError(msg);
        return { ok: false, message: msg };
      } finally {
        setMutating(false);
      }
    },
    [liveReachable, refresh, localOverlay, overview],
  );

  const resolveExternalEvidence = useCallback(
    async (
      evidenceId: string,
      providerId: string,
      payload: ResolveExternalEvidencePayload,
    ): Promise<{ ok: boolean; message?: string }> => {
      setMutating(true);
      setActionError(null);
      try {
        if (liveReachable) {
          const res = await fetch(
            `/api/creditwatch/v1/evidence/${encodeURIComponent(evidenceId)}/resolve`,
            {
              method: 'POST',
              headers: { 'content-type': 'application/json', Accept: 'application/json' },
              body: JSON.stringify(payload),
            },
          );
          const body = await res.json().catch(() => ({}));
          if (!res.ok) {
            const msg = body?.error || body?.message || `Resolution failed (HTTP ${res.status})`;
            setActionError(msg);
            return { ok: false, message: msg };
          }
          await refresh();
          void fetchProviderProfile(providerId);
          return { ok: true };
        }
        const next = applyLocalResolveExternalEvidence(
          localOverlay,
          evidenceId,
          payload.resolution_note,
        );
        setLocalOverlay(next);
        writeLocalOverlay(next);
        return { ok: true };
      } catch (e) {
        const msg = e instanceof Error ? e.message : 'Failed to remediate evidence.';
        setActionError(msg);
        return { ok: false, message: msg };
      } finally {
        setMutating(false);
      }
    },
    [liveReachable, refresh, fetchProviderProfile, localOverlay],
  );

  const releaseCommitteeOverride = useCallback(
    async (
      payload: ReleaseOverridePayload,
    ): Promise<{ ok: boolean; publication?: CreditPublication; message?: string }> => {
      setMutating(true);
      setActionError(null);
      try {
        if (liveReachable) {
          const res = await fetch('/api/creditwatch/v1/committee/release-override', {
            method: 'POST',
            headers: { 'content-type': 'application/json', Accept: 'application/json' },
            body: JSON.stringify(payload),
          });
          const body = await res.json().catch(() => ({}));
          if (!res.ok) {
            const msg = body?.error || body?.message || `Release failed (HTTP ${res.status})`;
            setActionError(msg);
            return { ok: false, message: msg };
          }
          await refresh();
          void fetchProviderProfile(payload.provider_id);
          return { ok: true, publication: body.publication as CreditPublication };
        }
        const profile = synthesized.profilesById[payload.provider_id];
        if (!profile) return { ok: false, message: 'Unknown provider identifier.' };
        const result = applyLocalReleaseOverride(
          localOverlay,
          profile,
          payload.committee_chair,
          payload.rationale,
        );
        setLocalOverlay(result.next);
        writeLocalOverlay(result.next);
        return { ok: true, publication: result.publication };
      } catch (e) {
        const msg = e instanceof Error ? e.message : 'Failed to release override.';
        setActionError(msg);
        return { ok: false, message: msg };
      } finally {
        setMutating(false);
      }
    },
    [liveReachable, refresh, fetchProviderProfile, synthesized.profilesById, localOverlay],
  );

  const publishComparativeAnalysis = useCallback(
    async (
      author?: string,
    ): Promise<{ ok: boolean; publication?: CreditPublication; message?: string }> => {
      setMutating(true);
      setActionError(null);
      try {
        if (liveReachable) {
          const res = await fetch('/api/creditwatch/v1/comparative/publish', {
            method: 'POST',
            headers: { 'content-type': 'application/json', Accept: 'application/json' },
            body: JSON.stringify({ author }),
          });
          const body = await res.json().catch(() => ({}));
          if (!res.ok) {
            const msg = body?.error || body?.message || `Publish failed (HTTP ${res.status})`;
            setActionError(msg);
            return { ok: false, message: msg };
          }
          await refresh();
          return { ok: true, publication: body.publication as CreditPublication };
        }
        const result = applyLocalPublishComparative(localOverlay, overview, author);
        setLocalOverlay(result.next);
        writeLocalOverlay(result.next);
        return { ok: true, publication: result.publication };
      } catch (e) {
        const msg = e instanceof Error ? e.message : 'Failed to publish comparative study.';
        setActionError(msg);
        return { ok: false, message: msg };
      } finally {
        setMutating(false);
      }
    },
    [liveReachable, refresh, localOverlay, overview],
  );

  return {
    overview,
    liveReachable,
    loading: snap.loading,
    mutating,
    error,
    refresh,
    fetchProviderProfile,
    getProfileSync,
    submitCommitteeAction,
    placeOnCreditWatch,
    resolveCreditWatchCase,
    submitExternalEvidence,
    resolveExternalEvidence,
    releaseCommitteeOverride,
    publishComparativeAnalysis,
    runPeriodicReview,
  };
}
