// [LAYER: DOMAIN]
//! Cloud autonomous agent & Custom MCP harness family.

pub mod cloud_agents;
pub mod custom_mcp;

use std::sync::Arc;

use crate::domain::telemetry::harnesses::IRankingHarnessAdapter;

pub fn adapters() -> Vec<Arc<dyn IRankingHarnessAdapter>> {
    let mut out: Vec<Arc<dyn IRankingHarnessAdapter>> = Vec::new();
    for a in cloud_agents::adapters() {
        out.push(Arc::new(*a));
    }
    out.push(Arc::new(custom_mcp::adapter()));
    out
}
