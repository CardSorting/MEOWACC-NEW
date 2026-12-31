// [LAYER: DOMAIN]
//! Native MEOW/ACC & HEAV3NS-CODE runtime harness family.

pub mod heav3ns_code;

use std::sync::Arc;

use crate::domain::telemetry::harnesses::types::IRankingHarnessAdapter;

pub fn adapters() -> Vec<Arc<dyn IRankingHarnessAdapter>> {
    vec![Arc::new(heav3ns_code::adapter())]
}
