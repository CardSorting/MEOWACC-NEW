// [LAYER: INFRASTRUCTURE]
//! Generational Write-Ahead Log (WAL), crash-safe torn-tail recovery, compressed `GLXB` v2
//! `.jsonb` snapshots, and lock-free durability metrics for `D1Ledger`
//! (ported from `GALXAI-NEW-main/src/infrastructure/ledger_wal_worker.rs` + `ledger_snapshot.rs`).

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::{
    decode_jsonb_shard, encode_compressed_jsonb_shard, D1PersistenceStats, StudioError,
};
use crate::infrastructure::r2_coherence::{atomic_backup_existing, atomic_write_file};

pub(crate) const DEFAULT_WAL_COMPACTION_THRESHOLD: usize = 128;

pub(crate) fn now_ms_utc() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GenerationStatus {
    Active,
    Retiring,
}

/// Authoritative WAL generation manifest persisted atomically at `d1_wal_gen.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WalGenerationManifest {
    pub generation_id: u64,
    pub active_wal_file: String,
    pub first_seq: u64,
    pub snapshot_seq: u64,
    pub previous_wal_file: Option<String>,
    pub status: GenerationStatus,
}

impl Default for WalGenerationManifest {
    fn default() -> Self {
        Self {
            generation_id: 1,
            active_wal_file: "d1_wal_g1.jsonl".to_string(),
            first_seq: 1,
            snapshot_seq: 0,
            previous_wal_file: None,
            status: GenerationStatus::Active,
        }
    }
}

/// Sequenced WAL record written as one newline-delimited JSON line into `d1_wal_g<N>.jsonl`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct SequencedWalRecord<E> {
    pub seq: u64,
    pub state_version: u64,
    pub entry: E,
}

/// Lock-free durability & Cloudflare D1 mirror counters shared across `D1Ledger`.
#[derive(Debug, Default)]
pub(crate) struct PersistenceMetrics {
    pub state_version: AtomicU64,
    pub authoritative_seq: AtomicU64,
    pub mirrored_seq: AtomicU64,
    pub wal_records: AtomicU64,
    pub wal_bytes: AtomicU64,
    pub compactions: AtomicU64,
    pub active_generation: AtomicU64,
    pub replayed_records: AtomicU64,
    pub truncated_torn_tail_bytes: AtomicU64,
    pub d1_mirror_queue_depth: AtomicUsize,
    pub d1_mirror_queue_cap: AtomicUsize,
    pub d1_mirror_rejected_queue_full: AtomicU64,
    pub d1_mirror_retries: AtomicU64,
    pub d1_mirror_failures: AtomicU64,
    pub replay_count: AtomicU64,
    pub last_successful_replay_ms: AtomicU64,
    pub last_failed_replay_ms: AtomicU64,
    pub last_commit_ms: AtomicU64,
    pub last_hydration_at_ms: AtomicU64,
    pub last_hydration_rows: AtomicU64,
}

impl PersistenceMetrics {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn snapshot(
        &self,
        durability_mode: &str,
        unresolved_mirror_count: usize,
        oldest_unresolved_seq: Option<u64>,
        has_cf_d1: bool,
        last_hydration_errors: Vec<String>,
        last_backfill_errors: Vec<String>,
        recent_mirror_errors: Vec<String>,
    ) -> D1PersistenceStats {
        let auth_seq = self.authoritative_seq.load(Ordering::Acquire);
        let mir_seq = self.mirrored_seq.load(Ordering::Acquire);
        let lag = if has_cf_d1 {
            auth_seq.saturating_sub(mir_seq)
        } else {
            0
        };
        let mirror_recovery_status = if !has_cf_d1 {
            "disabled"
        } else if unresolved_mirror_count > 0 {
            "degraded_unresolved"
        } else if !last_hydration_errors.is_empty() || !last_backfill_errors.is_empty() {
            "degraded_hydration"
        } else if lag > 0 {
            "lagging"
        } else {
            "healthy"
        }
        .to_string();

        D1PersistenceStats {
            durability_mode: durability_mode.to_string(),
            state_version: self.state_version.load(Ordering::Acquire),
            authoritative_seq: auth_seq,
            mirrored_seq: mir_seq,
            d1_mirror_lag: lag,
            wal_records: self.wal_records.load(Ordering::Relaxed),
            wal_bytes: self.wal_bytes.load(Ordering::Relaxed),
            compactions: self.compactions.load(Ordering::Relaxed),
            active_generation: self.active_generation.load(Ordering::Acquire),
            replayed_records: self.replayed_records.load(Ordering::Relaxed),
            truncated_torn_tail_bytes: self.truncated_torn_tail_bytes.load(Ordering::Relaxed),
            d1_mirror_queue_depth: self.d1_mirror_queue_depth.load(Ordering::Relaxed),
            d1_mirror_queue_cap: self.d1_mirror_queue_cap.load(Ordering::Relaxed),
            d1_mirror_rejected_queue_full: self
                .d1_mirror_rejected_queue_full
                .load(Ordering::Relaxed),
            d1_mirror_retries: self.d1_mirror_retries.load(Ordering::Relaxed),
            d1_mirror_failures: self.d1_mirror_failures.load(Ordering::Relaxed),
            unresolved_mirror_count,
            oldest_unresolved_seq,
            replay_count: self.replay_count.load(Ordering::Relaxed),
            last_successful_replay_ms: self.last_successful_replay_ms.load(Ordering::Relaxed),
            last_failed_replay_ms: self.last_failed_replay_ms.load(Ordering::Relaxed),
            mirror_recovery_status,
            last_commit_ms: self.last_commit_ms.load(Ordering::Relaxed),
            last_hydration_at_ms: self.last_hydration_at_ms.load(Ordering::Relaxed),
            last_hydration_rows: self.last_hydration_rows.load(Ordering::Relaxed),
            last_hydration_errors,
            last_backfill_errors,
            recent_mirror_errors,
        }
    }
}

pub(crate) fn wal_compaction_threshold() -> usize {
    std::env::var("MEOWACC_WAL_COMPACTION_THRESHOLD")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(DEFAULT_WAL_COMPACTION_THRESHOLD)
        .max(1)
}

pub(crate) fn read_generation_manifest(
    dir: &Path,
) -> Result<Option<WalGenerationManifest>, StudioError> {
    let path = dir.join("d1_wal_gen.json");
    if !path.exists() {
        return Ok(None);
    }
    let raw = fs::read_to_string(&path)
        .map_err(|e| StudioError::StorageError(format!("read d1_wal_gen.json failed: {e}")))?;
    let parsed: WalGenerationManifest = serde_json::from_str(&raw)
        .map_err(|e| StudioError::StorageError(format!("parse d1_wal_gen.json failed: {e}")))?;
    Ok(Some(parsed))
}

pub(crate) fn write_generation_manifest(
    dir: &Path,
    manifest: &WalGenerationManifest,
) -> Result<(), StudioError> {
    let bytes = serde_json::to_vec_pretty(manifest)
        .map_err(|e| StudioError::StorageError(format!("serialize d1_wal_gen.json failed: {e}")))?;
    atomic_write_file(&dir.join("d1_wal_gen.json"), &bytes)
}

pub(crate) fn read_seq_file(dir: &Path) -> u64 {
    fs::read_to_string(dir.join("d1_wal.seq"))
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(0)
}

pub(crate) fn write_seq_file(dir: &Path, seq: u64) {
    let seq_path = dir.join("d1_wal.seq");
    let tmp = dir.join(format!("d1_wal.seq.tmp.{}", Uuid::new_v4().simple()));
    if fs::File::create(&tmp)
        .and_then(|mut f| {
            f.write_all(seq.to_string().as_bytes())?;
            f.sync_data()
        })
        .is_ok()
    {
        if fs::rename(&tmp, &seq_path).is_err() {
            let _ = fs::remove_file(&tmp);
        }
    } else {
        let _ = fs::remove_file(&tmp);
    }
}

/// Decodes a `GLXB` v2 compressed `.jsonb` snapshot OR transparently falls back to UTF-8 JSON.
pub(crate) fn decode_snapshot_bytes<T: DeserializeOwned>(raw: &[u8]) -> Result<T, StudioError> {
    if raw.starts_with(b"GLXB") {
        let mut records: Vec<T> = decode_jsonb_shard(raw)?;
        records.pop().ok_or_else(|| {
            StudioError::StorageError("GLXB ledger snapshot contained zero records".to_string())
        })
    } else {
        serde_json::from_slice(raw)
            .map_err(|e| StudioError::StorageError(format!("parse JSON ledger snapshot: {e}")))
    }
}

/// Loads the newest valid snapshot (`d1_ledger.jsonb` → `.bak` → legacy `ledger_snapshot.json` → `.bak`).
pub(crate) fn load_snapshot_from_dir<T: DeserializeOwned + Default>(
    dir: &Path,
) -> Result<T, StudioError> {
    let candidates = [
        dir.join("d1_ledger.jsonb"),
        dir.join("d1_ledger.jsonb.bak"),
        dir.join("ledger_snapshot.json"),
        dir.join("ledger_snapshot.json.bak"),
    ];
    let mut last_err: Option<StudioError> = None;
    let mut any_exists = false;
    for path in &candidates {
        if !path.exists() {
            continue;
        }
        any_exists = true;
        match fs::read(path) {
            Ok(raw) if raw.iter().all(|b| b.is_ascii_whitespace()) => return Ok(T::default()),
            Ok(raw) => match decode_snapshot_bytes::<T>(&raw) {
                Ok(snap) => return Ok(snap),
                Err(err) => last_err = Some(err),
            },
            Err(err) => {
                last_err = Some(StudioError::StorageError(format!(
                    "read snapshot '{}' failed: {err}",
                    path.display()
                )));
            }
        }
    }
    if any_exists {
        return Err(last_err.unwrap_or_else(|| {
            StudioError::StorageError("all D1 snapshots on disk were unreadable".to_string())
        }));
    }
    Ok(T::default())
}

/// Writes a compressed `GLXB` v2 `.jsonb` snapshot atomically with `.bak` rotation.
pub(crate) fn write_compressed_snapshot<T: Serialize>(
    dir: &Path,
    snapshot: &T,
) -> Result<usize, StudioError> {
    let snap_path = dir.join("d1_ledger.jsonb");
    let bak_path = dir.join("d1_ledger.jsonb.bak");
    let (encoded, _, _) = encode_compressed_jsonb_shard(&[snapshot])?;
    let _ = atomic_backup_existing(&snap_path, &bak_path);
    atomic_write_file(&snap_path, &encoded)?;
    Ok(encoded.len())
}

/// Appends one sequenced WAL record with `sync_data()` durability and returns bytes appended.
pub(crate) fn append_wal_record<E: Serialize>(
    wal_path: &Path,
    record: &SequencedWalRecord<E>,
) -> Result<u64, StudioError> {
    let mut line = serde_json::to_vec(record)
        .map_err(|e| StudioError::StorageError(format!("serialize WAL record failed: {e}")))?;
    line.push(b'\n');
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(wal_path)
        .map_err(|e| {
            StudioError::StorageError(format!("open WAL '{}' failed: {e}", wal_path.display()))
        })?;
    file.write_all(&line)
        .map_err(|e| StudioError::StorageError(format!("write WAL record failed: {e}")))?;
    file.sync_data()
        .map_err(|e| StudioError::StorageError(format!("fsync WAL record failed: {e}")))?;
    Ok(line.len() as u64)
}

/// Reads and replays a WAL file, automatically truncating any torn/unterminated trailing crash line.
pub(crate) fn read_and_heal_wal<E: DeserializeOwned>(
    wal_path: &Path,
) -> Result<(Vec<SequencedWalRecord<E>>, u64, u64), StudioError> {
    if !wal_path.exists() {
        return Ok((Vec::new(), 0, 0));
    }
    let raw = fs::read(wal_path).map_err(|e| {
        StudioError::StorageError(format!("read WAL '{}' failed: {e}", wal_path.display()))
    })?;
    let complete_end = match raw.iter().rposition(|&b| b == b'\n') {
        Some(pos) => pos + 1,
        None => 0,
    };
    let mut truncated_bytes = 0u64;
    if complete_end < raw.len() {
        truncated_bytes = (raw.len() - complete_end) as u64;
        if let Ok(file) = OpenOptions::new().write(true).open(wal_path) {
            let _ = file.set_len(complete_end as u64);
            let _ = file.sync_data();
        }
    }
    let mut records = Vec::new();
    for line in raw[..complete_end].split(|&b| b == b'\n') {
        let Ok(text) = std::str::from_utf8(line) else {
            continue;
        };
        let trimmed = text.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Ok(rec) = serde_json::from_str::<SequencedWalRecord<E>>(trimmed) {
            records.push(rec);
        }
    }
    Ok((records, complete_end as u64, truncated_bytes))
}

/// Resolves ordered WAL files to replay on startup (previous retiring generation first, then active).
pub(crate) fn wal_replay_paths(dir: &Path, manifest: &WalGenerationManifest) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Some(ref prev) = manifest.previous_wal_file {
        let p = dir.join(prev);
        if p.exists() {
            paths.push(p);
        }
    }
    let active = dir.join(&manifest.active_wal_file);
    if active.exists() {
        paths.push(active);
    }
    paths
}
