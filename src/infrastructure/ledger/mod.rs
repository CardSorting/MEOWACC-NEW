// [LAYER: INFRASTRUCTURE]
//! Zenith D1-compatible ledger implementing the `GALXAI-NEW-main` D1 pattern strategy:
//! - Generational append-only WAL (`d1_wal_gen.json`, `d1_wal_g<N>.jsonl`, `d1_wal.seq`)
//! - Crash-safe torn-tail recovery & automatic compaction into compressed `GLXB` v2 `.jsonb` snapshots
//! - Transparent backward-compatible migration from legacy `ledger_snapshot.json`
//! - Monotonic `authoritative_seq` & optimistic `state_version` guards
//! - Bounded async Cloudflare D1 SQL mirroring with durable dead-letter journal
//!   (`d1_mirror_unresolved.jsonl`), checkpointing, and serialized idempotent replay reconciliation.

mod auth_org;
mod chess;
mod d1_hydration;
mod d1_hydration_parsers;
mod d1_parity;
mod release_ledger;
mod sql_builders;
mod state;
mod telemetry_creditwatch;
mod wal_snapshot;

pub use self::state::D1Ledger;
