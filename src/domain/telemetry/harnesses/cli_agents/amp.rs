// [LAYER: DOMAIN]
//! Sourcegraph Amp coding agent adapter.

use crate::domain::telemetry::harnesses::types::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const fn adapter() -> StaticHarnessAdapter {
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "amp",
        display_name: "Amp",
        monogram: "AM",
        color_hex: "#f97316",
        category: HarnessCategory::CliAgent,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::MultiProviderRouter,
        native_providers: &["anthropic", "openai", "gemini"],
        supports_byok: false,
        supports_local_models: false,
        config_path: "~/.config/amp/settings.json",
        summary:
            "Sourcegraph coding agent synced via `amp.mcpServers` with multi-frontier routing.",
        aliases: &["sourcegraph-amp", "amp-cli", "ampcode"],
        match_priority: 92,
        client_signatures: &[
            "sourcegraph-amp",
            "ampcode",
            "amp-cli",
            "amp/",
            "ampcode.com",
        ],
        extension_ids: &["sourcegraph.amp"],
        tool_fingerprints: &["oracle", "finder", "mermaid", "read_thread"],
        env_markers: &["AMP_API_URL", "AMP_THREAD_ID"],
    })
}
