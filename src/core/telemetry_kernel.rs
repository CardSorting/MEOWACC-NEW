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

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use chrono::Utc;
use tokio::sync::broadcast;

use crate::domain::{
    decode_jsonb_shard, encode_telemetry_shard_v3, inspect_glxb_header, shard_index_for_id,
    shard_key_for_partition, time_bucket_for_ms, validate_zero_pii_event, BillingKind,
    CompactionSummary, IObjectStore, IReleaseLedger, IngestBatchReport, PrefixStabilityKind,
    StorageCodecTelemetry, StudioError, TelemetryEvent, TelemetryQuery, TelemetryQueryResult,
    TelemetryShardDescriptor, TelemetryShardManifest, TelemetrySummary, ToolRollupEntry,
    TurnOutcome, FLAG_KEY_INTERNED, TELEMETRY_SCHEMA_V2,
};
use crate::plumbing::{sha256_hex, CompressionProfile, HdrHistogram, SharedState};

pub const TELEMETRY_MANIFEST_R2_KEY: &str = "telemetry/shards/manifest.json";
const TELEMETRY_MANIFEST_SCHEMA_VERSION: u32 = 3;

#[derive(Debug, Clone, Copy)]
pub struct TelemetryKernelConfig {
    pub shard_count: usize,
    pub max_records_per_shard: usize,
    pub max_hot_events: usize,
    pub dedup_capacity: usize,
}

impl Default for TelemetryKernelConfig {
    fn default() -> Self {
        Self {
            shard_count: 16,
            max_records_per_shard: 256,
            max_hot_events: 4_096,
            dedup_capacity: 65_536,
        }
    }
}

#[derive(Debug)]
struct DeduplicationRing {
    capacity: usize,
    seen: HashSet<String>,
    order: VecDeque<String>,
}

impl DeduplicationRing {
    fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(64),
            seen: HashSet::new(),
            order: VecDeque::new(),
        }
    }

    fn insert_if_new(&mut self, id: &str) -> bool {
        if self.seen.contains(id) {
            return false;
        }
        if self.order.len() >= self.capacity {
            if let Some(oldest) = self.order.pop_front() {
                self.seen.remove(&oldest);
            }
        }
        let owned = id.to_string();
        self.seen.insert(owned.clone());
        self.order.push_back(owned);
        true
    }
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
    pub(crate) prefix_checked_turns: u64,
    pub(crate) prefix_stable_turns: u64,
    pub(crate) total_tools_run: u64,
    pub(crate) total_coalesced_reads: u64,
    pub(crate) total_subprocesses_avoided: u64,
    pub(crate) roundtrip_hits: u64,
    pub(crate) roundtrip_origin_loads: u64,
    pub(crate) total_stale_file_saves: u64,
    pub(crate) total_verified_files_changed: u64,
    pub(crate) total_verified_lines_changed: u64,
    pub(crate) total_commands_run: u64,
    pub(crate) total_commands_sandboxed: u64,
    pub(crate) ci_gate_ran: u64,
    pub(crate) ci_gate_passed: u64,
    pub(crate) per_model: HashMap<(String, String), ModelAccum>,
    pub(crate) per_tool: HashMap<String, ToolAccum>,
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

        self.prefix_checked_turns += 1;
        if matches!(
            ev.tokens.prefix_status,
            PrefixStabilityKind::PinnedInitial | PrefixStabilityKind::Stable
        ) {
            self.prefix_stable_turns += 1;
        }

        self.total_tools_run = self.total_tools_run.saturating_add(ev.dag.tools_run as u64);
        self.total_coalesced_reads = self
            .total_coalesced_reads
            .saturating_add(ev.dag.coalesced_reads as u64);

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
        if ev.execution.outcome == TurnOutcome::Completed {
            m.completed_turns += 1;
            let ci_ok = !ev.safety.ci_gate_ran || ev.safety.ci_gate_passed;
            if ci_ok && !ev.safety.cas_undo_invoked {
                m.verified_shipped_turns += 1;
            }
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
}

#[derive(Clone)]
pub struct TelemetryKernel {
    ledger: Arc<dyn IReleaseLedger>,
    r2: Arc<dyn IObjectStore>,
    config: TelemetryKernelConfig,
    hot_partitions: SharedState<BTreeMap<(String, usize), Vec<TelemetryEvent>>>,
    dedup: SharedState<DeduplicationRing>,
    pub(crate) rollups: SharedState<LiveTelemetryRollups>,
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

        let (stream_tx, _) = broadcast::channel(1024);
        let kernel = Self {
            ledger,
            r2,
            config,
            hot_partitions: SharedState::new(BTreeMap::new()),
            dedup: SharedState::new(DeduplicationRing::new(config.dedup_capacity)),
            rollups: SharedState::new(LiveTelemetryRollups::default()),
            next_seq: Arc::new(AtomicU64::new(1)),
            stream_tx,
        };
        kernel.hydrate_from_sealed_shards();
        kernel
    }

    fn hydrate_from_sealed_shards(&self) {
        let shards = self.ledger.list_telemetry_shards();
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
                        if dedup.insert_if_new(&ev.event_id) {
                            rollups.record(&ev);
                        }
                    }
                }
            }
        }
        self.next_seq.store(max_seq + 1, Ordering::Relaxed);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<TelemetryEvent> {
        self.stream_tx.subscribe()
    }

    pub fn ingest_batch(&self, events: Vec<TelemetryEvent>) -> IngestBatchReport {
        let mut report = IngestBatchReport::default();

        // Phase 1: Pure CPU zero-lock privacy & schema validation across the entire batch.
        let mut validated = Vec::with_capacity(events.len());
        for ev in events {
            match validate_zero_pii_event(&ev) {
                Ok(()) => validated.push(ev),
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

        // Phase 2: Single lock acquisition for batch deduplication.
        let mut fresh = Vec::with_capacity(validated.len());
        {
            let mut dedup = self.dedup.write();
            for ev in validated {
                if dedup.insert_if_new(&ev.event_id) {
                    fresh.push(ev);
                } else {
                    report.deduplicated += 1;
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
            let mut merged_events: Vec<TelemetryEvent> = Vec::new();
            let mut seen_ids: HashSet<String> = HashSet::new();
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
                    if seen_ids.insert(ev.event_id.clone()) {
                        merged_events.push(ev);
                    }
                }
            }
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
                if dedup.insert_if_new(&ev.event_id) {
                    rollups.record(&ev);
                    restored += 1;
                }
            }
        }
        Ok(restored)
    }

    /// Time-windowed + dimensional query across hot buffers and header-pruned `GLXB` v3 cold shards.
    pub fn query(&self, q: &TelemetryQuery) -> Result<TelemetryQueryResult, StudioError> {
        let limit = q.limit.unwrap_or(100).clamp(1, 2000);
        let mut matched: Vec<TelemetryEvent> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        let mut hot_buffer_matched = 0usize;

        // 1. Scan hot partitions
        for events in self.hot_partitions.read().values() {
            for ev in events {
                if matches_query(ev, q) && seen.insert(ev.event_id.clone()) {
                    matched.push(ev.clone());
                    hot_buffer_matched += 1;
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
                if matches_query(&ev, q) && seen.insert(ev.event_id.clone()) {
                    matched.push(ev);
                }
            }
        }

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
            },
        }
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
