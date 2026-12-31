// [LAYER: CORE]
//! CoinMarketCap-style AI Model Tokenomics, Exchanges, Categories, Harnesses & Methods Engine.
//!
//! Broken down into focused submodules:
//! - `helpers`: shared bucket aggregation, adaptive chart series, billing & sentiment helpers
//! - `snapshot`: unified `market_snapshot` builder, venue/asset ranking & exchanges hub
//! - `harnesses`: `market_harnesses` & bidirectional Harness x Provider x Model matrix
//! - `methods`: `market_methods` attribution/category/transport rollups & striped pool stats
//! - `categories`: `market_categories` taxonomy builder
//! - `analytics`: movers, signals, protocols, MEOW-10 index & asset/provider lookups

mod analytics;
mod categories;
mod harnesses;
mod helpers;
mod methods;
mod snapshot;
mod trends;

pub use self::trends::is_valid_harness_trend_slug;
