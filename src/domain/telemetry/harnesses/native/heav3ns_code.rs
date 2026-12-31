// [LAYER: DOMAIN]
//! MEOWACC native Rust DAG runtime harness adapter.

use crate::domain::telemetry::harnesses::types::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const fn adapter() -> StaticHarnessAdapter {
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "meowacc",
        display_name: "MEOWACC",
        monogram: "MA",
        color_hex: "#ff4fa3",
        category: HarnessCategory::NativeRuntime,
        sync_transport: HarnessSyncTransport::NativeGlxbV3,
        provider_strategy: HarnessProviderStrategy::MultiProviderRouter,
        native_providers: &[
            "openai-codex",
            "openai",
            "anthropic",
            "gemini",
            "openrouter",
            "ollama",
        ],
        supports_byok: true,
        supports_local_models: true,
        config_path: "~/.heav3ns/config.toml",
        summary: "Native Rust DAG coding harness with zero-PII structural receipt streaming, 65-provider routing, and GLXB v3 sharded sync.",
        aliases: &[
            "heav3ns-code",
            "heav3ns",
            "heav3ns-micro",
            "heavens",
            "heavens-code",
            "meowacc-code",
            "meowacc-native",
            "meowacc-vs",
        ],
        match_priority: 100,
        client_signatures: &[
            "meowacc",
            "meowacc-code",
            "meowacc-native",
            "meowacc-runtime",
            "meowacc-vs",
            "heav3ns",
            "heav3ns-code",
            "heavens-code",
            "heav3ns-micro",
        ],
        extension_ids: &["meowacc.meowacc", "meowacc.meowacc-vs", "meowacc.heav3ns-code"],
        tool_fingerprints: &["cas_snapshot", "cas_undo", "pod_swarm", "dag_dispatch"],
        env_markers: &["HEAV3NS_HOME", "HEAV3NS_WORKSPACE_ID", "HEAV3NS_MICRO"],
    })
}
