// [LAYER: UI]
// Sharded GLXB v2 compressed JSONB loader for static edge & published HEAV3NS-MICRO rankings.
// Completely replaces the monolithic `heav3nsSnapshot.json` strategy with on-demand binary
// `.jsonb` shards (`/rankings/shards/manifest.jsonb` + `/rankings/shards/shard_XXXX_<route>.jsonb`),
// SHA-256 verification, native zlib decompression, and single-flight in-memory caching.

import { decodeGlxbShard } from './glxbDecoder';
import type {
  CuratedCompareResponse,
  CuratedDriftResponse,
  CuratedEconomicsResponse,
  CuratedModelsResponse,
  CuratedOverviewResponse,
  CuratedScheduleMetadata,
  CuratedTelemetryResponse,
} from './curatedTypes';

export type CuratedShardRoute =
  | 'overview'
  | 'models'
  | 'economics'
  | 'telemetry'
  | 'drift'
  | 'compare'
  | 'providers'
  | 'market'
  | 'harnesses'
  | 'categories'
  | 'methods'
  | 'creditwatch';

export interface CuratedShardDescriptor {
  shard_id: number;
  route: string;
  schema: string;
  file_name: string;
  record_count: number;
  byte_size: number;
  raw_byte_size: number;
  compressed: boolean;
  compression_ratio: number;
  sha256: string;
}

export interface CuratedShardedBundleManifest {
  schema: string;
  format: string;
  source_runtime: string;
  source_telemetry_schema: string;
  revision: number;
  published_at_ms: number;
  cadence_seconds: number;
  observed_turns: number;
  observed_models: number;
  total_bytes: number;
  total_raw_bytes: number;
  compression_ratio: number;
  curated_shards: CuratedShardDescriptor[];
  event_shard_count: number;
  event_shards: CuratedShardDescriptor[];
}

export interface DecodedShardResult<T> {
  payload: T;
  manifest: CuratedShardedBundleManifest | null;
  shard: CuratedShardDescriptor | null;
}

const SHARDS_BASE_URL = '/rankings/shards';

const ROUTE_SHARD_FILES: Record<CuratedShardRoute, string> = {
  overview: 'shard_0000_overview.jsonb',
  models: 'shard_0001_models.jsonb',
  economics: 'shard_0002_economics.jsonb',
  telemetry: 'shard_0003_telemetry.jsonb',
  drift: 'shard_0004_drift.jsonb',
  compare: 'shard_0005_compare.jsonb',
  providers: 'shard_0006_providers.jsonb',
  market: 'shard_0007_market.jsonb',
  harnesses: 'shard_0008_harnesses.jsonb',
  categories: 'shard_0009_categories.jsonb',
  methods: 'shard_0010_methods.jsonb',
  creditwatch: 'shard_0011_creditwatch.jsonb',
};

let manifestPromise: Promise<CuratedShardedBundleManifest | null> | null = null;
const shardCache = new Map<string, Promise<unknown>>();

export async function loadShardedManifest(): Promise<CuratedShardedBundleManifest | null> {
  if (typeof window === 'undefined') return null;
  if (!manifestPromise) {
    manifestPromise = (async () => {
      try {
        const res = await fetch(`${SHARDS_BASE_URL}/manifest.jsonb`, {
          headers: { Accept: 'application/octet-stream' },
        });
        if (!res.ok) return null;
        const buf = new Uint8Array(await res.arrayBuffer());
        const decoded = await decodeGlxbShard<CuratedShardedBundleManifest>(buf);
        return decoded.records[0] ?? null;
      } catch {
        return null;
      }
    })();
  }
  return manifestPromise;
}

export async function loadCuratedJsonbShard<T>(
  route: CuratedShardRoute,
): Promise<DecodedShardResult<T> | null> {
  if (typeof window === 'undefined') return null;

  const existing = shardCache.get(route) as Promise<DecodedShardResult<T> | null> | undefined;
  if (existing) return existing;

  const promise = (async (): Promise<DecodedShardResult<T> | null> => {
    try {
      const defaultFile = ROUTE_SHARD_FILES[route];
      // Eliminate 2-RTT sequential waterfall: fetch manifest and known shard file in parallel.
      const [manifest, defaultRes] = await Promise.all([
        loadShardedManifest(),
        fetch(`${SHARDS_BASE_URL}/${defaultFile}`, {
          headers: { Accept: 'application/octet-stream' },
        }).catch(() => null),
      ]);
      const shardMeta =
        manifest?.curated_shards.find((s) => s.route === route) ?? null;
      const targetFile = shardMeta?.file_name ?? defaultFile;
      const res =
        targetFile === defaultFile && defaultRes?.ok
          ? defaultRes
          : await fetch(`${SHARDS_BASE_URL}/${targetFile}`, {
              headers: { Accept: 'application/octet-stream' },
            });
      if (!res || !res.ok) return null;
      const bytes = new Uint8Array(await res.arrayBuffer());
      const decoded = await decodeGlxbShard<T>(bytes, shardMeta?.sha256);
      const payload = decoded.records[0];
      if (!payload) return null;
      return { payload, manifest, shard: shardMeta };
    } catch {
      shardCache.delete(route);
      return null;
    }
  })();

  shardCache.set(route, promise);
  return promise;
}

/** Clears cached shard promises so manual Refresh re-reads updated `.jsonb` shards. */
export function invalidateShardedCache(): void {
  manifestPromise = null;
  shardCache.clear();
}

export function buildInitialSchedule(): CuratedScheduleMetadata {
  const now = Date.now();
  return {
    schema: 'meowacc.rankings.schedule/v1',
    source_telemetry_schema: 'heav3ns.telemetry/v2',
    source_runtime: 'HEAV3NS-MICRO',
    cadence_seconds: 900,
    cron_expression: '*/15 * * * *',
    revision: 0,
    published_at_ms: null,
    next_refresh_at_ms: now + 900_000,
    freshness: 'pending_first_publish',
    provenance: 'awaiting_telemetry',
    observed_turns: 0,
    observed_models: 0,
    sealed_shards: 0,
    hot_unsealed_turns: 0,
    last_ingest_at_ms: null,
    trigger_source: 'glxb_v2_sharded_jsonb',
    snapshot_sha256: null,
    sync_diagnostics: null,
  };
}

export function buildEmptyOverview(): CuratedOverviewResponse {
  return {
    schema: 'meowacc.rankings.overview/v1',
    schedule: buildInitialSchedule(),
    entitlement: {
      tier: 'public_tape',
      enforced: false,
      window_clamped: false,
      effective_window: 'all',
      bulk_export_allowed: false,
      data_delivery_policy: 'terminal_only',
      terminal_analytics_allowed: false,
      watchlist_allowed: false,
      stream_allowed: false,
      redacted_fields: [],
    },
    fleet_pulse: {
      total_turns: 0,
      completed_turns: 0,
      verified_ship_rate: 0,
      median_turn_ms: 0,
      p95_turn_ms: 0,
      median_ttft_ms: 0,
      kv_cache_hit_rate: 0,
      kv_prefix_stability_rate: 0,
      total_subprocesses_avoided: 0,
      total_verified_lines_changed: 0,
      sandboxed_command_rate: 0,
      ci_gate_pass_rate: null,
      total_prompt_tokens: 0,
      total_cached_prompt_tokens: 0,
      total_completion_tokens: 0,
      total_reasoning_tokens: 0,
      exact_token_metering_rate: 0,
      avg_tokens_per_turn: 0,
    },
    route_counts: {
      tracked_models: 0,
      efficiency_leaders: 0,
      spend_traps: 0,
      active_alerts: 0,
      tracked_tools: 0,
      publication_revisions: 0,
    },
    market_share: {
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
    },
    podium: [],
    champion_turn: null,
    token_mill_turn: null,
    take_homes: [],
  };
}

export function buildEmptyEconomics(): CuratedEconomicsResponse {
  return {
    schema: 'meowacc.rankings.economics/v1',
    schedule: buildInitialSchedule(),
    tier: 'public_tape',
    bulk_export_allowed: false,
    fleet_economics: {
      total_turns: 0,
      metered_turns: 0,
      local_no_bill_turns: 0,
      subscription_turns: 0,
      unknown_billing_turns: 0,
      total_metered_usd: null,
      estimated_failure_waste_usd: null,
      blended_verified_ship_rate: 0,
      efficiency_leaders_count: 0,
      premium_performers_count: 0,
      local_value_count: 0,
      spend_traps_count: 0,
    },
    recommended_presets: [],
    models: [],
  };
}

export function buildEmptyTelemetry(): CuratedTelemetryResponse {
  const zeroLat = {
    count: 0,
    min_ms: 0,
    p50_ms: 0,
    p90_ms: 0,
    p95_ms: 0,
    p99_ms: 0,
    max_ms: 0,
    mean_ms: 0,
  };
  return {
    schema: 'meowacc.rankings.telemetry/v1',
    schedule: buildInitialSchedule(),
    tier: 'public_tape',
    execution: {
      total_turns: 0,
      completed_turns: 0,
      cancelled_turns: 0,
      failed_turns: 0,
      rolled_back_turns: 0,
      turn_latency: zeroLat,
      ttft_latency: zeroLat,
      llm_wait_latency: zeroLat,
      tool_exec_latency: zeroLat,
      cas_latency: zeroLat,
    },
    dag: {
      total_tools_run: 0,
      total_parallel_tool_rounds: 0,
      avg_max_parallel_tools: 0,
      total_coalesced_reads: 0,
      total_retries: 0,
      tool_matrix: [],
    },
    ergonomics: {
      roundtrip_cache_hit_rate: 0,
      total_subprocesses_avoided: 0,
      total_stale_file_saves: 0,
      approvals_requested: 0,
      approvals_granted: 0,
      approvals_denied: 0,
      approval_grant_rate: null,
      total_lane_rejections: 0,
      posture_breakdown: { ask: 0, accept_edits: 0, auto: 0 },
    },
    safety: {
      total_verified_files_changed: 0,
      total_verified_lines_changed: 0,
      sandboxed_command_rate: 0,
      ci_gate_pass_rate: null,
      cas_rollback_rate: 0,
    },
    storage: {
      hot_buffered_events: 0,
      sealed_shard_count: 0,
      sealed_total_records: 0,
      sealed_compressed_bytes: 0,
      sealed_raw_bytes: 0,
      compression_ratio: 1,
      r2_cache_entries: 0,
      r2_cache_bytes: 0,
      r2_cache_hits: 0,
      r2_cache_misses: 0,
      r2_cache_evictions: 0,
    },
    token_breakdown: {
      total_tokens: 0,
      fresh_prompt_tokens: 0,
      cached_prompt_tokens: 0,
      completion_tokens: 0,
      reasoning_tokens: 0,
      cache_savings_ratio: 0,
      input_output_ratio: 0,
      exact_metering_rate: 0,
      avg_tokens_per_turn: 0,
      tokens_per_verified_ship: null,
    },
    sync_diagnostics: null,
  };
}

export function buildEmptyDrift(): CuratedDriftResponse {
  return {
    schema: 'meowacc.rankings.drift/v1',
    schedule: buildInitialSchedule(),
    tier: 'public_tape',
    points: [],
    movers: [],
    alerts: [],
    locked_alerts_count: 0,
    locked_movers_count: 0,
    publication_history: [],
  };
}

export function buildEmptyCompare(): CuratedCompareResponse {
  return {
    schema: 'meowacc.rankings.compare/v1',
    schedule: buildInitialSchedule(),
    entitlement: {
      tier: 'public_tape',
      enforced: false,
      window_clamped: false,
      effective_window: 'all',
      bulk_export_allowed: false,
      data_delivery_policy: 'terminal_only',
      terminal_analytics_allowed: false,
      watchlist_allowed: false,
      stream_allowed: false,
      redacted_fields: [],
    },
    default_turns_per_day: 40,
    personas: [],
    models: [],
    privacy_guarantees: [],
  };
}

export function buildEmptyModels(): CuratedModelsResponse {
  return {
    schema: 'meowacc.rankings.models/v1',
    schedule: buildInitialSchedule(),
    entitlement: {
      tier: 'public_tape',
      enforced: false,
      window_clamped: false,
      effective_window: 'all',
      bulk_export_allowed: false,
      data_delivery_policy: 'terminal_only',
      terminal_analytics_allowed: false,
      watchlist_allowed: false,
      stream_allowed: false,
      redacted_fields: [],
    },
    pillars: [],
    applied_filters: {
      sort_by: 'zenith',
      window: 'all',
      provider: null,
      turn_kind: null,
      arch: null,
      confidence_tier: null,
      min_turns: 0,
      search: null,
    },
    available_providers: [],
    available_arches: [],
    total_unfiltered_models: 0,
    market_share: {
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
    },
    rankings: [],
  };
}

export type { CuratedModelsResponse };
