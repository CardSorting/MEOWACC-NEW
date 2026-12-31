// [LAYER: DOMAIN]
//! CLI coding agent family module registry (12 harnesses).

pub mod aider;
pub mod amazon_q;
pub mod amp;
pub mod claude_code;
pub mod codex_cli;
pub mod gemini_cli;
pub mod goose;
pub mod opencode;
pub mod terminal_specialists;

use std::sync::Arc;

use crate::domain::telemetry::harnesses::types::IRankingHarnessAdapter;

pub fn adapters() -> Vec<Arc<dyn IRankingHarnessAdapter>> {
    let mut out: Vec<Arc<dyn IRankingHarnessAdapter>> = vec![
        Arc::new(claude_code::adapter()),
        Arc::new(codex_cli::adapter()),
        Arc::new(gemini_cli::adapter()),
        Arc::new(opencode::adapter()),
        Arc::new(aider::adapter()),
        Arc::new(amp::adapter()),
        Arc::new(goose::adapter()),
        Arc::new(amazon_q::adapter()),
    ];
    for a in terminal_specialists::adapters() {
        out.push(Arc::new(*a));
    }
    out
}
