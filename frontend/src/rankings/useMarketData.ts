// [LAYER: UI]
'use client';

import {
  startTransition,
  useCallback,
  useEffect,
  useMemo,
  useSyncExternalStore,
} from 'react';
import type { RankingWindow, ReplayFeedback } from './types';
import {
  invalidateShardedCache,
  loadCuratedJsonbShard,
} from './heav3nsShards';
import {
  buildEmptyMarketSnapshot,
  type MarketSnapshotResponse,
} from './marketTypes';

const WATCHLIST_STORAGE_KEY = 'meowacc.terminal.watchlist.v1';
const SNAPSHOT_LOCAL_KEY = 'meowacc.market.snapshot.v3';
const SIGNALS_SESSION_KEY = 'meowacc.market.signals.v2';
const SNAPSHOTS_AUDIT_SESSION_KEY = 'meowacc.market.audit.v2';
const REVALIDATE_TTL_MS = 15_000;
const SESSION_CACHE_TTL_MS = 60_000;
const LOCAL_SNAPSHOT_TTL_MS = 24 * 60 * 60 * 1000;
const SHARD_RACE_DELAY_MS = 120;
const COLD_RETRY_DELAYS_MS = [3_000, 6_000, 12_000] as const;

export interface MarketSignalRecord {
  id: string;
  kind: string;
  severity: 'positive' | 'warning' | 'info' | string;
  title: string;
  detail: string;
  model_slug: string;
  ticker: string;
  provider_id: string;
  metric_label: string;
}

export interface PublicationAuditRecord {
  revision: number;
  published_at_ms: number;
  next_refresh_at_ms: number;
  cadence_seconds: number;
  trigger_source: string;
  observed_turns: number;
  observed_models: number;
  sealed_shards: number;
  newly_sealed_shards: number;
  shards_compacted: number;
  snapshot_sha256: string;
}

export interface GlxbShardAuditRecord {
  revision: number;
  route: string;
  shard_id: number;
  schema_id: string;
  file_name: string;
  record_count: number;
  byte_size: number;
  raw_byte_size: number;
  compression_ratio: number;
  sha256: string;
}

export interface MarketSnapshotsAuditPayload {
  publications: PublicationAuditRecord[];
  glxb_shards: GlxbShardAuditRecord[];
  persistence?: {
    durability_mode?: string;
    state_version?: number;
    authoritative_seq?: number;
    wal_records?: number;
    compactions?: number;
  };
}

interface StoreState {
  snapshotsByWindow: Partial<Record<RankingWindow, MarketSnapshotResponse>>;
  fetchedAtByWindow: Partial<Record<RankingWindow, number>>;
  pendingByWindow: Partial<Record<RankingWindow, boolean>>;
  lastKnownSnapshot: MarketSnapshotResponse | null;
  shardSnapshot: MarketSnapshotResponse | null;
  signals: MarketSignalRecord[] | null;
  signalsFetchedAt: number;
  snapshotsAudit: MarketSnapshotsAuditPayload | null;
  snapshotsAuditFetchedAt: number;
  reachable: boolean;
  hasHydratedClient: boolean;
  syncing: boolean;
  feedback: ReplayFeedback | null;
  lastLiveFlashMs: number;
  watchlist: string[];
}

const SERVER_EMPTY_SNAPSHOT = buildEmptyMarketSnapshot();

function readStoredWatchlist(): string[] {
  if (typeof window === 'undefined') return [];
  try {
    const raw = window.localStorage.getItem(WATCHLIST_STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed.filter((x): x is string => typeof x === 'string') : [];
  } catch {
    return [];
  }
}

interface SessionCacheEnvelope<T> {
  savedAtMs: number;
  data: T;
}

function readPersistedJson<T>(
  storage: Storage | null,
  key: string,
  maxAgeMs: number,
): T | null {
  if (!storage) return null;
  try {
    const raw = storage.getItem(key);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as Partial<SessionCacheEnvelope<T>>;
    if (
      typeof parsed?.savedAtMs !== 'number' ||
      !Number.isFinite(parsed.savedAtMs) ||
      Date.now() - parsed.savedAtMs > maxAgeMs ||
      parsed.data === undefined
    ) {
      storage.removeItem(key);
      return null;
    }
    return parsed.data;
  } catch {
    return null;
  }
}

function writePersistedJson<T>(storage: Storage | null, key: string, value: T): void {
  if (!storage) return;
  try {
    const envelope: SessionCacheEnvelope<T> = { savedAtMs: Date.now(), data: value };
    storage.setItem(key, JSON.stringify(envelope));
  } catch {
    // Ignore storage quota errors
  }
}

function readSessionJson<T>(key: string, maxAgeMs = SESSION_CACHE_TTL_MS): T | null {
  if (typeof window === 'undefined') return null;
  return readPersistedJson<T>(window.sessionStorage, key, maxAgeMs);
}

function writeSessionJson<T>(key: string, value: T): void {
  if (typeof window === 'undefined') return;
  writePersistedJson(window.sessionStorage, key, value);
}

function readLocalSnapshot(): MarketSnapshotResponse | null {
  if (typeof window === 'undefined') return null;
  const fromLocal = readPersistedJson<MarketSnapshotResponse>(
    window.localStorage,
    SNAPSHOT_LOCAL_KEY,
    LOCAL_SNAPSHOT_TTL_MS,
  );
  if (fromLocal && (fromLocal.schedule?.observed_turns ?? 0) > 0) return fromLocal;
  const legacy = readPersistedJson<MarketSnapshotResponse>(
    window.sessionStorage,
    'meowacc.market.snapshot.v2',
    LOCAL_SNAPSHOT_TTL_MS,
  );
  return legacy && (legacy.schedule?.observed_turns ?? 0) > 0 ? legacy : null;
}

function writeLocalSnapshot(value: MarketSnapshotResponse): void {
  if (typeof window === 'undefined') return;
  writePersistedJson(window.localStorage, SNAPSHOT_LOCAL_KEY, value);
}

// Module-level singleton state: persists instantaneously across ALL Next.js route changes
// with zero empty-state flash, deduplicated in-flight fetches, and 1 shared SSE connection.
let state: StoreState = {
  snapshotsByWindow: {},
  fetchedAtByWindow: {},
  pendingByWindow: {},
  lastKnownSnapshot: null,
  shardSnapshot: null,
  signals: null,
  signalsFetchedAt: 0,
  snapshotsAudit: null,
  snapshotsAuditFetchedAt: 0,
  reachable: false,
  hasHydratedClient: false,
  syncing: false,
  feedback: null,
  lastLiveFlashMs: 0,
  watchlist: [],
};

const listeners = new Set<() => void>();
const inFlightWindows = new Map<RankingWindow, Promise<void>>();
let inFlightShard: Promise<void> | null = null;
let inFlightSignals: Promise<void> | null = null;
let inFlightAudit: Promise<void> | null = null;
let coldRetryTimer: ReturnType<typeof setTimeout> | null = null;
let coldRetryAttempt = 0;

// Ref-counted shared SSE connection with a 4-second grace window so route switches never reconnect SSE
let sseRefCount = 0;
let activeSseWindow: RankingWindow = 'all';
let sharedEventSource: EventSource | null = null;
let sseCloseGraceTimer: ReturnType<typeof setTimeout> | null = null;
let sseDebounceTimer: ReturnType<typeof setTimeout> | null = null;
let storageListenerAttached = false;

function emit(): void {
  for (const l of listeners) {
    l();
  }
}

function setState(updater: (prev: StoreState) => StoreState): void {
  state = updater(state);
  emit();
}

type MeowaccBootPayload = {
  market?: Promise<MarketSnapshotResponse | null>;
  creditwatch?: Promise<unknown>;
};

function consumeEarlyBootMarket(): Promise<MarketSnapshotResponse | null> | null {
  if (typeof window === 'undefined') return null;
  const boot = (window as unknown as { __MEOWACC_BOOT__?: MeowaccBootPayload })
    .__MEOWACC_BOOT__;
  if (!boot?.market) return null;
  const p = boot.market;
  delete boot.market;
  return p;
}

let lifecycleListenersAttached = false;

function ensureLifecycleAutoHeal(): void {
  if (typeof window === 'undefined' || lifecycleListenersAttached) return;
  lifecycleListenersAttached = true;
  const onResume = () => {
    if (document.visibilityState === 'hidden') return;
    // Heal OS-suspended SSE connections on mobile unlock / tab resume
    if (
      sseRefCount > 0 &&
      sharedEventSource &&
      sharedEventSource.readyState === EventSource.CLOSED
    ) {
      sharedEventSource.close();
      sharedEventSource = null;
      openSharedSse();
    }
    const lastFetched = state.fetchedAtByWindow[activeSseWindow] ?? 0;
    if (Date.now() - lastFetched >= REVALIDATE_TTL_MS) {
      void fetchMarketWindow(activeSseWindow);
    }
  };
  document.addEventListener('visibilitychange', onResume);
  window.addEventListener('online', onResume);
}

function hydrateFromBrowserStorageOnce(): void {
  if (typeof window === 'undefined' || state.hasHydratedClient) return;
  const storedWatch = readStoredWatchlist();
  const cachedSnap = readLocalSnapshot();
  const cachedSignals = readSessionJson<MarketSignalRecord[]>(SIGNALS_SESSION_KEY);
  const cachedAudit = readSessionJson<MarketSnapshotsAuditPayload>(SNAPSHOTS_AUDIT_SESSION_KEY);

  const hasWarmSnap = Boolean(cachedSnap && (cachedSnap.schedule?.observed_turns ?? 0) > 0);
  state = {
    ...state,
    hasHydratedClient: true,
    watchlist: storedWatch,
    ...(hasWarmSnap && cachedSnap
      ? {
          snapshotsByWindow: {
            ...state.snapshotsByWindow,
            all: state.snapshotsByWindow.all ?? cachedSnap,
          },
          lastKnownSnapshot: state.lastKnownSnapshot ?? cachedSnap,
        }
      : {}),
    ...(cachedSignals ? { signals: state.signals ?? cachedSignals } : {}),
    ...(cachedAudit ? { snapshotsAudit: state.snapshotsAudit ?? cachedAudit } : {}),
  };

  if (!storageListenerAttached) {
    storageListenerAttached = true;
    window.addEventListener('storage', (e) => {
      if (e.key === WATCHLIST_STORAGE_KEY) {
        setState((prev) => ({ ...prev, watchlist: readStoredWatchlist() }));
      }
    });
  }
  ensureLifecycleAutoHeal();
  emit();
}

async function loadShardFallback(): Promise<void> {
  if (state.shardSnapshot) return;
  if (inFlightShard) return inFlightShard;
  inFlightShard = (async () => {
    try {
      const res = await loadCuratedJsonbShard<MarketSnapshotResponse>('market');
      if (res?.payload) {
        setState((prev) => ({
          ...prev,
          shardSnapshot: res.payload,
          lastKnownSnapshot: prev.lastKnownSnapshot ?? res.payload,
        }));
      }
    } finally {
      inFlightShard = null;
    }
  })();
  return inFlightShard;
}

function scheduleColdBootRetry(windowFilter: RankingWindow): void {
  if (typeof window === 'undefined' || windowFilter !== 'all') return;
  if (coldRetryTimer || coldRetryAttempt >= COLD_RETRY_DELAYS_MS.length) return;
  const delayMs = COLD_RETRY_DELAYS_MS[coldRetryAttempt];
  coldRetryAttempt += 1;
  coldRetryTimer = setTimeout(() => {
    coldRetryTimer = null;
    void fetchMarketWindow('all', { force: true });
  }, delayMs);
}

function clearColdBootRetry(): void {
  if (coldRetryTimer) {
    clearTimeout(coldRetryTimer);
    coldRetryTimer = null;
  }
  coldRetryAttempt = 0;
}

export async function fetchMarketWindow(
  windowFilter: RankingWindow = 'all',
  opts?: { force?: boolean },
): Promise<void> {
  if (typeof window === 'undefined') return;
  const now = Date.now();
  const lastFetched = state.fetchedAtByWindow[windowFilter] ?? 0;
  if (
    !opts?.force &&
    state.snapshotsByWindow[windowFilter] &&
    now - lastFetched < REVALIDATE_TTL_MS
  ) {
    return;
  }
  const existing = inFlightWindows.get(windowFilter);
  if (existing) return existing;

  setState((prev) => ({
    ...prev,
    pendingByWindow: { ...prev.pendingByWindow, [windowFilter]: true },
  }));

  // If we have NO warm local snapshot or shard yet, race the live API against the 32KB edge
  // GLXB shard after a 120ms head-start so cold container starts NEVER leave the UI at 0.
  const needsInstantBackup =
    windowFilter === 'all' && !state.lastKnownSnapshot && !state.shardSnapshot;
  let shardRaceTimer: ReturnType<typeof setTimeout> | null = needsInstantBackup
    ? setTimeout(() => {
        shardRaceTimer = null;
        if (!state.lastKnownSnapshot && !state.shardSnapshot) {
          void loadShardFallback();
        }
      }, SHARD_RACE_DELAY_MS)
    : null;

  const promise = (async () => {
    try {
      let payload: MarketSnapshotResponse | null = null;

      // Consume HTML-byte-0 preloaded fetch promise on initial 'all' load (zero JS waterfall)
      if (windowFilter === 'all' && !opts?.force) {
        const bootPromise = consumeEarlyBootMarket();
        if (bootPromise) {
          payload = await bootPromise;
        }
      }

      if (!payload) {
        const qs = windowFilter !== 'all' ? `?window=${encodeURIComponent(windowFilter)}` : '';
        const res = await fetch(`/api/market/v1/snapshot${qs}`, {
          headers: { Accept: 'application/json' },
        });
        if (!res.ok) {
          setState((prev) => ({ ...prev, reachable: false }));
          await loadShardFallback();
          if (res.status >= 500) {
            scheduleColdBootRetry(windowFilter);
          }
          return;
        }
        const ct = res.headers.get('content-type') ?? '';
        if (!ct.includes('application/json')) {
          setState((prev) => ({ ...prev, reachable: false }));
          await loadShardFallback();
          return;
        }
        payload = (await res.json()) as MarketSnapshotResponse;
      }

      const observed = (payload.schedule?.observed_turns ?? 0) > 0;
      if (shardRaceTimer && observed) {
        clearTimeout(shardRaceTimer);
        shardRaceTimer = null;
      }
      if (windowFilter === 'all' && observed) {
        clearColdBootRetry();
        writeLocalSnapshot(payload);
      }
      startTransition(() => {
        setState((prev) => ({
          ...prev,
          reachable: true,
          snapshotsByWindow:
            windowFilter === 'all' && !observed && prev.snapshotsByWindow.all
              ? prev.snapshotsByWindow
              : { ...prev.snapshotsByWindow, [windowFilter]: payload },
          fetchedAtByWindow:
            windowFilter === 'all' && !observed
              ? prev.fetchedAtByWindow
              : { ...prev.fetchedAtByWindow, [windowFilter]: Date.now() },
          lastKnownSnapshot: observed ? payload : prev.lastKnownSnapshot ?? payload,
        }));
      });
      if (!observed && windowFilter === 'all') {
        await loadShardFallback();
        scheduleColdBootRetry(windowFilter);
      }
    } catch {
      setState((prev) => ({ ...prev, reachable: false }));
      await loadShardFallback();
      scheduleColdBootRetry(windowFilter);
    } finally {
      if (shardRaceTimer) {
        clearTimeout(shardRaceTimer);
        shardRaceTimer = null;
      }
      inFlightWindows.delete(windowFilter);
      setState((prev) => ({
        ...prev,
        pendingByWindow: { ...prev.pendingByWindow, [windowFilter]: false },
      }));
    }
  })();

  inFlightWindows.set(windowFilter, promise);
  return promise;
}

export async function fetchMarketSignals(force = false): Promise<void> {
  if (typeof window === 'undefined') return;
  if (!force && state.signals && Date.now() - state.signalsFetchedAt < REVALIDATE_TTL_MS) return;
  if (inFlightSignals) return inFlightSignals;
  inFlightSignals = (async () => {
    try {
      const res = await fetch('/api/market/v1/signals', {
        headers: { Accept: 'application/json' },
      });
      if (!res.ok) return;
      const json = (await res.json()) as { signals?: MarketSignalRecord[] };
      if (Array.isArray(json.signals)) {
        writeSessionJson(SIGNALS_SESSION_KEY, json.signals);
        startTransition(() => {
          setState((prev) => ({
            ...prev,
            signals: json.signals ?? prev.signals,
            signalsFetchedAt: Date.now(),
          }));
        });
      }
    } catch {
      // Fallback computed from cached snapshot
    } finally {
      inFlightSignals = null;
    }
  })();
  return inFlightSignals;
}

export async function fetchMarketSnapshotsAudit(force = false): Promise<void> {
  if (typeof window === 'undefined') return;
  if (
    !force &&
    state.snapshotsAudit &&
    Date.now() - state.snapshotsAuditFetchedAt < REVALIDATE_TTL_MS
  ) {
    return;
  }
  if (inFlightAudit) return inFlightAudit;
  inFlightAudit = (async () => {
    try {
      const res = await fetch('/api/market/v1/snapshots', {
        headers: { Accept: 'application/json' },
      });
      if (!res.ok) return;
      const json = (await res.json()) as Partial<MarketSnapshotsAuditPayload>;
      const normalized: MarketSnapshotsAuditPayload = {
        publications: Array.isArray(json.publications) ? json.publications : [],
        glxb_shards: Array.isArray(json.glxb_shards) ? json.glxb_shards : [],
        persistence: json.persistence,
      };
      writeSessionJson(SNAPSHOTS_AUDIT_SESSION_KEY, normalized);
      startTransition(() => {
        setState((prev) => ({
          ...prev,
          snapshotsAudit: normalized,
          snapshotsAuditFetchedAt: Date.now(),
        }));
      });
    } catch {
      // Graceful fallback
    } finally {
      inFlightAudit = null;
    }
  })();
  return inFlightAudit;
}

/**
 * Hover/focus prefetch helper called by `MarketSubNav` so route transitions paint with warm data
 * before the click even lands.
 */
export function prefetchMarketRoute(href: string): void {
  if (typeof window === 'undefined') return;
  void fetchMarketWindow('all');
  if (href.startsWith('/signals')) {
    void fetchMarketSignals();
  } else if (href.startsWith('/snapshots')) {
    void fetchMarketSnapshotsAudit();
  }
}

function openSharedSse(): void {
  if (typeof window === 'undefined' || typeof EventSource === 'undefined' || sharedEventSource) {
    return;
  }
  try {
    const es = new EventSource('/api/market/v1/stream');
    const onLiveEvent = () => {
      if (sseDebounceTimer) clearTimeout(sseDebounceTimer);
      sseDebounceTimer = setTimeout(() => {
        setState((prev) => ({ ...prev, lastLiveFlashMs: Date.now() }));
        void fetchMarketWindow('all', { force: true });
        if (activeSseWindow !== 'all') {
          void fetchMarketWindow(activeSseWindow, { force: true });
        }
        if (state.signals !== null) void fetchMarketSignals(true);
        if (state.snapshotsAudit !== null) void fetchMarketSnapshotsAudit(true);
      }, 300);
    };
    es.addEventListener('market_delta', onLiveEvent);
    es.addEventListener('revision_pulse', onLiveEvent);
    es.addEventListener('turn_ingested', onLiveEvent);
    es.addEventListener('snapshot_published', onLiveEvent);
    sharedEventSource = es;
  } catch {
    // Optional SSE
  }
}

function retainSharedSse(): () => void {
  if (typeof window === 'undefined' || typeof EventSource === 'undefined') {
    return () => {};
  }
  sseRefCount += 1;
  if (sseCloseGraceTimer) {
    clearTimeout(sseCloseGraceTimer);
    sseCloseGraceTimer = null;
  }
  openSharedSse();

  return () => {
    sseRefCount = Math.max(0, sseRefCount - 1);
    if (sseRefCount === 0 && sharedEventSource) {
      sseCloseGraceTimer = setTimeout(() => {
        if (sseRefCount === 0 && sharedEventSource) {
          sharedEventSource.close();
          sharedEventSource = null;
        }
      }, 4000);
    }
  };
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

function getClientSnapshot(): StoreState {
  return state;
}

const SERVER_STORE_STATE: StoreState = {
  snapshotsByWindow: {},
  fetchedAtByWindow: {},
  pendingByWindow: {},
  lastKnownSnapshot: null,
  shardSnapshot: null,
  signals: null,
  signalsFetchedAt: 0,
  snapshotsAudit: null,
  snapshotsAuditFetchedAt: 0,
  reachable: false,
  hasHydratedClient: false,
  syncing: false,
  feedback: null,
  lastLiveFlashMs: 0,
  watchlist: [],
};

function getServerSnapshot(): StoreState {
  return SERVER_STORE_STATE;
}

/**
 * Zero-flicker market data hook backed by the module-level singleton store:
 * - Instant warm render across route transitions (never resets to 0 models / empty tables)
 * - `keepPreviousData` across window switches (`All` / `30d` / `7d` / `24h`)
 * - 1 shared ref-counted SSE listener across the entire app
 */
export function useMarketData(windowFilter: RankingWindow = 'all') {
  const snap = useSyncExternalStore(subscribe, getClientSnapshot, getServerSnapshot);

  useEffect(() => {
    activeSseWindow = windowFilter;
    hydrateFromBrowserStorageOnce();
    void fetchMarketWindow(windowFilter);
  }, [windowFilter]);

  const activeLive = snap.snapshotsByWindow[windowFilter] ?? null;
  const fallbackLive = snap.snapshotsByWindow.all ?? snap.lastKnownSnapshot;
  const hasLiveData =
    snap.reachable &&
    ((activeLive?.schedule?.observed_turns ?? 0) > 0 ||
      (fallbackLive?.schedule?.observed_turns ?? 0) > 0);

  useEffect(() => {
    if (!hasLiveData) return;
    return retainSharedSse();
  }, [hasLiveData]);

  const data = useMemo<MarketSnapshotResponse>(() => {
    // Respect exact windowed live API responses (e.g. 0 turns in 24h) instead of silently
    // substituting all-time totals under a 24h/7d/30d tab.
    if (activeLive && (windowFilter !== 'all' || (activeLive.schedule?.observed_turns ?? 0) > 0)) {
      return activeLive;
    }
    if (fallbackLive && (fallbackLive.schedule?.observed_turns ?? 0) > 0) return fallbackLive;
    if (snap.shardSnapshot) return snap.shardSnapshot;
    if (activeLive) return activeLive;
    return SERVER_EMPTY_SNAPSHOT;
  }, [activeLive, fallbackLive, snap.shardSnapshot, windowFilter]);

  const isWindowPending = Boolean(snap.pendingByWindow[windowFilter]) && !activeLive;
  const isInitialLoading =
    data === SERVER_EMPTY_SNAPSHOT &&
    (!snap.hasHydratedClient || Boolean(snap.pendingByWindow[windowFilter]));
  const loading = isInitialLoading;

  const reload = useCallback(async () => {
    invalidateShardedCache();
    await fetchMarketWindow(windowFilter, { force: true });
  }, [windowFilter]);

  const syncHeav3ns = useCallback(async () => {
    setState((prev) => ({ ...prev, syncing: true, feedback: null }));
    try {
      const isLocalNode =
        typeof window !== 'undefined' &&
        /^(localhost|127\.0\.0\.1|\[::1\])$/.test(window.location.hostname);

      if (!isLocalNode) {
        invalidateShardedCache();
        await fetchMarketWindow(windowFilter, { force: true });
        setState((prev) => ({
          ...prev,
          lastLiveFlashMs: Date.now(),
          feedback: {
            tone: 'ok',
            message: 'Refreshed live market snapshot from MEOW/ACC edge.',
          },
        }));
        return;
      }

      const res = await fetch('/api/rankings/sync-heav3ns', { method: 'POST' });
      if (!res.ok) {
        setState((prev) => ({
          ...prev,
          feedback: {
            tone: 'offline',
            message:
              'Refreshed live market snapshot — operator receipt sync requires local node authority.',
          },
        }));
        await fetchMarketWindow(windowFilter, { force: true });
        return;
      }
      const body = (await res.json().catch(() => ({}))) as {
        accepted?: number;
        observed_turns?: number;
      };
      setState((prev) => ({
        ...prev,
        lastLiveFlashMs: Date.now(),
        feedback: {
          tone: 'ok',
          message: `Synced ${body.accepted ?? 0} new HEAV3NS-MICRO turns (${body.observed_turns ?? 0} total observed).`,
        },
      }));
      await fetchMarketWindow(windowFilter, { force: true });
    } catch {
      setState((prev) => ({
        ...prev,
        feedback: {
          tone: 'offline',
          message: 'Refreshed from verified GLXB v2 sharded bundle.',
        },
      }));
      await fetchMarketWindow(windowFilter, { force: true });
    } finally {
      setState((prev) => ({ ...prev, syncing: false }));
    }
  }, [windowFilter]);

  const toggleWatch = useCallback((id: string) => {
    setState((prev) => {
      const exists = prev.watchlist.includes(id);
      const next = exists ? prev.watchlist.filter((x) => x !== id) : [...prev.watchlist, id];
      try {
        window.localStorage.setItem(WATCHLIST_STORAGE_KEY, JSON.stringify(next));
      } catch {
        // Ignore storage errors
      }
      return { ...prev, watchlist: next };
    });
  }, []);

  return {
    loading,
    isWindowPending,
    reachable: snap.reachable,
    hasLiveData,
    usingPublishedSnapshot: !hasLiveData,
    syncing: snap.syncing,
    feedback: snap.feedback,
    lastLiveFlashMs: snap.lastLiveFlashMs,
    watchlist: snap.watchlist,
    toggleWatch,
    data,
    reload,
    syncHeav3ns,
  };
}

export function useMarketSignals() {
  const snap = useSyncExternalStore(subscribe, getClientSnapshot, getServerSnapshot);
  useEffect(() => {
    hydrateFromBrowserStorageOnce();
    void fetchMarketSignals();
  }, [snap.lastLiveFlashMs]);
  return snap.signals;
}

export function useMarketSnapshotsAudit() {
  const snap = useSyncExternalStore(subscribe, getClientSnapshot, getServerSnapshot);
  useEffect(() => {
    hydrateFromBrowserStorageOnce();
    void fetchMarketSnapshotsAudit();
  }, [snap.lastLiveFlashMs]);
  return snap.snapshotsAudit;
}
