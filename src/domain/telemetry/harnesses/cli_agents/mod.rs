// [LAYER: DOMAIN]
//! CLI coding agent harness family broken into per-harness submodules.

pub mod claude_code;
pub mod codex_cli;
pub mod gemini_cli;
pub mod open_cli;

use std::sync::Arc;

use crate::domain::telemetry::harnesses::IRankingHarnessAdapter;

pub fn adapters() -> Vec<Arc<dyn IRankingHarnessAdapter>> {
    let mut out: Vec<Arc<dyn IRankingHarnessAdapter>> = vec![
        Arc::new(claude_code::adapter()),
        Arc::new(codex_cli::adapter()),
        Arc::new(gemini_cli::adapter()),
    ];
    for a in open_cli::adapters() {
        out.push(Arc::new(*a));
    }
    out
}
