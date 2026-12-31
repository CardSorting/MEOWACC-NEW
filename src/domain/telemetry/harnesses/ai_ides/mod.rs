// [LAYER: DOMAIN]
//! AI-native IDE & desktop family module registry (10 harnesses).

pub mod antigravity;
pub mod claude_desktop;
pub mod cursor;
pub mod emerging_ides;
pub mod jetbrains_junie;
pub mod kiro;
pub mod trae;
pub mod windsurf;
pub mod zed_ai;

use std::sync::Arc;

use crate::domain::telemetry::harnesses::types::IRankingHarnessAdapter;

pub fn adapters() -> Vec<Arc<dyn IRankingHarnessAdapter>> {
    let mut out: Vec<Arc<dyn IRankingHarnessAdapter>> = vec![
        Arc::new(cursor::adapter()),
        Arc::new(windsurf::adapter()),
        Arc::new(antigravity::adapter()),
        Arc::new(zed_ai::adapter()),
        Arc::new(kiro::adapter()),
        Arc::new(trae::adapter()),
        Arc::new(jetbrains_junie::adapter()),
        Arc::new(claude_desktop::adapter()),
    ];
    for a in emerging_ides::adapters() {
        out.push(Arc::new(*a));
    }
    out
}
