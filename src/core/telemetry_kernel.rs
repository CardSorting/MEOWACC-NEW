// [LAYER: CORE]
//! Zenith Streaming Telemetry Kernel for HEAV3NS-MICRO & MEOW/ACC Studio.
//!
//! Combines:
//! - Zero-PII runtime privacy firewall (`validate_zero_pii_event`)
//! - Idempotent bounded-memory deduplication (`DeduplicationRing`)
//! - O(1) live 6-pillar rollups + fixed-memory `HdrHistogram` latency percentiles
//! - Real-time SSE broadcast fan-out (`tokio::sync::broadcast`)
//! - Composite UTC time-bucket + FNV-1a sharded hot buffers sealing into self-verifying
//!   key-interned `GLXB` v3 compressed shards in `R2ObjectStore` with `D1Ledger` catalogs
//! - O(1) 40-byte header-only shard pruning on time-window queries
//! - Online cold shard compaction (`CompressionProfile::Balanced`) and verified DR restore.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use chrono::Utc;
use tokio::sync::broadcast;

use crate::domain::{
    decode_jsonb_shard, encode_telemetry_shard_v3, inspect_glxb_header, shard_index_for_id,
    shard_key_for_partition, time_bucket_for_ms, validate_zero_pii_event, BillingKind,
    CompactionSummary, CuratedPublicationRecord, CuratedScheduleMetadata, DataProvenance,
    FreshnessStatus, Heav3nsSyncDiagnostics, IObjectStore, IReleaseLedger, IngestBatchReport,
    PostureKind, PrefixStabilityKind, RankingProviderFactory, StorageCodecTelemetry, StudioError,
    TelemetryEvent, TelemetryQuery, TelemetryQueryResult, TelemetryShardDescriptor,
    TelemetryShardManifest, TelemetrySummary, ToolRollupEntry, TurnKind, TurnOutcome,
    DEFAULT_RANKINGS_CADENCE_SECS, DEFAULT_RANKINGS_CRON, FLAG_KEY_INTERNED,
    RANKINGS_SCHEDULE_SCHEMA_V1, TELEMETRY_SCHEMA_V2,
};
use crate::plumbing::{sha256_hex, CompressionProfile, HdrHistogram, SharedState};

pub const TELEMETRY_MANIFEST_R2_KEY: &str = "telemetry/shards/manifest.json";
pub const CURATED_PUBLICATION_R2_KEY: &str = "telemetry/curated/latest.json";
const TELEMETRY_MANIFEST_SCHEMA_VERSION: u32 = 3;

#[derive(Debug, Clone, Copy)]
pub struct TelemetryKernelConfig {
    pub shard_count: usize,
    pub max_records_per_shard: usize,
    pub max_hot_events: usize,
    pub dedup_capacity: usize,
    pub cadence_seconds: u64,
    pub auto_restore_from_r2: bool,
}

impl Default for TelemetryKernelConfig {
    fn default() -> Self {
        let cadence_seconds = std::env::var("MEOWACC_RANKINGS_CADENCE_SECS")
            .ok()
            .and_then(|v| v.trim().parse::<u64>().ok())
            .map(|s| s.clamp(60, 86_400))
            .unwrap_or(DEFAULT_RANKINGS_CADENCE_SECS);
        Self {
            shard_count: 16,
            max_records_per_shard: 256,
            max_hot_events: 4_096,
            dedup_capacity: 65_536,
            cadence_seconds,
            auto_restore_from_r2: true,
        }
    }
}

const RICH_TOOLS: u8 = 1 << 0;
const RICH_TTFT: u8 = 1 << 1;
const RICH_ROUNDTRIP: u8 = 1 << 2;
const RICH_SUBPROC: u8 = 1 << 3;
const RICH_REASONING: u8 = 1 << 4;

fn event_richness_bits(ev: &TelemetryEvent) -> u8 {
    let mut bits = 0u8;
    if !ev.dag.tool_summaries.is_empty() {
        bits |= RICH_TOOLS;
    }
    if ev.execution.ttft_ms.is_some() {
        bits |= RICH_TTFT;
    }
    if ev.ergonomics.direct_fast_path_hits > 0
        || ev.ergonomics.fresh_cache_hits > 0
        || ev.ergonomics.not_modified_304_hits > 0
        || ev.ergonomics.negative_cache_hits > 0
        || ev.ergonomics.single_flight_coalesced > 0
        || ev.ergonomics.origin_loads > 0
    {
        bits |= RICH_ROUNDTRIP;
    }
    if ev.ergonomics.subprocesses_avoided > 0 {
        bits |= RICH_SUBPROC;
    }
    if ev.tokens.reasoning_tokens > 0 {
        bits |= RICH_REASONING;
    }
    bits
}

fn merge_telemetry_event_overlay(base: &mut TelemetryEvent, incoming: TelemetryEvent) {
    if base.dag.tool_summaries.is_empty() && !incoming.dag.tool_summaries.is_empty() {
        base.dag.tool_summaries = incoming.dag.tool_summaries;
    }
    if base.execution.ttft_ms.is_none() && incoming.execution.ttft_ms.is_some() {
        base.execution.ttft_ms = incoming.execution.ttft_ms;
    }
    if base.ergonomics.direct_fast_path_hits == 0
        && base.ergonomics.fresh_cache_hits == 0
        && base.ergonomics.not_modified_304_hits == 0
        && base.ergonomics.negative_cache_hits == 0
        && base.ergonomics.single_flight_coalesced == 0
        && base.ergonomics.origin_loads == 0
    {
        base.ergonomics.direct_fast_path_hits = incoming.ergonomics.direct_fast_path_hits;
        base.ergonomics.fresh_cache_hits = incoming.ergonomics.fresh_cache_hits;
        base.ergonomics.not_modified_304_hits = incoming.ergonomics.not_modified_304_hits;
        base.ergonomics.negative_cache_hits = incoming.ergonomics.negative_cache_hits;
        base.ergonomics.single_flight_coalesced = incoming.ergonomics.single_flight_coalesced;
        base.ergonomics.origin_loads = incoming.ergonomics.origin_loads;
    }
    if base.ergonomics.subprocesses_avoided == 0 && incoming.ergonomics.subprocesses_avoided > 0 {
        base.ergonomics.subprocesses_avoided = incoming.ergonomics.subprocesses_avoided;
    }
    if base.tokens.reasoning_tokens == 0 && incoming.tokens.reasoning_tokens > 0 {
        base.tokens.reasoning_tokens = incoming.tokens.reasoning_tokens;
    }
    if !base.tokens.compaction_triggered && incoming.tokens.compaction_triggered {
        base.tokens.compaction_triggered = true;
        base.tokens.compaction_input_tokens = incoming.tokens.compaction_input_tokens;
        base.tokens.compaction_output_tokens = incoming.tokens.compaction_output_tokens;
    }
    if base.tokens.estimated_usd.is_none() && incoming.tokens.estimated_usd.is_some() {
        base.tokens.estimated_usd = incoming.tokens.estimated_usd;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DedupDecision {
    New,
    Enrich(u8),
    Duplicate,
}

#[derive(Debug)]
struct DeduplicationRing {
    capacity: usize,
    seen: HashMap<String, u8>,
    order: VecDeque<String>,
}

impl DeduplicationRing {
    fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(64),
            seen: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    fn insert_or_enrich(&mut self, id: &str, bits: u8) -> DedupDecision {
        if let Some(existing) = self.seen.get_mut(id) {
            let missing = bits & !*existing;
            if missing != 0 {
                *existing |= missing;
                return DedupDecision::Enrich(missing);
            }
            return DedupDecision::Duplicate;
        }
        if self.order.len() >= self.capacity {
            if let Some(oldest) = self.order.pop_front() {
                self.seen.remove(&oldest);
            }
        }
        let owned = id.to_string();
        self.seen.insert(owned.clone(), bits);
        self.order.push_back(owned);
        DedupDecision::New
    }
}

#[derive(Debug, Default)]
pub(crate) struct CategoryAccum {
    pub(crate) turns: u64,
    pub(crate) verified_shipped_turns: u64,
    pub(crate) turn_latency: HdrHistogram,
    pub(crate) model_shipped: HashMap<String, u64>,
}

#[derive(Debug, Default)]
pub(crate) struct ToolAccum {
    calls: u64,
    successes: u64,
    denied: u64,
    truncated: u64,
    total_duration_ms: u64,
    max_duration_ms: u64,
}

#[derive(Debug, Default)]
pub(crate) struct ModelAccum {
    pub(crate) turns: u64,
    pub(crate) completed_turns: u64,
    pub(crate) verified_shipped_turns: u64,
    pub(crate) ci_gate_ran: u64,
    pub(crate) ci_gate_passed: u64,
    pub(crate) turn_latency: HdrHistogram,
    pub(crate) ttft_latency: HdrHistogram,
    pub(crate) total_duration_ms: u64,
    pub(crate) total_llm_wait_ms: u64,
    pub(crate) total_tool_exec_ms: u64,
    pub(crate) total_cas_ms: u64,
    pub(crate) total_approval_wait_ms: u64,
    pub(crate) total_llm_rounds: u64,
    pub(crate) total_max_parallel_tools: u64,
    pub(crate) total_coalesced_reads: u64,
    pub(crate) total_prompt_tokens: u64,
    pub(crate) total_cached_prompt_tokens: u64,
    pub(crate) total_completion_tokens: u64,
    pub(crate) total_reasoning_tokens: u64,
    pub(crate) exact_token_turns: u64,
    pub(crate) prefix_checked_turns: u64,
    pub(crate) prefix_stable_turns: u64,
    pub(crate) prefix_drift_turns: u64,
    pub(crate) verified_lines_changed: u64,
    pub(crate) friction_events: u64,
    pub(crate) metered_usd_total: f64,
    pub(crate) local_no_bill_turns: u64,
    pub(crate) subscription_turns: u64,
    pub(crate) unknown_billing_turns: u64,
}

#[derive(Debug, Default)]
pub(crate) struct LiveTelemetryRollups {
    pub(crate) total_turns: u64,
    pub(crate) completed_turns: u64,
    pub(crate) cancelled_turns: u64,
    pub(crate) failed_turns: u64,
    pub(crate) rolled_back_turns: u64,
    pub(crate) turn_latency: HdrHistogram,
    pub(crate) ttft_latency: HdrHistogram,
    pub(crate) llm_wait_latency: HdrHistogram,
    pub(crate) tool_exec_latency: HdrHistogram,
    pub(crate) cas_latency: HdrHistogram,
    pub(crate) total_prompt_tokens: u64,
    pub(crate) total_cached_prompt_tokens: u64,
    pub(crate) total_completion_tokens: u64,
    pub(crate) total_reasoning_tokens: u64,
    pub(crate) exact_token_turns: u64,
    pub(crate) prefix_checked_turns: u64,
    pub(crate) prefix_stable_turns: u64,
    pub(crate) total_tools_run: u64,
    pub(crate) total_parallel_tool_rounds: u64,
    pub(crate) total_max_parallel_tools: u64,
    pub(crate) total_coalesced_reads: u64,
    pub(crate) total_retries: u64,
    pub(crate) total_subprocesses_avoided: u64,
    pub(crate) roundtrip_hits: u64,
    pub(crate) roundtrip_origin_loads: u64,
    pub(crate) total_stale_file_saves: u64,
    pub(crate) approvals_requested: u64,
    pub(crate) approvals_granted: u64,
    pub(crate) approvals_denied: u64,
    pub(crate) total_lane_rejections: u64,
    pub(crate) posture_ask: u64,
    pub(crate) posture_accept_edits: u64,
    pub(crate) posture_auto: u64,
    pub(crate) last_ingest_at_ms: Option<u64>,
    pub(crate) arches: BTreeSet<String>,
    pub(crate) total_verified_files_changed: u64,
    pub(crate) total_verified_lines_changed: u64,
    pub(crate) total_commands_run: u64,
    pub(crate) total_commands_sandboxed: u64,
    pub(crate) ci_gate_ran: u64,
    pub(crate) ci_gate_passed: u64,
    pub(crate) per_model: HashMap<(String, String), ModelAccum>,
    pub(crate) per_tool: HashMap<String, ToolAccum>,
    pub(crate) per_category: BTreeMap<TurnKind, CategoryAccum>,
}

impl LiveTelemetryRollups {
    pub(crate) fn record(&mut self, ev: &TelemetryEvent) {
        self.total_turns = self.total_turns.saturating_add(1);
        match ev.execution.outcome {
            TurnOutcome::Completed => self.completed_turns += 1,
            TurnOutcome::Cancelled => self.cancelled_turns += 1,
            TurnOutcome::Failed => self.failed_turns += 1,
            TurnOutcome::RolledBack => self.rolled_back_turns += 1,
            TurnOutcome::Deferred => {}
        }

        self.turn_latency.record(ev.execution.duration_ms);
        if let Some(ttft) = ev.execution.ttft_ms {
            self.ttft_latency.record(ttft);
        }
        self.llm_wait_latency.record(ev.execution.llm_wait_ms);
        self.tool_exec_latency.record(ev.execution.tool_exec_ms);
        self.cas_latency.record(ev.execution.cas_ms);

        self.total_prompt_tokens = self
            .total_prompt_tokens
            .saturating_add(ev.tokens.prompt_tokens);
        self.total_cached_prompt_tokens = self
            .total_cached_prompt_tokens
            .saturating_add(ev.tokens.cached_prompt_tokens);
        self.total_completion_tokens = self
            .total_completion_tokens
            .saturating_add(ev.tokens.completion_tokens);
        self.total_reasoning_tokens = self
            .total_reasoning_tokens
            .saturating_add(ev.tokens.reasoning_tokens);
        if ev.tokens.tokens_exact {
            self.exact_token_turns = self.exact_token_turns.saturating_add(1);
        }

        self.prefix_checked_turns += 1;
        if matches!(
            ev.tokens.prefix_status,
            PrefixStabilityKind::PinnedInitial | PrefixStabilityKind::Stable
        ) {
            self.prefix_stable_turns += 1;
        }

        self.total_tools_run = self.total_tools_run.saturating_add(ev.dag.tools_run as u64);
        self.total_parallel_tool_rounds = self
            .total_parallel_tool_rounds
            .saturating_add(ev.dag.parallel_tool_rounds as u64);
        self.total_max_parallel_tools = self
            .total_max_parallel_tools
            .saturating_add(ev.dag.max_parallel_tools as u64);
        self.total_coalesced_reads = self
            .total_coalesced_reads
            .saturating_add(ev.dag.coalesced_reads as u64);
        self.total_retries = self.total_retries.saturating_add(ev.dag.retries as u64);

        let rt_hits = ev
            .ergonomics
            .direct_fast_path_hits
            .saturating_add(ev.ergonomics.fresh_cache_hits)
            .saturating_add(ev.ergonomics.not_modified_304_hits)
            .saturating_add(ev.ergonomics.negative_cache_hits)
            .saturating_add(ev.ergonomics.single_flight_coalesced);
        self.roundtrip_hits = self.roundtrip_hits.saturating_add(rt_hits);
        self.roundtrip_origin_loads = self
            .roundtrip_origin_loads
            .saturating_add(ev.ergonomics.origin_loads);
        self.total_subprocesses_avoided = self
            .total_subprocesses_avoided
            .saturating_add(ev.ergonomics.subprocesses_avoided);
        self.total_stale_file_saves = self
            .total_stale_file_saves
            .saturating_add(ev.ergonomics.stale_file_saves as u64);
        self.approvals_requested = self
            .approvals_requested
            .saturating_add(ev.ergonomics.approvals_requested as u64);
        self.approvals_granted = self
            .approvals_granted
            .saturating_add(ev.ergonomics.approvals_granted as u64);
        self.approvals_denied = self
            .approvals_denied
            .saturating_add(ev.ergonomics.approvals_denied as u64);
        self.total_lane_rejections = self
            .total_lane_rejections
            .saturating_add(ev.ergonomics.lane_rejections);
        match ev.ergonomics.posture {
            PostureKind::Ask => self.posture_ask += 1,
            PostureKind::AcceptEdits => self.posture_accept_edits += 1,
            PostureKind::Auto => self.posture_auto += 1,
        }
        self.last_ingest_at_ms = Some(
            self.last_ingest_at_ms
                .map_or(ev.timestamp_ms, |prev| prev.max(ev.timestamp_ms)),
        );
        let arch = ev.arch.trim();
        if !arch.is_empty() {
            self.arches.insert(arch.to_ascii_lowercase());
        }

        let changed_lines =
            (ev.safety.lines_added as u64).saturating_add(ev.safety.lines_removed as u64);
        self.total_verified_files_changed = self
            .total_verified_files_changed
            .saturating_add(ev.safety.files_changed_count as u64);
        self.total_verified_lines_changed = self
            .total_verified_lines_changed
            .saturating_add(changed_lines);
        self.total_commands_run = self
            .total_commands_run
            .saturating_add(ev.safety.commands_run as u64);
        self.total_commands_sandboxed = self
            .total_commands_sandboxed
            .saturating_add(ev.safety.commands_sandboxed as u64);
        if ev.safety.ci_gate_ran {
            self.ci_gate_ran += 1;
            if ev.safety.ci_gate_passed {
                self.ci_gate_passed += 1;
            }
        }

        for ts in &ev.dag.tool_summaries {
            let entry = self.per_tool.entry(ts.name.clone()).or_default();
            entry.calls = entry.calls.saturating_add(ts.calls as u64);
            entry.successes = entry.successes.saturating_add(ts.successes as u64);
            entry.denied = entry.denied.saturating_add(ts.denied as u64);
            entry.truncated = entry.truncated.saturating_add(ts.truncated as u64);
            entry.total_duration_ms = entry.total_duration_ms.saturating_add(ts.total_duration_ms);
            if ts.max_duration_ms > entry.max_duration_ms {
                entry.max_duration_ms = ts.max_duration_ms;
            }
        }

        let m = self
            .per_model
            .entry((ev.provider.clone(), ev.model.clone()))
            .or_default();
        m.turns += 1;
        let mut verified_shipped = false;
        if ev.execution.outcome == TurnOutcome::Completed {
            m.completed_turns += 1;
            let ci_ok = !ev.safety.ci_gate_ran || ev.safety.ci_gate_passed;
            if ci_ok && !ev.safety.cas_undo_invoked {
                m.verified_shipped_turns += 1;
                verified_shipped = true;
            }
        }
        let cat = self.per_category.entry(ev.execution.turn_kind).or_default();
        cat.turns += 1;
        cat.turn_latency.record(ev.execution.duration_ms);
        if verified_shipped {
            cat.verified_shipped_turns += 1;
            *cat.model_shipped.entry(ev.model.clone()).or_insert(0) += 1;
        }
        if ev.safety.ci_gate_ran {
            m.ci_gate_ran += 1;
            if ev.safety.ci_gate_passed {
                m.ci_gate_passed += 1;
            }
        }
        m.turn_latency.record(ev.execution.duration_ms);
        if let Some(ttft) = ev.execution.ttft_ms {
            m.ttft_latency.record(ttft);
        }
        m.total_duration_ms = m.total_duration_ms.saturating_add(ev.execution.duration_ms);
        m.total_llm_wait_ms = m.total_llm_wait_ms.saturating_add(ev.execution.llm_wait_ms);
        m.total_tool_exec_ms = m
            .total_tool_exec_ms
            .saturating_add(ev.execution.tool_exec_ms);
        m.total_cas_ms = m.total_cas_ms.saturating_add(ev.execution.cas_ms);
        m.total_approval_wait_ms = m
            .total_approval_wait_ms
            .saturating_add(ev.execution.approval_wait_ms);
        m.total_llm_rounds = m
            .total_llm_rounds
            .saturating_add(ev.execution.llm_rounds as u64);
        m.total_max_parallel_tools = m
            .total_max_parallel_tools
            .saturating_add(ev.dag.max_parallel_tools as u64);
        m.total_coalesced_reads = m
            .total_coalesced_reads
            .saturating_add(ev.dag.coalesced_reads as u64);
        m.total_prompt_tokens = m
            .total_prompt_tokens
            .saturating_add(ev.tokens.prompt_tokens);
        m.total_cached_prompt_tokens = m
            .total_cached_prompt_tokens
            .saturating_add(ev.tokens.cached_prompt_tokens);
        m.total_completion_tokens = m
            .total_completion_tokens
            .saturating_add(ev.tokens.completion_tokens);
        m.total_reasoning_tokens = m
            .total_reasoning_tokens
            .saturating_add(ev.tokens.reasoning_tokens);
        if ev.tokens.tokens_exact {
            m.exact_token_turns = m.exact_token_turns.saturating_add(1);
        }
        m.prefix_checked_turns += 1;
        match ev.tokens.prefix_status {
            PrefixStabilityKind::PinnedInitial | PrefixStabilityKind::Stable => {
                m.prefix_stable_turns += 1;
            }
            PrefixStabilityKind::Drift => {
                m.prefix_drift_turns += 1;
            }
            PrefixStabilityKind::Repinned => {}
        }
        m.verified_lines_changed = m.verified_lines_changed.saturating_add(changed_lines);

        let friction = (ev.dag.retries as u64)
            .saturating_add(ev.ergonomics.approvals_denied as u64)
            .saturating_add(ev.ergonomics.lane_rejections)
            .saturating_add(if ev.tokens.prefix_status == PrefixStabilityKind::Drift {
                1
            } else {
                0
            })
            .saturating_add(if ev.safety.cas_undo_invoked { 1 } else { 0 })
            .saturating_add(if ev.execution.outcome == TurnOutcome::Failed {
                1
            } else {
                0
            });
        m.friction_events = m.friction_events.saturating_add(friction);

        match ev.tokens.billing_kind {
            BillingKind::Metered => {
                if let Some(usd) = ev.tokens.estimated_usd {
                    m.metered_usd_total += usd;
                }
            }
            BillingKind::LocalNoBill => m.local_no_bill_turns += 1,
            BillingKind::Subscription => m.subscription_turns += 1,
            BillingKind::Unknown => m.unknown_billing_turns += 1,
        }
    }

    /// Enriches an already-counted canonical turn with strictly missing supplementary signals
    /// (Pillar 2 `tool_summaries`, `ttft_ms` histograms, or roundtrip ergonomics counters)
    /// without double-counting `total_turns`, tokens, duration, or billing.
    fn enrich(&mut self, ev: &TelemetryEvent, missing_bits: u8) {
        if missing_bits & RICH_TOOLS != 0 {
            for ts in &ev.dag.tool_summaries {
                let entry = self.per_tool.entry(ts.name.clone()).or_default();
                entry.calls = entry.calls.saturating_add(ts.calls as u64);
                entry.successes = entry.successes.saturating_add(ts.successes as u64);
                entry.denied = entry.denied.saturating_add(ts.denied as u64);
                entry.truncated = entry.truncated.saturating_add(ts.truncated as u64);
                entry.total_duration_ms =
                    entry.total_duration_ms.saturating_add(ts.total_duration_ms);
                if ts.max_duration_ms > entry.max_duration_ms {
                    entry.max_duration_ms = ts.max_duration_ms;
                }
            }
        }
        if missing_bits & RICH_TTFT != 0 {
            if let Some(ttft) = ev.execution.ttft_ms {
                self.ttft_latency.record(ttft);
                if let Some(m) = self
                    .per_model
                    .get_mut(&(ev.provider.clone(), ev.model.clone()))
                {
                    m.ttft_latency.record(ttft);
                }
            }
        }
        if missing_bits & RICH_ROUNDTRIP != 0 {
            let rt_hits = ev
                .ergonomics
                .direct_fast_path_hits
                .saturating_add(ev.ergonomics.fresh_cache_hits)
                .saturating_add(ev.ergonomics.not_modified_304_hits)
                .saturating_add(ev.ergonomics.negative_cache_hits)
                .saturating_add(ev.ergonomics.single_flight_coalesced);
            self.roundtrip_hits = self.roundtrip_hits.saturating_add(rt_hits);
            self.roundtrip_origin_loads = self
                .roundtrip_origin_loads
                .saturating_add(ev.ergonomics.origin_loads);
        }
        if missing_bits & RICH_SUBPROC != 0 {
            self.total_subprocesses_avoided = self
                .total_subprocesses_avoided
                .saturating_add(ev.ergonomics.subprocesses_avoided);
        }
        if missing_bits & RICH_REASONING != 0 {
            self.total_reasoning_tokens = self
                .total_reasoning_tokens
                .saturating_add(ev.tokens.reasoning_tokens);
            if let Some(m) = self
                .per_model
                .get_mut(&(ev.provider.clone(), ev.model.clone()))
            {
                m.total_reasoning_tokens = m
                    .total_reasoning_tokens
                    .saturating_add(ev.tokens.reasoning_tokens);
            }
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct CachedMarketSnapshot {
    pub(crate) revision: u64,
    pub(crate) observed_turns: u64,
    pub(crate) last_ingest_at_ms: Option<u64>,
    pub(crate) computed_at_ms: u64,
    pub(crate) snapshot: crate::domain::MarketSnapshotResponse,
}

#[derive(Clone)]
pub struct TelemetryKernel {
    pub(crate) ledger: Arc<dyn IReleaseLedger>,
    r2: Arc<dyn IObjectStore>,
    config: TelemetryKernelConfig,
    provider_factory: Arc<RankingProviderFactory>,
    hot_partitions: SharedState<BTreeMap<(String, usize), Vec<TelemetryEvent>>>,
    dedup: SharedState<DeduplicationRing>,
    pub(crate) rollups: SharedState<LiveTelemetryRollups>,
    last_sync_diagnostics: SharedState<Option<Heav3nsSyncDiagnostics>>,
    pub(crate) market_cache:
        SharedState<HashMap<crate::domain::RankingWindow, CachedMarketSnapshot>>,
    next_seq: Arc<AtomicU64>,
    stream_tx: broadcast::Sender<TelemetryEvent>,
}

impl TelemetryKernel {
    pub fn new(
        ledger: Arc<dyn IReleaseLedger>,
        r2: Arc<dyn IObjectStore>,
        mut config: TelemetryKernelConfig,
    ) -> Self {
        config.shard_count = config.shard_count.clamp(1, 1024);
        config.max_records_per_shard = config.max_records_per_shard.max(1);
        config.max_hot_events = config.max_hot_events.max(config.max_records_per_shard);
        config.cadence_seconds = config.cadence_seconds.clamp(60, 86_400);

        let (stream_tx, _) = broadcast::channel(1024);
        let kernel = Self {
            ledger,
            r2,
            config,
            provider_factory: Arc::new(RankingProviderFactory::new()),
            hot_partitions: SharedState::new(BTreeMap::new()),
            dedup: SharedState::new(DeduplicationRing::new(config.dedup_capacity)),
            rollups: SharedState::new(LiveTelemetryRollups::default()),
            last_sync_diagnostics: SharedState::new(None),
            market_cache: SharedState::new(HashMap::new()),
            next_seq: Arc::new(AtomicU64::new(1)),
            stream_tx,
        };
        kernel.hydrate_from_sealed_shards();
        kernel
    }

    /// Canonical `RankingProviderFactory` managing all registered providers & model descriptors.
    pub fn provider_factory(&self) -> &RankingProviderFactory {
        &self.provider_factory
    }

    /// Records the latest `HEAV3NS-MICRO` sync diagnostics for `/api/rankings/schedule` & `/telemetry`.
    pub fn record_sync_diagnostics(&self, diag: Heav3nsSyncDiagnostics) {
        *self.last_sync_diagnostics.write() = Some(diag);
    }

    /// Returns the latest recorded `HEAV3NS-MICRO` sync diagnostics snapshot.
    pub fn sync_diagnostics(&self) -> Option<Heav3nsSyncDiagnostics> {
        self.last_sync_diagnostics.read().clone()
    }

    fn hydrate_from_sealed_shards(&self) {
        let shards = self.ledger.list_telemetry_shards();
        if shards.is_empty() {
            if self.config.auto_restore_from_r2 {
                // Cold-start DR recovery: if the local D1 ledger starts empty (e.g. fresh container),
                // automatically hydrate from R2 manifest when available so live rankings never revert to empty.
                let _ = self.restore_from_r2_manifest();
            }
        } else {
            let mut max_seq = 0u64;
            for desc in shards {
                if desc.seq > max_seq {
                    max_seq = desc.seq;
                }
                if let Ok(Some(bytes)) = self.r2.get_bytes(&desc.r2_key) {
                    if sha256_hex(&bytes) != desc.sha256 {
                        continue;
                    }
                    if let Ok(events) = decode_jsonb_shard::<TelemetryEvent>(&bytes) {
                        let mut dedup = self.dedup.write();
                        let mut rollups = self.rollups.write();
                        for ev in events {
                            match dedup.insert_or_enrich(&ev.event_id, event_richness_bits(&ev)) {
                                DedupDecision::New => rollups.record(&ev),
                                DedupDecision::Enrich(missing) => rollups.enrich(&ev, missing),
                                DedupDecision::Duplicate => {}
                            }
                        }
                    }
                }
            }
            self.next_seq.store(max_seq + 1, Ordering::Relaxed);
        }

        if self.ledger.latest_curated_publication().is_none() {
            if let Ok(Some(bytes)) = self.r2.get_bytes(CURATED_PUBLICATION_R2_KEY) {
                if let Ok(pub_rec) = serde_json::from_slice::<CuratedPublicationRecord>(&bytes) {
                    let _ = self.ledger.save_curated_publication(pub_rec);
                }
            }
        }
    }

    pub fn cadence_seconds(&self) -> u64 {
        self.config.cadence_seconds
    }

    /// Executes a deterministic scheduled publication pass:
    /// 1. Seals any hot buffered `HEAV3NS-MICRO` turns into compressed GLXB v3 R2 shards.
    /// 2. Compacts fragmented shards when multiple shards exist in the same partition.
    /// 3. Computes a deterministic SHA-256 digest of the published ranking summary and
    ///    persists a versioned `CuratedPublicationRecord` to both D1Ledger and R2.
    pub fn publish_curated_snapshot(
        &self,
        trigger: &str,
    ) -> Result<CuratedPublicationRecord, StudioError> {
        let sealed = self.flush_all()?;
        let compacted = self.compact_shards()?;
        let now_ms = Utc::now().timestamp_millis().max(0) as u64;
        let cadence_seconds = self.config.cadence_seconds;
        let next_refresh_at_ms = now_ms.saturating_add(cadence_seconds.saturating_mul(1_000));

        let prev_rev = self
            .ledger
            .latest_curated_publication()
            .map(|p| p.revision)
            .unwrap_or(0);
        let revision = prev_rev.saturating_add(1);

        let (observed_turns, observed_models) = {
            let r = self.rollups.read();
            (r.total_turns, r.per_model.len())
        };
        let sealed_shards = self.ledger.list_telemetry_shards().len();
        let digest_input = format!(
            "rev={revision}|turns={observed_turns}|models={observed_models}|shards={sealed_shards}|ts={now_ms}"
        );
        let snapshot_sha256 = sha256_hex(digest_input.as_bytes());

        let record = CuratedPublicationRecord {
            revision,
            published_at_ms: now_ms,
            next_refresh_at_ms,
            cadence_seconds,
            trigger_source: trigger.trim().to_string(),
            observed_turns,
            observed_models,
            sealed_shards,
            newly_sealed_shards: sealed.len(),
            shards_compacted: compacted.shards_merged,
            snapshot_sha256,
        };

        self.ledger.save_curated_publication(record.clone())?;
        if let Ok(bytes) = serde_json::to_vec_pretty(&record) {
            let _ = self.r2.put_bytes(CURATED_PUBLICATION_R2_KEY, &bytes);
        }
        Ok(record)
    }

    pub fn publication_history(&self, limit: usize) -> Vec<CuratedPublicationRecord> {
        self.ledger.list_curated_publications(limit.clamp(1, 64))
    }

    pub fn schedule_metadata(&self) -> CuratedScheduleMetadata {
        let now_ms = Utc::now().timestamp_millis().max(0) as u64;
        let cadence_seconds = self.config.cadence_seconds;
        let cadence_ms = cadence_seconds.saturating_mul(1_000);
        let latest = self.ledger.latest_curated_publication();
        let (observed_turns, observed_models, last_ingest_at_ms) = {
            let r = self.rollups.read();
            (r.total_turns, r.per_model.len(), r.last_ingest_at_ms)
        };
        let hot_unsealed_turns: usize = self.hot_partitions.read().values().map(Vec::len).sum();
        let sealed_shards = self.ledger.list_telemetry_shards().len();

        let (
            revision,
            published_at_ms,
            next_refresh_at_ms,
            freshness,
            trigger_source,
            snapshot_sha256,
        ) = match latest {
            Some(pub_rec) => {
                let age_ms = now_ms.saturating_sub(pub_rec.published_at_ms);
                // Allow a 25% grace buffer before declaring stale during scheduled tick jitter.
                let stale_after_ms = cadence_ms.saturating_add(cadence_ms / 4);
                let freshness = if age_ms <= stale_after_ms {
                    FreshnessStatus::Fresh
                } else {
                    FreshnessStatus::Stale
                };
                let next_ms = if pub_rec.next_refresh_at_ms > now_ms {
                    pub_rec.next_refresh_at_ms
                } else {
                    now_ms.saturating_add(cadence_ms)
                };
                (
                    pub_rec.revision,
                    Some(pub_rec.published_at_ms),
                    next_ms,
                    freshness,
                    pub_rec.trigger_source,
                    Some(pub_rec.snapshot_sha256),
                )
            }
            None => (
                0,
                None,
                now_ms.saturating_add(cadence_ms),
                FreshnessStatus::PendingFirstPublish,
                "scheduled_pending".to_string(),
                None,
            ),
        };

        let provenance = if observed_turns == 0 {
            DataProvenance::AwaitingTelemetry
        } else if published_at_ms.is_some() && hot_unsealed_turns == 0 {
            DataProvenance::LiveScheduled
        } else {
            DataProvenance::LiveStreaming
        };

        let cron_expression = if cadence_seconds == DEFAULT_RANKINGS_CADENCE_SECS {
            DEFAULT_RANKINGS_CRON.to_string()
        } else if cadence_seconds % 60 == 0 && cadence_seconds < 3600 {
            format!("*/{} * * * *", cadence_seconds / 60)
        } else {
            format!("every {cadence_seconds}s")
        };

        CuratedScheduleMetadata {
            schema: RANKINGS_SCHEDULE_SCHEMA_V1.to_string(),
            source_telemetry_schema: TELEMETRY_SCHEMA_V2.to_string(),
            source_runtime: "HEAV3NS-MICRO".to_string(),
            cadence_seconds,
            cron_expression,
            revision,
            published_at_ms,
            next_refresh_at_ms,
            freshness,
            provenance,
            observed_turns,
            observed_models,
            sealed_shards,
            hot_unsealed_turns,
            last_ingest_at_ms,
            trigger_source,
            snapshot_sha256,
            sync_diagnostics: self.sync_diagnostics(),
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<TelemetryEvent> {
        self.stream_tx.subscribe()
    }

    pub fn ingest_batch(&self, events: Vec<TelemetryEvent>) -> IngestBatchReport {
        let mut report = IngestBatchReport::default();

        // Phase 1: Pure CPU zero-lock privacy, schema validation & factory canonicalization.
        let mut validated = Vec::with_capacity(events.len());
        for mut ev in events {
            match validate_zero_pii_event(&ev) {
                Ok(()) => {
                    let resolved = self.provider_factory.resolve_model(&ev.provider, &ev.model);
                    ev.provider = resolved.provider_id;
                    ev.model = resolved.model_id;
                    validated.push(ev);
                }
                Err(err) => {
                    let msg = err.to_string();
                    if matches!(err, StudioError::Forbidden(_)) {
                        report.rejected_privacy += 1;
                    } else {
                        report.rejected_invalid += 1;
                    }
                    if report.errors.len() < 16 {
                        report.errors.push(msg);
                    }
                }
            }
        }
        if validated.is_empty() {
            return report;
        }

        // Phase 2: Single lock acquisition for batch deduplication & richness enrichment detection.
        let mut fresh = Vec::with_capacity(validated.len());
        let mut enrichments: Vec<(TelemetryEvent, u8)> = Vec::new();
        {
            let mut dedup = self.dedup.write();
            for ev in validated {
                let bits = event_richness_bits(&ev);
                match dedup.insert_or_enrich(&ev.event_id, bits) {
                    DedupDecision::New => fresh.push(ev),
                    DedupDecision::Enrich(missing_bits) => {
                        report.enriched += 1;
                        enrichments.push((ev, missing_bits));
                    }
                    DedupDecision::Duplicate => {
                        report.deduplicated += 1;
                    }
                }
            }
        }
        if !enrichments.is_empty() {
            {
                let mut rollups = self.rollups.write();
                for (ev, missing_bits) in &enrichments {
                    rollups.enrich(ev, *missing_bits);
                }
            }
            for (ev, _) in &enrichments {
                let _ = self.stream_tx.send(ev.clone());
            }
            // Upgrade matching unsealed hot-buffer events in place; if the original bare event
            // was already sealed into cold R2, persist the enriched frame as a durable overlay
            // record so container restart hydration preserves tool_summaries & ttft_ms without
            // double-counting turns or tokens.
            let mut hot = self.hot_partitions.write();
            for (ev, missing_bits) in enrichments {
                let bucket = time_bucket_for_ms(ev.timestamp_ms);
                let shard_id = shard_index_for_id(&ev.partition_key(), self.config.shard_count);
                let list = hot.entry((bucket, shard_id)).or_default();
                if let Some(existing) = list.iter_mut().find(|e| e.event_id == ev.event_id) {
                    if missing_bits & RICH_TOOLS != 0 {
                        existing.dag.tool_summaries = ev.dag.tool_summaries;
                    }
                    if missing_bits & RICH_TTFT != 0 {
                        existing.execution.ttft_ms = ev.execution.ttft_ms;
                    }
                    if missing_bits & RICH_ROUNDTRIP != 0 {
                        existing.ergonomics.direct_fast_path_hits =
                            ev.ergonomics.direct_fast_path_hits;
                        existing.ergonomics.fresh_cache_hits = ev.ergonomics.fresh_cache_hits;
                        existing.ergonomics.not_modified_304_hits =
                            ev.ergonomics.not_modified_304_hits;
                        existing.ergonomics.negative_cache_hits = ev.ergonomics.negative_cache_hits;
                        existing.ergonomics.single_flight_coalesced =
                            ev.ergonomics.single_flight_coalesced;
                        existing.ergonomics.origin_loads = ev.ergonomics.origin_loads;
                    }
                    if missing_bits & RICH_SUBPROC != 0 {
                        existing.ergonomics.subprocesses_avoided =
                            ev.ergonomics.subprocesses_avoided;
                    }
                    if missing_bits & RICH_REASONING != 0 {
                        existing.tokens.reasoning_tokens = ev.tokens.reasoning_tokens;
                    }
                } else {
                    list.push(ev);
                }
            }
        }
        if fresh.is_empty() {
            return report;
        }

        // Phase 3: Single lock acquisition for O(1) 6-pillar rollups + HDR histograms.
        {
            let mut rollups = self.rollups.write();
            for ev in &fresh {
                rollups.record(ev);
            }
        }

        // Phase 4: Broadcast to live SSE subscribers (lock-free channel send).
        for ev in &fresh {
            let _ = self.stream_tx.send(ev.clone());
        }

        // Phase 5: Single lock acquisition for hot-partition buffering & threshold draining.
        let mut partitions_to_seal: Vec<(String, usize, Vec<TelemetryEvent>)> = Vec::new();
        {
            let mut hot = self.hot_partitions.write();
            for ev in fresh {
                let bucket = time_bucket_for_ms(ev.timestamp_ms);
                let shard_id = shard_index_for_id(&ev.partition_key(), self.config.shard_count);
                let entry = hot.entry((bucket.clone(), shard_id)).or_default();
                entry.push(ev);
                if entry.len() >= self.config.max_records_per_shard {
                    let drained = std::mem::take(entry);
                    hot.remove(&(bucket.clone(), shard_id));
                    partitions_to_seal.push((bucket, shard_id, drained));
                }
                report.accepted += 1;
            }
            loop {
                let total_hot: usize = hot.values().map(Vec::len).sum();
                if total_hot < self.config.max_hot_events {
                    break;
                }
                let Some(largest_key) = hot
                    .iter()
                    .max_by_key(|(_, v)| v.len())
                    .map(|(k, _)| k.clone())
                else {
                    break;
                };
                if let Some(drained) = hot.remove(&largest_key) {
                    if !drained.is_empty() {
                        partitions_to_seal.push((largest_key.0, largest_key.1, drained));
                    }
                }
            }
        }

        for (bucket, shard_id, records) in partitions_to_seal {
            if self
                .seal_partition(&bucket, shard_id, records, CompressionProfile::Fast)
                .is_ok()
            {
                report.sealed_shards += 1;
            }
        }

        if report.sealed_shards > 0 {
            let _ = self.persist_manifest();
        }
        report
    }

    /// Ingests a binary `GLXB` v1, v2, or v3 compressed telemetry batch directly over HTTP/RPC.
    pub fn ingest_glxb_bytes(&self, bytes: &[u8]) -> Result<IngestBatchReport, StudioError> {
        let events: Vec<TelemetryEvent> = decode_jsonb_shard(bytes)?;
        Ok(self.ingest_batch(events))
    }

    fn seal_partition(
        &self,
        bucket: &str,
        shard_id: usize,
        mut records: Vec<TelemetryEvent>,
        profile: CompressionProfile,
    ) -> Result<TelemetryShardDescriptor, StudioError> {
        records.sort_by_key(|e| e.timestamp_ms);
        let min_ts = records.first().map(|e| e.timestamp_ms).unwrap_or(0);
        let max_ts = records.last().map(|e| e.timestamp_ms).unwrap_or(0);

        let (encoded, header, raw_json_bytes) =
            encode_telemetry_shard_v3(&records, min_ts, max_ts, profile)?;
        let seq = self.next_seq.fetch_add(1, Ordering::Relaxed);
        let r2_key = shard_key_for_partition(bucket, shard_id, seq);
        let hash = sha256_hex(&encoded);
        let byte_size = encoded.len();

        self.r2.put_bytes(&r2_key, &encoded)?;
        let desc = TelemetryShardDescriptor {
            bucket: bucket.to_string(),
            shard_id,
            seq,
            r2_key,
            format_version: header.version,
            encoding: header.encoding,
            key_interned: (header.flags & FLAG_KEY_INTERNED) != 0,
            record_count: records.len(),
            byte_size,
            raw_byte_size: raw_json_bytes,
            min_timestamp_ms: min_ts,
            max_timestamp_ms: max_ts,
            crc32: header.crc32,
            sha256: hash,
            created_at: Utc::now(),
        };
        self.ledger.save_telemetry_shard(desc.clone())?;
        Ok(desc)
    }

    /// Seals all hot partition buffers into compressed `GLXB` v3 shards and writes `manifest.json`.
    pub fn flush_all(&self) -> Result<Vec<TelemetryShardDescriptor>, StudioError> {
        let drained: Vec<((String, usize), Vec<TelemetryEvent>)> = {
            let mut hot = self.hot_partitions.write();
            std::mem::take(&mut *hot).into_iter().collect()
        };
        let mut sealed = Vec::with_capacity(drained.len());
        for ((bucket, shard_id), records) in drained {
            if records.is_empty() {
                continue;
            }
            sealed.push(self.seal_partition(
                &bucket,
                shard_id,
                records,
                CompressionProfile::Fast,
            )?);
        }
        if !sealed.is_empty() {
            self.persist_manifest()?;
        }
        Ok(sealed)
    }

    /// Compacts fragmented sealed shards within the same `(bucket, shard_id)` partition into
    /// denser `CompressionProfile::Balanced` `GLXB` v3 shards, verifying SHA-256 + CRC32 before swap.
    pub fn compact_shards(&self) -> Result<CompactionSummary, StudioError> {
        let all_shards = self.ledger.list_telemetry_shards();
        let mut groups: BTreeMap<(String, usize), Vec<TelemetryShardDescriptor>> = BTreeMap::new();
        for desc in all_shards {
            groups
                .entry((desc.bucket.clone(), desc.shard_id))
                .or_default()
                .push(desc);
        }

        let mut summary = CompactionSummary::default();
        for ((bucket, shard_id), group) in groups {
            if group.len() < 2 {
                continue;
            }
            let mut merged_by_id: BTreeMap<String, TelemetryEvent> = BTreeMap::new();
            let mut bytes_before = 0usize;

            for desc in &group {
                let Some(bytes) = self.r2.get_bytes(&desc.r2_key)? else {
                    continue;
                };
                if sha256_hex(&bytes) != desc.sha256 {
                    return Err(StudioError::StorageError(format!(
                        "shard '{}' SHA-256 mismatch during compaction",
                        desc.r2_key
                    )));
                }
                let decoded: Vec<TelemetryEvent> = decode_jsonb_shard(&bytes)?;
                bytes_before = bytes_before.saturating_add(desc.byte_size);
                for ev in decoded {
                    match merged_by_id.get_mut(&ev.event_id) {
                        Some(existing) => merge_telemetry_event_overlay(existing, ev),
                        None => {
                            merged_by_id.insert(ev.event_id.clone(), ev);
                        }
                    }
                }
            }
            let merged_events: Vec<TelemetryEvent> = merged_by_id.into_values().collect();
            if merged_events.is_empty() {
                continue;
            }

            let new_desc = self.seal_partition(
                &bucket,
                shard_id,
                merged_events,
                CompressionProfile::Balanced,
            )?;

            for old in &group {
                let _ = self.ledger.delete_telemetry_shard(&old.r2_key);
                let _ = self.r2.delete_key(&old.r2_key);
                summary.shards_removed += 1;
            }
            summary.buckets_compacted += 1;
            summary.shards_merged += group.len();
            summary.bytes_before = summary.bytes_before.saturating_add(bytes_before);
            summary.bytes_after = summary.bytes_after.saturating_add(new_desc.byte_size);
        }

        if summary.buckets_compacted > 0 {
            self.persist_manifest()?;
        }
        Ok(summary)
    }

    pub fn build_manifest(&self) -> TelemetryShardManifest {
        let shards = self.ledger.list_telemetry_shards();
        let total_records = shards.iter().map(|s| s.record_count).sum();
        let total_bytes: usize = shards.iter().map(|s| s.byte_size).sum();
        let total_raw_bytes: usize = shards.iter().map(|s| s.raw_byte_size).sum();
        let compression_ratio = if total_bytes > 0 {
            total_raw_bytes as f64 / total_bytes as f64
        } else {
            1.0
        };
        TelemetryShardManifest {
            schema_version: TELEMETRY_MANIFEST_SCHEMA_VERSION,
            shard_count_modulus: self.config.shard_count,
            total_records,
            total_bytes,
            total_raw_bytes,
            compression_ratio,
            created_at: Utc::now(),
            shards,
        }
    }

    pub fn persist_manifest(&self) -> Result<TelemetryShardManifest, StudioError> {
        let manifest = self.build_manifest();
        let bytes = serde_json::to_vec_pretty(&manifest).map_err(|e| {
            StudioError::Internal(format!("serialize telemetry manifest failed: {e}"))
        })?;
        self.r2.put_bytes(TELEMETRY_MANIFEST_R2_KEY, &bytes)?;
        Ok(manifest)
    }

    /// Verified disaster recovery restore from `telemetry/shards/manifest.json` in `R2ObjectStore`.
    pub fn restore_from_r2_manifest(&self) -> Result<usize, StudioError> {
        let manifest_bytes = self
            .r2
            .get_bytes(TELEMETRY_MANIFEST_R2_KEY)?
            .ok_or_else(|| {
                StudioError::NotFound("telemetry manifest not found in R2".to_string())
            })?;
        let manifest: TelemetryShardManifest = serde_json::from_slice(&manifest_bytes)
            .map_err(|e| StudioError::BadRequest(format!("invalid telemetry manifest: {e}")))?;

        let mut restored = 0usize;
        for desc in manifest.shards {
            let shard_bytes = self.r2.get_bytes(&desc.r2_key)?.ok_or_else(|| {
                StudioError::NotFound(format!("missing telemetry R2 shard '{}'", desc.r2_key))
            })?;
            let actual_hash = sha256_hex(&shard_bytes);
            if actual_hash != desc.sha256 {
                return Err(StudioError::StorageError(format!(
                    "telemetry R2 shard '{}' checksum mismatch: expected {}, got {actual_hash}",
                    desc.r2_key, desc.sha256
                )));
            }
            let events: Vec<TelemetryEvent> = decode_jsonb_shard(&shard_bytes)?;
            self.ledger.save_telemetry_shard(desc)?;
            let mut dedup = self.dedup.write();
            let mut rollups = self.rollups.write();
            for ev in events {
                match dedup.insert_or_enrich(&ev.event_id, event_richness_bits(&ev)) {
                    DedupDecision::New => {
                        rollups.record(&ev);
                        restored += 1;
                    }
                    DedupDecision::Enrich(missing) => {
                        rollups.enrich(&ev, missing);
                    }
                    DedupDecision::Duplicate => {}
                }
            }
        }
        Ok(restored)
    }

    /// Time-windowed + dimensional query across hot buffers and header-pruned `GLXB` v3 cold shards,
    /// losslessly merging any bare + enrichment overlay records for the same canonical `event_id`.
    pub fn query(&self, q: &TelemetryQuery) -> Result<TelemetryQueryResult, StudioError> {
        let limit = q.limit.unwrap_or(100).clamp(1, 2000);
        let mut matched_by_id: HashMap<String, TelemetryEvent> = HashMap::new();
        let mut hot_buffer_matched = 0usize;

        // 1. Scan hot partitions
        for events in self.hot_partitions.read().values() {
            for ev in events {
                if matches_query(ev, q) {
                    match matched_by_id.get_mut(&ev.event_id) {
                        Some(existing) => merge_telemetry_event_overlay(existing, ev.clone()),
                        None => {
                            matched_by_id.insert(ev.event_id.clone(), ev.clone());
                            hot_buffer_matched += 1;
                        }
                    }
                }
            }
        }

        // 2. Scan sealed shards with O(1) partition-key + 40-byte header time-window pruning
        let target_shard_id = match (&q.provider, &q.model) {
            (Some(p), Some(m)) => {
                let pkey = format!(
                    "{}:{}",
                    p.trim().to_ascii_lowercase(),
                    m.trim().to_ascii_lowercase()
                );
                Some(shard_index_for_id(&pkey, self.config.shard_count))
            }
            _ => None,
        };

        let shards = self.ledger.list_telemetry_shards();
        let shards_total = shards.len();
        let mut shards_pruned_by_header = 0usize;
        let mut shards_pruned_by_partition = 0usize;
        let mut shards_scanned = 0usize;
        let mut decompressed_bytes = 0usize;

        for desc in &shards {
            if let Some(target_sid) = target_shard_id {
                if desc.shard_id != target_sid {
                    shards_pruned_by_partition += 1;
                    continue;
                }
            }
            if let Some(from) = q.from_ms {
                if desc.max_timestamp_ms < from {
                    shards_pruned_by_header += 1;
                    continue;
                }
            }
            if let Some(to) = q.to_ms {
                if desc.min_timestamp_ms > to {
                    shards_pruned_by_header += 1;
                    continue;
                }
            }
            let Some(bytes) = self.r2.get_bytes(&desc.r2_key)? else {
                continue;
            };
            let header = inspect_glxb_header(&bytes)?;
            if !header.overlaps_window(q.from_ms, q.to_ms) {
                shards_pruned_by_header += 1;
                continue;
            }
            shards_scanned += 1;
            decompressed_bytes = decompressed_bytes.saturating_add(header.raw_len as usize);
            let decoded: Vec<TelemetryEvent> = decode_jsonb_shard(&bytes)?;
            for ev in decoded {
                if matches_query(&ev, q) {
                    match matched_by_id.get_mut(&ev.event_id) {
                        Some(existing) => merge_telemetry_event_overlay(existing, ev),
                        None => {
                            matched_by_id.insert(ev.event_id.clone(), ev);
                        }
                    }
                }
            }
        }

        let mut matched: Vec<TelemetryEvent> = matched_by_id.into_values().collect();
        matched.sort_by(|a, b| b.timestamp_ms.cmp(&a.timestamp_ms));
        let total_matched = matched.len();
        matched.truncate(limit);

        Ok(TelemetryQueryResult {
            events: matched,
            total_matched,
            shards_total,
            shards_pruned_by_header,
            shards_pruned_by_partition,
            shards_scanned,
            decompressed_bytes,
            hot_buffer_matched,
        })
    }

    /// Losslessly collects ALL merged events with `timestamp_ms >= from_ms` across hot buffers and
    /// every SHA-256-verified sealed `GLXB` v3 shard — skipping cold shards whose entire window
    /// precedes `from_ms` and avoiding the 2,000-event HTTP `query()` cap.
    pub fn merged_events_since(
        &self,
        from_ms: Option<u64>,
    ) -> Result<Vec<TelemetryEvent>, StudioError> {
        let mut by_id: HashMap<String, TelemetryEvent> = HashMap::new();
        for events in self.hot_partitions.read().values() {
            for ev in events {
                if let Some(min_ts) = from_ms {
                    if ev.timestamp_ms < min_ts {
                        continue;
                    }
                }
                match by_id.get_mut(&ev.event_id) {
                    Some(existing) => merge_telemetry_event_overlay(existing, ev.clone()),
                    None => {
                        by_id.insert(ev.event_id.clone(), ev.clone());
                    }
                }
            }
        }
        for desc in self.ledger.list_telemetry_shards() {
            if let Some(min_ts) = from_ms {
                if desc.max_timestamp_ms < min_ts {
                    continue;
                }
            }
            let Some(bytes) = self.r2.get_bytes(&desc.r2_key)? else {
                continue;
            };
            if sha256_hex(&bytes) != desc.sha256 {
                continue;
            }
            if let Ok(decoded) = decode_jsonb_shard::<TelemetryEvent>(&bytes) {
                for ev in decoded {
                    if let Some(min_ts) = from_ms {
                        if ev.timestamp_ms < min_ts {
                            continue;
                        }
                    }
                    match by_id.get_mut(&ev.event_id) {
                        Some(existing) => merge_telemetry_event_overlay(existing, ev),
                        None => {
                            by_id.insert(ev.event_id.clone(), ev);
                        }
                    }
                }
            }
        }
        let mut out: Vec<TelemetryEvent> = by_id.into_values().collect();
        out.sort_by_key(|e| e.timestamp_ms);
        Ok(out)
    }

    /// Losslessly collects ALL merged events across hot buffers and every sealed `GLXB` v3 shard
    /// without the 2,000-event HTTP `query()` cap (used by sharded `.jsonb` bundle exports & DR).
    pub fn export_all_merged_events(&self) -> Result<Vec<TelemetryEvent>, StudioError> {
        self.merged_events_since(None)
    }

    pub fn summary(&self) -> TelemetrySummary {
        let r = self.rollups.read();
        let hot_buffered_events: usize = self.hot_partitions.read().values().map(Vec::len).sum();
        let shards = self.ledger.list_telemetry_shards();
        let sealed_total_records: usize = shards.iter().map(|s| s.record_count).sum();
        let sealed_compressed_bytes: usize = shards.iter().map(|s| s.byte_size).sum();
        let sealed_raw_bytes: usize = shards.iter().map(|s| s.raw_byte_size).sum();
        let compression_ratio = if sealed_compressed_bytes > 0 {
            sealed_raw_bytes as f64 / sealed_compressed_bytes as f64
        } else {
            1.0
        };
        let cache = self.r2.cache_stats();

        let mut top_tools: Vec<ToolRollupEntry> = r
            .per_tool
            .iter()
            .map(|(name, t)| ToolRollupEntry {
                name: name.clone(),
                calls: t.calls,
                successes: t.successes,
                denied: t.denied,
                truncated: t.truncated,
                success_rate: ratio(t.successes, t.calls),
                mean_duration_ms: if t.calls > 0 {
                    t.total_duration_ms as f64 / t.calls as f64
                } else {
                    0.0
                },
                max_duration_ms: t.max_duration_ms,
            })
            .collect();
        top_tools.sort_by(|a, b| b.calls.cmp(&a.calls).then(a.name.cmp(&b.name)));
        top_tools.truncate(20);

        let rt_total = r.roundtrip_hits.saturating_add(r.roundtrip_origin_loads);

        TelemetrySummary {
            schema: TELEMETRY_SCHEMA_V2.to_string(),
            total_turns: r.total_turns,
            completed_turns: r.completed_turns,
            cancelled_turns: r.cancelled_turns,
            failed_turns: r.failed_turns,
            rolled_back_turns: r.rolled_back_turns,
            turn_latency: r.turn_latency.snapshot(),
            ttft_latency: r.ttft_latency.snapshot(),
            llm_wait_latency: r.llm_wait_latency.snapshot(),
            tool_exec_latency: r.tool_exec_latency.snapshot(),
            cas_latency: r.cas_latency.snapshot(),
            total_prompt_tokens: r.total_prompt_tokens,
            total_cached_prompt_tokens: r.total_cached_prompt_tokens,
            total_completion_tokens: r.total_completion_tokens,
            kv_cache_hit_rate: ratio(r.total_cached_prompt_tokens, r.total_prompt_tokens),
            kv_prefix_stability_rate: ratio(r.prefix_stable_turns, r.prefix_checked_turns),
            total_tools_run: r.total_tools_run,
            total_coalesced_reads: r.total_coalesced_reads,
            total_subprocesses_avoided: r.total_subprocesses_avoided,
            roundtrip_cache_hit_rate: ratio(r.roundtrip_hits, rt_total),
            total_stale_file_saves: r.total_stale_file_saves,
            total_verified_files_changed: r.total_verified_files_changed,
            total_verified_lines_changed: r.total_verified_lines_changed,
            sandboxed_command_rate: ratio(r.total_commands_sandboxed, r.total_commands_run),
            ci_gate_pass_rate: (r.ci_gate_ran > 0).then(|| ratio(r.ci_gate_passed, r.ci_gate_ran)),
            top_tools,
            storage: StorageCodecTelemetry {
                hot_buffered_events,
                sealed_shard_count: shards.len(),
                sealed_total_records,
                sealed_compressed_bytes,
                sealed_raw_bytes,
                compression_ratio,
                r2_cache_entries: cache.entries,
                r2_cache_bytes: cache.bytes,
                r2_cache_hits: cache.hits,
                r2_cache_misses: cache.misses,
                r2_cache_evictions: cache.evictions,
                d1_persistence: Some(self.ledger.persistence_stats()),
            },
        }
    }

    pub fn d1_persistence_stats(&self) -> crate::domain::D1PersistenceStats {
        self.ledger.persistence_stats()
    }

    pub fn glxb_shard_catalog(&self) -> Vec<crate::domain::D1GlxbShardCatalogRecord> {
        self.ledger.list_glxb_shard_catalog()
    }

    pub async fn replay_unresolved_d1_mirrors(&self) -> Result<usize, StudioError> {
        self.ledger.replay_unresolved_d1_mirrors().await
    }

    pub async fn hydrate_from_remote_d1(&self) -> Result<usize, StudioError> {
        let count = self.ledger.hydrate_from_remote_d1().await?;
        if count > 0 {
            self.hydrate_from_sealed_shards();
        }
        Ok(count)
    }
}

pub(crate) fn ratio(num: u64, denom: u64) -> f64 {
    if denom == 0 {
        0.0
    } else {
        (num as f64 / denom as f64).clamp(0.0, 1.0)
    }
}

fn matches_query(ev: &TelemetryEvent, q: &TelemetryQuery) -> bool {
    if let Some(from) = q.from_ms {
        if ev.timestamp_ms < from {
            return false;
        }
    }
    if let Some(to) = q.to_ms {
        if ev.timestamp_ms > to {
            return false;
        }
    }
    if let Some(ref p) = q.provider {
        if !ev.provider.eq_ignore_ascii_case(p.trim()) {
            return false;
        }
    }
    if let Some(ref m) = q.model {
        if !ev.model.eq_ignore_ascii_case(m.trim()) {
            return false;
        }
    }
    if let Some(o) = q.outcome {
        if ev.execution.outcome != o {
            return false;
        }
    }
    true
}
