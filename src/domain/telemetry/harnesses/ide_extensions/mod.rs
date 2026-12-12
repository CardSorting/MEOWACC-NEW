// [LAYER: DOMAIN]
//! IDE Extension coding harness family broken into Cline-lineage and Copilot/IDE submodules.

pub mod cline_family;
pub mod copilot_and_ide;

use std::sync::Arc;

use crate::domain::telemetry::harnesses::IRankingHarnessAdapter;

pub fn adapters() -> Vec<Arc<dyn IRankingHarnessAdapter>> {
    let mut out: Vec<Arc<dyn IRankingHarnessAdapter>> = Vec::new();
    for a in cline_family::adapters() {
        out.push(Arc::new(*a));
    }
    for a in copilot_and_ide::adapters() {
        out.push(Arc::new(*a));
    }
    out
}
