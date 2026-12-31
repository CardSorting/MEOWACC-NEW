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

mod cursors;
mod parser;
mod sync;

pub use self::cursors::{canonical_heav3ns_event_id, resolve_heav3ns_workspaces_dir};
pub use self::sync::{
    sync_heav3ns_receipts_from_dir, sync_heav3ns_receipts_full, Heav3nsReceiptSyncer,
};
pub use crate::domain::Heav3nsSyncReport;
