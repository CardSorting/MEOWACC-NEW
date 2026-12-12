// [LAYER: DOMAIN]
//! AI-native IDE harness family broken into per-harness submodules.

pub mod antigravity;
pub mod cursor;
pub mod windsurf;
pub mod zed_and_emerging;

use std::sync::Arc;

use crate::domain::telemetry::harnesses::IRankingHarnessAdapter;

pub fn adapters() -> Vec<Arc<dyn IRankingHarnessAdapter>> {
    let mut out: Vec<Arc<dyn IRankingHarnessAdapter>> = vec![
        Arc::new(cursor::adapter()),
        Arc::new(windsurf::adapter()),
        Arc::new(antigravity::adapter()),
    ];
    for a in zed_and_emerging::adapters() {
        out.push(Arc::new(*a));
    }
    out
}
