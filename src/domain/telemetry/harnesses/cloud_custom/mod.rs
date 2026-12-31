// [LAYER: DOMAIN]
//! Cloud autonomous & custom MCP family module registry (8 harnesses).

pub mod cloud_builders;
pub mod custom_mcp;
pub mod devin;
pub mod openhands;
pub mod swe_agent;

use std::sync::Arc;

use crate::domain::telemetry::harnesses::types::IRankingHarnessAdapter;

pub fn adapters() -> Vec<Arc<dyn IRankingHarnessAdapter>> {
    let mut out: Vec<Arc<dyn IRankingHarnessAdapter>> = vec![
        Arc::new(openhands::adapter()),
        Arc::new(devin::adapter()),
        Arc::new(swe_agent::adapter()),
    ];
    for a in cloud_builders::adapters() {
        out.push(Arc::new(*a));
    }
    out.push(Arc::new(custom_mcp::adapter()));
    out
}
