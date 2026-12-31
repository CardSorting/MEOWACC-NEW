// [LAYER: INFRASTRUCTURE]
//! Disk-backed generational WAL recovery, atomic append + D1 mirror commit path,
//! and compressed `GLXB` v2 snapshot compaction for `D1Ledger`.

use std::fs;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::domain::StudioError;
use crate::infrastructure::cloudflare_d1::CloudflareD1Client;
use crate::infrastructure::ledger::state::{
    apply_wal_entry, D1Ledger, LedgerSnapshot, LedgerWalEntry,
};
use crate::infrastructure::ledger_d1_mirror::{
    enqueue_mirror_batch, D1MirrorState, UnresolvedMirrorBatch,
};
use crate::infrastructure::ledger_wal::{
    append_wal_record, load_snapshot_from_dir, now_ms_utc, read_and_heal_wal,
    read_generation_manifest, read_seq_file, wal_compaction_threshold, wal_replay_paths,
    write_compressed_snapshot, write_generation_manifest, write_seq_file, GenerationStatus,
    PersistenceMetrics, SequencedWalRecord, WalGenerationManifest,
};
use crate::infrastructure::r2_coherence::acquire_lock_at;
use crate::plumbing::SharedState;

impl Default for D1Ledger {
    fn default() -> Self {
        Self::new()
    }
}

impl D1Ledger {
    pub fn new() -> Self {
        let metrics = Arc::new(PersistenceMetrics::default());
        metrics.active_generation.store(1, Ordering::Release);
        Self {
            state: SharedState::new(LedgerSnapshot::default()),
            data_dir: None,
            lock_path: None,
            wal_gen: Arc::new(Mutex::new(WalGenerationManifest::default())),
            metrics,
            cf_d1: None,
            cf_write_tx: Arc::new(Mutex::new(None)),
            mirror_state: Arc::new(D1MirrorState::default()),
        }
    }

    pub fn open(dir: impl AsRef<Path>) -> Result<Self, StudioError> {
        let mut ledger = Self::open_local(dir)?;
        if let Some(cf) = CloudflareD1Client::from_env() {
            ledger = ledger.with_cloudflare_d1(cf);
        }
        Ok(ledger)
    }

    /// Opens a disk-backed WAL + compressed `GLXB` v2 snapshot ledger without reading env vars.
    pub fn open_local(dir: impl AsRef<Path>) -> Result<Self, StudioError> {
        let dir_path = dir.as_ref().to_path_buf();
        fs::create_dir_all(&dir_path)
            .map_err(|e| StudioError::StorageError(format!("create d1 dir failed: {e}")))?;
        let lock_path = dir_path.join(".ledger.lock");
        let _lock = acquire_lock_at(&lock_path, 5_000)?;

        let mut snapshot: LedgerSnapshot = load_snapshot_from_dir(&dir_path)?;
        let mut gen_manifest = read_generation_manifest(&dir_path)?.unwrap_or_default();

        let mut max_seq = snapshot.compacted_seq.max(read_seq_file(&dir_path));
        let mut max_state_ver = snapshot.state_version;
        let mut replayed = 0u64;
        let mut total_wal_bytes = 0u64;
        let mut total_torn = 0u64;
        let mut active_wal_records = 0u64;

        for wal_path in wal_replay_paths(&dir_path, &gen_manifest) {
            let is_active = wal_path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n == gen_manifest.active_wal_file);
            let (records, bytes, torn) = read_and_heal_wal::<LedgerWalEntry>(&wal_path)?;
            total_torn = total_torn.saturating_add(torn);
            if is_active {
                total_wal_bytes = bytes;
            }
            for rec in records {
                if rec.seq <= snapshot.compacted_seq {
                    continue;
                }
                apply_wal_entry(&mut snapshot, rec.entry);
                max_seq = max_seq.max(rec.seq);
                max_state_ver = max_state_ver.max(rec.state_version);
                replayed += 1;
                if is_active {
                    active_wal_records += 1;
                }
            }
        }
        snapshot.state_version = max_state_ver;

        // Clean up any retiring previous generation once safely replayed or compacted.
        if gen_manifest.status == GenerationStatus::Retiring {
            if let Some(ref prev) = gen_manifest.previous_wal_file {
                let _ = fs::remove_file(dir_path.join(prev));
            }
            gen_manifest.previous_wal_file = None;
            gen_manifest.status = GenerationStatus::Active;
            let _ = write_generation_manifest(&dir_path, &gen_manifest);
        }

        let metrics = Arc::new(PersistenceMetrics::default());
        metrics.authoritative_seq.store(max_seq, Ordering::Release);
        metrics
            .state_version
            .store(max_state_ver, Ordering::Release);
        metrics
            .active_generation
            .store(gen_manifest.generation_id, Ordering::Release);
        metrics.replayed_records.store(replayed, Ordering::Relaxed);
        metrics
            .wal_records
            .store(active_wal_records, Ordering::Relaxed);
        metrics.wal_bytes.store(total_wal_bytes, Ordering::Relaxed);
        metrics
            .truncated_torn_tail_bytes
            .store(total_torn, Ordering::Relaxed);

        let mirror_state = Arc::new(D1MirrorState::default());
        mirror_state.configure_dir(&dir_path, &metrics);

        Ok(Self {
            state: SharedState::new(snapshot),
            data_dir: Some(dir_path),
            lock_path: Some(lock_path),
            wal_gen: Arc::new(Mutex::new(gen_manifest)),
            metrics,
            cf_d1: None,
            cf_write_tx: Arc::new(Mutex::new(None)),
            mirror_state,
        })
    }

    /// Attaches a remote Cloudflare D1 client for bounded async SQL WAL mirroring and cold hydration.
    pub fn with_cloudflare_d1(mut self, client: CloudflareD1Client) -> Self {
        self.cf_d1 = Some(Arc::new(client));
        self
    }

    pub fn unresolved_mirror_count(&self) -> usize {
        self.mirror_state.len()
    }

    pub fn unresolved_mirror_batches(&self) -> Vec<UnresolvedMirrorBatch> {
        self.mirror_state
            .unresolved
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .iter()
            .cloned()
            .collect()
    }

    pub async fn drain_d1_mirror(&self, timeout: Duration) -> bool {
        let deadline = tokio::time::Instant::now() + timeout;
        while tokio::time::Instant::now() < deadline {
            if self.metrics.d1_mirror_queue_depth.load(Ordering::Acquire) == 0 {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        self.metrics.d1_mirror_queue_depth.load(Ordering::Acquire) == 0
    }

    /// Forces an immediate generational WAL compaction into a compressed `GLXB` v2 `.jsonb` snapshot.
    pub fn compact_now(&self) -> Result<usize, StudioError> {
        let mut guard = self.state.write();
        self.compact_locked(&mut guard)
    }

    pub(crate) fn durability_mode(&self) -> &'static str {
        match (self.data_dir.is_some(), self.cf_d1.is_some()) {
            (true, true) => "wal_jsonb_d1_mirror",
            (true, false) => "wal_jsonb",
            (false, true) => "memory_d1_mirror",
            (false, false) => "memory",
        }
    }

    pub(crate) fn commit_wal_and_mirror(
        &self,
        snap: &mut LedgerSnapshot,
        entry: LedgerWalEntry,
        mirror_stmts: Vec<(String, Vec<serde_json::Value>)>,
    ) -> Result<(), StudioError> {
        let seq = self
            .metrics
            .authoritative_seq
            .fetch_add(1, Ordering::AcqRel)
            + 1;
        let state_version = self.metrics.state_version.fetch_add(1, Ordering::AcqRel) + 1;
        snap.state_version = state_version;
        self.metrics
            .last_commit_ms
            .store(now_ms_utc(), Ordering::Relaxed);

        if let Some(ref dir) = self.data_dir {
            let _lock = match &self.lock_path {
                Some(lp) => Some(acquire_lock_at(lp, 5_000)?),
                None => None,
            };
            let wal_file_name = {
                let gen_guard = self.wal_gen.lock().unwrap_or_else(|p| p.into_inner());
                gen_guard.active_wal_file.clone()
            };
            let wal_path = dir.join(&wal_file_name);
            let rec = SequencedWalRecord {
                seq,
                state_version,
                entry,
            };
            let appended = append_wal_record(&wal_path, &rec)?;
            write_seq_file(dir, seq);
            let wal_recs = self.metrics.wal_records.fetch_add(1, Ordering::Relaxed) + 1;
            self.metrics
                .wal_bytes
                .fetch_add(appended, Ordering::Relaxed);

            if wal_recs as usize >= wal_compaction_threshold() {
                self.compact_locked(snap)?;
            }
        }

        if !mirror_stmts.is_empty() {
            enqueue_mirror_batch(
                &self.cf_d1,
                &self.cf_write_tx,
                &self.metrics,
                &self.mirror_state,
                mirror_stmts,
                seq,
            );
        }
        Ok(())
    }

    pub(crate) fn compact_locked(&self, snap: &mut LedgerSnapshot) -> Result<usize, StudioError> {
        let Some(ref dir) = self.data_dir else {
            return Ok(0);
        };
        let auth_seq = self.metrics.authoritative_seq.load(Ordering::Acquire);
        snap.compacted_seq = auth_seq;
        let bytes_written = write_compressed_snapshot(dir, snap)?;

        let mut gen_guard = self.wal_gen.lock().unwrap_or_else(|p| p.into_inner());
        let old_wal = gen_guard.active_wal_file.clone();
        let next_gen_id = gen_guard.generation_id + 1;
        let next_wal = format!("d1_wal_g{next_gen_id}.jsonl");

        // Two-phase generation transition (GALXAI crash-safe rotation)
        let retiring = WalGenerationManifest {
            generation_id: next_gen_id,
            active_wal_file: next_wal.clone(),
            first_seq: auth_seq + 1,
            snapshot_seq: auth_seq,
            previous_wal_file: Some(old_wal.clone()),
            status: GenerationStatus::Retiring,
        };
        write_generation_manifest(dir, &retiring)?;

        let _ = fs::remove_file(dir.join(&old_wal));

        let active = WalGenerationManifest {
            previous_wal_file: None,
            status: GenerationStatus::Active,
            ..retiring
        };
        write_generation_manifest(dir, &active)?;
        *gen_guard = active;

        self.metrics
            .active_generation
            .store(next_gen_id, Ordering::Release);
        self.metrics.wal_records.store(0, Ordering::Relaxed);
        self.metrics.wal_bytes.store(0, Ordering::Relaxed);
        self.metrics.compactions.fetch_add(1, Ordering::Relaxed);
        Ok(bytes_written)
    }
}
