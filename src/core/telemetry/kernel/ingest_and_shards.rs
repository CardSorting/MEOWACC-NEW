// [LAYER: CORE]
//! Lock-striped pooled batch ingestion, GLXB v3 shard sealing, compaction, and verified R2 DR restore.

use std::collections::BTreeMap;
use std::sync::atomic::Ordering;

use chrono::Utc;
use tokio::sync::broadcast;

use crate::core::telemetry::kernel::dedup_and_overlay::{
    event_richness_bits, merge_telemetry_event_overlay, DedupDecision, RICH_REASONING,
    RICH_ROUNDTRIP, RICH_SUBPROC, RICH_TOOLS, RICH_TTFT,
};
use crate::core::telemetry::kernel::{
    TelemetryKernel, TELEMETRY_MANIFEST_R2_KEY, TELEMETRY_MANIFEST_SCHEMA_VERSION,
};
use crate::domain::{
    decode_jsonb_shard, encode_telemetry_shard_v3, shard_index_for_id, shard_key_for_partition,
    time_bucket_for_ms, validate_zero_pii_event, CompactionSummary, IngestBatchReport, StudioError,
    TelemetryEvent, TelemetryShardDescriptor, TelemetryShardManifest, FLAG_KEY_INTERNED,
};
use crate::plumbing::{sha256_hex, CompressionProfile};

impl TelemetryKernel {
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
            // Upgrade matching unsealed hot-buffer events in place inside their exact stripe; if the original
            // bare event was already sealed into cold R2, persist the enriched frame as a durable overlay record.
            for (ev, missing_bits) in enrichments {
                let bucket = time_bucket_for_ms(ev.timestamp_ms);
                let shard_id = shard_index_for_id(&ev.partition_key(), self.config.shard_count);
                let mut stripe = self.hot_partitions.stripe(shard_id).write();
                let list = stripe
                    .entry((bucket, shard_id))
                    .or_insert_with(|| self.event_buffer_pool.acquire());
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

        // Phase 5: Lock-striped & pooled hot-partition batching (groups incoming turns by stripe first
        // so each stripe lock is acquired at most ONCE per batch, with zero-allocation buffer reuse).
        self.batches_ingested.fetch_add(1, Ordering::Relaxed);
        self.events_coalesced_in_batches
            .fetch_add(fresh.len() as u64, Ordering::Relaxed);

        let mut by_stripe: BTreeMap<usize, Vec<(String, usize, TelemetryEvent)>> = BTreeMap::new();
        for ev in fresh {
            let bucket = time_bucket_for_ms(ev.timestamp_ms);
            let shard_id = shard_index_for_id(&ev.partition_key(), self.config.shard_count);
            let stripe_idx = shard_id % self.hot_partitions.stripe_count();
            by_stripe
                .entry(stripe_idx)
                .or_default()
                .push((bucket, shard_id, ev));
            report.accepted += 1;
        }

        let mut partitions_to_seal: Vec<(String, usize, Vec<TelemetryEvent>)> = Vec::new();
        for (stripe_idx, items) in by_stripe {
            let mut stripe = self.hot_partitions.stripe(stripe_idx).write();
            for (bucket, shard_id, ev) in items {
                let entry = stripe
                    .entry((bucket.clone(), shard_id))
                    .or_insert_with(|| self.event_buffer_pool.acquire());
                entry.push(ev);
                if entry.len() >= self.config.max_records_per_shard {
                    if let Some(drained) = stripe.remove(&(bucket.clone(), shard_id)) {
                        partitions_to_seal.push((bucket, shard_id, drained));
                    }
                }
            }
        }

        // Enforce global hot-buffer ceiling by draining the largest partition across stripes.
        loop {
            let (total_hot, _) = self.count_hot_events_and_partitions();
            if total_hot < self.config.max_hot_events {
                break;
            }
            let mut largest: Option<(usize, (String, usize), usize)> = None;
            for (s_idx, stripe_state) in self.hot_partitions.iter_stripes().enumerate() {
                let guard = stripe_state.read();
                if let Some((k, v)) = guard.iter().max_by_key(|(_, v)| v.len()) {
                    if largest.as_ref().is_none_or(|(_, _, best)| v.len() > *best) {
                        largest = Some((s_idx, k.clone(), v.len()));
                    }
                }
            }
            let Some((s_idx, key, _)) = largest else {
                break;
            };
            let drained = self.hot_partitions.stripe(s_idx).write().remove(&key);
            if let Some(records) = drained {
                if !records.is_empty() {
                    partitions_to_seal.push((key.0, key.1, records));
                }
            } else {
                break;
            }
        }

        for (bucket, shard_id, records) in partitions_to_seal {
            if self
                .seal_partition(&bucket, shard_id, records, CompressionProfile::Fast)
                .is_ok()
            {
                report.sealed_shards += 1;
                self.auto_seals_triggered.fetch_add(1, Ordering::Relaxed);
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
        // Return cleared slab to the reusable `BufferPool<TelemetryEvent>` to avoid heap churn.
        self.event_buffer_pool.release(records);
        Ok(desc)
    }

    /// Seals all striped hot partition buffers into compressed `GLXB` v3 shards and writes `manifest.json`.
    pub fn flush_all(&self) -> Result<Vec<TelemetryShardDescriptor>, StudioError> {
        let mut drained: Vec<((String, usize), Vec<TelemetryEvent>)> = Vec::new();
        for stripe in self.hot_partitions.iter_stripes() {
            let mut guard = stripe.write();
            drained.extend(std::mem::take(&mut *guard));
        }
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
}
