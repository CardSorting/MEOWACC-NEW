// [LAYER: INFRASTRUCTURE]
//! Zero-PII incremental `HEAV3NS-MICRO` turn receipt & offline spool collector
//! (`~/.heav3ns/workspaces/*/receipts.jsonl` + `~/.heav3ns/telemetry_spool.jsonl`).
//!
//! Features:
//! - O(1) stat-based incremental byte-offset file cursors (`len` + `mtime_ms`) with truncation reset
//! - Factory canonicalization (`RankingProviderFactory`) mapping all 66 `HEAV3NS-MICRO` providers 1:1
//! - Principled live-telemetry authenticity gate separating authentic production turns from
//!   placeholder/scripted fixtures and loopback mock-HTTP / `ScriptedProvider` unit-test artifacts
//! - Strict zero-PII structural projection (zero paths, commands, prompts, or secrets)
//! - Durable sync diagnostics recorded onto `TelemetryKernel`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, RwLock};
use std::time::{Instant, UNIX_EPOCH};

use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::TelemetryKernel;
use crate::domain::{
    decode_jsonb_shard, encode_compressed_jsonb_shard, BillingKind, CrashStage, DagAndToolsMetrics,
    ErgonomicsMetrics, ErrorCodeSource, ErrorSeverity, ExecutionFlowMetrics,
    Heav3nsSyncDiagnostics, PostureKind, PrefixStabilityKind, ProviderCreditTelemetry,
    RankingProviderFactory, SafetyAndOutcomeMetrics, SessionCrashReport,
    SessionDiagnosticsTelemetry, SessionLifecycleStatus, StudioError, TelemetryErrorCode,
    TelemetryEvent, TimingPrecision, TokenAndCacheMetrics, TurnKind, TurnOutcome,
    TELEMETRY_SCHEMA_V2,
};
use crate::infrastructure::r2_coherence::acquire_lock_at;
use crate::plumbing::sha256_hex;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Heav3nsSyncReport {
    pub workspaces_dir: String,
    pub incremental_mode: bool,
    pub sync_duration_ms: u64,
    pub receipt_files_scanned: usize,
    pub files_unchanged_skipped: usize,
    pub receipts_parsed: usize,
    pub spool_events_ingested: usize,
    pub glxb_shards_verified: usize,
    pub corrupt_shards_skipped: usize,
    pub canonical_dedup_coalesced: usize,
    pub cursor_checkpoint_persisted: bool,
    pub skipped_placeholders: usize,
    pub skipped_test_artifacts: usize,
    pub accepted: usize,
    pub deduplicated: usize,
    pub enriched: usize,
    pub rejected_privacy: usize,
    pub rejected_invalid: usize,
    pub sealed_shards: usize,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
struct FileCursorState {
    byte_offset: u64,
    file_len: u64,
    mtime_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PersistedCursorEntry {
    path: String,
    cursor: FileCursorState,
}

#[derive(Debug, Deserialize)]
struct ExternalShardDescriptor {
    file_name: String,
    sha256: String,
}

#[derive(Debug, Deserialize)]
struct ExternalShardManifest {
    #[serde(default)]
    shards: Vec<ExternalShardDescriptor>,
}

/// Canonical deterministic `event_id` formula shared 1:1 with `HEAV3NS-MICRO`
/// (`src/domain/telemetry_projection.rs::canonical_heav3ns_event_id`).
pub fn canonical_heav3ns_event_id(
    turn_id: &str,
    frame_index: u64,
    timestamp_ms: u64,
    provider: &str,
    model: &str,
) -> String {
    let seed = format!(
        "{}:{}:{}:{}:{}",
        turn_id.trim(),
        frame_index,
        timestamp_ms,
        provider.trim(),
        model.trim()
    );
    format!("hm-{}", &sha256_hex(seed.as_bytes())[..24])
}

fn resolve_cursor_checkpoint_path(workspaces_dir: &Path) -> Option<PathBuf> {
    if let Ok(explicit) = std::env::var("MEOWACC_SYNC_CURSORS_PATH") {
        let trimmed = explicit.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    workspaces_dir
        .parent()
        .map(|root| root.join(".meowacc_sync_cursors.jsonb"))
}

fn hydrate_persisted_cursors_once(workspaces_dir: &Path) {
    let Some(ckpt_path) = resolve_cursor_checkpoint_path(workspaces_dir) else {
        return;
    };
    let Ok(bytes) = fs::read(&ckpt_path) else {
        return;
    };
    let Ok(entries) = decode_jsonb_shard::<PersistedCursorEntry>(&bytes) else {
        return;
    };
    if let Ok(mut map) = global_sync_cursors().write() {
        for item in entries {
            map.entry(PathBuf::from(item.path)).or_insert(item.cursor);
        }
    }
}

fn persist_sync_cursors(workspaces_dir: &Path) -> bool {
    let Some(ckpt_path) = resolve_cursor_checkpoint_path(workspaces_dir) else {
        return false;
    };
    let entries: Vec<PersistedCursorEntry> = {
        let Ok(map) = global_sync_cursors().read() else {
            return false;
        };
        let prefix = workspaces_dir
            .parent()
            .unwrap_or(workspaces_dir)
            .to_path_buf();
        map.iter()
            .filter(|(p, _)| p.starts_with(&prefix))
            .map(|(p, &cursor)| PersistedCursorEntry {
                path: p.to_string_lossy().to_string(),
                cursor,
            })
            .collect()
    };
    if entries.is_empty() {
        return false;
    }
    let Ok((encoded, _, _)) = encode_compressed_jsonb_shard(&entries) else {
        return false;
    };
    let tmp = ckpt_path.with_file_name(format!(
        ".meowacc_sync_cursors.jsonb.tmp.{}",
        std::process::id()
    ));
    if fs::write(&tmp, &encoded).is_ok() && fs::rename(&tmp, &ckpt_path).is_ok() {
        true
    } else {
        let _ = fs::remove_file(&tmp);
        false
    }
}

fn event_richness_score(ev: &TelemetryEvent) -> usize {
    let tools = ev.dag.tool_summaries.len() * 8;
    let ttft = usize::from(ev.execution.ttft_ms.is_some()) * 4;
    let waterfall = usize::from(ev.resolved_timing().precision.has_split()) * 4;
    let rt = usize::from(
        ev.ergonomics.direct_fast_path_hits > 0
            || ev.ergonomics.fresh_cache_hits > 0
            || ev.ergonomics.not_modified_304_hits > 0
            || ev.ergonomics.negative_cache_hits > 0
            || ev.ergonomics.single_flight_coalesced > 0
            || ev.ergonomics.subprocesses_avoided > 0
            || ev.ergonomics.origin_loads > 0,
    ) * 2;
    let reasoning = usize::from(ev.tokens.reasoning_tokens > 0) * 2;
    let exact = usize::from(ev.tokens.tokens_exact) * 2;
    let diag = usize::from(ev.diagnostics.has_any_signal()) * 2;
    let comp = usize::from(ev.tokens.compaction_triggered);
    tools + ttft + waterfall + rt + reasoning + exact + diag + comp
}

fn is_local_test_artifact_event(ev: &TelemetryEvent, is_local_provider: bool) -> bool {
    let duration_ms = ev.execution.duration_ms;
    let llm_wait_ms = ev.execution.llm_wait_ms;
    let tokens_exact = ev.tokens.tokens_exact;
    if !is_local_provider && (duration_ms < 250 || (llm_wait_ms > 0 && llm_wait_ms < 50)) {
        return true;
    }
    if duration_ms < 500 && !tokens_exact && llm_wait_ms == 0 {
        return true;
    }
    false
}

fn global_sync_cursors() -> &'static RwLock<HashMap<PathBuf, FileCursorState>> {
    static CURSORS: OnceLock<RwLock<HashMap<PathBuf, FileCursorState>>> = OnceLock::new();
    CURSORS.get_or_init(|| RwLock::new(HashMap::new()))
}

fn global_sync_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

fn file_mtime_ms(meta: &fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Resolves the `HEAV3NS-MICRO` workspaces root (`MEOWACC_HEAV3NS_WORKSPACES_DIR` or `$HOME/.heav3ns/workspaces`).
pub fn resolve_heav3ns_workspaces_dir() -> Option<PathBuf> {
    if let Ok(explicit) = std::env::var("MEOWACC_HEAV3NS_WORKSPACES_DIR") {
        let trimmed = explicit.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            return p.is_dir().then_some(p);
        }
    }
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .ok()?;
    let default_dir = PathBuf::from(home).join(".heav3ns").join("workspaces");
    default_dir.is_dir().then_some(default_dir)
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

/// Reads from `start_offset` up to the last complete `\n` boundary so partial concurrent appends
/// from an active `HEAV3NS-MICRO` turn are never dropped or corrupted.
fn read_complete_jsonl_chunk(path: &Path, start_offset: u64) -> Option<(String, u64)> {
    let mut file = File::open(path).ok()?;
    let total_len = file.metadata().ok()?.len();
    if start_offset >= total_len {
        return Some((String::new(), start_offset));
    }
    file.seek(SeekFrom::Start(start_offset)).ok()?;
    let mut buf = Vec::with_capacity((total_len - start_offset) as usize);
    file.read_to_end(&mut buf).ok()?;
    if buf.is_empty() {
        return Some((String::new(), start_offset));
    }
    // If file ends cleanly with '\n' or is a complete JSON object, advance through the whole buffer;
    // otherwise only advance through the last '\n' so an in-flight write finishes on next tick.
    let usable_len = if buf.ends_with(b"\n") || serde_json::from_slice::<Value>(&buf).is_ok() {
        buf.len()
    } else if let Some(last_nl) = buf.iter().rposition(|&b| b == b'\n') {
        last_nl + 1
    } else {
        return Some((String::new(), start_offset));
    };
    let text = String::from_utf8_lossy(&buf[..usable_len]).into_owned();
    Some((text, start_offset + usable_len as u64))
}

/// Physics-based authenticity gate rejecting local loopback mock-HTTP and in-memory
/// `ScriptedProvider` unit-test artifacts while preserving every real cloud & local turn.
fn is_local_test_artifact(v: &Value, is_local_provider: bool) -> bool {
    let duration_ms = v.get("durationMs").and_then(Value::as_u64).unwrap_or(0);
    let usage = v.get("usage");
    let tokens_exact = usage
        .and_then(|u| u.get("isExact"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let llm_wait_ms = v
        .get("orchestration")
        .and_then(|o| o.get("llmWaitMs"))
        .and_then(Value::as_u64)
        .unwrap_or(0);

    // 1. Remote cloud providers cannot execute TLS + LLM inference in < 250ms total or < 50ms llmWaitMs
    //    (loopback 127.0.0.1 mock HTTP servers in `cargo test` answer in 3-180ms).
    if !is_local_provider && (duration_ms < 250 || (llm_wait_ms > 0 && llm_wait_ms < 50)) {
        return true;
    }

    // 2. Sub-500ms non-exact turns with zero recorded LLM wait are in-memory `ScriptedProvider` tests
    //    that left `config.provider` at its default value.
    if duration_ms < 500 && !tokens_exact && llm_wait_ms == 0 {
        return true;
    }

    false
}

fn project_receipt_json_to_telemetry(
    v: &Value,
    session_hash: &str,
    factory: &RankingProviderFactory,
) -> Option<TelemetryEvent> {
    let raw_provider = v.get("provider")?.as_str()?.trim();
    let raw_model = v.get("model")?.as_str()?.trim();
    let resolved = factory.resolve_model(raw_provider, raw_model);
    let provider = resolved.provider_id.as_str();
    let model = resolved.model_id.as_str();
    let turn_id = v
        .get("turnId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("turn-0");
    let frame_index = v.get("frameIndex").and_then(Value::as_u64).unwrap_or(1);
    let timestamp_ms = v.get("timestampMs").and_then(Value::as_u64).unwrap_or(0);
    if timestamp_ms == 0 {
        return None;
    }

    let event_id = canonical_heav3ns_event_id(turn_id, frame_index, timestamp_ms, provider, model);

    let outcome = match v
        .get("outcome")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "completed" | "ok" | "success" => TurnOutcome::Completed,
        "cancelled" | "canceled" => TurnOutcome::Cancelled,
        "deferred" => TurnOutcome::Deferred,
        "rolled_back" | "rollback" => TurnOutcome::RolledBack,
        _ => TurnOutcome::Failed,
    };

    let posture = match v
        .get("posture")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "ask" => PostureKind::Ask,
        "auto" | "full_auto" | "autonomous" | "auto_review" => PostureKind::Auto,
        _ => PostureKind::AcceptEdits,
    };

    let duration_ms = v.get("durationMs").and_then(Value::as_u64).unwrap_or(0);
    let orch = v.get("orchestration");
    let llm_rounds = orch
        .and_then(|o| o.get("llmRounds"))
        .and_then(Value::as_u64)
        .unwrap_or(1)
        .max(1) as usize;
    let llm_wait_ms = orch
        .and_then(|o| o.get("llmWaitMs"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let tool_exec_ms = orch
        .and_then(|o| o.get("toolExecMs"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let cas_ms = orch
        .and_then(|o| o.get("casMs"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let parallel_tool_rounds = orch
        .and_then(|o| o.get("parallelToolRounds"))
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let max_parallel_tools = orch
        .and_then(|o| o.get("maxParallelTools"))
        .and_then(Value::as_u64)
        .unwrap_or(1)
        .max(1) as usize;
    let coalesced_reads = orch
        .and_then(|o| o.get("coalescedReads"))
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let retries = orch
        .and_then(|o| o.get("retries"))
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let ttft_ms = orch.and_then(|o| o.get("ttftMs")).and_then(Value::as_u64);
    let serialized_edges = orch
        .and_then(|o| o.get("serializedEdges"))
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;

    let usage = v.get("usage");
    let prompt_tokens = usage
        .and_then(|u| u.get("promptTokens"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let completion_tokens = usage
        .and_then(|u| u.get("completionTokens"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let reasoning_tokens = usage
        .and_then(|u| u.get("reasoningTokens"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let raw_cached = usage
        .and_then(|u| u.get("cachedPromptTokens"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let cached_prompt_tokens = if prompt_tokens > 0 {
        raw_cached.min(prompt_tokens)
    } else {
        0
    };
    let raw_cache_creation = usage
        .and_then(|u| {
            u.get("cacheCreationTokens")
                .or_else(|| u.get("cache_creation_tokens"))
        })
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let cache_creation_tokens = if prompt_tokens > 0 {
        raw_cache_creation.min(prompt_tokens)
    } else {
        0
    };
    let tokens_exact = usage
        .and_then(|u| u.get("isExact"))
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let billing_kind = match v
        .get("billingKind")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "metered" => BillingKind::Metered,
        "local_no_bill" | "free" => BillingKind::LocalNoBill,
        "subscription" => BillingKind::Subscription,
        _ => match resolved.default_billing_kind {
            BillingKind::LocalNoBill => BillingKind::LocalNoBill,
            BillingKind::Subscription => BillingKind::Subscription,
            _ => BillingKind::Unknown,
        },
    };

    let estimated_usd = if billing_kind == BillingKind::Metered {
        v.get("estimatedUsd")
            .or_else(|| v.get("estimated_usd"))
            .and_then(Value::as_f64)
            .filter(|u| u.is_finite() && *u >= 0.0)
            .or_else(|| {
                v.get("billingDisplay")
                    .and_then(Value::as_str)
                    .and_then(parse_usd_display)
            })
    } else {
        None
    };

    let prefix_status = match v
        .get("prefixStatus")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        s if s.starts_with("drift") => PrefixStabilityKind::Drift,
        s if s.starts_with("repin") => PrefixStabilityKind::Repinned,
        "stable" => PrefixStabilityKind::Stable,
        _ => PrefixStabilityKind::PinnedInitial,
    };

    // Pure structural diff & command counts — NEVER touch paths, commands, or approval text.
    let file_changes = v.get("fileChanges").and_then(Value::as_array);
    let files_changed_count = file_changes.map(Vec::len).unwrap_or(0);
    let lines_added: usize = file_changes
        .map(|arr| {
            arr.iter()
                .filter_map(|fc| fc.get("linesAdded").and_then(Value::as_u64))
                .sum::<u64>() as usize
        })
        .unwrap_or(0);
    let lines_removed: usize = file_changes
        .map(|arr| {
            arr.iter()
                .filter_map(|fc| fc.get("linesRemoved").and_then(Value::as_u64))
                .sum::<u64>() as usize
        })
        .unwrap_or(0);

    let commands = v.get("commands").and_then(Value::as_array);
    let commands_run = commands.map(Vec::len).unwrap_or(0);
    let commands_sandboxed = commands
        .map(|arr| {
            arr.iter()
                .filter(|c| c.get("sandboxed").and_then(Value::as_bool).unwrap_or(false))
                .count()
        })
        .unwrap_or(0);
    let commands_failed = commands
        .map(|arr| {
            arr.iter()
                .filter(|c| {
                    let o = c.get("outcome").and_then(Value::as_str).unwrap_or("");
                    !o.eq_ignore_ascii_case("ok") && !o.eq_ignore_ascii_case("success")
                })
                .count()
        })
        .unwrap_or(0);

    let approvals = v.get("approvals").and_then(Value::as_array);
    let approvals_requested = approvals.map(Vec::len).unwrap_or(0);
    let approvals_denied = approvals
        .map(|arr| {
            arr.iter()
                .filter(|a| {
                    a.as_str()
                        .map(|s| {
                            let l = s.to_ascii_lowercase();
                            l.contains("deny") || l.contains("denied")
                        })
                        .unwrap_or(false)
                })
                .count()
        })
        .unwrap_or(0);
    let approvals_granted = approvals_requested.saturating_sub(approvals_denied);

    let ci_gate = v.get("ciGate").filter(|g| g.is_object());
    let ci_gate_ran = ci_gate.is_some();
    let ci_gate_passed = ci_gate
        .and_then(|g| g.get("passed"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let ci_gate_blocking_count = ci_gate
        .and_then(|g| g.get("blockingCount"))
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let ci_gate_duration_ms = ci_gate
        .and_then(|g| g.get("durationMs"))
        .and_then(Value::as_u64)
        .unwrap_or(0);

    let tools_run = v.get("toolsRun").and_then(Value::as_u64).unwrap_or(0) as usize;

    // Infer real HEAV3NS-MICRO workflow TurnKind from structural signals
    let turn_kind = if ci_gate_ran || commands_failed > 0 || retries > 0 {
        TurnKind::Repair
    } else if files_changed_count == 0 && commands_run == 0 && tools_run > 0 {
        TurnKind::Inspect
    } else if posture == PostureKind::Auto && llm_rounds >= 3 {
        TurnKind::Autonomous
    } else {
        TurnKind::Interactive
    };

    // Derive realistic model-wait fallback when older receipts recorded durationMs without orchestration.llmWaitMs
    let effective_llm_wait_ms = if llm_wait_ms > 0 {
        llm_wait_ms
    } else {
        duration_ms.saturating_sub(tool_exec_ms.saturating_add(cas_ms))
    };

    let provider_credit = ProviderCreditTelemetry {
        rate_limit_hits: orch
            .and_then(|o| o.get("rateLimitHits"))
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize,
        server_error_hits: orch
            .and_then(|o| o.get("serverErrorHits"))
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize,
        timeout_hits: orch
            .and_then(|o| o.get("timeoutHits"))
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize,
        network_error_hits: orch
            .and_then(|o| o.get("networkErrorHits"))
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize,
        budget_error_hits: orch
            .and_then(|o| o.get("budgetErrorHits"))
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize,
        contract_error_hits: orch
            .and_then(|o| o.get("contractErrorHits"))
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize,
        auth_error_hits: orch
            .and_then(|o| o.get("authErrorHits"))
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize,
        fallback_model_triggered: orch
            .and_then(|o| o.get("fallbackModelTriggered"))
            .and_then(Value::as_bool)
            .unwrap_or(false),
        provider_failover_triggered: orch
            .and_then(|o| o.get("providerFailoverTriggered"))
            .and_then(Value::as_bool)
            .unwrap_or(false),
        failed_primary_provider: orch
            .and_then(|o| o.get("failedPrimaryProvider"))
            .and_then(Value::as_str)
            .map(|s| factory.normalize_provider_id(s))
            .filter(|s| {
                !s.is_empty()
                    && s.len() <= 64
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
            }),
        backoff_wait_ms: orch
            .and_then(|o| o.get("backoffWaitMs"))
            .and_then(Value::as_u64)
            .unwrap_or(0),
        min_round_llm_ms: orch
            .and_then(|o| o.get("minRoundLlmMs"))
            .and_then(Value::as_u64)
            .unwrap_or(0),
        max_round_llm_ms: orch
            .and_then(|o| o.get("maxRoundLlmMs"))
            .and_then(Value::as_u64)
            .unwrap_or(0),
        last_http_status: orch
            .and_then(|o| o.get("lastHttpStatus"))
            .and_then(Value::as_u64)
            .and_then(|s| u16::try_from(s).ok())
            .filter(|s| (100..=599).contains(s)),
        last_error_category: orch
            .and_then(|o| o.get("lastErrorCategory"))
            .and_then(Value::as_str)
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| {
                !s.is_empty()
                    && s.len() <= 40
                    && s.bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
            }),
    };

    let dispatch_ms = orch
        .and_then(|o| o.get("dispatchMs").or_else(|| o.get("dispatch_ms")))
        .and_then(Value::as_u64);
    let orchestration_ms = orch
        .and_then(|o| {
            o.get("orchestrationMs")
                .or_else(|| o.get("orchestration_ms"))
        })
        .and_then(Value::as_u64);
    let local_overhead_ms = orch
        .and_then(|o| {
            o.get("localOverheadMs")
                .or_else(|| o.get("local_overhead_ms"))
        })
        .and_then(Value::as_u64);
    let approval_wait_ms = orch
        .and_then(|o| {
            o.get("approvalWaitMs")
                .or_else(|| o.get("approval_wait_ms"))
        })
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let provider_stream_ms = orch
        .and_then(|o| {
            o.get("providerStreamMs")
                .or_else(|| o.get("provider_stream_ms"))
        })
        .and_then(Value::as_u64);
    let network_rtt_ms = orch
        .and_then(|o| o.get("networkRttMs").or_else(|| o.get("network_rtt_ms")))
        .and_then(Value::as_u64);
    let streaming = orch
        .and_then(|o| o.get("streaming"))
        .and_then(Value::as_bool);
    let timing_precision = if dispatch_ms.is_some()
        || orchestration_ms.is_some()
        || local_overhead_ms.is_some()
    {
        TimingPrecision::FullWaterfall
    } else if effective_llm_wait_ms > 0 || tool_exec_ms > 0 || cas_ms > 0 || approval_wait_ms > 0 {
        TimingPrecision::PartialSplit
    } else {
        TimingPrecision::E2eOnly
    };

    Some(TelemetryEvent {
        schema: TELEMETRY_SCHEMA_V2.to_string(),
        event_id,
        turn_id: turn_id.chars().take(64).collect(),
        frame_index,
        timestamp_ms,
        provider: provider.chars().take(64).collect(),
        model: model.chars().take(64).collect(),
        harness: "meowacc".to_string(),
        harness_version: "16.4.9".to_string(),
        classification_source: "native_glxb".to_string(),
        provider_inference_source: "explicit_provider".to_string(),
        runtime_version: "heav3ns-micro".to_string(),
        app_version: "16.4.9".to_string(),
        arch: std::env::consts::ARCH.to_string(),
        os_family: std::env::consts::OS.to_string(),
        client_install_hash: "heav3ns-local".to_string(),
        session_hash: session_hash.to_string(),
        privacy_class: "structural_only".to_string(),
        execution: ExecutionFlowMetrics {
            outcome,
            turn_kind,
            duration_ms,
            ttft_ms,
            llm_rounds,
            llm_wait_ms: effective_llm_wait_ms,
            tool_exec_ms,
            cas_ms,
            approval_wait_ms,
            timing_precision,
            dispatch_ms,
            orchestration_ms,
            local_overhead_ms,
            provider_stream_ms,
            network_rtt_ms,
            streaming,
        },
        dag: DagAndToolsMetrics {
            tools_run,
            parallel_tool_rounds,
            max_parallel_tools,
            coalesced_reads,
            serialized_edges,
            retries,
            tool_summaries: Vec::new(),
        },
        tokens: TokenAndCacheMetrics {
            prompt_tokens,
            cached_prompt_tokens,
            cache_creation_tokens,
            completion_tokens,
            reasoning_tokens,
            tokens_exact,
            billing_kind,
            estimated_usd,
            prefix_status,
            compaction_triggered: false,
            compaction_input_tokens: 0,
            compaction_output_tokens: 0,
        },
        ergonomics: ErgonomicsMetrics {
            posture,
            approvals_requested,
            approvals_granted,
            approvals_denied,
            stale_file_saves: 0,
            read_before_write_guards: 0,
            direct_fast_path_hits: 0,
            fresh_cache_hits: 0,
            not_modified_304_hits: 0,
            negative_cache_hits: 0,
            single_flight_coalesced: 0,
            subprocesses_avoided: 0,
            origin_loads: 0,
            lane_rejections: 0,
            active_pods: 0,
        },
        safety: SafetyAndOutcomeMetrics {
            files_changed_count,
            lines_added,
            lines_removed,
            cas_snapshot_created: v.get("snapshotAfter").and_then(Value::as_str).is_some(),
            cas_undo_invoked: outcome == TurnOutcome::RolledBack,
            commands_run,
            commands_sandboxed,
            commands_failed,
            ci_gate_ran,
            ci_gate_passed,
            ci_gate_blocking_count,
            ci_gate_duration_ms,
        },
        provider_credit,
        diagnostics: extract_receipt_diagnostics(v, orch, outcome, duration_ms),
    })
}

fn extract_receipt_diagnostics(
    v: &Value,
    orch: Option<&Value>,
    outcome: TurnOutcome,
    duration_ms: u64,
) -> SessionDiagnosticsTelemetry {
    let diag = v.get("diagnostics").filter(|d| d.is_object());
    let session_active_ms = diag
        .and_then(|d| d.get("sessionActiveMs"))
        .and_then(Value::as_u64)
        .unwrap_or(duration_ms);
    let session_idle_ms = diag
        .and_then(|d| d.get("sessionIdleMs"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let session_started_at_ms = diag
        .and_then(|d| d.get("sessionStartedAtMs"))
        .and_then(Value::as_u64);
    let session_ended_at_ms = diag
        .and_then(|d| d.get("sessionEndedAtMs"))
        .and_then(Value::as_u64);

    let session_status = match diag
        .and_then(|d| d.get("sessionStatus"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "crashed" => SessionLifecycleStatus::Crashed,
        "aborted" | "cancelled" => SessionLifecycleStatus::Aborted,
        "timed_out" | "timeout" => SessionLifecycleStatus::TimedOut,
        "completed" => SessionLifecycleStatus::Completed,
        _ => match outcome {
            TurnOutcome::Failed => SessionLifecycleStatus::Crashed,
            TurnOutcome::Cancelled => SessionLifecycleStatus::Aborted,
            TurnOutcome::Completed => SessionLifecycleStatus::Completed,
            _ => SessionLifecycleStatus::Active,
        },
    };

    let crash = diag
        .and_then(|d| d.get("crash"))
        .filter(|c| c.is_object())
        .map(|c| SessionCrashReport {
            stage: c
                .get("stage")
                .and_then(Value::as_str)
                .map(CrashStage::from_token)
                .unwrap_or(CrashStage::Unknown),
            component: c
                .get("component")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_string())
                .filter(|s| {
                    !s.is_empty()
                        && s.len() <= 64
                        && s.bytes().all(|b| {
                            b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':')
                        })
                }),
            signal: c
                .get("signal")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_string())
                .filter(|s| {
                    !s.is_empty()
                        && s.len() <= 64
                        && s.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
                }),
            error_code: c
                .get("errorCode")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_ascii_uppercase())
                .filter(|s| {
                    !s.is_empty()
                        && s.len() <= 48
                        && s.bytes().all(|b| {
                            b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':')
                        })
                }),
            fatal: c.get("fatal").and_then(Value::as_bool).unwrap_or(true),
            recovered_via: c
                .get("recoveredVia")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_string())
                .filter(|s| {
                    !s.is_empty()
                        && s.len() <= 48
                        && s.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
                }),
        });

    let mut error_codes = Vec::new();
    if let Some(arr) = diag
        .and_then(|d| d.get("errorCodes"))
        .and_then(Value::as_array)
    {
        for item in arr.iter().take(16) {
            if let Some(code) = item
                .get("code")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_ascii_uppercase())
                .filter(|s| {
                    !s.is_empty()
                        && s.len() <= 48
                        && s.bytes().all(|b| {
                            b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':')
                        })
                })
            {
                error_codes.push(TelemetryErrorCode {
                    code,
                    source: ErrorCodeSource::Unknown,
                    severity: ErrorSeverity::Medium,
                    stage: item
                        .get("stage")
                        .and_then(Value::as_str)
                        .map(CrashStage::from_token)
                        .unwrap_or(CrashStage::Unknown),
                    http_status: item
                        .get("httpStatus")
                        .and_then(Value::as_u64)
                        .and_then(|s| u16::try_from(s).ok())
                        .filter(|s| (100..=599).contains(s)),
                    exit_code: item
                        .get("exitCode")
                        .and_then(Value::as_i64)
                        .and_then(|e| i32::try_from(e).ok()),
                    retryable: item
                        .get("retryable")
                        .and_then(Value::as_bool)
                        .unwrap_or(true),
                    count: item
                        .get("count")
                        .and_then(Value::as_u64)
                        .unwrap_or(1)
                        .clamp(1, 10_000) as u32,
                });
            }
        }
    }
    if error_codes.is_empty() {
        if let Some(code_str) = orch
            .and_then(|o| o.get("lastErrorCode"))
            .and_then(Value::as_str)
            .map(|s| s.trim().to_ascii_uppercase())
            .filter(|s| {
                !s.is_empty()
                    && s.len() <= 48
                    && s.bytes().all(|b| {
                        b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':')
                    })
            })
        {
            error_codes.push(TelemetryErrorCode {
                code: code_str,
                source: ErrorCodeSource::Provider,
                severity: ErrorSeverity::Medium,
                stage: CrashStage::ProviderTransport,
                http_status: orch
                    .and_then(|o| o.get("lastHttpStatus"))
                    .and_then(Value::as_u64)
                    .and_then(|s| u16::try_from(s).ok())
                    .filter(|s| (100..=599).contains(s)),
                exit_code: None,
                retryable: true,
                count: 1,
            });
        }
    }

    SessionDiagnosticsTelemetry {
        session_started_at_ms,
        session_ended_at_ms,
        session_active_ms,
        session_idle_ms,
        session_status,
        crash,
        error_codes,
    }
}

fn parse_usd_display(raw: &str) -> Option<f64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let idx = trimmed.find('$')?;
    let after = &trimmed[idx + 1..];
    let num_str: String = after
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    if num_str.is_empty() {
        return None;
    }
    let val = num_str.parse::<f64>().ok()?;
    (val.is_finite() && val >= 0.0).then_some(val)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::TelemetryKernelConfig;
    use crate::infrastructure::{D1Ledger, R2ObjectStore};
    use std::sync::Arc;
    use tempfile::TempDir;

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

        // Second sync with unchanged file skips reading in O(1)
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
        use crate::domain::ToolMetricSummary;

        let dir = TempDir::new().unwrap();
        let ws = dir.path().join("workspaces").join("ws-dual");
        let shards_dir = dir.path().join("telemetry_shards");
        fs::create_dir_all(&ws).unwrap();
        fs::create_dir_all(&shards_dir).unwrap();

        let ts = 1_766_000_000_000u64;
        // 1. Bare turn in `receipts.jsonl` (no toolSummaries, no ttftMs)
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

        // 2. Rich `TelemetryShipper` frame for the EXACT SAME turn in `telemetry_shards/shard_0000.jsonb`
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

        // 3. Corrupt/tampered shard_0001.jsonb whose SHA-256 mismatches manifest.jsonb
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
        // Same turn present in BOTH receipts.jsonl AND shard_0000.jsonb must be coalesced into 1 turn!
        assert_eq!(r1.accepted, 1);
        assert_eq!(r1.canonical_dedup_coalesced, 1);
        assert_eq!(r1.glxb_shards_verified, 1);
        assert_eq!(r1.corrupt_shards_skipped, 1);
        assert!(r1.cursor_checkpoint_persisted);

        // Rich TelemetryShipper fields (ttft_ms + tool_summaries) must have won over bare receipt!
        let summary = kernel.summary();
        assert_eq!(summary.total_turns, 1);
        assert_eq!(summary.ttft_latency.p50_ms, 410);
        assert_eq!(summary.top_tools.len(), 1);
        assert_eq!(summary.top_tools[0].name, "view_file");

        // Simulate restart: wipe RAM cursors and sync incrementally — must hydrate from `.meowacc_sync_cursors.jsonb`
        if let Ok(mut map) = global_sync_cursors().write() {
            map.retain(|p, _| !p.starts_with(dir.path()));
        }
        let r2 = sync_heav3ns_receipts_from_dir(&dir.path().join("workspaces"), &kernel).unwrap();
        assert!(r2.incremental_mode);
        assert_eq!(r2.receipt_files_scanned, 0);
        assert!(r2.files_unchanged_skipped >= 2);
    }
}
