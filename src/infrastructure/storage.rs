// [LAYER: INFRASTRUCTURE]
//! R2-compatible object store upgraded from dreambees-alpha:
//! - Lazy metadata indexing on `open()` (zero eager full-corpus file reads)
//! - O(1) `IntrusiveLru<Vec<u8>>` entry- and byte-bounded RAM cache
//! - Atomic crash-safe writes (`TempFileGuard` + `fsync` + parent `fsync_dir`)
//! - Exclusive `put_if_absent`, prefix scans (`list_prefix`), and `delete_key`
//! - Optional Cloudflare R2 Worker Bridge (`MEOWACC_R2_BRIDGE_URL`) for durable async
//!   write-through mirroring and cold-start read-through hydration across container restarts.

use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use parking_lot::Mutex;

use crate::domain::{IObjectStore, ObjectCacheStats, StudioError};
use crate::infrastructure::r2_coherence::{atomic_write_file, fsync_dir, write_new_file_exclusive};
use crate::plumbing::{IntrusiveLru, SharedState};

const DEFAULT_R2_CACHE_MAX_BYTES: usize = 64 * 1024 * 1024;
const DEFAULT_R2_CACHE_MAX_ENTRIES: usize = 8_192;
const R2_BRIDGE_QUEUE_CAP: usize = 2_048;

fn configured_r2_cache_max_bytes() -> usize {
    std::env::var("MEOWACC_R2_CACHE_MB")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .map(|mb| mb.saturating_mul(1024 * 1024))
        .unwrap_or(DEFAULT_R2_CACHE_MAX_BYTES)
}

fn shared_r2_runtime() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("meowacc-r2-bridge")
            .enable_all()
            .build()
            .expect("failed to build dedicated R2 bridge tokio runtime")
    })
}

fn shared_r2_http_client() -> reqwest::Client {
    static HTTP: OnceLock<reqwest::Client> = OnceLock::new();
    HTTP.get_or_init(|| {
        reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(20))
            .pool_idle_timeout(Duration::from_secs(60))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    })
    .clone()
}

fn encode_r2_key_path(key: &str) -> String {
    let mut out = String::with_capacity(key.len());
    for byte in key.bytes() {
        let safe = byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~' | b'/');
        if safe {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

enum R2BridgeOp {
    Put { key: String, bytes: Vec<u8> },
    Delete { key: String },
}

/// Async write-through & read-through client for the Worker internal R2 bridge (`/api/_internal/r2/*`).
#[derive(Clone)]
pub struct CloudflareR2BridgeClient {
    http: reqwest::Client,
    base_url: String,
    token: String,
    tx: tokio::sync::mpsc::Sender<R2BridgeOp>,
    pending_ops: Arc<AtomicUsize>,
    write_failures: Arc<AtomicU64>,
}

impl std::fmt::Debug for CloudflareR2BridgeClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CloudflareR2BridgeClient")
            .field("base_url", &self.base_url)
            .field("token", &"[REDACTED]")
            .field("pending_ops", &self.pending_ops.load(Ordering::Relaxed))
            .field(
                "write_failures",
                &self.write_failures.load(Ordering::Relaxed),
            )
            .finish()
    }
}

impl CloudflareR2BridgeClient {
    pub fn new(base_url: impl Into<String>, token: impl Into<String>) -> Self {
        let base_url = base_url.into().trim_end_matches('/').to_string();
        let token = token.into();
        let http = shared_r2_http_client();
        let pending_ops = Arc::new(AtomicUsize::new(0));
        let write_failures = Arc::new(AtomicU64::new(0));
        let (tx, mut rx) = tokio::sync::mpsc::channel::<R2BridgeOp>(R2_BRIDGE_QUEUE_CAP);

        let worker_http = http.clone();
        let worker_base = base_url.clone();
        let worker_token = token.clone();
        let worker_pending = Arc::clone(&pending_ops);
        let worker_failures = Arc::clone(&write_failures);

        shared_r2_runtime().spawn(async move {
            while let Some(op) = rx.recv().await {
                match op {
                    R2BridgeOp::Put { key, bytes } => {
                        let url = format!("{worker_base}/object/{}", encode_r2_key_path(&key));
                        let mut ok = false;
                        for attempt in 0..3 {
                            let res = worker_http
                                .put(&url)
                                .bearer_auth(&worker_token)
                                .header("content-type", "application/octet-stream")
                                .body(bytes.clone())
                                .send()
                                .await;
                            match res {
                                Ok(resp) if resp.status().is_success() => {
                                    ok = true;
                                    break;
                                }
                                Ok(resp) => {
                                    let status = resp.status();
                                    if attempt == 2 || status.is_client_error() {
                                        eprintln!(
                                            "[meowacc:r2-bridge] PUT {key} failed with HTTP {status}"
                                        );
                                        break;
                                    }
                                    tokio::time::sleep(Duration::from_millis(
                                        if attempt == 0 { 50 } else { 150 },
                                    ))
                                    .await;
                                }
                                Err(err) => {
                                    if attempt == 2 {
                                        eprintln!(
                                            "[meowacc:r2-bridge] PUT {key} request failed: {err}"
                                        );
                                        break;
                                    }
                                    tokio::time::sleep(Duration::from_millis(
                                        if attempt == 0 { 50 } else { 150 },
                                    ))
                                    .await;
                                }
                            }
                        }
                        if !ok {
                            worker_failures.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                    R2BridgeOp::Delete { key } => {
                        let url = format!("{worker_base}/object/{}", encode_r2_key_path(&key));
                        let mut ok = false;
                        for attempt in 0..3 {
                            let res = worker_http
                                .delete(&url)
                                .bearer_auth(&worker_token)
                                .send()
                                .await;
                            match res {
                                Ok(resp)
                                    if resp.status().is_success()
                                        || resp.status() == reqwest::StatusCode::NOT_FOUND =>
                                {
                                    ok = true;
                                    break;
                                }
                                Ok(resp) => {
                                    let status = resp.status();
                                    if attempt == 2 || status.is_client_error() {
                                        eprintln!(
                                            "[meowacc:r2-bridge] DELETE {key} failed with HTTP {status}"
                                        );
                                        break;
                                    }
                                    tokio::time::sleep(Duration::from_millis(
                                        if attempt == 0 { 50 } else { 150 },
                                    ))
                                    .await;
                                }
                                Err(err) => {
                                    if attempt == 2 {
                                        eprintln!(
                                            "[meowacc:r2-bridge] DELETE {key} request failed: {err}"
                                        );
                                        break;
                                    }
                                    tokio::time::sleep(Duration::from_millis(
                                        if attempt == 0 { 50 } else { 150 },
                                    ))
                                    .await;
                                }
                            }
                        }
                        if !ok {
                            worker_failures.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                }
                worker_pending.fetch_sub(1, Ordering::AcqRel);
            }
        });

        Self {
            http,
            base_url,
            token,
            tx,
            pending_ops,
            write_failures,
        }
    }

    pub fn from_env() -> Option<Self> {
        let base_url = std::env::var("MEOWACC_R2_BRIDGE_URL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())?;
        let token = std::env::var("MEOWACC_R2_BRIDGE_TOKEN")
            .or_else(|_| std::env::var("MEOWACC_INTERNAL_SECRET"))
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())?;
        Some(Self::new(base_url, token))
    }

    pub fn enqueue_put(&self, key: String, bytes: Vec<u8>) {
        self.pending_ops.fetch_add(1, Ordering::AcqRel);
        if self.tx.try_send(R2BridgeOp::Put { key, bytes }).is_err() {
            self.pending_ops.fetch_sub(1, Ordering::AcqRel);
            self.write_failures.fetch_add(1, Ordering::Relaxed);
            eprintln!("[meowacc:r2-bridge] PUT queue saturated; write dropped");
        }
    }

    pub fn enqueue_delete(&self, key: String) {
        self.pending_ops.fetch_add(1, Ordering::AcqRel);
        if self.tx.try_send(R2BridgeOp::Delete { key }).is_err() {
            self.pending_ops.fetch_sub(1, Ordering::AcqRel);
            self.write_failures.fetch_add(1, Ordering::Relaxed);
            eprintln!("[meowacc:r2-bridge] DELETE queue saturated; delete dropped");
        }
    }

    pub fn get_bytes_sync(&self, key: &str) -> Result<Option<Vec<u8>>, StudioError> {
        let url = format!("{}/object/{}", self.base_url, encode_r2_key_path(key));
        let http = self.http.clone();
        let token = self.token.clone();
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        shared_r2_runtime().spawn(async move {
            let outcome = match http.get(&url).bearer_auth(&token).send().await {
                Ok(resp) if resp.status() == reqwest::StatusCode::NOT_FOUND => Ok(None),
                Ok(resp) if resp.status().is_success() => resp
                    .bytes()
                    .await
                    .map(|b| Some(b.to_vec()))
                    .map_err(|e| StudioError::StorageError(format!("R2 bridge read body: {e}"))),
                Ok(resp) => Err(StudioError::StorageError(format!(
                    "R2 bridge GET failed with HTTP {}",
                    resp.status()
                ))),
                Err(err) => Err(StudioError::StorageError(format!(
                    "R2 bridge GET request failed: {err}"
                ))),
            };
            let _ = tx.send(outcome);
        });
        rx.recv_timeout(Duration::from_secs(15)).map_err(|_| {
            StudioError::StorageError(format!("R2 bridge GET timed out for '{key}'"))
        })?
    }

    pub fn drain(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if self.pending_ops.load(Ordering::Acquire) == 0 {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        self.pending_ops.load(Ordering::Acquire) == 0
    }

    pub fn write_failures(&self) -> u64 {
        self.write_failures.load(Ordering::Relaxed)
    }
}

#[derive(Clone)]
pub struct R2ObjectStore {
    objects: SharedState<HashMap<String, Vec<u8>>>,
    disk_index: SharedState<HashMap<String, usize>>,
    disk_cache: Arc<Mutex<IntrusiveLru<Vec<u8>>>>,
    total_bytes: Arc<AtomicUsize>,
    root_dir: Option<PathBuf>,
    remote_r2: Option<Arc<CloudflareR2BridgeClient>>,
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
            remote_r2: None,
        }
    }

    pub fn open(dir: impl AsRef<Path>) -> Result<Self, StudioError> {
        let mut store = Self::open_with_cache_limit(dir, configured_r2_cache_max_bytes())?;
        if let Some(remote) = CloudflareR2BridgeClient::from_env() {
            store = store.with_remote_r2(remote);
        }
        Ok(store)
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
            remote_r2: None,
        })
    }

    pub fn with_remote_r2(mut self, client: CloudflareR2BridgeClient) -> Self {
        self.remote_r2 = Some(Arc::new(client));
        self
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
            if let Some(ref remote) = self.remote_r2 {
                remote.enqueue_put(key.to_string(), bytes.to_vec());
            }
            return Ok(());
        }
        let prev_len = self
            .objects
            .write()
            .insert(key.to_string(), bytes.to_vec())
            .map(|v| v.len())
            .unwrap_or(0);
        self.update_total_bytes(prev_len, bytes.len());
        if let Some(ref remote) = self.remote_r2 {
            remote.enqueue_put(key.to_string(), bytes.to_vec());
        }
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
                    if let Some(ref remote) = self.remote_r2 {
                        remote.enqueue_put(key.to_string(), bytes.to_vec());
                    }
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
        drop(guard);
        if let Some(ref remote) = self.remote_r2 {
            remote.enqueue_put(key.to_string(), bytes.to_vec());
        }
        Ok(true)
    }

    fn get_bytes(&self, key: &str) -> Result<Option<Vec<u8>>, StudioError> {
        let rel = Self::validate_key(key)?;
        if let Some(root) = &self.root_dir {
            if let Some(hit) = self.disk_cache.lock().get(key).cloned() {
                return Ok(Some(hit));
            }
            let full = root.join(&rel);
            if full.is_file() {
                let bytes = fs::read(&full).map_err(|e| {
                    StudioError::StorageError(format!("read r2 object failed: {e}"))
                })?;
                self.disk_cache
                    .lock()
                    .insert(key.to_string(), bytes.clone(), bytes.len());
                return Ok(Some(bytes));
            }
            // Read-through cold hydration from Cloudflare R2 (`meowacc-r2`) on local disk miss.
            if let Some(ref remote) = self.remote_r2 {
                match remote.get_bytes_sync(key) {
                    Ok(Some(bytes)) => {
                        let _ = atomic_write_file(&full, &bytes);
                        let prev_len = self
                            .disk_index
                            .write()
                            .insert(key.to_string(), bytes.len())
                            .unwrap_or(0);
                        self.update_total_bytes(prev_len, bytes.len());
                        self.disk_cache
                            .lock()
                            .insert(key.to_string(), bytes.clone(), bytes.len());
                        return Ok(Some(bytes));
                    }
                    Ok(None) => return Ok(None),
                    Err(err) => {
                        eprintln!("[meowacc:r2-bridge] read-through miss for '{key}': {err}");
                        return Ok(None);
                    }
                }
            }
            return Ok(None);
        }
        if let Some(hit) = self.objects.read().get(key).cloned() {
            return Ok(Some(hit));
        }
        if let Some(ref remote) = self.remote_r2 {
            match remote.get_bytes_sync(key) {
                Ok(Some(bytes)) => {
                    let prev_len = self
                        .objects
                        .write()
                        .insert(key.to_string(), bytes.clone())
                        .map(|v| v.len())
                        .unwrap_or(0);
                    self.update_total_bytes(prev_len, bytes.len());
                    return Ok(Some(bytes));
                }
                Ok(None) => return Ok(None),
                Err(err) => {
                    eprintln!("[meowacc:r2-bridge] read-through miss for '{key}': {err}");
                    return Ok(None);
                }
            }
        }
        Ok(None)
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
            if let Some(ref remote) = self.remote_r2 {
                remote.enqueue_delete(key.to_string());
            }
            if let Some(prev_len) = self.disk_index.write().remove(key) {
                self.update_total_bytes(prev_len, 0);
                return Ok(true);
            }
            return Ok(existed);
        }
        if let Some(ref remote) = self.remote_r2 {
            remote.enqueue_delete(key.to_string());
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

    fn drain_remote_r2(&self, timeout: Duration) -> bool {
        match self.remote_r2 {
            Some(ref remote) => remote.drain(timeout),
            None => true,
        }
    }

    fn ping(&self) -> Result<(), StudioError> {
        let _guard = self.objects.read();
        Ok(())
    }
}
