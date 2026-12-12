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

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};
use std::time::{Instant, UNIX_EPOCH};

use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::TelemetryKernel;
use crate::domain::{
    decode_jsonb_shard, BillingKind, DagAndToolsMetrics, ErgonomicsMetrics, ExecutionFlowMetrics,
    Heav3nsSyncDiagnostics, PostureKind, PrefixStabilityKind, RankingProviderFactory,
    SafetyAndOutcomeMetrics, StudioError, TelemetryEvent, TokenAndCacheMetrics, TurnKind,
    TurnOutcome, TELEMETRY_SCHEMA_V2,
};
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
    pub skipped_placeholders: usize,
    pub skipped_test_artifacts: usize,
    pub accepted: usize,
    pub deduplicated: usize,
    pub rejected_privacy: usize,
    pub rejected_invalid: usize,
    pub sealed_shards: usize,
}

#[derive(Debug, Clone, Copy, Default)]
struct FileCursorState {
    byte_offset: u64,
    file_len: u64,
    mtime_ms: u64,
}

fn global_sync_cursors() -> &'static RwLock<HashMap<PathBuf, FileCursorState>> {
    static CURSORS: OnceLock<RwLock<HashMap<PathBuf, FileCursorState>>> = OnceLock::new();
    CURSORS.get_or_init(|| RwLock::new(HashMap::new()))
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
    let use_incremental = kernel.summary().total_turns > 0;
    sync_heav3ns_receipts_inner(workspaces_dir, kernel, use_incremental)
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
    let started = Instant::now();
    let mut report = Heav3nsSyncReport {
        workspaces_dir: workspaces_dir.display().to_string(),
        incremental_mode: incremental,
        ..Default::default()
    };

    if !workspaces_dir.is_dir() {
        return Ok(report);
    }

    let entries = fs::read_dir(workspaces_dir).map_err(|e| {
        StudioError::StorageError(format!(
            "read heav3ns workspaces dir '{}' failed: {e}",
            workspaces_dir.display()
        ))
    })?;

    let factory = kernel.provider_factory();
    let mut events: Vec<TelemetryEvent> = Vec::new();
    let mut cursor_updates: Vec<(PathBuf, FileCursorState)> = Vec::new();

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
                events.push(ev);
            }
        }
    }

    // Also ingest sibling `~/.heav3ns/telemetry_shards/*.jsonb` (GLXB compressed shards from HEAV3NS-MICRO)
    // and legacy `~/.heav3ns/telemetry_spool.jsonl` if present.
    if let Some(heav3ns_root) = workspaces_dir.parent() {
        let shards_dir = heav3ns_root.join("telemetry_shards");
        if shards_dir.is_dir() {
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
                    if let Ok(bytes) = fs::read(&sp) {
                        cursor_updates.push((
                            sp,
                            FileCursorState {
                                byte_offset: meta.len(),
                                file_len: meta.len(),
                                mtime_ms,
                            },
                        ));
                        if let Ok(shard_events) = decode_jsonb_shard::<TelemetryEvent>(&bytes) {
                            for ev in shard_events {
                                if factory.is_placeholder(&ev.provider, &ev.model) {
                                    report.skipped_placeholders += 1;
                                    continue;
                                }
                                report.spool_events_ingested += 1;
                                events.push(ev);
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
                            if let Ok(ev) = serde_json::from_str::<TelemetryEvent>(trimmed) {
                                if factory.is_placeholder(&ev.provider, &ev.model) {
                                    report.skipped_placeholders += 1;
                                    continue;
                                }
                                report.spool_events_ingested += 1;
                                events.push(ev);
                            }
                        }
                    }
                }
            }
        }
    }

    if let Ok(mut map) = global_sync_cursors().write() {
        for (path, state) in cursor_updates {
            map.insert(path, state);
        }
    }

    if !events.is_empty() {
        // Ingest in chronological order so trend buckets & moving windows stay well-ordered.
        events.sort_by_key(|e| e.timestamp_ms);
        let batch = kernel.ingest_batch(events);
        report.accepted = batch.accepted;
        report.deduplicated = batch.deduplicated;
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

    let seed = format!("{session_hash}:{turn_id}:{frame_index}:{timestamp_ms}:{provider}:{model}");
    let event_id = format!("hm-{}", &sha256_hex(seed.as_bytes())[..24]);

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
        v.get("billingDisplay")
            .and_then(Value::as_str)
            .and_then(parse_usd_display)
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

    Some(TelemetryEvent {
        schema: TELEMETRY_SCHEMA_V2.to_string(),
        event_id,
        turn_id: turn_id.chars().take(64).collect(),
        frame_index,
        timestamp_ms,
        provider: provider.chars().take(64).collect(),
        model: model.chars().take(64).collect(),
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
            ttft_ms: None,
            llm_rounds,
            llm_wait_ms: effective_llm_wait_ms,
            tool_exec_ms,
            cas_ms,
            approval_wait_ms: 0,
        },
        dag: DagAndToolsMetrics {
            tools_run,
            parallel_tool_rounds,
            max_parallel_tools,
            coalesced_reads,
            serialized_edges: 0,
            retries,
            tool_summaries: Vec::new(),
        },
        tokens: TokenAndCacheMetrics {
            prompt_tokens,
            cached_prompt_tokens,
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
    })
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
    }
}
