// [LAYER: DOMAIN]
//! HEAV3NS-CODE native Rust DAG runtime harness adapter.

use crate::domain::telemetry::harnesses::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const fn adapter() -> StaticHarnessAdapter {
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "heav3ns-code",
        display_name: "HEAV3NS-CODE",
        monogram: "HC",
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
        summary: "Native Rust DAG coding harness with zero-PII HEAV3NS-MICRO receipt streaming, 65-provider routing, and GLXB v3 sharded sync.",
        aliases: &[
            "heav3ns",
            "heav3ns-micro",
            "heavens",
            "heavens-code",
            "meowacc",
            "meowacc-native",
        ],
        match_priority: 100,
        client_signatures: &[
            "heav3ns",
            "heavens-code",
            "heav3ns-micro",
            "meowacc-native",
            "meowacc-runtime",
        ],
        extension_ids: &["meowacc.heav3ns-code"],
        tool_fingerprints: &["cas_snapshot", "cas_undo", "pod_swarm", "dag_dispatch"],
        env_markers: &["HEAV3NS_HOME", "HEAV3NS_WORKSPACE_ID", "HEAV3NS_MICRO"],
    })
}
