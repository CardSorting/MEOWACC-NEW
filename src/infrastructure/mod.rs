// [LAYER: INFRASTRUCTURE]
//! Concrete infrastructure adapters implementing `src/domain/interfaces/` contracts.

pub mod cloudflare_d1;
pub mod heav3ns_collector;
pub mod ledger;
pub mod ledger_auth_sql;
pub mod ledger_chess_sql;
pub mod ledger_d1_mirror;
pub mod ledger_wal;
pub mod r2_coherence;
pub mod rate_limiter;
pub mod release_client;
pub mod storage;

pub use self::cloudflare_d1::CloudflareD1Client;
pub use self::heav3ns_collector::{
    resolve_heav3ns_workspaces_dir, sync_heav3ns_receipts_from_dir, sync_heav3ns_receipts_full,
    Heav3nsSyncReport,
};
pub use self::ledger::D1Ledger;
pub use self::ledger_d1_mirror::UnresolvedMirrorBatch;
pub use self::rate_limiter::LocalRateLimitCoordinator;
pub use self::release_client::{MockReleaseClient, UpstreamReleaseClient};
pub use self::storage::{CloudflareR2BridgeClient, R2ObjectStore};
