// [LAYER: INFRASTRUCTURE]
//! R2-compatible object store upgraded from dreambees-alpha:
//! - Lazy metadata indexing on `open()` (zero eager full-corpus file reads)
//! - O(1) `IntrusiveLru<Vec<u8>>` entry- and byte-bounded RAM cache
//! - Atomic crash-safe writes (`TempFileGuard` + `fsync` + parent `fsync_dir`)
//! - Exclusive `put_if_absent`, prefix scans (`list_prefix`), and `delete_key`.

use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use parking_lot::Mutex;

use crate::domain::{IObjectStore, ObjectCacheStats, StudioError};
use crate::infrastructure::r2_coherence::{atomic_write_file, fsync_dir, write_new_file_exclusive};
use crate::plumbing::{IntrusiveLru, SharedState};

const DEFAULT_R2_CACHE_MAX_BYTES: usize = 64 * 1024 * 1024;
const DEFAULT_R2_CACHE_MAX_ENTRIES: usize = 8_192;

fn configured_r2_cache_max_bytes() -> usize {
    std::env::var("MEOWACC_R2_CACHE_MB")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .map(|mb| mb.saturating_mul(1024 * 1024))
        .unwrap_or(DEFAULT_R2_CACHE_MAX_BYTES)
}

#[derive(Clone)]
pub struct R2ObjectStore {
    objects: SharedState<HashMap<String, Vec<u8>>>,
    disk_index: SharedState<HashMap<String, usize>>,
    disk_cache: Arc<Mutex<IntrusiveLru<Vec<u8>>>>,
    total_bytes: Arc<AtomicUsize>,
    root_dir: Option<PathBuf>,
}

impl Default for R2ObjectStore {
    fn default() -> Self {
        Self::new()
    }
}

impl R2ObjectStore {
    pub fn new() -> Self {
        Self {
            objects: SharedState::default(),
            disk_index: SharedState::default(),
            disk_cache: Arc::new(Mutex::new(IntrusiveLru::new(
                DEFAULT_R2_CACHE_MAX_ENTRIES,
                configured_r2_cache_max_bytes(),
            ))),
            total_bytes: Arc::new(AtomicUsize::new(0)),
            root_dir: None,
        }
    }

    pub fn open(dir: impl AsRef<Path>) -> Result<Self, StudioError> {
        Self::open_with_cache_limit(dir, configured_r2_cache_max_bytes())
    }

    pub fn open_with_cache_limit(
        dir: impl AsRef<Path>,
        max_cache_bytes: usize,
    ) -> Result<Self, StudioError> {
        let root = dir.as_ref().to_path_buf();
        fs::create_dir_all(&root)
            .map_err(|e| StudioError::StorageError(format!("create r2 dir failed: {e}")))?;
        let mut index = HashMap::new();
        let mut total = 0usize;
        Self::index_dir_recursive(&root, &root, &mut index, &mut total)?;
        Ok(Self {
            objects: SharedState::default(),
            disk_index: SharedState::new(index),
            disk_cache: Arc::new(Mutex::new(IntrusiveLru::new(
                DEFAULT_R2_CACHE_MAX_ENTRIES,
                max_cache_bytes,
            ))),
            total_bytes: Arc::new(AtomicUsize::new(total)),
            root_dir: Some(root),
        })
    }

    fn index_dir_recursive(
        base: &Path,
        current: &Path,
        index: &mut HashMap<String, usize>,
        total_bytes: &mut usize,
    ) -> Result<(), StudioError> {
        let entries = fs::read_dir(current)
            .map_err(|e| StudioError::StorageError(format!("failed to read R2 dir: {e}")))?;
        for entry in entries {
            let entry = entry
                .map_err(|e| StudioError::StorageError(format!("failed to read R2 entry: {e}")))?;
            let path = entry.path();
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.starts_with('.') || name.ends_with(".lock") {
                    continue;
                }
            }
            let meta = entry
                .metadata()
                .map_err(|e| StudioError::StorageError(format!("failed to stat R2 entry: {e}")))?;
            if meta.is_dir() {
                Self::index_dir_recursive(base, &path, index, total_bytes)?;
            } else if meta.is_file() {
                let rel = path
                    .strip_prefix(base)
                    .map_err(|e| StudioError::StorageError(format!("invalid R2 path: {e}")))?;
                let key = rel.to_string_lossy().replace('\\', "/");
                let size = meta.len() as usize;
                *total_bytes = total_bytes.saturating_add(size);
                index.insert(key, size);
            }
        }
        Ok(())
    }

    fn validate_key(key: &str) -> Result<PathBuf, StudioError> {
        if key.trim().is_empty() || key.len() > 512 {
            return Err(StudioError::BadRequest(
                "R2 key must be 1..=512 characters".to_string(),
            ));
        }
        if key.bytes().any(|b| b == 0 || b < 0x20) {
            return Err(StudioError::BadRequest(
                "R2 key contains invalid control characters".to_string(),
            ));
        }
        let mut rel = PathBuf::new();
        for comp in Path::new(key).components() {
            match comp {
                Component::Normal(seg) => rel.push(seg),
                _ => {
                    return Err(StudioError::BadRequest(format!(
                        "invalid R2 key path traversal: {key}"
                    )))
                }
            }
        }
        Ok(rel)
    }

    fn update_total_bytes(&self, prev_len: usize, new_len: usize) {
        if new_len >= prev_len {
            self.total_bytes
                .fetch_add(new_len - prev_len, Ordering::Relaxed);
        } else {
            self.total_bytes
                .fetch_sub(prev_len - new_len, Ordering::Relaxed);
        }
    }
}

impl IObjectStore for R2ObjectStore {
    fn put_bytes(&self, key: &str, bytes: &[u8]) -> Result<(), StudioError> {
        let rel = Self::validate_key(key)?;
        if let Some(root) = &self.root_dir {
            let full = root.join(rel);
            atomic_write_file(&full, bytes)?;
            let prev_len = self
                .disk_index
                .write()
                .insert(key.to_string(), bytes.len())
                .unwrap_or(0);
            self.update_total_bytes(prev_len, bytes.len());
            self.disk_cache
                .lock()
                .insert(key.to_string(), bytes.to_vec(), bytes.len());
            return Ok(());
        }
        let prev_len = self
            .objects
            .write()
            .insert(key.to_string(), bytes.to_vec())
            .map(|v| v.len())
            .unwrap_or(0);
        self.update_total_bytes(prev_len, bytes.len());
        Ok(())
    }

    fn put_if_absent(&self, key: &str, bytes: &[u8]) -> Result<bool, StudioError> {
        let rel = Self::validate_key(key)?;
        if let Some(root) = &self.root_dir {
            let full = root.join(rel);
            match write_new_file_exclusive(&full, bytes) {
                Ok(()) => {
                    self.disk_index.write().insert(key.to_string(), bytes.len());
                    self.total_bytes.fetch_add(bytes.len(), Ordering::Relaxed);
                    self.disk_cache
                        .lock()
                        .insert(key.to_string(), bytes.to_vec(), bytes.len());
                    return Ok(true);
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Ok(false),
                Err(e) => {
                    return Err(StudioError::StorageError(format!(
                        "exclusive R2 write failed: {e}"
                    )))
                }
            }
        }
        let mut guard = self.objects.write();
        if guard.contains_key(key) {
            return Ok(false);
        }
        guard.insert(key.to_string(), bytes.to_vec());
        self.total_bytes.fetch_add(bytes.len(), Ordering::Relaxed);
        Ok(true)
    }

    fn get_bytes(&self, key: &str) -> Result<Option<Vec<u8>>, StudioError> {
        let rel = Self::validate_key(key)?;
        if let Some(root) = &self.root_dir {
            if let Some(hit) = self.disk_cache.lock().get(key).cloned() {
                return Ok(Some(hit));
            }
            let full = root.join(rel);
            if !full.is_file() {
                return Ok(None);
            }
            let bytes = fs::read(&full)
                .map_err(|e| StudioError::StorageError(format!("read r2 object failed: {e}")))?;
            self.disk_cache
                .lock()
                .insert(key.to_string(), bytes.clone(), bytes.len());
            return Ok(Some(bytes));
        }
        Ok(self.objects.read().get(key).cloned())
    }

    fn delete_key(&self, key: &str) -> Result<bool, StudioError> {
        let rel = Self::validate_key(key)?;
        if let Some(root) = &self.root_dir {
            let full = root.join(rel);
            let existed = if full.exists() {
                fs::remove_file(&full).map_err(|e| {
                    StudioError::StorageError(format!("delete r2 object failed: {e}"))
                })?;
                if let Some(parent) = full.parent() {
                    fsync_dir(parent);
                }
                true
            } else {
                false
            };
            self.disk_cache.lock().remove(key);
            if let Some(prev_len) = self.disk_index.write().remove(key) {
                self.update_total_bytes(prev_len, 0);
                return Ok(true);
            }
            return Ok(existed);
        }
        if let Some(prev) = self.objects.write().remove(key) {
            self.update_total_bytes(prev.len(), 0);
            return Ok(true);
        }
        Ok(false)
    }

    fn list_prefix(&self, prefix: &str) -> Vec<String> {
        let mut keys: Vec<String> = if self.root_dir.is_some() {
            self.disk_index
                .read()
                .keys()
                .filter(|k| k.starts_with(prefix))
                .cloned()
                .collect()
        } else {
            self.objects
                .read()
                .keys()
                .filter(|k| k.starts_with(prefix))
                .cloned()
                .collect()
        };
        keys.sort();
        keys
    }

    fn exists(&self, key: &str) -> bool {
        let Ok(rel) = Self::validate_key(key) else {
            return false;
        };
        if let Some(root) = &self.root_dir {
            if self.disk_index.read().contains_key(key) {
                return true;
            }
            return root.join(rel).is_file();
        }
        self.objects.read().contains_key(key)
    }

    fn object_count(&self) -> usize {
        if self.root_dir.is_some() {
            self.disk_index.read().len()
        } else {
            self.objects.read().len()
        }
    }

    fn total_bytes(&self) -> usize {
        self.total_bytes.load(Ordering::Relaxed)
    }

    fn cache_stats(&self) -> ObjectCacheStats {
        if self.root_dir.is_some() {
            let c = self.disk_cache.lock();
            ObjectCacheStats {
                entries: c.len(),
                bytes: c.total_bytes(),
                hits: c.hits(),
                misses: c.misses(),
                evictions: c.evictions(),
            }
        } else {
            ObjectCacheStats {
                entries: self.objects.read().len(),
                bytes: self.total_bytes.load(Ordering::Relaxed),
                hits: 0,
                misses: 0,
                evictions: 0,
            }
        }
    }

    fn ping(&self) -> Result<(), StudioError> {
        let _guard = self.objects.read();
        Ok(())
    }
}
