// [LAYER: INFRASTRUCTURE]
//! Incremental & full directory synchronization orchestration for `HEAV3NS-MICRO` turn receipts,
//! compressed GLXB telemetry shards, and offline spool files.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use chrono::Utc;
use serde_json::Value;

use crate::core::TelemetryKernel;
use crate::domain::{
    decode_jsonb_shard, Heav3nsSyncDiagnostics, Heav3nsSyncReport, IHeav3nsReceiptSyncer,
    StudioError, TelemetryEvent,
};
use crate::infrastructure::heav3ns_collector::cursors::{
    canonical_heav3ns_event_id, file_mtime_ms, global_sync_cursors, global_sync_lock,
    hydrate_persisted_cursors_once, persist_sync_cursors, read_complete_jsonl_chunk,
    resolve_heav3ns_workspaces_dir, ExternalShardManifest, FileCursorState,
};
use crate::infrastructure::heav3ns_collector::parser::{
    event_richness_score, is_local_test_artifact, is_local_test_artifact_event,
    project_receipt_json_to_telemetry,
};
use crate::infrastructure::r2_coherence::acquire_lock_at;
use crate::plumbing::sha256_hex;

/// Concrete `INFRASTRUCTURE` implementation of [`IHeav3nsReceiptSyncer`] bound to a
/// [`TelemetryKernel`], wired at the composition root so `UI` never imports `INFRASTRUCTURE`.
pub struct Heav3nsReceiptSyncer {
    kernel: TelemetryKernel,
}

impl Heav3nsReceiptSyncer {
    pub fn new(kernel: TelemetryKernel) -> Self {
        Self { kernel }
    }
}

impl IHeav3nsReceiptSyncer for Heav3nsReceiptSyncer {
    fn sync_default_workspaces(&self) -> Result<Option<Heav3nsSyncReport>, StudioError> {
        let Some(ws_dir) = resolve_heav3ns_workspaces_dir() else {
            return Ok(None);
        };
        let report = sync_heav3ns_receipts_from_dir(&ws_dir, &self.kernel)?;
        Ok(Some(report))
    }
}

/// Incrementally scans `workspaces_dir/*/receipts.jsonl` (and sibling `telemetry_spool.jsonl`)
/// using O(1) stat + byte-offset cursors, filters out placeholders and local unit-test artifacts,
/// projects strictly structural `heav3ns.telemetry/v2` envelopes, and records sync diagnostics.
pub fn sync_heav3ns_receipts_from_dir(
    workspaces_dir: &Path,
    kernel: &TelemetryKernel,
) -> Result<Heav3nsSyncReport, StudioError> {
    // If the kernel only contains bundled cold-start seed shards (never synced live receipts yet),
    // force a full scan so persisted `.meowacc_sync_cursors.jsonb` from prior runs cannot hide
    // receipts newer than the bundled seed.
    let use_incremental = kernel.summary().total_turns > 0 && !kernel.has_unsynced_bundled_seed();
    let report = sync_heav3ns_receipts_inner(workspaces_dir, kernel, use_incremental)?;
    kernel.mark_bundled_seed_only(false);
    Ok(report)
}

/// Performs a full scan ignoring incremental cursors (useful for fresh snapshot exports).
pub fn sync_heav3ns_receipts_full(
    workspaces_dir: &Path,
    kernel: &TelemetryKernel,
) -> Result<Heav3nsSyncReport, StudioError> {
    sync_heav3ns_receipts_inner(workspaces_dir, kernel, false)
}

fn sync_heav3ns_receipts_inner(
    workspaces_dir: &Path,
    kernel: &TelemetryKernel,
    incremental: bool,
) -> Result<Heav3nsSyncReport, StudioError> {
    let _single_flight = global_sync_lock().lock().unwrap_or_else(|e| e.into_inner());
    let started = Instant::now();
    let mut report = Heav3nsSyncReport {
        workspaces_dir: workspaces_dir.display().to_string(),
        incremental_mode: incremental,
        ..Default::default()
    };

    if !workspaces_dir.is_dir() {
        return Ok(report);
    }

    if incremental {
        hydrate_persisted_cursors_once(workspaces_dir);
    }

    let entries = fs::read_dir(workspaces_dir).map_err(|e| {
        StudioError::StorageError(format!(
            "read heav3ns workspaces dir '{}' failed: {e}",
            workspaces_dir.display()
        ))
    })?;

    let factory = kernel.provider_factory();
    let mut coalesced: BTreeMap<String, TelemetryEvent> = BTreeMap::new();
    let mut cursor_updates: Vec<(PathBuf, FileCursorState)> = Vec::new();
    let mut live_workspace_files: HashSet<PathBuf> = HashSet::new();

    let mut insert_event = |ev: TelemetryEvent, coalesced_count: &mut usize| {
        let key = ev.event_id.clone();
        match coalesced.get(&key) {
            Some(existing) => {
                *coalesced_count += 1;
                if event_richness_score(&ev) > event_richness_score(existing) {
                    coalesced.insert(key, ev);
                }
            }
            None => {
                coalesced.insert(key, ev);
            }
        }
    };

    for entry in entries.flatten() {
        let ws_path = entry.path();
        if !ws_path.is_dir() {
            continue;
        }
        let receipts_path = ws_path.join("receipts.jsonl");
        let Ok(meta) = fs::metadata(&receipts_path) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        live_workspace_files.insert(receipts_path.clone());
        let file_len = meta.len();
        let mtime_ms = file_mtime_ms(&meta);

        let prev_cursor = if incremental {
            global_sync_cursors()
                .read()
                .ok()
                .and_then(|map| map.get(&receipts_path).copied())
        } else {
            None
        };

        if let Some(prev) = prev_cursor {
            if prev.file_len == file_len && prev.mtime_ms == mtime_ms {
                report.files_unchanged_skipped += 1;
                continue;
            }
        }

        report.receipt_files_scanned += 1;
        let start_offset = prev_cursor
            .map(|c| {
                if file_len >= c.byte_offset {
                    c.byte_offset
                } else {
                    0
                }
            })
            .unwrap_or(0);

        let Some((chunk, new_offset)) = read_complete_jsonl_chunk(&receipts_path, start_offset)
        else {
            continue;
        };

        cursor_updates.push((
            receipts_path,
            FileCursorState {
                byte_offset: new_offset,
                file_len,
                mtime_ms,
            },
        ));

        let ws_name = entry.file_name().to_string_lossy().to_string();
        let session_hash = format!("ws-{}", &sha256_hex(ws_name.as_bytes())[..12]);

        for line in chunk.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Ok(v) = serde_json::from_str::<Value>(trimmed) else {
                continue;
            };
            report.receipts_parsed += 1;

            let provider = v
                .get("provider")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("");
            let model = v
                .get("model")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("");

            if provider.is_empty() || factory.is_placeholder(provider, model) {
                report.skipped_placeholders += 1;
                continue;
            }

            let resolved = factory.resolve_model(provider, model);
            if is_local_test_artifact(&v, resolved.is_local) {
                report.skipped_test_artifacts += 1;
                continue;
            }

            if let Some(ev) = project_receipt_json_to_telemetry(&v, &session_hash, factory) {
                insert_event(ev, &mut report.canonical_dedup_coalesced);
            }
        }
    }

    // Also ingest sibling `~/.heav3ns/telemetry_shards/*.jsonb` (GLXB compressed shards from HEAV3NS-MICRO)
    // with SHA-256 verification against `manifest.jsonb`, plus legacy `~/.heav3ns/telemetry_spool.jsonl`.
    if let Some(heav3ns_root) = workspaces_dir.parent() {
        let shards_dir = heav3ns_root.join("telemetry_shards");
        if shards_dir.is_dir() {
            // Coordinate with HEAV3NS-MICRO `TelemetryShipper` via shared kernel `flock(2)`
            // so we never observe a torn manifest/shard pair mid-write.
            let _shards_flock =
                acquire_lock_at(&shards_dir.join(".telemetry_shards.lock"), 5_000).ok();
            let mut expected_hashes: HashMap<String, String> = HashMap::new();
            let manifest_path = shards_dir.join("manifest.jsonb");
            if let Ok(m_bytes) = fs::read(&manifest_path) {
                if let Ok(mut manifests) = decode_jsonb_shard::<ExternalShardManifest>(&m_bytes) {
                    if let Some(m) = manifests.pop() {
                        for d in m.shards {
                            expected_hashes.insert(d.file_name, d.sha256);
                        }
                    }
                }
            }

            if let Ok(shard_entries) = fs::read_dir(&shards_dir) {
                for entry in shard_entries.flatten() {
                    let sp = entry.path();
                    if sp.extension().and_then(|e| e.to_str()) != Some("jsonb")
                        || sp.file_name().and_then(|n| n.to_str()) == Some("manifest.jsonb")
                    {
                        continue;
                    }
                    let Ok(meta) = fs::metadata(&sp) else {
                        continue;
                    };
                    if !meta.is_file() || meta.len() == 0 {
                        continue;
                    }
                    let mtime_ms = file_mtime_ms(&meta);
                    let prev = if incremental {
                        global_sync_cursors()
                            .read()
                            .ok()
                            .and_then(|m| m.get(&sp).copied())
                    } else {
                        None
                    };
                    if let Some(p) = prev {
                        if p.file_len == meta.len() && p.mtime_ms == mtime_ms {
                            report.files_unchanged_skipped += 1;
                            continue;
                        }
                    }
                    let file_name = sp
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("")
                        .to_string();
                    if let Ok(bytes) = fs::read(&sp) {
                        if let Some(expected_sha) = expected_hashes.get(&file_name) {
                            if &sha256_hex(&bytes) != expected_sha {
                                report.corrupt_shards_skipped += 1;
                                continue;
                            }
                            report.glxb_shards_verified += 1;
                        }
                        cursor_updates.push((
                            sp,
                            FileCursorState {
                                byte_offset: meta.len(),
                                file_len: meta.len(),
                                mtime_ms,
                            },
                        ));
                        match decode_jsonb_shard::<TelemetryEvent>(&bytes) {
                            Ok(shard_events) => {
                                for mut ev in shard_events {
                                    if factory.is_placeholder(&ev.provider, &ev.model) {
                                        report.skipped_placeholders += 1;
                                        continue;
                                    }
                                    let resolved = factory.resolve_model(&ev.provider, &ev.model);
                                    if is_local_test_artifact_event(&ev, resolved.is_local) {
                                        report.skipped_test_artifacts += 1;
                                        continue;
                                    }
                                    // Canonicalize provider/model and event_id for 1:1 cross-source dedup
                                    ev.provider = resolved.provider_id;
                                    ev.model = resolved.model_id;
                                    if !ev.event_id.starts_with("hm-") {
                                        ev.event_id = canonical_heav3ns_event_id(
                                            &ev.turn_id,
                                            ev.frame_index,
                                            ev.timestamp_ms,
                                            &ev.provider,
                                            &ev.model,
                                        );
                                    }
                                    report.spool_events_ingested += 1;
                                    insert_event(ev, &mut report.canonical_dedup_coalesced);
                                }
                            }
                            Err(_) => {
                                report.corrupt_shards_skipped += 1;
                            }
                        }
                    }
                }
            }
        }

        let spool_path = heav3ns_root.join("telemetry_spool.jsonl");
        if let Ok(meta) = fs::metadata(&spool_path) {
            if meta.is_file() && meta.len() > 0 {
                let prev = if incremental {
                    global_sync_cursors()
                        .read()
                        .ok()
                        .and_then(|m| m.get(&spool_path).copied())
                } else {
                    None
                };
                let unchanged = prev
                    .map(|p| p.file_len == meta.len() && p.mtime_ms == file_mtime_ms(&meta))
                    .unwrap_or(false);
                if !unchanged {
                    let start_off = prev
                        .map(|c| {
                            if meta.len() >= c.byte_offset {
                                c.byte_offset
                            } else {
                                0
                            }
                        })
                        .unwrap_or(0);
                    if let Some((chunk, new_off)) =
                        read_complete_jsonl_chunk(&spool_path, start_off)
                    {
                        cursor_updates.push((
                            spool_path,
                            FileCursorState {
                                byte_offset: new_off,
                                file_len: meta.len(),
                                mtime_ms: file_mtime_ms(&meta),
                            },
                        ));
                        for line in chunk.lines() {
                            let trimmed = line.trim();
                            if trimmed.is_empty() {
                                continue;
                            }
                            if let Ok(mut ev) = serde_json::from_str::<TelemetryEvent>(trimmed) {
                                if factory.is_placeholder(&ev.provider, &ev.model) {
                                    report.skipped_placeholders += 1;
                                    continue;
                                }
                                let resolved = factory.resolve_model(&ev.provider, &ev.model);
                                if is_local_test_artifact_event(&ev, resolved.is_local) {
                                    report.skipped_test_artifacts += 1;
                                    continue;
                                }
                                ev.provider = resolved.provider_id;
                                ev.model = resolved.model_id;
                                if !ev.event_id.starts_with("hm-") {
                                    ev.event_id = canonical_heav3ns_event_id(
                                        &ev.turn_id,
                                        ev.frame_index,
                                        ev.timestamp_ms,
                                        &ev.provider,
                                        &ev.model,
                                    );
                                }
                                report.spool_events_ingested += 1;
                                insert_event(ev, &mut report.canonical_dedup_coalesced);
                            }
                        }
                    }
                }
            }
        }
    }

    let mut pruned_stale = false;
    if let Ok(mut map) = global_sync_cursors().write() {
        let before = map.len();
        map.retain(|p, _| !p.starts_with(workspaces_dir) || live_workspace_files.contains(p));
        pruned_stale = map.len() < before;
        for (path, state) in cursor_updates {
            map.insert(path, state);
        }
    }
    if pruned_stale || !live_workspace_files.is_empty() {
        report.cursor_checkpoint_persisted = persist_sync_cursors(workspaces_dir);
    }

    let mut events: Vec<TelemetryEvent> = coalesced.into_values().collect();
    if !events.is_empty() {
        // Ingest in chronological order so trend buckets & moving windows stay well-ordered.
        events.sort_by_key(|e| e.timestamp_ms);
        let batch = kernel.ingest_batch(events);
        report.accepted = batch.accepted;
        report.deduplicated = batch.deduplicated;
        report.enriched = batch.enriched;
        report.rejected_privacy = batch.rejected_privacy;
        report.rejected_invalid = batch.rejected_invalid;
        report.sealed_shards = batch.sealed_shards;
    }

    report.sync_duration_ms = started.elapsed().as_millis() as u64;
    let now_ms = Utc::now().timestamp_millis().max(0) as u64;
    kernel.record_sync_diagnostics(Heav3nsSyncDiagnostics {
        last_sync_at_ms: now_ms,
        sync_duration_ms: report.sync_duration_ms,
        incremental_mode: report.incremental_mode,
        receipt_files_scanned: report.receipt_files_scanned,
        files_unchanged_skipped: report.files_unchanged_skipped,
        receipts_parsed: report.receipts_parsed,
        spool_events_ingested: report.spool_events_ingested,
        skipped_placeholders: report.skipped_placeholders,
        skipped_test_artifacts: report.skipped_test_artifacts,
        accepted_last_sync: report.accepted,
        deduplicated_last_sync: report.deduplicated,
        glxb_shards_verified: report.glxb_shards_verified,
        corrupt_shards_skipped: report.corrupt_shards_skipped,
        canonical_dedup_coalesced: report.canonical_dedup_coalesced,
        cursor_checkpoint_persisted: report.cursor_checkpoint_persisted,
    });

    Ok(report)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::Arc;

    use tempfile::TempDir;

    use crate::core::{TelemetryKernel, TelemetryKernelConfig};
    use crate::domain::{
        encode_compressed_jsonb_shard, BillingKind, DagAndToolsMetrics, ErgonomicsMetrics,
        ExecutionFlowMetrics, PrefixStabilityKind, ProviderCreditTelemetry,
        SafetyAndOutcomeMetrics, SessionDiagnosticsTelemetry, TelemetryEvent, TokenAndCacheMetrics,
        ToolMetricSummary, TurnKind, TurnOutcome, TELEMETRY_SCHEMA_V2,
    };
    use crate::infrastructure::heav3ns_collector::cursors::{
        canonical_heav3ns_event_id, global_sync_cursors,
    };
    use crate::infrastructure::heav3ns_collector::sync::sync_heav3ns_receipts_from_dir;
    use crate::infrastructure::ledger::D1Ledger;
    use crate::infrastructure::storage::R2ObjectStore;
    use crate::plumbing::sha256_hex;

    #[test]
    fn incremental_sync_skips_unchanged_files_and_filters_mock_test_artifacts() {
        let dir = TempDir::new().unwrap();
        let ws = dir.path().join("workspaces").join("ws-real");
        fs::create_dir_all(&ws).unwrap();
        let receipts_path = ws.join("receipts.jsonl");

        let real_turn = serde_json::json!({
            "schema": "heav3ns.receipt/v1",
            "turnId": "turn-real-1",
            "frameIndex": 1,
            "timestampMs": 1_765_800_000_000u64,
            "provider": "openai-codex",
            "model": "gpt-6-luna",
            "outcome": "completed",
            "durationMs": 42_500,
            "usage": { "promptTokens": 84_000, "cachedPromptTokens": 42_000, "completionTokens": 2_400, "isExact": true },
            "billingKind": "subscription",
            "orchestration": { "llmRounds": 4, "llmWaitMs": 39_000, "toolExecMs": 3_100, "casMs": 120 }
        });
        let mock_test_turn = serde_json::json!({
            "schema": "heav3ns.receipt/v1",
            "turnId": "turn-mock-1",
            "frameIndex": 2,
            "timestampMs": 1_765_800_010_000u64,
            "provider": "openai",
            "model": "gpt-4o",
            "outcome": "completed",
            "durationMs": 12,
            "usage": { "promptTokens": 5, "cachedPromptTokens": 0, "completionTokens": 3, "isExact": true },
            "billingKind": "metered"
        });
        let scripted_turn = serde_json::json!({
            "schema": "heav3ns.receipt/v1",
            "turnId": "turn-scripted-1",
            "frameIndex": 3,
            "timestampMs": 1_765_800_020_000u64,
            "provider": "scripted",
            "model": "flight-test-1",
            "outcome": "completed",
            "durationMs": 1_500
        });
        fs::write(
            &receipts_path,
            format!("{real_turn}\n{mock_test_turn}\n{scripted_turn}\n"),
        )
        .unwrap();

        let kernel = TelemetryKernel::new(
            Arc::new(D1Ledger::new()),
            Arc::new(R2ObjectStore::open(dir.path().join("r2")).unwrap()),
            TelemetryKernelConfig {
                auto_restore_from_r2: false,
                ..TelemetryKernelConfig::default()
            },
        );

        let r1 = sync_heav3ns_receipts_from_dir(&dir.path().join("workspaces"), &kernel).unwrap();
        assert_eq!(r1.accepted, 1);
        assert_eq!(r1.skipped_test_artifacts, 1);
        assert_eq!(r1.skipped_placeholders, 1);
        assert_eq!(r1.receipt_files_scanned, 1);

        let r2 = sync_heav3ns_receipts_from_dir(&dir.path().join("workspaces"), &kernel).unwrap();
        assert!(r2.incremental_mode);
        assert_eq!(r2.files_unchanged_skipped, 1);
        assert_eq!(r2.receipt_files_scanned, 0);
        assert_eq!(r2.accepted, 0);

        let diag = kernel
            .sync_diagnostics()
            .expect("sync diagnostics recorded");
        assert_eq!(diag.files_unchanged_skipped, 1);

        let rankings = kernel.rankings();
        assert_eq!(rankings.len(), 1);
        assert_eq!(rankings[0].provider, "openai-codex");
        assert_eq!(rankings[0].total_uncached_prompt_tokens, 42_000);
        assert_eq!(rankings[0].exact_token_metering_rate, 1.0);
        assert!((rankings[0].input_output_token_ratio - 35.0).abs() < 0.01);
        assert!(r1.cursor_checkpoint_persisted);
    }

    #[test]
    fn cross_channel_canonical_coalescing_sha256_quarantine_and_persisted_cursors() {
        let dir = TempDir::new().unwrap();
        let ws = dir.path().join("workspaces").join("ws-dual");
        let shards_dir = dir.path().join("telemetry_shards");
        fs::create_dir_all(&ws).unwrap();
        fs::create_dir_all(&shards_dir).unwrap();

        let ts = 1_766_000_000_000u64;
        let bare_receipt = serde_json::json!({
            "schema": "heav3ns.receipt/v1",
            "turnId": "turn-dual-1",
            "frameIndex": 1,
            "timestampMs": ts,
            "provider": "anthropic",
            "model": "claude-sonnet-5.5",
            "outcome": "completed",
            "durationMs": 12_400,
            "toolsRun": 2,
            "usage": { "promptTokens": 20_000, "cachedPromptTokens": 10_000, "completionTokens": 1_200, "isExact": true },
            "billingKind": "metered",
            "orchestration": { "llmRounds": 2, "llmWaitMs": 9_500, "toolExecMs": 2_200, "casMs": 100 }
        });
        fs::write(ws.join("receipts.jsonl"), format!("{bare_receipt}\n")).unwrap();

        let rich_ev = TelemetryEvent {
            schema: TELEMETRY_SCHEMA_V2.to_string(),
            event_id: canonical_heav3ns_event_id(
                "turn-dual-1",
                1,
                ts,
                "anthropic",
                "claude-sonnet-5.5",
            ),
            turn_id: "turn-dual-1".to_string(),
            frame_index: 1,
            timestamp_ms: ts,
            provider: "anthropic".to_string(),
            model: "claude-sonnet-5.5".to_string(),
            harness: "meowacc".to_string(),
            harness_version: "16.4.9".to_string(),
            classification_source: "native_glxb".to_string(),
            provider_inference_source: "explicit_provider".to_string(),
            runtime_version: "1.1.4".to_string(),
            app_version: "16.4.9".to_string(),
            arch: "aarch64".to_string(),
            os_family: "macos".to_string(),
            client_install_hash: "heav3ns-local".to_string(),
            session_hash: "sess-1".to_string(),
            privacy_class: "structural_only".to_string(),
            execution: ExecutionFlowMetrics {
                outcome: TurnOutcome::Completed,
                turn_kind: TurnKind::Interactive,
                duration_ms: 12_400,
                ttft_ms: Some(410),
                llm_rounds: 2,
                llm_wait_ms: 9_500,
                tool_exec_ms: 2_200,
                cas_ms: 100,
                approval_wait_ms: 0,
                ..Default::default()
            },
            dag: DagAndToolsMetrics {
                tools_run: 2,
                parallel_tool_rounds: 1,
                max_parallel_tools: 2,
                coalesced_reads: 1,
                serialized_edges: 0,
                retries: 0,
                tool_summaries: vec![ToolMetricSummary {
                    name: "view_file".to_string(),
                    calls: 2,
                    successes: 2,
                    denied: 0,
                    truncated: 0,
                    total_duration_ms: 42,
                    max_duration_ms: 28,
                }],
            },
            tokens: TokenAndCacheMetrics {
                prompt_tokens: 20_000,
                cached_prompt_tokens: 10_000,
                cache_creation_tokens: 0,
                completion_tokens: 1_200,
                reasoning_tokens: 0,
                tokens_exact: true,
                billing_kind: BillingKind::Metered,
                estimated_usd: Some(0.042),
                prefix_status: PrefixStabilityKind::Stable,
                compaction_triggered: false,
                compaction_input_tokens: 0,
                compaction_output_tokens: 0,
            },
            ergonomics: ErgonomicsMetrics::default(),
            safety: SafetyAndOutcomeMetrics::default(),
            provider_credit: ProviderCreditTelemetry::default(),
            diagnostics: SessionDiagnosticsTelemetry::default(),
        };
        let (good_shard_bytes, _, _) = encode_compressed_jsonb_shard(&[rich_ev]).unwrap();
        let good_sha = sha256_hex(&good_shard_bytes);
        fs::write(shards_dir.join("shard_0000.jsonb"), &good_shard_bytes).unwrap();

        fs::write(shards_dir.join("shard_0001.jsonb"), b"GLXBcorrupted").unwrap();
        let manifest_val = serde_json::json!({
            "schema_version": 2,
            "shards": [
                { "file_name": "shard_0000.jsonb", "sha256": good_sha },
                { "file_name": "shard_0001.jsonb", "sha256": "0000000000000000000000000000000000000000000000000000000000000000" }
            ]
        });
        let (manifest_bytes, _, _) = encode_compressed_jsonb_shard(&[manifest_val]).unwrap();
        fs::write(shards_dir.join("manifest.jsonb"), &manifest_bytes).unwrap();

        let kernel = TelemetryKernel::new(
            Arc::new(D1Ledger::new()),
            Arc::new(R2ObjectStore::open(dir.path().join("r2")).unwrap()),
            TelemetryKernelConfig {
                auto_restore_from_r2: false,
                ..TelemetryKernelConfig::default()
            },
        );

        let r1 = sync_heav3ns_receipts_from_dir(&dir.path().join("workspaces"), &kernel).unwrap();
        assert_eq!(r1.accepted, 1);
        assert_eq!(r1.canonical_dedup_coalesced, 1);
        assert_eq!(r1.glxb_shards_verified, 1);
        assert_eq!(r1.corrupt_shards_skipped, 1);
        assert!(r1.cursor_checkpoint_persisted);

        let summary = kernel.summary();
        assert_eq!(summary.total_turns, 1);
        assert_eq!(summary.ttft_latency.p50_ms, 410);
        assert_eq!(summary.top_tools.len(), 1);
        assert_eq!(summary.top_tools[0].name, "view_file");

        if let Ok(mut map) = global_sync_cursors().write() {
            map.retain(|p, _| !p.starts_with(dir.path()));
        }
        let r2 = sync_heav3ns_receipts_from_dir(&dir.path().join("workspaces"), &kernel).unwrap();
        assert!(r2.incremental_mode);
        assert_eq!(r2.receipt_files_scanned, 0);
        assert!(r2.files_unchanged_skipped >= 2);
    }
}
