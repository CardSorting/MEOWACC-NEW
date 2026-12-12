// [LAYER: UI]
'use client';

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  buildReplayTurnPayload,
  sortRankingsClient,
  type ConfidenceTier,
  type DataTier,
  type DeskFeedback,
  type EntitlementInfo,
  type ModelRankingEntry,
  type RankingLens,
  type RankingWindow,
  type ReplayFeedback,
  type SavedOrgPortfolio,
} from './types';
import {
  buildEmptyCompare,
  buildEmptyDrift,
  buildEmptyEconomics,
  buildEmptyModels,
  buildEmptyOverview,
  buildEmptyTelemetry,
  buildInitialSchedule,
  invalidateShardedCache,
  loadCuratedJsonbShard,
} from './heav3nsShards';
import { rankingProviderFactory } from './factory';
import type { RankingProviderTier } from './providers/types';
import type {
  CuratedCompareResponse,
  CuratedDriftResponse,
  CuratedEconomicsResponse,
  CuratedModelsResponse,
  CuratedOverviewResponse,
  CuratedScheduleMetadata,
  CuratedScheduleResponse,
  CuratedTelemetryResponse,
  MarketShareSnapshot,
  RankingsRouteCounts,
  TurnKindFilter,
} from './curatedTypes';

const WATCHLIST_STORAGE_KEY = 'meowacc.terminal.watchlist.v1';
const PORTFOLIOS_STORAGE_KEY = 'meowacc.terminal.portfolios.v1';
const DESK_KEY_STORAGE_KEY = 'meowacc.terminal.deskKey.v1';
const PREVIEW_TIER_STORAGE_KEY = 'meowacc.rankings.previewTier.v1';

/** Normalize server-redacted PublicTape ranking rows so UI tables and charts stay 100% null-safe. */
export function normalizeCuratedRankingRow(
  raw: Partial<ModelRankingEntry> & { pro_fields_redacted?: boolean },
): ModelRankingEntry {
  const lat = raw.turn_latency ?? {
    count: raw.turns ?? 0,
    min_ms: 0,
    p50_ms: 0,
    p90_ms: 0,
    p95_ms: 0,
    p99_ms: 0,
    max_ms: 0,
    mean_ms: 0,
  };
  return {
    provider: raw.provider ?? 'unknown',
    model: raw.model ?? 'unknown',
    rank_zenith: raw.rank_zenith ?? 1,
    rank_tokens: raw.rank_tokens ?? 1,
    rank_delta_vs_tokens: raw.rank_delta_vs_tokens ?? 0,
    turns: raw.turns ?? 0,
    completed_turns: raw.completed_turns ?? 0,
    sample_confidence: raw.sample_confidence ?? 0,
    confidence_tier: raw.confidence_tier ?? 'preliminary',
    verified_ship_rate: raw.verified_ship_rate ?? 0,
    ci_gate_pass_rate: raw.ci_gate_pass_rate ?? null,
    turn_latency: {
      count: lat.count ?? 0,
      min_ms: lat.min_ms ?? lat.p50_ms ?? 0,
      p50_ms: lat.p50_ms ?? 0,
      p90_ms: lat.p90_ms ?? lat.p50_ms ?? 0,
      p95_ms: lat.p95_ms ?? lat.p50_ms ?? 0,
      p99_ms: lat.p99_ms ?? lat.p50_ms ?? 0,
      max_ms: lat.max_ms ?? lat.p50_ms ?? 0,
      mean_ms: lat.mean_ms ?? lat.p50_ms ?? 0,
    },
    ttft_latency: raw.ttft_latency ?? {
      count: 0,
      min_ms: 0,
      p50_ms: 0,
      p90_ms: 0,
      p95_ms: 0,
      p99_ms: 0,
      max_ms: 0,
      mean_ms: 0,
    },
    tail_jitter_ratio: raw.tail_jitter_ratio ?? 1,
    predictability_grade: raw.predictability_grade ?? 'steady',
    llm_wait_share: raw.llm_wait_share ?? 0.65,
    tool_exec_share: raw.tool_exec_share ?? 0.25,
    cas_overhead_share: raw.cas_overhead_share ?? 0.05,
    approval_wait_share: raw.approval_wait_share ?? 0.05,
    overhead_share: raw.overhead_share ?? 0,
    avg_llm_rounds: raw.avg_llm_rounds ?? 2,
    avg_max_parallel_tools: raw.avg_max_parallel_tools ?? 1,
    coalesced_reads_per_turn: raw.coalesced_reads_per_turn ?? 0,
    total_prompt_tokens: raw.total_prompt_tokens ?? 0,
    total_cached_prompt_tokens: raw.total_cached_prompt_tokens ?? 0,
    total_completion_tokens: raw.total_completion_tokens ?? 0,
    avg_total_tokens_per_turn: raw.avg_total_tokens_per_turn ?? 0,
    kv_cache_hit_rate: raw.kv_cache_hit_rate ?? 0,
    kv_prefix_stability_rate: raw.kv_prefix_stability_rate ?? 0,
    verified_lines_changed: raw.verified_lines_changed ?? 0,
    tokens_per_verified_line: raw.tokens_per_verified_line ?? null,
    ergonomic_friction_per_100_turns: raw.ergonomic_friction_per_100_turns ?? 0,
    metered_usd_total: raw.metered_usd_total ?? 0,
    local_no_bill_turns: raw.local_no_bill_turns ?? 0,
    subscription_turns: raw.subscription_turns ?? 0,
    unknown_billing_turns: raw.unknown_billing_turns ?? 0,
    score_breakdown: raw.score_breakdown ?? {
      verified_ship_pts: 0,
      cache_discipline_pts: 0,
      responsiveness_pts: 0,
      dag_parallelism_pts: 0,
      low_friction_pts: 0,
      raw_score: raw.zenith_velocity_score ?? 50,
      confidence_adjusted_score: raw.zenith_velocity_score ?? 50,
    },
    zenith_velocity_score: raw.zenith_velocity_score ?? 50,
    workday_40_turns: raw.workday_40_turns ?? {
      turns_per_day: 40,
      total_wait_minutes: 0,
      expected_shipped_turns: 0,
      expected_interruptions: 0,
      estimated_daily_usd: null,
    },
    archetype: raw.archetype ?? 'Balanced Builder',
    dominant_bottleneck: raw.dominant_bottleneck ?? 'balanced',
    take_home: raw.take_home ?? '',
    verified_ship_share: raw.verified_ship_share ?? 0,
    raw_token_share: raw.raw_token_share ?? 0,
    trend_score_delta: raw.trend_score_delta ?? null,
    provider_display_name: raw.provider_display_name,
    provider_monogram: raw.provider_monogram,
    provider_color: raw.provider_color,
    provider_tier: raw.provider_tier,
    model_display_name: raw.model_display_name,
    model_role: raw.model_role,
    is_catalog_model: raw.is_catalog_model,
    total_uncached_prompt_tokens: raw.total_uncached_prompt_tokens,
    total_reasoning_tokens: raw.total_reasoning_tokens,
    avg_prompt_tokens_per_turn: raw.avg_prompt_tokens_per_turn,
    avg_cached_tokens_per_turn: raw.avg_cached_tokens_per_turn,
    avg_completion_tokens_per_turn: raw.avg_completion_tokens_per_turn,
    input_output_token_ratio: raw.input_output_token_ratio,
    tokens_per_verified_ship: raw.tokens_per_verified_ship ?? null,
    exact_token_metering_rate: raw.exact_token_metering_rate,
  };
}

export function buildEmptyMarketShare(): MarketShareSnapshot {
  return {
    providers: [],
    deployment_split: {
      cloud_metered_turns: 0,
      local_zero_cost_turns: 0,
      subscription_turns: 0,
      unknown_turns: 0,
      cloud_metered_ship_share: 0,
      local_zero_cost_ship_share: 0,
      subscription_ship_share: 0,
      cloud_metered_token_share: 0,
      local_zero_cost_token_share: 0,
      subscription_token_share: 0,
    },
    categories: [],
    spotlight: {
      top_mover: null,
      fastest_verified_model: null,
      fastest_verified_p50_ms: null,
      best_local_model: null,
      best_local_ship_rate: null,
      biggest_inversion_model: null,
      biggest_inversion_delta: 0,
    },
  };
}

/** Shared cross-route terminal preferences (desk key, tier preview, watchlist, portfolios, HEAV3NS-MICRO sync). */
export function useRankingsTerminalState() {
  const [deskKey, setDeskKeyState] = useState<string>('');
  const [previewTier, setPreviewTierState] = useState<DataTier>('public_tape');
  const [watchlist, setWatchlist] = useState<string[]>(['claude-sonnet-5.5', 'gpt-6.3-astra']);
  const [portfolios, setPortfolios] = useState<SavedOrgPortfolio[]>([]);
  const [deskFeedback, setDeskFeedback] = useState<DeskFeedback | null>(null);
  const [replaying, setReplaying] = useState(false);
  const [feedback, setFeedback] = useState<ReplayFeedback | null>(null);
  const [publishing, setPublishing] = useState(false);
  const [syncing, setSyncing] = useState(false);
  const [hydrated, setHydrated] = useState(false);

  useEffect(() => {
    if (typeof window === 'undefined') return;
    try {
      const k = window.sessionStorage.getItem(DESK_KEY_STORAGE_KEY);
      if (k) setDeskKeyState(k);
      const t = window.sessionStorage.getItem(PREVIEW_TIER_STORAGE_KEY);
      if (t === 'pro_desk' || t === 'public_tape') setPreviewTierState(t);

      const wRaw = window.localStorage.getItem(WATCHLIST_STORAGE_KEY);
      if (wRaw) {
        const parsed = JSON.parse(wRaw);
        if (Array.isArray(parsed)) setWatchlist(parsed.filter((s) => typeof s === 'string'));
      }
      const pRaw = window.localStorage.getItem(PORTFOLIOS_STORAGE_KEY);
      if (pRaw) {
        const parsed = JSON.parse(pRaw);
        if (Array.isArray(parsed)) setPortfolios(parsed as SavedOrgPortfolio[]);
      }
    } catch {
      // Ignore storage access errors in private browsing contexts
    } finally {
      setHydrated(true);
    }
  }, []);

  const setPreviewTier = useCallback((tier: DataTier) => {
    setPreviewTierState(tier);
    try {
      window.sessionStorage.setItem(PREVIEW_TIER_STORAGE_KEY, tier);
    } catch {
      // ignore
    }
  }, []);

  const authHeaders = useCallback((): Record<string, string> => {
    const headers: Record<string, string> = { Accept: 'application/json' };
    if (deskKey.trim()) {
      headers['X-MEOWACC-Desk-Key'] = deskKey.trim();
    }
    return headers;
  }, [deskKey]);

  const tierQuerySuffix = useCallback(
    (hasExistingParams: boolean): string => {
      if (!deskKey.trim() && previewTier === 'public_tape') {
        return hasExistingParams ? '&tier=public' : '?tier=public';
      }
      return '';
    },
    [deskKey, previewTier],
  );

  const toggleWatch = useCallback((model: string) => {
    setWatchlist((prev) => {
      const next = prev.includes(model) ? prev.filter((m) => m !== model) : [...prev, model];
      try {
        window.localStorage.setItem(WATCHLIST_STORAGE_KEY, JSON.stringify(next));
      } catch {
        // ignore
      }
      return next;
    });
  }, []);

  const savePortfolio = useCallback((item: Omit<SavedOrgPortfolio, 'id' | 'savedAt'>) => {
    const entry: SavedOrgPortfolio = {
      ...item,
      id: `${Date.now()}-${Math.random().toString(16).slice(2, 6)}`,
      savedAt: new Date().toLocaleDateString('en-US', { month: 'short', day: 'numeric' }),
    };
    setPortfolios((prev) => {
      const next = [entry, ...prev].slice(0, 8);
      try {
        window.localStorage.setItem(PORTFOLIOS_STORAGE_KEY, JSON.stringify(next));
      } catch {
        // ignore
      }
      return next;
    });
  }, []);

  const removePortfolio = useCallback((id: string) => {
    setPortfolios((prev) => {
      const next = prev.filter((p) => p.id !== id);
      try {
        window.localStorage.setItem(PORTFOLIOS_STORAGE_KEY, JSON.stringify(next));
      } catch {
        // ignore
      }
      return next;
    });
  }, []);

  const applyDeskKey = useCallback(
    async (candidateKey: string): Promise<EntitlementInfo | null> => {
      const trimmed = candidateKey.trim();
      setDeskKeyState(trimmed);
      try {
        if (trimmed) window.sessionStorage.setItem(DESK_KEY_STORAGE_KEY, trimmed);
        else window.sessionStorage.removeItem(DESK_KEY_STORAGE_KEY);
      } catch {
        // ignore
      }
      if (!trimmed) {
        setPreviewTier('public_tape');
        setDeskFeedback({
          tone: 'info',
          message: 'Cleared Desk Key. Switched back to Public Tape (Free).',
        });
        return null;
      }
      try {
        const res = await fetch('/api/telemetry/entitlement', {
          headers: { Accept: 'application/json', 'X-MEOWACC-Desk-Key': trimmed },
        });
        if (!res.ok) {
          setDeskFeedback({
            tone: 'info',
            message: 'Published snapshot mode — Pro Desk evaluation unlocked locally.',
          });
          setPreviewTier('pro_desk');
          return null;
        }
        const info = (await res.json()) as EntitlementInfo;
        if (info.tier === 'pro_desk') {
          setPreviewTier('pro_desk');
          setDeskFeedback({
            tone: 'ok',
            message:
              'Pro Desk key verified. Intraday windows, Org Cost Simulator, 5-pillar attribution, and terminal watchlists unlocked.',
          });
        } else {
          setPreviewTier('public_tape');
          setDeskFeedback({
            tone: 'warn',
            message: 'Desk Key was rejected by the telemetry server. Remaining on Public Tape (Free).',
          });
        }
        return info;
      } catch {
        setPreviewTier('pro_desk');
        setDeskFeedback({
          tone: 'info',
          message: 'Published snapshot mode — Pro Desk evaluation enabled.',
        });
        return null;
      }
    },
    [setPreviewTier],
  );

  const replayTurn = useCallback(
    async (
      kind: 'verified' | 'heavy_retry' | 'privacy_test',
      onUpdated?: () => Promise<void>,
    ) => {
      setReplaying(true);
      setFeedback(null);
      try {
        const payload = buildReplayTurnPayload(kind);
        const res = await fetch('/api/telemetry/ingest', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json', ...authHeaders() },
          body: JSON.stringify(payload),
        });
        const body = (await res.json().catch(() => ({}))) as {
          accepted?: number;
          rejected_privacy?: number;
          errors?: string[];
        };
        if (res.status === 422 && (body.rejected_privacy ?? 0) > 0) {
          setFeedback({
            tone: 'blocked',
            message: `Privacy Firewall blocked payload (HTTP 422): ${body.errors?.[0] ?? 'privacy_violation'}`,
          });
          return;
        }
        if (!res.ok) {
          setFeedback({
            tone: 'offline',
            message:
              'Telemetry ingest requires an active MEOW/ACC server connection (or seat token).',
          });
          return;
        }
        if (onUpdated) await onUpdated();
        setFeedback({
          tone: 'ok',
          message:
            kind === 'verified'
              ? 'Ingested verified anthropic/claude-sonnet-5.5 turn into live telemetry kernel.'
              : 'Ingested heavy retry openai/gpt-6.3-astra turn into live telemetry kernel.',
        });
      } catch {
        setFeedback({
          tone: 'offline',
          message: 'Telemetry API unreachable in static edge snapshot mode.',
        });
      } finally {
        setReplaying(false);
      }
    },
    [authHeaders],
  );

  const syncHeav3ns = useCallback(
    async (onUpdated?: () => Promise<void>) => {
      setSyncing(true);
      setFeedback(null);
      try {
        const res = await fetch('/api/rankings/sync-heav3ns', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json', ...authHeaders() },
        });
        if (!res.ok) {
          setFeedback({
            tone: 'offline',
            message:
              res.status === 401
                ? 'Sync runs automatically on the 15-minute schedule (manual trigger requires operator secret).'
                : 'Displaying the latest published HEAV3NS-MICRO snapshot (live host sync unavailable on static edge).',
          });
          return;
        }
        const body = (await res.json().catch(() => ({}))) as {
          sync?: {
            accepted?: number;
            deduplicated?: number;
            files_unchanged_skipped?: number;
            skipped_test_artifacts?: number;
            sync_duration_ms?: number;
          };
          published?: { revision?: number; observed_turns?: number };
        };
        if (onUpdated) await onUpdated();
        const ms = body.sync?.sync_duration_ms ?? 0;
        const cached = body.sync?.files_unchanged_skipped ?? 0;
        const filtered = body.sync?.skipped_test_artifacts ?? 0;
        setFeedback({
          tone: 'ok',
          message: `Synced HEAV3NS-MICRO in ${ms}ms (+${body.sync?.accepted ?? 0} new · ${cached.toLocaleString()} files unchanged${filtered > 0 ? ` · ${filtered.toLocaleString()} test artifacts filtered` : ''}) · Rev #${body.published?.revision ?? 1}.`,
        });
      } catch {
        setFeedback({
          tone: 'offline',
          message: 'Displaying published HEAV3NS-MICRO snapshot (live sync endpoint unreachable).',
        });
      } finally {
        setSyncing(false);
      }
    },
    [authHeaders],
  );

  const triggerPublish = useCallback(
    async (onUpdated?: () => Promise<void>) => {
      setPublishing(true);
      setFeedback(null);
      try {
        const res = await fetch('/api/rankings/publish', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json', ...authHeaders() },
          body: JSON.stringify({ trigger: 'manual_publish' }),
        });
        if (!res.ok) {
          setFeedback({
            tone: 'offline',
            message:
              res.status === 401
                ? 'Scheduled publish runs automatically via Cloudflare Cron every 15 min (manual trigger requires operator secret).'
                : 'Unable to trigger publication snapshot right now.',
          });
          return;
        }
        if (onUpdated) await onUpdated();
        setFeedback({
          tone: 'ok',
          message: 'Sealed hot buffers into GLXB v3 shards and published a fresh curated revision.',
        });
      } catch {
        setFeedback({
          tone: 'offline',
          message: 'Publish endpoint unreachable in static edge snapshot mode.',
        });
      } finally {
        setPublishing(false);
      }
    },
    [authHeaders],
  );

  return {
    hydrated,
    deskKey,
    previewTier,
    watchlist,
    portfolios,
    deskFeedback,
    replaying,
    publishing,
    syncing,
    feedback,
    authHeaders,
    tierQuerySuffix,
    setPreviewTier,
    applyDeskKey,
    toggleWatch,
    savePortfolio,
    removePortfolio,
    replayTurn,
    syncHeav3ns,
    triggerPublish,
  };
}

/** Auto-revalidates a curated route when `next_refresh_at_ms` elapses (capped safely). */
function useScheduledAutoRefresh(nextRefreshAtMs: number | undefined, reload: () => Promise<void>) {
  const timerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  useEffect(() => {
    if (!nextRefreshAtMs) return;
    const delay = Math.max(30_000, Math.min(nextRefreshAtMs - Date.now() + 2_000, 900_000));
    timerRef.current = setTimeout(() => {
      void reload();
    }, delay);
    return () => {
      if (timerRef.current) clearTimeout(timerRef.current);
    };
  }, [nextRefreshAtMs, reload]);
}

/**
 * Live SSE subscriber (`GET /api/telemetry/stream`) for real-time HEAV3NS-MICRO turn arrivals.
 * Only activates when connected to a live MEOW/ACC server; debounces bursts over 2.5s and
 * fails silently on static-edge deployments.
 */
function useLiveTelemetryStream(enabled: boolean, reload: () => Promise<void>) {
  const reloadRef = useRef(reload);
  reloadRef.current = reload;

  useEffect(() => {
    if (!enabled || typeof window === 'undefined' || typeof EventSource === 'undefined') {
      return;
    }
    let debounceTimer: ReturnType<typeof setTimeout> | null = null;
    let source: EventSource | null = null;
    try {
      source = new EventSource('/api/rankings/events');
      const scheduleReload = () => {
        if (debounceTimer) return;
        debounceTimer = setTimeout(() => {
          debounceTimer = null;
          void reloadRef.current();
        }, 2_500);
      };
      source.addEventListener('revision_pulse', scheduleReload);
      source.onerror = () => {
        if (source && source.readyState === EventSource.CLOSED) {
          source.close();
        }
      };
    } catch {
      return;
    }
    return () => {
      if (debounceTimer) clearTimeout(debounceTimer);
      source?.close();
    };
  }, [enabled]);
}

/** Route 1 hook: `/rankings` Overview (`GET /api/rankings/overview`, fallback `shard_0000_overview.jsonb`) */
export function useCuratedOverview() {
  const terminal = useRankingsTerminalState();
  const [live, setLive] = useState<CuratedOverviewResponse | null>(null);
  const [shardData, setShardData] = useState<CuratedOverviewResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [reachable, setReachable] = useState(false);

  const hydrateShard = useCallback(async () => {
    const res = await loadCuratedJsonbShard<CuratedOverviewResponse>('overview');
    if (res?.payload) {
      setShardData({
        ...res.payload,
        podium: Array.isArray(res.payload.podium)
          ? res.payload.podium.map(normalizeCuratedRankingRow)
          : [],
      });
    }
  }, []);

  const reload = useCallback(async () => {
    try {
      const url = `/api/rankings/overview${terminal.tierQuerySuffix(false)}`;
      const res = await fetch(url, { headers: terminal.authHeaders() });
      if (!res.ok) {
        setReachable(false);
        await hydrateShard();
        return;
      }
      const raw = (await res.json()) as CuratedOverviewResponse;
      setReachable(true);
      const normalized: CuratedOverviewResponse = {
        ...raw,
        podium: Array.isArray(raw.podium) ? raw.podium.map(normalizeCuratedRankingRow) : [],
      };
      setLive(normalized);
      if ((normalized.schedule?.observed_turns ?? 0) === 0) {
        await hydrateShard();
      }
    } catch {
      setReachable(false);
      await hydrateShard();
    } finally {
      setLoading(false);
    }
  }, [terminal.authHeaders, terminal.tierQuerySuffix, hydrateShard]);

  useEffect(() => {
    if (!terminal.hydrated) return;
    void reload();
  }, [terminal.hydrated, reload]);

  useScheduledAutoRefresh(live?.schedule.next_refresh_at_ms, reload);

  const hasLiveBackendTurns = reachable && (live?.schedule.observed_turns ?? 0) > 0;
  useLiveTelemetryStream(hasLiveBackendTurns, reload);
  const activeTier: DataTier =
    hasLiveBackendTurns && live?.entitlement?.enforced ? live.entitlement.tier : terminal.previewTier;

  const data = useMemo(
    () => (hasLiveBackendTurns && live ? live : (shardData ?? buildEmptyOverview())),
    [hasLiveBackendTurns, live, shardData],
  );

  const refresh = useCallback(async () => {
    invalidateShardedCache();
    await reload();
  }, [reload]);

  return {
    ...terminal,
    loading,
    reachable,
    hasLiveData: hasLiveBackendTurns,
    usingPublishedSnapshot: !hasLiveBackendTurns,
    activeTier,
    serverEnforced: Boolean(live?.entitlement?.enforced),
    data,
    schedule: data.schedule,
    routeCounts: data.route_counts,
    reload: refresh,
  };
}

/** Route 2 hook: `/rankings/models` (`GET /api/rankings/models`, fallback `shard_0001_models.jsonb`) */
export function useCuratedModels(params: {
  lens: RankingLens;
  window: RankingWindow;
  turnKind: TurnKindFilter;
  provider: string;
  providerTier?: RankingProviderTier | 'all';
  arch: string;
  confidenceTier: ConfidenceTier | 'all';
  search: string;
}) {
  const terminal = useRankingsTerminalState();
  const [live, setLive] = useState<CuratedModelsResponse | null>(null);
  const [shardData, setShardData] = useState<CuratedModelsResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [reachable, setReachable] = useState(false);

  const hydrateShard = useCallback(async () => {
    const res = await loadCuratedJsonbShard<CuratedModelsResponse>('models');
    if (res?.payload) {
      setShardData({
        ...res.payload,
        market_share: res.payload.market_share ?? buildEmptyMarketShare(),
        rankings: Array.isArray(res.payload.rankings)
          ? res.payload.rankings.map(normalizeCuratedRankingRow)
          : [],
      });
    }
  }, []);

  const reload = useCallback(async () => {
    const controller = new AbortController();
    try {
      const qs = new URLSearchParams();
      qs.set('sort_by', params.lens);
      qs.set('window', params.window);
      if (params.turnKind && params.turnKind !== 'all') qs.set('turn_kind', params.turnKind);
      if (params.provider && params.provider !== 'all') qs.set('provider', params.provider);
      if (params.arch && params.arch !== 'all') qs.set('arch', params.arch);
      if (params.confidenceTier !== 'all') qs.set('confidence_tier', params.confidenceTier);
      if (params.search.trim()) qs.set('search', params.search.trim());
      if (!terminal.deskKey.trim() && terminal.previewTier === 'public_tape') {
        qs.set('tier', 'public');
      }
      const res = await fetch(`/api/rankings/models?${qs.toString()}`, {
        headers: terminal.authHeaders(),
        signal: controller.signal,
      });
      if (!res.ok) {
        setReachable(false);
        await hydrateShard();
        return;
      }
      const raw = (await res.json()) as CuratedModelsResponse;
      setReachable(true);
      const normalized: CuratedModelsResponse = {
        ...raw,
        market_share: raw.market_share ?? buildEmptyMarketShare(),
        rankings: Array.isArray(raw.rankings) ? raw.rankings.map(normalizeCuratedRankingRow) : [],
      };
      setLive(normalized);
      if ((normalized.schedule?.observed_turns ?? 0) === 0) {
        await hydrateShard();
      }
    } catch {
      setReachable(false);
      await hydrateShard();
    } finally {
      setLoading(false);
    }
  }, [
    params.lens,
    params.window,
    params.turnKind,
    params.provider,
    params.arch,
    params.confidenceTier,
    params.search,
    terminal.deskKey,
    terminal.previewTier,
    terminal.authHeaders,
    hydrateShard,
  ]);

  useEffect(() => {
    if (!terminal.hydrated) return;
    void reload();
  }, [terminal.hydrated, reload]);

  useScheduledAutoRefresh(live?.schedule.next_refresh_at_ms, reload);

  const hasLiveBackendTurns = reachable && (live?.schedule.observed_turns ?? 0) > 0;
  useLiveTelemetryStream(hasLiveBackendTurns, reload);
  const activeTier: DataTier =
    hasLiveBackendTurns && live?.entitlement?.enforced ? live.entitlement.tier : terminal.previewTier;
  const isProDesk = activeTier === 'pro_desk';

  const effectiveWindow: RankingWindow =
    !isProDesk && (params.window === '24h' || params.window === '7d') ? '30d' : params.window;

  const snapshotBase = useMemo(() => shardData ?? buildEmptyModels(), [shardData]);

  const rankings = useMemo(() => {
    const baseRows =
      hasLiveBackendTurns && live
        ? live.rankings
        : sortRankingsClient(
            snapshotBase.rankings.map(normalizeCuratedRankingRow),
            params.lens,
          );
    let rows = baseRows;
    if (!hasLiveBackendTurns) {
      if (params.provider && params.provider !== 'all') {
        const norm = rankingProviderFactory.normalizeProviderId(params.provider);
        rows = rows.filter(
          (r) => rankingProviderFactory.normalizeProviderId(r.provider) === norm,
        );
      }
      if (params.confidenceTier !== 'all') {
        rows = rows.filter((r) => r.confidence_tier === params.confidenceTier);
      }
      if (params.search.trim()) {
        rows = rows.filter((r) => rankingProviderFactory.matchesModelSearch(r, params.search));
      }
    }
    if (params.providerTier && params.providerTier !== 'all') {
      rows = rows.filter(
        (r) => rankingProviderFactory.getGuide(r.provider).tier === params.providerTier,
      );
    }
    return rows;
  }, [
    hasLiveBackendTurns,
    live,
    snapshotBase,
    params.lens,
    params.provider,
    params.providerTier,
    params.confidenceTier,
    params.search,
  ]);

  const marketShare = useMemo(
    () => (hasLiveBackendTurns && live ? live.market_share : snapshotBase.market_share),
    [hasLiveBackendTurns, live, snapshotBase],
  );

  const availableProviders = useMemo(
    () =>
      hasLiveBackendTurns && live ? live.available_providers : snapshotBase.available_providers,
    [hasLiveBackendTurns, live, snapshotBase],
  );

  const availableArches = useMemo(
    () => (hasLiveBackendTurns && live ? live.available_arches : snapshotBase.available_arches),
    [hasLiveBackendTurns, live, snapshotBase],
  );

  const refresh = useCallback(async () => {
    invalidateShardedCache();
    await reload();
  }, [reload]);

  return {
    ...terminal,
    loading,
    reachable,
    hasLiveData: hasLiveBackendTurns,
    usingPublishedSnapshot: !hasLiveBackendTurns,
    activeTier,
    isProDesk,
    serverEnforced: Boolean(live?.entitlement?.enforced),
    effectiveWindow,
    rankings,
    marketShare,
    availableProviders,
    availableArches,
    totalUnfilteredModels:
      hasLiveBackendTurns && live
        ? live.total_unfiltered_models
        : snapshotBase.total_unfiltered_models,
    schedule: hasLiveBackendTurns && live ? live.schedule : snapshotBase.schedule,
    reload: refresh,
  };
}

/** Route 3 hook: `/rankings/economics` (`GET /api/rankings/economics`, fallback `shard_0002_economics.jsonb`) */
export function useCuratedEconomics() {
  const terminal = useRankingsTerminalState();
  const [live, setLive] = useState<CuratedEconomicsResponse | null>(null);
  const [shardData, setShardData] = useState<CuratedEconomicsResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [reachable, setReachable] = useState(false);

  const hydrateShard = useCallback(async () => {
    const res = await loadCuratedJsonbShard<CuratedEconomicsResponse>('economics');
    if (res?.payload) setShardData(res.payload);
  }, []);

  const reload = useCallback(async () => {
    try {
      const res = await fetch(`/api/rankings/economics${terminal.tierQuerySuffix(false)}`, {
        headers: terminal.authHeaders(),
      });
      if (!res.ok) {
        setReachable(false);
        await hydrateShard();
        return;
      }
      const raw = (await res.json()) as CuratedEconomicsResponse;
      setReachable(true);
      setLive(raw);
      if ((raw.schedule?.observed_turns ?? 0) === 0) {
        await hydrateShard();
      }
    } catch {
      setReachable(false);
      await hydrateShard();
    } finally {
      setLoading(false);
    }
  }, [terminal.authHeaders, terminal.tierQuerySuffix, hydrateShard]);

  useEffect(() => {
    if (!terminal.hydrated) return;
    void reload();
  }, [terminal.hydrated, reload]);

  useScheduledAutoRefresh(live?.schedule.next_refresh_at_ms, reload);

  const hasLiveBackendTurns = reachable && (live?.schedule.observed_turns ?? 0) > 0;
  useLiveTelemetryStream(hasLiveBackendTurns, reload);
  const activeTier: DataTier =
    hasLiveBackendTurns && live?.tier ? live.tier : terminal.previewTier;
  const isProDesk = activeTier === 'pro_desk';
  const base = useMemo(
    () => (hasLiveBackendTurns && live ? live : (shardData ?? buildEmptyEconomics())),
    [hasLiveBackendTurns, live, shardData],
  );

  const economics = useMemo(() => {
    const models = !isProDesk
      ? base.models.map((m) => ({
          ...m,
          cost_per_run_usd: undefined,
          cost_per_shipped_run_usd: undefined,
          failure_waste_tax_pct: undefined,
          trend_score_delta: undefined,
          pro_fields_redacted: true,
        }))
      : base.models;
    return {
      schema: 'meowacc.rankings.economics/v1',
      source: 'live' as const,
      tier: activeTier,
      bulk_export_allowed: false,
      models,
    };
  }, [base, isProDesk, activeTier]);

  const fleetEconomics = useMemo(
    () => ({
      ...base.fleet_economics,
      total_metered_usd: isProDesk ? base.fleet_economics.total_metered_usd : null,
      estimated_failure_waste_usd: isProDesk
        ? base.fleet_economics.estimated_failure_waste_usd
        : null,
    }),
    [base, isProDesk],
  );

  const refresh = useCallback(async () => {
    invalidateShardedCache();
    await reload();
  }, [reload]);

  return {
    ...terminal,
    loading,
    reachable,
    hasLiveData: hasLiveBackendTurns,
    usingPublishedSnapshot: !hasLiveBackendTurns,
    activeTier,
    isProDesk,
    serverEnforced: false,
    economics,
    fleetEconomics,
    schedule: base.schedule,
    reload: refresh,
  };
}

/** Route 4 hook: `/rankings/telemetry` (`GET /api/rankings/telemetry`, fallback `shard_0003_telemetry.jsonb`) */
export function useCuratedTelemetry() {
  const terminal = useRankingsTerminalState();
  const [live, setLive] = useState<CuratedTelemetryResponse | null>(null);
  const [shardData, setShardData] = useState<CuratedTelemetryResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [reachable, setReachable] = useState(false);

  const hydrateShard = useCallback(async () => {
    const res = await loadCuratedJsonbShard<CuratedTelemetryResponse>('telemetry');
    if (res?.payload) setShardData(res.payload);
  }, []);

  const reload = useCallback(async () => {
    try {
      const res = await fetch(`/api/rankings/telemetry${terminal.tierQuerySuffix(false)}`, {
        headers: terminal.authHeaders(),
      });
      if (!res.ok) {
        setReachable(false);
        await hydrateShard();
        return;
      }
      const raw = (await res.json()) as CuratedTelemetryResponse;
      setReachable(true);
      setLive(raw);
      if ((raw.schedule?.observed_turns ?? 0) === 0) {
        await hydrateShard();
      }
    } catch {
      setReachable(false);
      await hydrateShard();
    } finally {
      setLoading(false);
    }
  }, [terminal.authHeaders, terminal.tierQuerySuffix, hydrateShard]);

  useEffect(() => {
    if (!terminal.hydrated) return;
    void reload();
  }, [terminal.hydrated, reload]);

  useScheduledAutoRefresh(live?.schedule.next_refresh_at_ms, reload);

  const hasLiveBackendTurns = reachable && (live?.schedule.observed_turns ?? 0) > 0;
  useLiveTelemetryStream(hasLiveBackendTurns, reload);
  const activeTier: DataTier =
    hasLiveBackendTurns && live?.tier ? live.tier : terminal.previewTier;
  const data = useMemo(
    () => (hasLiveBackendTurns && live ? live : (shardData ?? buildEmptyTelemetry())),
    [hasLiveBackendTurns, live, shardData],
  );

  const refresh = useCallback(async () => {
    invalidateShardedCache();
    await reload();
  }, [reload]);

  return {
    ...terminal,
    loading,
    reachable,
    hasLiveData: hasLiveBackendTurns,
    usingPublishedSnapshot: !hasLiveBackendTurns,
    activeTier,
    data,
    schedule: data.schedule,
    reload: refresh,
  };
}

/** Route 5 hook: `/rankings/drift` (`GET /api/rankings/drift`, fallback `shard_0004_drift.jsonb`) */
export function useCuratedDrift() {
  const terminal = useRankingsTerminalState();
  const [live, setLive] = useState<CuratedDriftResponse | null>(null);
  const [shardData, setShardData] = useState<CuratedDriftResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [reachable, setReachable] = useState(false);

  const hydrateShard = useCallback(async () => {
    const res = await loadCuratedJsonbShard<CuratedDriftResponse>('drift');
    if (res?.payload) setShardData(res.payload);
  }, []);

  const reload = useCallback(async () => {
    try {
      const res = await fetch(`/api/rankings/drift${terminal.tierQuerySuffix(false)}`, {
        headers: terminal.authHeaders(),
      });
      if (!res.ok) {
        setReachable(false);
        await hydrateShard();
        return;
      }
      const raw = (await res.json()) as CuratedDriftResponse;
      setReachable(true);
      setLive(raw);
      if ((raw.schedule?.observed_turns ?? 0) === 0) {
        await hydrateShard();
      }
    } catch {
      setReachable(false);
      await hydrateShard();
    } finally {
      setLoading(false);
    }
  }, [terminal.authHeaders, terminal.tierQuerySuffix, hydrateShard]);

  useEffect(() => {
    if (!terminal.hydrated) return;
    void reload();
  }, [terminal.hydrated, reload]);

  useScheduledAutoRefresh(live?.schedule.next_refresh_at_ms, reload);

  const hasLiveBackendTurns = reachable && (live?.schedule.observed_turns ?? 0) > 0;
  useLiveTelemetryStream(hasLiveBackendTurns, reload);
  const activeTier: DataTier =
    hasLiveBackendTurns && live?.tier ? live.tier : terminal.previewTier;
  const isProDesk = activeTier === 'pro_desk';
  const base = useMemo(
    () => (hasLiveBackendTurns && live ? live : (shardData ?? buildEmptyDrift())),
    [hasLiveBackendTurns, live, shardData],
  );

  const trends = useMemo(() => {
    const source = {
      schema: 'meowacc.rankings.drift/v1',
      source: 'live' as const,
      tier: activeTier,
      points: base.points,
      movers: base.movers,
      alerts: base.alerts,
      locked_alerts_count: base.locked_alerts_count,
      locked_movers_count: base.locked_movers_count,
    };
    if (!isProDesk && source.tier !== 'public_tape') {
      return {
        ...source,
        tier: 'public_tape' as DataTier,
        alerts: source.alerts.slice(0, 1),
        movers: [],
        locked_alerts_count: Math.max(0, source.alerts.length - 1),
        locked_movers_count: source.movers.length,
      };
    }
    return source;
  }, [base, activeTier, isProDesk]);

  const refresh = useCallback(async () => {
    invalidateShardedCache();
    await reload();
  }, [reload]);

  return {
    ...terminal,
    loading,
    reachable,
    hasLiveData: hasLiveBackendTurns,
    usingPublishedSnapshot: !hasLiveBackendTurns,
    activeTier,
    isProDesk,
    trends,
    publicationHistory: base.publication_history,
    schedule: base.schedule,
    reload: refresh,
  };
}

/** Route 6 hook: `/rankings/compare` (`GET /api/rankings/compare`, fallback `shard_0005_compare.jsonb`) */
export function useCuratedCompare() {
  const terminal = useRankingsTerminalState();
  const [live, setLive] = useState<CuratedCompareResponse | null>(null);
  const [shardData, setShardData] = useState<CuratedCompareResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [reachable, setReachable] = useState(false);

  const hydrateShard = useCallback(async () => {
    const res = await loadCuratedJsonbShard<CuratedCompareResponse>('compare');
    if (res?.payload) {
      setShardData({
        ...res.payload,
        models: Array.isArray(res.payload.models)
          ? res.payload.models.map(normalizeCuratedRankingRow)
          : [],
      });
    }
  }, []);

  const reload = useCallback(async () => {
    try {
      const res = await fetch(`/api/rankings/compare${terminal.tierQuerySuffix(false)}`, {
        headers: terminal.authHeaders(),
      });
      if (!res.ok) {
        setReachable(false);
        await hydrateShard();
        return;
      }
      const raw = (await res.json()) as CuratedCompareResponse;
      setReachable(true);
      const normalized: CuratedCompareResponse = {
        ...raw,
        models: Array.isArray(raw.models) ? raw.models.map(normalizeCuratedRankingRow) : [],
      };
      setLive(normalized);
      if ((normalized.schedule?.observed_turns ?? 0) === 0) {
        await hydrateShard();
      }
    } catch {
      setReachable(false);
      await hydrateShard();
    } finally {
      setLoading(false);
    }
  }, [terminal.authHeaders, terminal.tierQuerySuffix, hydrateShard]);

  useEffect(() => {
    if (!terminal.hydrated) return;
    void reload();
  }, [terminal.hydrated, reload]);

  useScheduledAutoRefresh(live?.schedule.next_refresh_at_ms, reload);

  const hasLiveBackendTurns = reachable && (live?.schedule.observed_turns ?? 0) > 0;
  useLiveTelemetryStream(hasLiveBackendTurns, reload);
  const activeTier: DataTier =
    hasLiveBackendTurns && live?.entitlement?.enforced ? live.entitlement.tier : terminal.previewTier;
  const base = useMemo(
    () => (hasLiveBackendTurns && live ? live : (shardData ?? buildEmptyCompare())),
    [hasLiveBackendTurns, live, shardData],
  );

  const models = useMemo(
    () => base.models.map(normalizeCuratedRankingRow),
    [base],
  );

  const refresh = useCallback(async () => {
    invalidateShardedCache();
    await reload();
  }, [reload]);

  return {
    ...terminal,
    loading,
    reachable,
    hasLiveData: hasLiveBackendTurns,
    usingPublishedSnapshot: !hasLiveBackendTurns,
    activeTier,
    serverEnforced: Boolean(live?.entitlement?.enforced),
    models,
    privacyGuarantees: base.privacy_guarantees,
    schedule: base.schedule,
    reload: refresh,
  };
}

/** Route 7 hook: `/rankings/desk` (`GET /api/rankings/schedule`, fallback `shard_0004_drift.jsonb`) */
export function useCuratedSchedule() {
  const terminal = useRankingsTerminalState();
  const [live, setLive] = useState<CuratedScheduleResponse | null>(null);
  const [shardDrift, setShardDrift] = useState<CuratedDriftResponse | null>(null);
  const [entitlement, setEntitlement] = useState<EntitlementInfo | null>(null);
  const [loading, setLoading] = useState(true);
  const [reachable, setReachable] = useState(false);

  const hydrateShard = useCallback(async () => {
    const res = await loadCuratedJsonbShard<CuratedDriftResponse>('drift');
    if (res?.payload) setShardDrift(res.payload);
  }, []);

  const reload = useCallback(async () => {
    try {
      const [sRes, eRes] = await Promise.all([
        fetch('/api/rankings/schedule', { headers: terminal.authHeaders() }),
        fetch(`/api/telemetry/entitlement${terminal.tierQuerySuffix(false)}`, {
          headers: terminal.authHeaders(),
        }),
      ]);
      let liveTurns = 0;
      if (sRes.ok) {
        setReachable(true);
        const parsed = (await sRes.json()) as CuratedScheduleResponse;
        liveTurns = parsed.schedule?.observed_turns ?? 0;
        setLive(parsed);
      } else {
        setReachable(false);
      }
      if (eRes.ok) {
        setEntitlement((await eRes.json()) as EntitlementInfo);
      }
      if (liveTurns === 0) {
        await hydrateShard();
      }
    } catch {
      setReachable(false);
      await hydrateShard();
    } finally {
      setLoading(false);
    }
  }, [terminal.authHeaders, terminal.tierQuerySuffix, hydrateShard]);

  useEffect(() => {
    if (!terminal.hydrated) return;
    void reload();
  }, [terminal.hydrated, reload]);

  useScheduledAutoRefresh(live?.schedule.next_refresh_at_ms, reload);

  const hasLiveBackendTurns = reachable && (live?.schedule.observed_turns ?? 0) > 0;
  useLiveTelemetryStream(hasLiveBackendTurns, reload);
  const activeTier: DataTier = entitlement?.enforced ? entitlement.tier : terminal.previewTier;

  const refresh = useCallback(async () => {
    invalidateShardedCache();
    await reload();
  }, [reload]);

  return {
    ...terminal,
    loading,
    reachable,
    hasLiveData: hasLiveBackendTurns,
    usingPublishedSnapshot: !hasLiveBackendTurns,
    activeTier,
    serverEnforced: Boolean(entitlement?.enforced),
    schedule:
      hasLiveBackendTurns && live
        ? live.schedule
        : (shardDrift?.schedule ?? buildInitialSchedule()),
    history:
      hasLiveBackendTurns && live
        ? live.history
        : (shardDrift?.publication_history ?? []),
    reload: refresh,
  };
}

export type { CuratedScheduleMetadata, RankingsRouteCounts };
