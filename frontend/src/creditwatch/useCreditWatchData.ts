// [LAYER: UI]
'use client';

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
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
  const [liveOverview, setLiveOverview] = useState<CreditWatchOverviewResponse | null>(null);
  const [shardOverview, setShardOverview] = useState<CreditWatchOverviewResponse | null>(null);
  const [liveReachable, setLiveReachable] = useState(false);
  const [loading, setLoading] = useState(true);
  const [mutating, setMutating] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [localOverlay, setLocalOverlay] = useState<LocalCreditWatchOverlay>(() =>
    emptyLocalOverlay(),
  );
  const [cachedProfiles, setCachedProfiles] = useState<
    Record<string, ProviderCreditProfileResponse>
  >({});
  const cachedProfilesRef = useRef<Record<string, ProviderCreditProfileResponse>>({});
  cachedProfilesRef.current = cachedProfiles;

  useEffect(() => {
    setLocalOverlay(readLocalOverlay());
    const cached = readCachedCreditWatchOverview();
    if (cached) {
      setShardOverview((prev) => prev ?? cached);
      setLoading(false);
    }
  }, []);

  const refresh = useCallback(async () => {
    let shardTimer: ReturnType<typeof setTimeout> | null = setTimeout(() => {
      shardTimer = null;
      void loadCuratedJsonbShard<CreditWatchOverviewResponse>('creditwatch')
        .then((decoded) => {
          if (decoded?.payload && Array.isArray(decoded.payload.registry)) {
            setShardOverview((prev) => prev ?? decoded.payload);
          }
        })
        .catch(() => {});
    }, 150);

    try {
      const res = await fetch('/api/creditwatch/v1/overview', {
        headers: { Accept: 'application/json' },
      });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const json = (await res.json()) as CreditWatchOverviewResponse;
      if (json && Array.isArray(json.registry)) {
        const hasObserved = (json.observed_turns_total ?? 0) > 0;
        if (hasObserved) {
          if (shardTimer) {
            clearTimeout(shardTimer);
            shardTimer = null;
          }
          writeCachedCreditWatchOverview(json);
          setLiveOverview(json);
          setLiveReachable(true);
          setError(null);
        } else {
          // Cold-boot 0-turn overview: keep warm/shard overview rather than flashing empty NR state
          const decoded = await loadCuratedJsonbShard<CreditWatchOverviewResponse>('creditwatch');
          if (decoded?.payload && Array.isArray(decoded.payload.registry)) {
            setShardOverview((prev) => prev ?? decoded.payload);
          }
        }
      }
    } catch {
      setLiveReachable(false);
      // On static-export or offline deployments, load the authoritative Rust-computed
      // GLXB v2 shard (`shard_0011_creditwatch.jsonb`) before falling back to local synthesis.
      try {
        const decoded = await loadCuratedJsonbShard<CreditWatchOverviewResponse>('creditwatch');
        if (decoded?.payload && Array.isArray(decoded.payload.registry)) {
          setShardOverview((prev) => prev ?? decoded.payload);
        }
      } catch {
        // Fall back cleanly to local deterministic synthesis
      }
    } finally {
      if (shardTimer) {
        clearTimeout(shardTimer);
        shardTimer = null;
      }
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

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

  const overview = liveOverview ?? (hasLocalSessionOverlay ? synthesized.overview : (shardOverview ?? synthesized.overview));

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
            cachedProfilesRef.current = { ...cachedProfilesRef.current, [providerId]: prof };
            setCachedProfiles((prev) => ({ ...prev, [providerId]: prof }));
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
      return cachedProfilesRef.current[providerId] ?? synthesized.profilesById[providerId] ?? null;
    },
    [synthesized.profilesById],
  );

  const submitCommitteeAction = useCallback(
    async (
      payload: CommitteeActionPayload,
    ): Promise<{ ok: boolean; publication?: CreditPublication; message?: string }> => {
      setMutating(true);
      setError(null);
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
            setError(msg);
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
        setError(msg);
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
      setError(null);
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
            setError(msg);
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
        setError(msg);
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
      setError(null);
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
            setError(msg);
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
        setError(msg);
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
      setError(null);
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
            setError(msg);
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
        setError(msg);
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
      setError(null);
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
            setError(msg);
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
        setError(msg);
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
      setError(null);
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
            setError(msg);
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
        setError(msg);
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
      setError(null);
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
            setError(msg);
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
        setError(msg);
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
      setError(null);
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
            setError(msg);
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
        setError(msg);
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
    loading,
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
