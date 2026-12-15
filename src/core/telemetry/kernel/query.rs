// [LAYER: CORE]
//! Time-windowed & partition-pruned GLXB v3 query engine and lossless full-history merger.

use std::collections::{HashMap, HashSet};

use crate::core::telemetry::kernel::dedup_and_overlay::merge_telemetry_event_overlay;
use crate::core::telemetry::kernel::TelemetryKernel;
use crate::domain::{
    decode_jsonb_shard, inspect_glxb_header, shard_index_for_id, StudioError, TelemetryEvent,
    TelemetryQuery, TelemetryQueryResult,
};
use crate::plumbing::sha256_hex;

impl TelemetryKernel {
    /// Time-windowed + dimensional query across hot buffers and header-pruned `GLXB` v3 cold shards,
    /// losslessly merging any bare + enrichment overlay records for the same canonical `event_id`.
    pub fn query(&self, q: &TelemetryQuery) -> Result<TelemetryQueryResult, StudioError> {
        let limit = q.limit.unwrap_or(100).clamp(1, 2000);
        let mut matched_by_id: HashMap<String, TelemetryEvent> = HashMap::new();
        let mut hot_buffer_matched = 0usize;

        // 1. Scan striped hot partitions
        for stripe in self.hot_partitions.iter_stripes() {
            let guard = stripe.read();
            for events in guard.values() {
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
        for stripe in self.hot_partitions.iter_stripes() {
            let guard = stripe.read();
            for events in guard.values() {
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

    /// Losslessly collects ALL merged events within `[from_ms, to_ms]` belonging to any
    /// `client_install_hash` in `install_hashes`, across striped hot partitions and
    /// header-pruned, SHA-256-verified sealed `GLXB` v3 shards — eliminating the 2,000-event
    /// HTTP `query()` cap so FinOps statements and monthly seat spend never silently truncate.
    pub fn merged_events_for_installs_in_window(
        &self,
        from_ms: u64,
        to_ms: u64,
        install_hashes: &HashSet<String>,
    ) -> Result<Vec<TelemetryEvent>, StudioError> {
        if install_hashes.is_empty() || from_ms > to_ms {
            return Ok(Vec::new());
        }
        let mut by_id: HashMap<String, TelemetryEvent> = HashMap::new();
        for stripe in self.hot_partitions.iter_stripes() {
            let guard = stripe.read();
            for events in guard.values() {
                for ev in events {
                    if ev.timestamp_ms < from_ms
                        || ev.timestamp_ms > to_ms
                        || !install_hashes.contains(&ev.client_install_hash)
                    {
                        continue;
                    }
                    match by_id.get_mut(&ev.event_id) {
                        Some(existing) => merge_telemetry_event_overlay(existing, ev.clone()),
                        None => {
                            by_id.insert(ev.event_id.clone(), ev.clone());
                        }
                    }
                }
            }
        }
        for desc in self.ledger.list_telemetry_shards() {
            if desc.max_timestamp_ms < from_ms || desc.min_timestamp_ms > to_ms {
                continue;
            }
            let Some(bytes) = self.r2.get_bytes(&desc.r2_key)? else {
                continue;
            };
            if sha256_hex(&bytes) != desc.sha256 {
                continue;
            }
            if let Ok(header) = inspect_glxb_header(&bytes) {
                if !header.overlaps_window(Some(from_ms), Some(to_ms)) {
                    continue;
                }
            }
            if let Ok(decoded) = decode_jsonb_shard::<TelemetryEvent>(&bytes) {
                for ev in decoded {
                    if ev.timestamp_ms < from_ms
                        || ev.timestamp_ms > to_ms
                        || !install_hashes.contains(&ev.client_install_hash)
                    {
                        continue;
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
