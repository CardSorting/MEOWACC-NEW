// [LAYER: UI]
'use client';

import { useCallback, useEffect, useState } from 'react';
import {
  buildReplayTurnPayload,
  getSyntheticRankingsForWindow,
  sortRankingsClient,
  SYNTHETIC_LAB_ECONOMICS,
  SYNTHETIC_LAB_STORIES,
  SYNTHETIC_LAB_SUMMARY,
  SYNTHETIC_LAB_TRENDS,
  type DataTier,
  type EntitlementInfo,
  type HeroStoriesResponse,
  type ModelRankingEntry,
  type OrgEconomicsResponse,
  type RankingLens,
  type RankingWindow,
  type SavedOrgPortfolio,
  type TelemetrySummary,
  type TelemetryTrendsResponse,
  type TurnStorySnapshot,
} from './types';

export type DataSourceMode = 'live' | 'lab-replay';

export interface ReplayFeedback {
  tone: 'ok' | 'blocked' | 'offline';
  message: string;
}

export interface DeskFeedback {
  tone: 'ok' | 'warn' | 'info';
  message: string;
}

const WATCHLIST_STORAGE_KEY = 'meowacc.terminal.watchlist.v1';
const PORTFOLIOS_STORAGE_KEY = 'meowacc.terminal.portfolios.v1';

/** Normalize a server-redacted PublicTape row so UI components stay 100% null-safe. */
function normalizeRankingRow(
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
  };
}

export function useTelemetryRankings(lens: RankingLens, timeWindow: RankingWindow) {
  const [liveRankings, setLiveRankings] = useState<ModelRankingEntry[]>([]);
  const [liveSummary, setLiveSummary] = useState<TelemetrySummary | null>(null);
  const [liveStories, setLiveStories] = useState<HeroStoriesResponse | null>(null);
  const [liveTrends, setLiveTrends] = useState<TelemetryTrendsResponse | null>(null);
  const [liveEconomics, setLiveEconomics] = useState<OrgEconomicsResponse | null>(null);
  const [serverEntitlement, setServerEntitlement] = useState<EntitlementInfo | null>(null);
  const [kernelReachable, setKernelReachable] = useState(false);
  const [sseConnected, setSseConnected] = useState(false);
  const [sseEventCount, setSseEventCount] = useState(0);
  const [preferredMode, setPreferredMode] = useState<'auto' | DataSourceMode>('auto');
  const [deskKey, setDeskKey] = useState<string>('');
  const [previewTier, setPreviewTier] = useState<DataTier>('public_tape');
  const [deskFeedback, setDeskFeedback] = useState<DeskFeedback | null>(null);
  const [replaying, setReplaying] = useState(false);
  const [feedback, setFeedback] = useState<ReplayFeedback | null>(null);
  const [watchlist, setWatchlist] = useState<string[]>(['claude-sonnet-4', 'qwen3-coder:local']);
  const [portfolios, setPortfolios] = useState<SavedOrgPortfolio[]>([]);

  // Hydrate persistent in-terminal watchlist & saved org routing portfolios
  useEffect(() => {
    if (typeof window === 'undefined') return;
    try {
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
      // Ignore storage errors in restricted contexts
    }
  }, []);

  const toggleWatch = useCallback((model: string) => {
    setWatchlist((prev) => {
      const next = prev.includes(model) ? prev.filter((m) => m !== model) : [...prev, model];
      try {
        window.localStorage.setItem(WATCHLIST_STORAGE_KEY, JSON.stringify(next));
      } catch {
        // Ignore storage write errors
      }
      return next;
    });
  }, []);

  const savePortfolio = useCallback(
    (item: Omit<SavedOrgPortfolio, 'id' | 'savedAt'>) => {
      const entry: SavedOrgPortfolio = {
        ...item,
        id: `${Date.now()}-${Math.random().toString(16).slice(2, 6)}`,
        savedAt: new Date().toLocaleDateString('en-US', { month: 'short', day: 'numeric' }),
      };
      setPortfolios((prev) => {
        const next = [entry, ...prev].slice(0, 6);
        try {
          window.localStorage.setItem(PORTFOLIOS_STORAGE_KEY, JSON.stringify(next));
        } catch {
          // Ignore storage write errors
        }
        return next;
      });
    },
    [],
  );

  const removePortfolio = useCallback((id: string) => {
    setPortfolios((prev) => {
      const next = prev.filter((p) => p.id !== id);
      try {
        window.localStorage.setItem(PORTFOLIOS_STORAGE_KEY, JSON.stringify(next));
      } catch {
        // Ignore storage write errors
      }
      return next;
    });
  }, []);

  const authHeaders = useCallback((): Record<string, string> => {
    const headers: Record<string, string> = { Accept: 'application/json' };
    if (deskKey.trim()) {
      headers['X-MEOWACC-Desk-Key'] = deskKey.trim();
    }
    return headers;
  }, [deskKey]);

  const fetchLive = useCallback(async () => {
    try {
      const headers = authHeaders();
      const tierParam = !deskKey.trim() && previewTier === 'public_tape' ? '&tier=public' : '';
      const qTier = !deskKey.trim() && previewTier === 'public_tape' ? '?tier=public' : '';
      const [rRes, sRes, stRes, trRes, ecRes] = await Promise.all([
        fetch(
          `/api/telemetry/rankings?sort_by=${encodeURIComponent(lens)}&window=${encodeURIComponent(timeWindow)}${tierParam}`,
          { headers },
        ),
        fetch('/api/telemetry/summary', { headers }),
        fetch('/api/telemetry/stories', { headers }),
        fetch(`/api/telemetry/trends${qTier}`, { headers }),
        fetch(`/api/telemetry/economics${qTier}`, { headers }),
      ]);
      if (!rRes.ok || !sRes.ok) {
        setKernelReachable(false);
        return;
      }
      const rJson = (await rRes.json()) as {
        rankings?: Partial<ModelRankingEntry>[];
        entitlement?: EntitlementInfo;
      };
      const sJson = (await sRes.json()) as TelemetrySummary;
      const stJson = stRes.ok ? ((await stRes.json()) as HeroStoriesResponse) : null;
      const trJson = trRes.ok ? ((await trRes.json()) as TelemetryTrendsResponse) : null;
      const ecJson = ecRes.ok ? ((await ecRes.json()) as OrgEconomicsResponse) : null;
      setKernelReachable(true);
      setLiveRankings(
        Array.isArray(rJson.rankings) ? rJson.rankings.map(normalizeRankingRow) : [],
      );
      setServerEntitlement(rJson.entitlement ?? null);
      setLiveSummary(sJson);
      setLiveStories(stJson);
      setLiveTrends(trJson);
      setLiveEconomics(ecJson);
    } catch {
      setKernelReachable(false);
    }
  }, [lens, timeWindow, authHeaders, deskKey, previewTier]);

  useEffect(() => {
    void fetchLive();
  }, [fetchLive]);

  const hasLiveTurns = kernelReachable && (liveSummary?.total_turns ?? 0) > 0;
  const activeMode: DataSourceMode =
    preferredMode === 'lab-replay'
      ? 'lab-replay'
      : preferredMode === 'live' && hasLiveTurns
        ? 'live'
        : hasLiveTurns
          ? 'live'
          : 'lab-replay';

  const activeTier: DataTier =
    activeMode === 'live' && serverEntitlement?.enforced
      ? serverEntitlement.tier
      : previewTier;

  const isProDesk = activeTier === 'pro_desk';

  useEffect(() => {
    if (!kernelReachable || !isProDesk || typeof EventSource === 'undefined') return;
    let es: EventSource | null = null;
    try {
      es = new EventSource('/api/telemetry/stream');
      es.addEventListener('ready', () => setSseConnected(true));
      es.addEventListener('telemetry', () => {
        setSseEventCount((c) => c + 1);
        void fetchLive();
      });
      es.onerror = () => setSseConnected(false);
    } catch {
      setSseConnected(false);
    }
    return () => {
      es?.close();
      setSseConnected(false);
    };
  }, [kernelReachable, isProDesk, fetchLive]);

  const effectiveWindow: RankingWindow =
    !isProDesk && (timeWindow === '24h' || timeWindow === '7d') ? '30d' : timeWindow;

  const rankings =
    activeMode === 'live'
      ? liveRankings
      : sortRankingsClient(getSyntheticRankingsForWindow(effectiveWindow), lens);

  const summary =
    activeMode === 'live' && liveSummary ? liveSummary : SYNTHETIC_LAB_SUMMARY;

  const championTurn: TurnStorySnapshot =
    activeMode === 'live' && liveStories?.champion_turn
      ? liveStories.champion_turn
      : SYNTHETIC_LAB_STORIES.champion;

  const tokenMillTurn: TurnStorySnapshot =
    activeMode === 'live' && liveStories?.token_mill_turn
      ? liveStories.token_mill_turn
      : SYNTHETIC_LAB_STORIES.tokenMill;

  const rawTrends: TelemetryTrendsResponse =
    activeMode === 'live' && liveTrends && liveTrends.points.length >= 2
      ? liveTrends
      : SYNTHETIC_LAB_TRENDS;

  const trends: TelemetryTrendsResponse =
    !isProDesk && rawTrends.tier !== 'public_tape'
      ? {
          ...rawTrends,
          tier: 'public_tape',
          alerts: rawTrends.alerts.slice(0, 1),
          movers: [],
          locked_alerts_count: Math.max(0, rawTrends.alerts.length - 1),
          locked_movers_count: rawTrends.movers.length,
        }
      : {
          ...rawTrends,
          tier: activeTier,
          locked_alerts_count: rawTrends.locked_alerts_count ?? 0,
          locked_movers_count: rawTrends.locked_movers_count ?? 0,
        };

  const rawEconomics: OrgEconomicsResponse =
    activeMode === 'live' && liveEconomics && liveEconomics.models.length > 0
      ? liveEconomics
      : SYNTHETIC_LAB_ECONOMICS;

  const economics: OrgEconomicsResponse =
    !isProDesk
      ? {
          ...rawEconomics,
          tier: 'public_tape',
          bulk_export_allowed: false,
          models: rawEconomics.models.map((m) => ({
            ...m,
            cost_per_run_usd: undefined,
            cost_per_shipped_run_usd: undefined,
            failure_waste_tax_pct: undefined,
            trend_score_delta: undefined,
            pro_fields_redacted: true,
          })),
        }
      : {
          ...rawEconomics,
          tier: activeTier,
          bulk_export_allowed: false,
        };

  const applyDeskKey = useCallback(async (candidateKey: string) => {
    const trimmed = candidateKey.trim();
    setDeskKey(trimmed);
    if (!trimmed) {
      setPreviewTier('public_tape');
      setDeskFeedback({
        tone: 'info',
        message: 'Cleared Desk Key. Switched back to Public Tape (Free).',
      });
      return;
    }
    try {
      const res = await fetch('/api/telemetry/entitlement', {
        headers: { Accept: 'application/json', 'X-MEOWACC-Desk-Key': trimmed },
      });
      if (!res.ok) {
        setDeskFeedback({
          tone: 'info',
          message:
            'Static preview mode — Pro Desk terminal preview unlocked for interactive evaluation.',
        });
        setPreviewTier('pro_desk');
        return;
      }
      const info = (await res.json()) as EntitlementInfo;
      setServerEntitlement(info);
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
    } catch {
      setPreviewTier('pro_desk');
      setDeskFeedback({
        tone: 'info',
        message: 'Static preview mode — Pro Desk terminal preview enabled.',
      });
    }
  }, []);

  const replayTurn = useCallback(
    async (kind: 'verified' | 'token_mill' | 'privacy_test') => {
      setReplaying(true);
      setFeedback(null);
      try {
        const payload = buildReplayTurnPayload(kind);
        const res = await fetch('/api/telemetry/ingest', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify(payload),
        });
        const body = (await res.json().catch(() => ({}))) as {
          accepted?: number;
          rejected_privacy?: number;
          errors?: string[];
          error?: string;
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
              'Viewing static preview. Live replay updates the board when connected to the MEOW/ACC telemetry API.',
          });
          return;
        }
        setPreferredMode('live');
        await fetchLive();
        setFeedback({
          tone: 'ok',
          message:
            kind === 'verified'
              ? 'Added verified 2.4s turn — rankings, economics, and live stream updated.'
              : 'Added 9-round Token Mill turn — flip to Raw Token Volume to see the rank inversion.',
        });
      } catch {
        setFeedback({
          tone: 'offline',
          message:
            'Viewing static preview. Connect to the MEOW/ACC telemetry API to stream live turns.',
        });
      } finally {
        setReplaying(false);
      }
    },
    [fetchLive],
  );

  return {
    activeMode,
    activeTier,
    isProDesk,
    serverEnforced: Boolean(serverEntitlement?.enforced),
    effectiveWindow,
    hasLiveTurns,
    kernelReachable,
    sseConnected,
    sseEventCount,
    rankings,
    summary,
    championTurn,
    tokenMillTurn,
    trends,
    economics,
    watchlist,
    portfolios,
    deskKey,
    deskFeedback,
    replaying,
    feedback,
    setPreferredMode,
    setPreviewTier,
    applyDeskKey,
    toggleWatch,
    savePortfolio,
    removePortfolio,
    replayTurn,
  };
}
