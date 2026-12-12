// [LAYER: CORE]
//! Application use-case orchestration layer.
//! Coordinates `domain` contracts and `infrastructure` adapters. Never imports `ui`.

mod auth_service;
mod billing_service;
mod device_auth;
mod org_ops;
pub mod studio_service;
pub mod telemetry_kernel;
mod telemetry_rankings;

pub use self::studio_service::StudioService;
pub use self::telemetry_kernel::{TelemetryKernel, TelemetryKernelConfig};
