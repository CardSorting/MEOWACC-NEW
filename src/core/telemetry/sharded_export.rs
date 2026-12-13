// [LAYER: CORE]
//! Sharded compressed `GLXB` v2 JSONB export & low-memory streaming ingest for MEOW/ACC Telemetry
//! (adapted directly from `dreambees-alpha/src/core/lookup/sharded_backup.rs`).
//!
//! Replaces monolithic `.json` snapshots with deterministic, winner-take-all zlib-compressed
//! binary `GLXB` v2 `.jsonb` shards + a compressed `manifest.jsonb` index carrying per-shard
//! SHA-256 digests and compression telemetry.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::Utc;
use serde::{Deserialize, Serialize};

use crate::core::creditwatch::CreditWatchService;
use crate::core::telemetry::kernel::TelemetryKernel;
use crate::domain::{
    decode_jsonb_shard, encode_compressed_jsonb_shard, shard_index_for_id, CuratedModelsQuery,
    DataTier, RankingWindow, StudioError, TelemetryEvent,
};
use crate::plumbing::sha256_hex;

pub const CURATED_SHARDED_JSONB_SCHEMA_V1: &str = "meowacc.rankings.sharded_jsonb/v1";

/// Per-shard descriptor inside `manifest.jsonb` (exact `dreambees-alpha` parity + schema tag).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CuratedShardDescriptor {
    pub shard_id: usize,
    pub route: String,
    pub schema: String,
    pub file_name: String,
    pub record_count: usize,
    pub byte_size: usize,
    pub raw_byte_size: usize,
    pub compressed: bool,
    pub compression_ratio: f64,
    pub sha256: String,
}

/// Binary `GLXB` v2 sharded bundle manifest replacing `heav3nsSnapshot.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CuratedShardedBundleManifest {
    pub schema: String,
    pub format: String,
    pub source_runtime: String,
    pub source_telemetry_schema: String,
    pub revision: u64,
    pub published_at_ms: u64,
    pub cadence_seconds: u64,
    pub observed_turns: u64,
    pub observed_models: usize,
    pub total_bytes: usize,
    pub total_raw_bytes: usize,
    pub compression_ratio: f64,
    pub curated_shards: Vec<CuratedShardDescriptor>,
    pub event_shard_count: usize,
    pub event_shards: Vec<CuratedShardDescriptor>,
}

/// Compact counters returned by low-memory streaming `*.jsonb` shard ingestion.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TelemetryShardIngestSummary {
    pub shards_processed: usize,
    pub total_submitted: usize,
    pub accepted: usize,
    pub deduplicated: usize,
    pub rejected_privacy: usize,
    pub rejected_invalid: usize,
    pub sealed_shards: usize,
}

fn write_atomic_bytes(path: &Path, bytes: &[u8]) -> Result<(), StudioError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            StudioError::StorageError(format!(
                "create shard dir '{}' failed: {e}",
                parent.display()
            ))
        })?;
    }
    let tmp = path.with_extension("jsonb.tmp");
    fs::write(&tmp, bytes).map_err(|e| {
        StudioError::StorageError(format!("write temp shard '{}' failed: {e}", tmp.display()))
    })?;
    fs::rename(&tmp, path).map_err(|e| {
        StudioError::StorageError(format!("rename shard '{}' failed: {e}", path.display()))
    })?;
    Ok(())
}

fn write_single_curated_shard<T: Serialize>(
    out_dir: &Path,
    shard_id: usize,
    route: &str,
    schema: &str,
    file_name: &str,
    payload: &T,
) -> Result<CuratedShardDescriptor, StudioError> {
    let (encoded, raw_byte_size, compressed) = encode_compressed_jsonb_shard(&[payload])?;
    let sha256 = sha256_hex(&encoded);
    let byte_size = encoded.len();
    let ratio = if byte_size > 0 {
        raw_byte_size as f64 / byte_size as f64
    } else {
        1.0
    };
    write_atomic_bytes(&out_dir.join(file_name), &encoded)?;
    Ok(CuratedShardDescriptor {
        shard_id,
        route: route.to_string(),
        schema: schema.to_string(),
        file_name: file_name.to_string(),
        record_count: 1,
        byte_size,
        raw_byte_size,
        compressed,
        compression_ratio: ratio,
        sha256,
    })
}

impl TelemetryKernel {
    /// Exports all 7 curated rankings views AND FNV-1a partitioned raw `heav3ns.telemetry/v2`
    /// event shards into winner-take-all zlib-compressed `GLXB` v2 `.jsonb` files + `manifest.jsonb`,
    /// pruning any orphaned `.jsonb` files from earlier revisions.
    pub fn export_curated_sharded_jsonb(
        &self,
        out_dir: &Path,
        num_event_shards: usize,
    ) -> Result<CuratedShardedBundleManifest, StudioError> {
        fs::create_dir_all(out_dir).map_err(|e| {
            StudioError::StorageError(format!(
                "create sharded export dir '{}' failed: {e}",
                out_dir.display()
            ))
        })?;

        let schedule = self.schedule_metadata();
        let overview = self.curated_overview(DataTier::ProDesk, false);
        let models = self.curated_models(&CuratedModelsQuery::default(), DataTier::ProDesk, false);
        let economics = self.curated_economics(DataTier::ProDesk);
        let telemetry = self.curated_telemetry(DataTier::ProDesk);
        let drift = self.curated_drift(DataTier::ProDesk);
        let compare = self.curated_compare(DataTier::ProDesk, false);
        let providers = self.curated_providers();
        let market = self.market_snapshot(RankingWindow::All);
        let harnesses = self.market_harnesses(RankingWindow::All);
        let categories = self.market_categories(RankingWindow::All);
        let methods = self.market_methods(RankingWindow::All);
        let creditwatch =
            CreditWatchService::new(Arc::clone(&self.ledger), self.clone()).overview();

        // Phase 1: Materialize each curated route as its own compressed GLXB v2 `.jsonb` shard.
        let curated_shards = vec![
            write_single_curated_shard(
                out_dir,
                0,
                "overview",
                &overview.schema,
                "shard_0000_overview.jsonb",
                &overview,
            )?,
            write_single_curated_shard(
                out_dir,
                1,
                "models",
                &models.schema,
                "shard_0001_models.jsonb",
                &models,
            )?,
            write_single_curated_shard(
                out_dir,
                2,
                "economics",
                &economics.schema,
                "shard_0002_economics.jsonb",
                &economics,
            )?,
            write_single_curated_shard(
                out_dir,
                3,
                "telemetry",
                &telemetry.schema,
                "shard_0003_telemetry.jsonb",
                &telemetry,
            )?,
            write_single_curated_shard(
                out_dir,
                4,
                "drift",
                &drift.schema,
                "shard_0004_drift.jsonb",
                &drift,
            )?,
            write_single_curated_shard(
                out_dir,
                5,
                "compare",
                &compare.schema,
                "shard_0005_compare.jsonb",
                &compare,
            )?,
            write_single_curated_shard(
                out_dir,
                6,
                "providers",
                &providers.schema,
                "shard_0006_providers.jsonb",
                &providers,
            )?,
            write_single_curated_shard(
                out_dir,
                7,
                "market",
                &market.schema,
                "shard_0007_market.jsonb",
                &market,
            )?,
            write_single_curated_shard(
                out_dir,
                8,
                "harnesses",
                &harnesses.schema,
                "shard_0008_harnesses.jsonb",
                &harnesses,
            )?,
            write_single_curated_shard(
                out_dir,
                9,
                "categories",
                &market.schema,
                "shard_0009_categories.jsonb",
                &categories,
            )?,
            write_single_curated_shard(
                out_dir,
                10,
                "methods",
                &methods.schema,
                "shard_0010_methods.jsonb",
                &methods,
            )?,
            write_single_curated_shard(
                out_dir,
                11,
                "creditwatch",
                &creditwatch.schema,
                "shard_0011_creditwatch.jsonb",
                &creditwatch,
            )?,
        ];

        // Phase 2: Partition raw `heav3ns.telemetry/v2` events via category-aware deterministic FNV-1a
        // sharding into `events/shard_XXXX.jsonb` for superior per-category/harness compression locality.
        let shard_count = num_event_shards.clamp(1, 1024);
        let events_dir = out_dir.join("events");
        fs::create_dir_all(&events_dir).map_err(|e| {
            StudioError::StorageError(format!(
                "create events shard dir '{}' failed: {e}",
                events_dir.display()
            ))
        })?;

        let all_events = self.export_all_merged_events().unwrap_or_default();
        let harness_factory = crate::domain::global_ranking_harness_factory();

        let mut buckets: BTreeMap<usize, Vec<TelemetryEvent>> = BTreeMap::new();
        for ev in all_events {
            let resolved_h = harness_factory.resolve(&ev.harness);
            let pkey = ev.category_partition_key(&resolved_h.category_slug);
            let sid = shard_index_for_id(&pkey, shard_count);
            buckets.entry(sid).or_default().push(ev);
        }

        let mut event_shards = Vec::with_capacity(buckets.len());
        let mut active_event_files = BTreeSet::new();
        for (sid, mut recs) in buckets {
            if recs.is_empty() {
                continue;
            }
            recs.sort_by_key(|e| e.timestamp_ms);
            let file_name = format!("events/shard_{sid:04}.jsonb");
            let (encoded, raw_byte_size, compressed) = encode_compressed_jsonb_shard(&recs)?;
            let sha256 = sha256_hex(&encoded);
            let byte_size = encoded.len();
            let ratio = if byte_size > 0 {
                raw_byte_size as f64 / byte_size as f64
            } else {
                1.0
            };
            write_atomic_bytes(&out_dir.join(&file_name), &encoded)?;
            active_event_files.insert(format!("shard_{sid:04}.jsonb"));
            event_shards.push(CuratedShardDescriptor {
                shard_id: sid,
                route: "events".to_string(),
                schema: "heav3ns.telemetry/v2".to_string(),
                file_name,
                record_count: recs.len(),
                byte_size,
                raw_byte_size,
                compressed,
                compression_ratio: ratio,
                sha256,
            });
        }

        // Prune orphaned event shards from prior exports with a different shard count.
        if let Ok(entries) = fs::read_dir(&events_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().and_then(|e| e.to_str()) == Some("jsonb") {
                    if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                        if !active_event_files.contains(name) {
                            let _ = fs::remove_file(&p);
                        }
                    }
                }
            }
        }

        let total_bytes: usize = curated_shards
            .iter()
            .chain(event_shards.iter())
            .map(|s| s.byte_size)
            .sum();
        let total_raw_bytes: usize = curated_shards
            .iter()
            .chain(event_shards.iter())
            .map(|s| s.raw_byte_size)
            .sum();
        let compression_ratio = if total_bytes > 0 {
            total_raw_bytes as f64 / total_bytes as f64
        } else {
            1.0
        };

        let manifest = CuratedShardedBundleManifest {
            schema: CURATED_SHARDED_JSONB_SCHEMA_V1.to_string(),
            format: "GLXB_V2".to_string(),
            source_runtime: "HEAV3NS-MICRO".to_string(),
            source_telemetry_schema: "heav3ns.telemetry/v2".to_string(),
            revision: schedule.revision,
            published_at_ms: schedule
                .published_at_ms
                .unwrap_or_else(|| Utc::now().timestamp_millis().max(0) as u64),
            cadence_seconds: schedule.cadence_seconds,
            observed_turns: schedule.observed_turns,
            observed_models: schedule.observed_models,
            total_bytes,
            total_raw_bytes,
            compression_ratio,
            curated_shards,
            event_shard_count: shard_count,
            event_shards,
        };

        let (manifest_encoded, _, _) = encode_compressed_jsonb_shard(&[&manifest])?;
        write_atomic_bytes(&out_dir.join("manifest.jsonb"), &manifest_encoded)?;

        // Persist the exported GLXB v2 shard catalog into D1Ledger (WAL + async Cloudflare D1 mirror)
        let catalog_rows: Vec<crate::domain::D1GlxbShardCatalogRecord> = manifest
            .curated_shards
            .iter()
            .chain(manifest.event_shards.iter())
            .map(|s| crate::domain::D1GlxbShardCatalogRecord {
                revision: manifest.revision,
                route: s.route.clone(),
                shard_id: s.shard_id,
                schema_id: s.schema.clone(),
                file_name: s.file_name.clone(),
                record_count: s.record_count,
                byte_size: s.byte_size,
                raw_byte_size: s.raw_byte_size,
                compressed: s.compressed,
                compression_ratio: s.compression_ratio,
                sha256: s.sha256.clone(),
                state_version: 0,
                updated_at_ms: manifest.published_at_ms,
            })
            .collect();
        let _ = self.ledger.save_glxb_shard_catalog(catalog_rows);

        Ok(manifest)
    }

    /// Streams and ingests a directory of `*.jsonb` `GLXB` v1/v2/v3 telemetry event shards
    /// one shard at a time (O(single shard) heap memory, exact `dreambees-alpha` parity).
    pub fn ingest_sharded_jsonb_dir(
        &self,
        dir: &Path,
    ) -> Result<TelemetryShardIngestSummary, StudioError> {
        if !dir.is_dir() {
            return Err(StudioError::NotFound(format!(
                "JSONB shard directory '{}' not found",
                dir.display()
            )));
        }
        let mut shard_paths: Vec<PathBuf> = fs::read_dir(dir)
            .map_err(|e| {
                StudioError::StorageError(format!("read shard dir '{}' failed: {e}", dir.display()))
            })?
            .filter_map(|e| e.ok().map(|entry| entry.path()))
            .filter(|p| {
                p.extension().and_then(|e| e.to_str()) == Some("jsonb")
                    && p.file_name().and_then(|n| n.to_str()) != Some("manifest.jsonb")
            })
            .collect();
        shard_paths.sort();

        let mut summary = TelemetryShardIngestSummary::default();
        for path in shard_paths {
            let bytes = fs::read(&path).map_err(|e| {
                StudioError::StorageError(format!("read shard '{}' failed: {e}", path.display()))
            })?;
            let items: Vec<TelemetryEvent> = decode_jsonb_shard(&bytes)?;
            summary.total_submitted += items.len();
            let batch = self.ingest_batch(items);
            summary.accepted += batch.accepted;
            summary.deduplicated += batch.deduplicated;
            summary.rejected_privacy += batch.rejected_privacy;
            summary.rejected_invalid += batch.rejected_invalid;
            summary.sealed_shards += batch.sealed_shards;
            summary.shards_processed += 1;
        }
        Ok(summary)
    }
}
