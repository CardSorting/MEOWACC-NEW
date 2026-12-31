// [LAYER: DOMAIN]
//! IDE extension family module registry (8 harnesses).

pub mod augment_code;
pub mod cline;
pub mod continue_ext;
pub mod github_copilot;
pub mod ide_specialists;
pub mod kilo_code;
pub mod roo_code;

use std::sync::Arc;

use crate::domain::telemetry::harnesses::types::IRankingHarnessAdapter;

pub fn adapters() -> Vec<Arc<dyn IRankingHarnessAdapter>> {
    let mut out: Vec<Arc<dyn IRankingHarnessAdapter>> = vec![
        Arc::new(cline::adapter()),
        Arc::new(roo_code::adapter()),
        Arc::new(kilo_code::adapter()),
        Arc::new(github_copilot::adapter()),
        Arc::new(continue_ext::adapter()),
        Arc::new(augment_code::adapter()),
    ];
    for a in ide_specialists::adapters() {
        out.push(Arc::new(*a));
    }
    out
}
