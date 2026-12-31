// [LAYER: INFRASTRUCTURE]
//! Incremental byte-offset file cursor persistence, workspace discovery, and complete-line JSONL
//! chunk reading for the `HEAV3NS-MICRO` receipt collector.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, RwLock};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::domain::{decode_jsonb_shard, encode_compressed_jsonb_shard};
use crate::plumbing::sha256_hex;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub(crate) struct FileCursorState {
    pub(crate) byte_offset: u64,
    pub(crate) file_len: u64,
    pub(crate) mtime_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PersistedCursorEntry {
    path: String,
    cursor: FileCursorState,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ExternalShardDescriptor {
    pub(crate) file_name: String,
    pub(crate) sha256: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ExternalShardManifest {
    #[serde(default)]
    pub(crate) shards: Vec<ExternalShardDescriptor>,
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

pub(crate) fn hydrate_persisted_cursors_once(workspaces_dir: &Path) {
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

pub(crate) fn persist_sync_cursors(workspaces_dir: &Path) -> bool {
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

pub(crate) fn global_sync_cursors() -> &'static RwLock<HashMap<PathBuf, FileCursorState>> {
    static CURSORS: OnceLock<RwLock<HashMap<PathBuf, FileCursorState>>> = OnceLock::new();
    CURSORS.get_or_init(|| RwLock::new(HashMap::new()))
}

pub(crate) fn global_sync_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

pub(crate) fn file_mtime_ms(meta: &fs::Metadata) -> u64 {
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

/// Reads from `start_offset` up to the last complete `\n` boundary so partial concurrent appends
/// from an active `HEAV3NS-MICRO` turn are never dropped or corrupted.
pub(crate) fn read_complete_jsonl_chunk(path: &Path, start_offset: u64) -> Option<(String, u64)> {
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
