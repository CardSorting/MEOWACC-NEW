// [LAYER: INFRASTRUCTURE]
//! Bounded async Cloudflare D1 WAL mirroring with lag tracking, durable unresolved dead-letter
//! journal (`d1_mirror_unresolved.jsonl`), monotonic checkpointing (`d1_mirror_checkpoint.seq`),
//! smart table-level batch parallelization, and serialized idempotent replay reconciliation
//! (exact `GALXAI-NEW-main/src/infrastructure/ledger_d1_mirror.rs` strategy).

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::StudioError;
use crate::infrastructure::cloudflare_d1::CloudflareD1Client;
use crate::infrastructure::ledger_wal::{now_ms_utc, PersistenceMetrics};

const DEFAULT_D1_MIRROR_QUEUE_CAP: usize = 2048;
const MAX_UNRESOLVED_MIRROR_BATCHES: usize = 4096;

#[derive(Debug, Clone)]
pub(crate) struct MirrorBatchItem {
    pub seq: u64,
    pub stmts: Vec<(String, Vec<serde_json::Value>)>,
}

/// Durably journaled failed or queue-saturated D1 SQL batch awaiting idempotent replay.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnresolvedMirrorBatch {
    pub seq: u64,
    pub reason: String,
    pub stmts: Vec<(String, Vec<serde_json::Value>)>,
}

#[derive(Debug)]
pub(crate) struct D1MirrorState {
    pub unresolved: Mutex<VecDeque<UnresolvedMirrorBatch>>,
    pub journal_path: Mutex<Option<PathBuf>>,
    pub checkpoint_path: Mutex<Option<PathBuf>>,
    pub replay_lock: tokio::sync::Mutex<()>,
    pub last_hydration_errors: Mutex<Vec<String>>,
    pub last_backfill_errors: Mutex<Vec<String>>,
}

impl Default for D1MirrorState {
    fn default() -> Self {
        Self {
            unresolved: Mutex::new(VecDeque::new()),
            journal_path: Mutex::new(None),
            checkpoint_path: Mutex::new(None),
            replay_lock: tokio::sync::Mutex::new(()),
            last_hydration_errors: Mutex::new(Vec::new()),
            last_backfill_errors: Mutex::new(Vec::new()),
        }
    }
}

impl D1MirrorState {
    pub(crate) fn configure_dir(&self, dir: &Path, metrics: &PersistenceMetrics) {
        let j_path = dir.join("d1_mirror_unresolved.jsonl");
        let c_path = dir.join("d1_mirror_checkpoint.seq");
        *self.journal_path.lock().unwrap_or_else(|p| p.into_inner()) = Some(j_path.clone());
        *self
            .checkpoint_path
            .lock()
            .unwrap_or_else(|p| p.into_inner()) = Some(c_path.clone());

        if let Ok(raw_ckpt) = fs::read_to_string(&c_path) {
            if let Ok(seq) = raw_ckpt.trim().parse::<u64>() {
                advance_mirrored_seq(metrics, seq);
            }
        }

        if j_path.exists() {
            if let Ok(raw) = fs::read(&j_path) {
                let complete_end = match raw.iter().rposition(|&b| b == b'\n') {
                    Some(pos) => pos + 1,
                    None => 0,
                };
                if complete_end < raw.len() {
                    if let Ok(f) = OpenOptions::new().write(true).open(&j_path) {
                        let _ = f.set_len(complete_end as u64);
                    }
                }
                let mut dedup: BTreeMap<u64, UnresolvedMirrorBatch> = BTreeMap::new();
                for line in raw[..complete_end].split(|&b| b == b'\n') {
                    let Ok(s) = std::str::from_utf8(line) else {
                        continue;
                    };
                    let trimmed = s.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    if let Ok(batch) = serde_json::from_str::<UnresolvedMirrorBatch>(trimmed) {
                        dedup.insert(batch.seq, batch);
                    }
                }
                let mut guard = self.unresolved.lock().unwrap_or_else(|p| p.into_inner());
                guard.clear();
                for (_, batch) in dedup {
                    if guard.len() >= MAX_UNRESOLVED_MIRROR_BATCHES {
                        guard.pop_front();
                    }
                    guard.push_back(batch);
                }
            }
        }
    }

    pub(crate) fn push_unresolved(&self, batch: UnresolvedMirrorBatch) {
        if let Some(ref j_path) = *self.journal_path.lock().unwrap_or_else(|p| p.into_inner()) {
            if let Ok(mut line) = serde_json::to_vec(&batch) {
                line.push(b'\n');
                if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(j_path) {
                    if f.write_all(&line).is_ok() {
                        let _ = f.sync_data();
                    }
                }
            }
        }
        let mut guard = self.unresolved.lock().unwrap_or_else(|p| p.into_inner());
        if !guard.iter().any(|existing| existing.seq == batch.seq) {
            if guard.len() >= MAX_UNRESOLVED_MIRROR_BATCHES {
                guard.pop_front();
            }
            guard.push_back(batch);
        }
    }

    pub(crate) fn persist_remaining_journal(&self, remaining: &[UnresolvedMirrorBatch]) {
        let Some(ref j_path) = *self.journal_path.lock().unwrap_or_else(|p| p.into_inner()) else {
            return;
        };
        let tmp = j_path.with_file_name(format!(
            "d1_mirror_unresolved.jsonl.tmp.{}",
            Uuid::new_v4().simple()
        ));
        let mut buf = Vec::new();
        for b in remaining {
            if serde_json::to_writer(&mut buf, b).is_ok() {
                buf.push(b'\n');
            }
        }
        if fs::File::create(&tmp)
            .and_then(|mut f| {
                f.write_all(&buf)?;
                f.sync_data()
            })
            .is_ok()
        {
            if fs::rename(&tmp, j_path).is_err() {
                let _ = fs::remove_file(&tmp);
            }
        } else {
            let _ = fs::remove_file(&tmp);
        }
    }

    pub(crate) fn persist_checkpoint(&self, seq: u64) {
        if seq == 0 {
            return;
        }
        let Some(ref c_path) = *self
            .checkpoint_path
            .lock()
            .unwrap_or_else(|p| p.into_inner())
        else {
            return;
        };
        let tmp = c_path.with_file_name(format!(
            "d1_mirror_checkpoint.seq.tmp.{}",
            Uuid::new_v4().simple()
        ));
        if fs::File::create(&tmp)
            .and_then(|mut f| {
                f.write_all(seq.to_string().as_bytes())?;
                f.sync_data()
            })
            .is_ok()
        {
            if fs::rename(&tmp, c_path).is_err() {
                let _ = fs::remove_file(&tmp);
            }
        } else {
            let _ = fs::remove_file(&tmp);
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.unresolved
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .len()
    }

    pub(crate) fn oldest_seq(&self) -> Option<u64> {
        self.unresolved
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .iter()
            .map(|b| b.seq)
            .min()
    }

    pub(crate) fn recent_mirror_errors(&self, limit: usize) -> Vec<String> {
        self.unresolved
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .iter()
            .rev()
            .take(limit)
            .map(|b| format!("seq={}: {}", b.seq, b.reason))
            .collect()
    }

    pub(crate) fn set_hydration_errors(&self, mut errors: Vec<String>) {
        errors.truncate(32);
        *self
            .last_hydration_errors
            .lock()
            .unwrap_or_else(|p| p.into_inner()) = errors;
    }

    pub(crate) fn hydration_errors(&self) -> Vec<String> {
        self.last_hydration_errors
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    pub(crate) fn set_backfill_errors(&self, mut errors: Vec<String>) {
        errors.truncate(32);
        *self
            .last_backfill_errors
            .lock()
            .unwrap_or_else(|p| p.into_inner()) = errors;
    }

    pub(crate) fn backfill_errors(&self) -> Vec<String> {
        self.last_backfill_errors
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }
}

fn is_transient_d1_error(err: &StudioError) -> bool {
    let msg = err.to_string().to_ascii_lowercase();
    !msg.contains("syntax")
        && !msg.contains("constraint")
        && !msg.contains("no such table")
        && !msg.contains("400")
        && !msg.contains("401")
        && !msg.contains("403")
}

async fn query_with_retry(
    client: &CloudflareD1Client,
    sql: &str,
    params: &[serde_json::Value],
    metrics: &PersistenceMetrics,
) -> Result<(), String> {
    for attempt in 0..3 {
        match client.query(sql, params.to_vec()).await {
            Ok(_) => return Ok(()),
            Err(err) if attempt < 2 && is_transient_d1_error(&err) => {
                metrics.d1_mirror_retries.fetch_add(1, Ordering::Relaxed);
                let ms = if attempt == 0 { 50 } else { 150 };
                tokio::time::sleep(Duration::from_millis(ms)).await;
            }
            Err(err) => {
                metrics.d1_mirror_failures.fetch_add(1, Ordering::Relaxed);
                return Err(err.to_string());
            }
        }
    }
    Err("D1 mirror retry budget exhausted".to_string())
}

pub(crate) fn advance_mirrored_seq(metrics: &PersistenceMetrics, seq: u64) {
    if seq == 0 {
        return;
    }
    let mut current = metrics.mirrored_seq.load(Ordering::Acquire);
    while seq > current {
        match metrics.mirrored_seq.compare_exchange_weak(
            current,
            seq,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) => break,
            Err(actual) => current = actual,
        }
    }
}

fn d1_target_table(sql: &str) -> Option<&str> {
    let mut words = sql.split_whitespace();
    let first = words.next()?;
    let raw = if first.eq_ignore_ascii_case("INSERT") {
        words.find(|w| w.eq_ignore_ascii_case("INTO"))?;
        words.next()?
    } else if first.eq_ignore_ascii_case("UPDATE") {
        let next = words.next()?;
        if next.eq_ignore_ascii_case("OR") {
            let _conflict = words.next()?;
            words.next()?
        } else {
            next
        }
    } else if first.eq_ignore_ascii_case("DELETE") {
        words.find(|w| w.eq_ignore_ascii_case("FROM"))?;
        words.next()?
    } else {
        return None;
    };
    let table = raw
        .split('(')
        .next()
        .unwrap_or(raw)
        .trim_matches(|c| matches!(c, '"' | '`'));
    (!table.is_empty()).then_some(table)
}

/// Returns true when every statement in `batch` writes to a distinct, non-parent SQL table,
/// allowing concurrent HTTP dispatch via `join_all` without foreign-key ordering hazards.
pub(crate) fn can_parallelize_d1_batch(batch: &[(String, Vec<serde_json::Value>)]) -> bool {
    if batch.len() <= 1 {
        return false;
    }
    let mut seen = HashSet::with_capacity(batch.len());
    for (sql, _) in batch {
        let Some(table) = d1_target_table(sql) else {
            return false;
        };
        if matches!(
            table,
            "user_accounts" | "org_accounts" | "ranking_publication_snapshots"
        ) || !seen.insert(table)
        {
            return false;
        }
    }
    true
}

pub(crate) async fn execute_mirror_batch(
    client: &CloudflareD1Client,
    batch: Vec<(String, Vec<serde_json::Value>)>,
    metrics: &PersistenceMetrics,
) -> Result<(), (String, Vec<(String, Vec<serde_json::Value>)>)> {
    if can_parallelize_d1_batch(&batch) {
        let mut failed_stmts = Vec::new();
        let mut last_err = String::new();
        let results =
            futures_util::future::join_all(batch.into_iter().map(|(sql, params)| async move {
                let res = query_with_retry(client, &sql, &params, metrics).await;
                (sql, params, res)
            }))
            .await;
        for (sql, params, res) in results {
            if let Err(err) = res {
                last_err = err;
                failed_stmts.push((sql, params));
            }
        }
        if failed_stmts.is_empty() {
            Ok(())
        } else {
            Err((last_err, failed_stmts))
        }
    } else {
        let mut iter = batch.into_iter();
        while let Some((sql, params)) = iter.next() {
            if let Err(err) = query_with_retry(client, &sql, &params, metrics).await {
                let mut remaining = vec![(sql, params)];
                remaining.extend(iter);
                return Err((err, remaining));
            }
        }
        Ok(())
    }
}

pub(crate) fn enqueue_mirror_batch(
    cf_d1: &Option<Arc<CloudflareD1Client>>,
    cf_write_tx: &Mutex<Option<tokio::sync::mpsc::Sender<MirrorBatchItem>>>,
    metrics: &Arc<PersistenceMetrics>,
    mirror_state: &Arc<D1MirrorState>,
    stmts: Vec<(String, Vec<serde_json::Value>)>,
    seq: u64,
) {
    let Some(ref d1) = cf_d1 else {
        return;
    };
    if stmts.is_empty() {
        return;
    }
    let Ok(handle) = tokio::runtime::Handle::try_current() else {
        mirror_state.push_unresolved(UnresolvedMirrorBatch {
            seq,
            reason: "no active tokio runtime for D1 mirror".to_string(),
            stmts,
        });
        metrics.d1_mirror_failures.fetch_add(1, Ordering::Relaxed);
        return;
    };
    let queue_cap = std::env::var("MEOWACC_D1_MIRROR_QUEUE_CAP")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(DEFAULT_D1_MIRROR_QUEUE_CAP)
        .max(4);
    metrics
        .d1_mirror_queue_cap
        .store(queue_cap, Ordering::Relaxed);

    let mut guard = cf_write_tx.lock().unwrap_or_else(|p| p.into_inner());
    if guard.is_none() {
        let (tx, mut rx) = tokio::sync::mpsc::channel::<MirrorBatchItem>(queue_cap);
        let d1_client = Arc::clone(d1);
        let worker_metrics = Arc::clone(metrics);
        let worker_mirror = Arc::clone(mirror_state);
        handle.spawn(async move {
            while let Some(item) = rx.recv().await {
                match execute_mirror_batch(&d1_client, item.stmts, &worker_metrics).await {
                    Ok(()) => {
                        advance_mirrored_seq(&worker_metrics, item.seq);
                        if worker_mirror.len() == 0 {
                            worker_mirror.persist_checkpoint(item.seq);
                            // Flush a single remote checkpoint row when the burst drains to idle.
                            if worker_metrics.d1_mirror_queue_depth.load(Ordering::Acquire) <= 1 {
                                let auth_seq =
                                    worker_metrics.authoritative_seq.load(Ordering::Acquire);
                                let mir_seq = worker_metrics.mirrored_seq.load(Ordering::Acquire);
                                let state_ver =
                                    worker_metrics.state_version.load(Ordering::Acquire);
                                let _ = d1_client
                                    .query(
                                        "INSERT INTO d1_mirror_checkpoints (
                                            node_id, authoritative_seq, mirrored_seq, state_version, updated_at
                                         ) VALUES (?1, ?2, ?3, ?4, datetime('now'))
                                         ON CONFLICT(node_id) DO UPDATE SET
                                           authoritative_seq = excluded.authoritative_seq,
                                           mirrored_seq = excluded.mirrored_seq,
                                           state_version = excluded.state_version,
                                           updated_at = datetime('now')",
                                        vec![
                                            serde_json::json!("primary"),
                                            serde_json::json!(auth_seq),
                                            serde_json::json!(mir_seq),
                                            serde_json::json!(state_ver),
                                        ],
                                    )
                                    .await;
                            }
                        }
                    }
                    Err((err, remaining)) => {
                        eprintln!(
                            "[meowacc:d1-mirror] seq={} failed ({} stmt(s) queued to dead-letter): {}",
                            item.seq,
                            remaining.len(),
                            err
                        );
                        worker_mirror.push_unresolved(UnresolvedMirrorBatch {
                            seq: item.seq,
                            reason: err,
                            stmts: remaining,
                        });
                    }
                }
                worker_metrics
                    .d1_mirror_queue_depth
                    .fetch_sub(1, Ordering::AcqRel);
            }
        });
        *guard = Some(tx);
    }

    if let Some(ref tx) = *guard {
        metrics.d1_mirror_queue_depth.fetch_add(1, Ordering::AcqRel);
        if let Err(err) = tx.try_send(MirrorBatchItem { seq, stmts }) {
            metrics.d1_mirror_queue_depth.fetch_sub(1, Ordering::AcqRel);
            metrics
                .d1_mirror_rejected_queue_full
                .fetch_add(1, Ordering::Relaxed);
            let rejected_item = match err {
                tokio::sync::mpsc::error::TrySendError::Full(item)
                | tokio::sync::mpsc::error::TrySendError::Closed(item) => item,
            };
            mirror_state.push_unresolved(UnresolvedMirrorBatch {
                seq: rejected_item.seq,
                reason: "D1 mirror queue saturated".to_string(),
                stmts: rejected_item.stmts,
            });
        }
    }
}

/// Serialized, ordered, idempotent replay of all durably journaled unresolved D1 mirror batches.
pub(crate) async fn replay_unresolved_batches(
    d1: &CloudflareD1Client,
    metrics: &PersistenceMetrics,
    mirror_state: &D1MirrorState,
) -> Result<usize, StudioError> {
    let _replay_guard = mirror_state.replay_lock.lock().await;
    let mut batches: Vec<UnresolvedMirrorBatch> = {
        let mut guard = mirror_state
            .unresolved
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        guard.drain(..).collect()
    };
    if batches.is_empty() {
        return Ok(0);
    }
    batches.sort_by_key(|b| b.seq);

    let mut replayed = 0usize;
    let mut still_unresolved = Vec::new();
    for batch in batches {
        match execute_mirror_batch(d1, batch.stmts, metrics).await {
            Ok(()) => {
                if still_unresolved.is_empty() {
                    advance_mirrored_seq(metrics, batch.seq);
                    mirror_state.persist_checkpoint(batch.seq);
                }
                metrics.replay_count.fetch_add(1, Ordering::Relaxed);
                metrics
                    .last_successful_replay_ms
                    .store(now_ms_utc(), Ordering::Relaxed);
                replayed += 1;
            }
            Err((err, remaining)) => {
                metrics
                    .last_failed_replay_ms
                    .store(now_ms_utc(), Ordering::Relaxed);
                still_unresolved.push(UnresolvedMirrorBatch {
                    seq: batch.seq,
                    reason: err,
                    stmts: remaining,
                });
            }
        }
    }
    mirror_state.persist_remaining_journal(&still_unresolved);
    if !still_unresolved.is_empty() {
        let mut guard = mirror_state
            .unresolved
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        for item in still_unresolved {
            guard.push_back(item);
        }
    }
    Ok(replayed)
}
