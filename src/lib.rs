// [LAYER: CORE]
//! MEOW/ACC Studio crate root and composition builders.

pub mod api;
pub mod core;
pub mod domain;
pub mod infrastructure;
pub mod plumbing;
pub mod ui;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use crate::core::StudioService;
use crate::domain::StudioError;
use crate::infrastructure::heav3ns_collector::Heav3nsReceiptSyncer;
use crate::infrastructure::release_client::DEFAULT_HEAV3NS_CODE_MANIFEST_URL;
use crate::infrastructure::{
    D1Ledger, LocalRateLimitCoordinator, MockReleaseClient, R2ObjectStore, UpstreamReleaseClient,
};

fn attach_default_heav3ns_syncer(svc: StudioService) -> StudioService {
    let syncer = Arc::new(Heav3nsReceiptSyncer::new(svc.telemetry().clone()));
    svc.with_heav3ns_syncer(syncer)
}

pub fn build_default_studio() -> StudioService {
    let ledger = Arc::new(D1Ledger::new());
    let object_store = Arc::new(R2ObjectStore::new());
    let upstream = Arc::new(UpstreamReleaseClient::default());
    let rate_limiter = Arc::new(LocalRateLimitCoordinator::new(Duration::from_secs(60), 120));
    attach_default_heav3ns_syncer(StudioService::new(
        ledger,
        object_store,
        upstream,
        rate_limiter,
    ))
}

pub fn build_mock_studio(manifest: serde_json::Value) -> StudioService {
    let ledger = Arc::new(D1Ledger::new());
    let object_store = Arc::new(R2ObjectStore::new());
    let upstream = Arc::new(MockReleaseClient::with_manifest(manifest));
    let rate_limiter = Arc::new(LocalRateLimitCoordinator::new(Duration::from_secs(60), 120));
    attach_default_heav3ns_syncer(StudioService::new(
        ledger,
        object_store,
        upstream,
        rate_limiter,
    ))
}

pub fn build_production_studio(
    data_dir: Option<&Path>,
    ui_dist_dir: Option<&Path>,
    use_mock: bool,
) -> Result<StudioService, StudioError> {
    let (ledger, object_store) = if let Some(dir) = data_dir {
        (
            Arc::new(D1Ledger::open(dir.join("d1"))?),
            Arc::new(R2ObjectStore::open(dir.join("r2"))?),
        )
    } else {
        (Arc::new(D1Ledger::new()), Arc::new(R2ObjectStore::new()))
    };

    let upstream: Arc<dyn crate::domain::IUpstreamReleaseClient> = if use_mock {
        Arc::new(MockReleaseClient::with_manifest(
            crate::core::studio_service::pinned_heav3ns_code_fallback(),
        ))
    } else {
        let url = std::env::var("MEOWACC_HEAV3NS_CODE_MANIFEST_URL")
            .unwrap_or_else(|_| DEFAULT_HEAV3NS_CODE_MANIFEST_URL.to_string());
        Arc::new(UpstreamReleaseClient::new(url))
    };

    let rate_limiter = Arc::new(LocalRateLimitCoordinator::new(Duration::from_secs(60), 180));
    let mut svc = attach_default_heav3ns_syncer(StudioService::new(
        ledger,
        object_store,
        upstream,
        rate_limiter,
    ));
    if let Some(dist) = ui_dist_dir {
        svc = svc.with_ui_dist_dir(dist.to_path_buf());
    }
    Ok(svc)
}
