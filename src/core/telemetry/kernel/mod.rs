// [LAYER: CORE]
//! Zenith Streaming Telemetry Kernel (`src/core/telemetry/kernel/`).
//!
//! Broken down into focused Joyzoning submodules:
//! - `dedup_and_overlay`: bounded deduplication ring & late-arrival richness merge
//! - `rollups`: O(1) live 6-pillar accumulators & HDR histograms
//! - `ingest_and_shards`: 16-stripe pooled batching, GLXB v3 sealing, compaction & R2 DR
//! - `query`: header-pruned & partition-pruned GLXB query & lossless event merging

mod dedup_and_overlay;
mod ingest_and_shards;
mod query;
mod rollups;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use chrono::Utc;
use tokio::sync::broadcast;

pub(crate) use self::dedup_and_overlay::{event_richness_bits, DedupDecision, DeduplicationRing};
pub(crate) use self::rollups::{LiveTelemetryRollups, ModelAccum};
use crate::domain::{
    decode_jsonb_shard, explain_error_code, CuratedPublicationRecord, CuratedScheduleMetadata,
    DataProvenance, FleetCrashStageRollup, FleetErrorCodeRollup, FleetSessionDiagnosticsSummary,
    FreshnessStatus, Heav3nsSyncDiagnostics, IObjectStore, IReleaseLedger, RankingProviderFactory,
    StorageCodecTelemetry, StudioError, TelemetryEvent, TelemetryPoolStats, TelemetrySummary,
    ToolRollupEntry, DEFAULT_RANKINGS_CADENCE_SECS, DEFAULT_RANKINGS_CRON,
    RANKINGS_SCHEDULE_SCHEMA_V1, TELEMETRY_SCHEMA_V2,
};
use crate::plumbing::{sha256_hex, BufferPool, SharedState, StripedMapPool};

pub const TELEMETRY_MANIFEST_R2_KEY: &str = "telemetry/shards/manifest.json";
pub const CURATED_PUBLICATION_R2_KEY: &str = "telemetry/curated/latest.json";
pub(super) const TELEMETRY_MANIFEST_SCHEMA_VERSION: u32 = 3;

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

#[derive(Debug, Clone)]
pub(crate) struct CachedMarketSnapshot {
    pub(crate) revision: u64,
    pub(crate) observed_turns: u64,
    pub(crate) last_ingest_at_ms: Option<u64>,
    pub(crate) mutation_seq: u64,
    pub(crate) computed_at_ms: u64,
    pub(crate) snapshot: crate::domain::MarketSnapshotResponse,
}

const HOT_PARTITION_STRIPES: usize = 16;

#[derive(Clone)]
pub struct TelemetryKernel {
    pub(crate) ledger: Arc<dyn IReleaseLedger>,
    pub(super) r2: Arc<dyn IObjectStore>,
    pub(super) config: TelemetryKernelConfig,
    pub(super) provider_factory: Arc<RankingProviderFactory>,
    pub(super) hot_partitions:
        StripedMapPool<HOT_PARTITION_STRIPES, (String, usize), Vec<TelemetryEvent>>,
    pub(super) event_buffer_pool: Arc<BufferPool<TelemetryEvent>>,
    pub(super) dedup: SharedState<DeduplicationRing>,
    pub(crate) rollups: SharedState<LiveTelemetryRollups>,
    last_sync_diagnostics: SharedState<Option<Heav3nsSyncDiagnostics>>,
    pub(crate) market_cache:
        SharedState<HashMap<crate::domain::RankingWindow, CachedMarketSnapshot>>,
    pub(super) next_seq: Arc<AtomicU64>,
    pub(super) batches_ingested: Arc<AtomicU64>,
    pub(super) events_coalesced_in_batches: Arc<AtomicU64>,
    pub(super) auto_seals_triggered: Arc<AtomicU64>,
    pub(crate) mutation_seq: Arc<AtomicU64>,
    pub(crate) bundled_seed_only: Arc<AtomicBool>,
    pub(super) stream_tx: broadcast::Sender<TelemetryEvent>,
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

        let (stream_tx, _) = broadcast::channel(2048);
        let kernel = Self {
            ledger,
            r2,
            config,
            provider_factory: Arc::new(RankingProviderFactory::new()),
            hot_partitions: StripedMapPool::new(),
            event_buffer_pool: Arc::new(BufferPool::new(
                64,
                config.max_records_per_shard.min(256),
                config.max_records_per_shard.saturating_mul(2).max(512),
            )),
            dedup: SharedState::new(DeduplicationRing::new(config.dedup_capacity)),
            rollups: SharedState::new(LiveTelemetryRollups::default()),
            last_sync_diagnostics: SharedState::new(None),
            market_cache: SharedState::new(HashMap::new()),
            next_seq: Arc::new(AtomicU64::new(1)),
            batches_ingested: Arc::new(AtomicU64::new(0)),
            events_coalesced_in_batches: Arc::new(AtomicU64::new(0)),
            auto_seals_triggered: Arc::new(AtomicU64::new(0)),
            mutation_seq: Arc::new(AtomicU64::new(0)),
            bundled_seed_only: Arc::new(AtomicBool::new(false)),
            stream_tx,
        };
        kernel.hydrate_from_sealed_shards();
        kernel
    }

    fn count_hot_events_and_partitions(&self) -> (usize, usize) {
        let mut events = 0usize;
        let mut partitions = 0usize;
        for stripe in self.hot_partitions.iter_stripes() {
            let guard = stripe.read();
            partitions += guard.len();
            events += guard.values().map(Vec::len).sum::<usize>();
        }
        (events, partitions)
    }

    /// Returns live striped-partition pooling, buffer reuse, and batch coalescing telemetry.
    pub fn pool_stats(&self) -> TelemetryPoolStats {
        let (hot_buffered_events, active_partitions) = self.count_hot_events_and_partitions();
        let snap = self.event_buffer_pool.snapshot();
        let total_acquires = snap.hits.saturating_add(snap.misses);
        let hit_rate_pct = if total_acquires > 0 {
            ((snap.hits as f64 / total_acquires as f64) * 1000.0).round() / 10.0
        } else {
            0.0
        };
        let batches = self.batches_ingested.load(Ordering::Relaxed);
        let coalesced = self.events_coalesced_in_batches.load(Ordering::Relaxed);
        let avg_batch = if batches > 0 {
            ((coalesced as f64 / batches as f64) * 10.0).round() / 10.0
        } else {
            0.0
        };
        TelemetryPoolStats {
            stripe_count: self.hot_partitions.stripe_count(),
            hot_buffered_events,
            active_partitions,
            event_pool_hits: snap.hits,
            event_pool_misses: snap.misses,
            event_pool_returns: snap.returns,
            event_pool_pooled: snap.pooled_count,
            event_pool_hit_rate_pct: hit_rate_pct,
            batches_ingested: batches,
            events_coalesced_in_batches: coalesced,
            avg_batch_size: avg_batch,
            auto_seals_triggered: self.auto_seals_triggered.load(Ordering::Relaxed),
            live_stream_subscribers: self.stream_tx.receiver_count(),
        }
    }

    /// Monotonic counter incremented on every accepted batch, late-arrival enrichment, restore, or publication.
    pub fn mutation_seq(&self) -> u64 {
        self.mutation_seq.load(Ordering::Acquire)
    }

    pub fn mark_bundled_seed_only(&self, seed_only: bool) {
        self.bundled_seed_only.store(seed_only, Ordering::Release);
    }

    pub fn has_unsynced_bundled_seed(&self) -> bool {
        self.bundled_seed_only.load(Ordering::Acquire)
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
        let mut_seq = self.mutation_seq();
        let digest_input = format!(
            "rev={revision}|turns={observed_turns}|models={observed_models}|shards={sealed_shards}|mut={mut_seq}|ts={now_ms}"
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
        self.mutation_seq.fetch_add(1, Ordering::AcqRel);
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
        let (hot_unsealed_turns, _) = self.count_hot_events_and_partitions();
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

    pub fn summary(&self) -> TelemetrySummary {
        let r = self.rollups.read();
        let (hot_buffered_events, _) = self.count_hot_events_and_partitions();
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

        let mut crash_stages: Vec<FleetCrashStageRollup> = r
            .per_crash_stage
            .iter()
            .map(|(&stage, acc)| FleetCrashStageRollup {
                stage,
                plain_label: stage.plain_label().to_string(),
                crashes: acc.crashes,
                fatal_crashes: acc.fatal_crashes,
            })
            .collect();
        crash_stages.sort_by(|a, b| b.crashes.cmp(&a.crashes));

        let mut top_error_codes: Vec<FleetErrorCodeRollup> = r
            .per_error_code
            .iter()
            .map(|(code, acc)| FleetErrorCodeRollup {
                code: code.clone(),
                plain_title: explain_error_code(code).plain_title.to_string(),
                source: acc.source,
                severity: acc.severity,
                occurrences: acc.occurrences,
            })
            .collect();
        top_error_codes.sort_by(|a, b| {
            b.occurrences
                .cmp(&a.occurrences)
                .then(b.severity.rank().cmp(&a.severity.rank()))
        });
        top_error_codes.truncate(16);

        let session_diagnostics = Some(FleetSessionDiagnosticsSummary {
            tracked_sessions: r.seen_sessions.len() as u64,
            crashed_sessions: r.crashed_sessions.len() as u64,
            total_session_active_ms: r.total_session_active_ms,
            total_error_code_hits: r.total_error_code_hits,
            crash_stages,
            top_error_codes,
        });

        TelemetrySummary {
            schema: TELEMETRY_SCHEMA_V2.to_string(),
            total_turns: r.total_turns,
            completed_turns: r.completed_turns,
            verified_shipped_turns: r.verified_shipped_turns,
            cancelled_turns: r.cancelled_turns,
            failed_turns: r.failed_turns,
            rolled_back_turns: r.rolled_back_turns,
            turn_latency: r.turn_latency.snapshot(),
            ttft_latency: r.ttft_latency.snapshot(),
            llm_wait_latency: r.llm_wait_latency.snapshot(),
            tool_exec_latency: r.tool_exec_latency.snapshot(),
            cas_latency: r.cas_latency.snapshot(),
            total_prompt_tokens: r.total_prompt_tokens,
            total_cached_prompt_tokens: r.total_cached_prompt_tokens.min(r.total_prompt_tokens),
            total_completion_tokens: r.total_completion_tokens,
            kv_cache_hit_rate: ratio(
                r.total_cached_prompt_tokens.min(r.total_prompt_tokens),
                r.total_prompt_tokens,
            ),
            exact_kv_cache_hit_rate: (r.exact_prompt_tokens > 0).then(|| {
                ratio(
                    r.exact_cached_prompt_tokens.min(r.exact_prompt_tokens),
                    r.exact_prompt_tokens,
                )
            }),
            exact_token_metering_rate: ratio(r.exact_token_turns, r.total_turns),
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
            session_diagnostics,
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

    pub async fn backfill_local_state_to_d1(&self) -> Result<usize, StudioError> {
        self.ledger.backfill_local_state_to_d1().await
    }

    pub async fn drain_d1_mirror_queue(&self, timeout: std::time::Duration) -> bool {
        self.ledger
            .drain_d1_mirror_queue(timeout)
            .await
            .unwrap_or(false)
    }

    pub async fn verify_d1_parity(&self) -> Result<crate::domain::D1ParityReport, StudioError> {
        self.ledger.verify_d1_parity().await
    }

    pub fn drain_remote_r2(&self, timeout: std::time::Duration) -> bool {
        self.r2.drain_remote_r2(timeout)
    }
}

pub(crate) fn ratio(num: u64, denom: u64) -> f64 {
    if denom == 0 {
        0.0
    } else {
        (num as f64 / denom as f64).clamp(0.0, 1.0)
    }
}
