// [LAYER: DOMAIN]
//! Block Goose open-source developer agent adapter.

use crate::domain::telemetry::harnesses::types::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const fn adapter() -> StaticHarnessAdapter {
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "goose",
        display_name: "Goose",
        monogram: "GS",
        color_hex: "#14b8a6",
        category: HarnessCategory::CliAgent,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::ByokAndLocal,
        native_providers: &["anthropic", "openai", "gemini", "openrouter", "ollama"],
        supports_byok: true,
        supports_local_models: true,
        config_path: "~/.config/goose/config.yaml",
        summary: "Block extensible open-source developer agent with BYOK, local runtimes, and Streamable HTTP MCP extensions.",
        aliases: &["block-goose", "goose-cli", "goose-agent"],
        match_priority: 92,
        client_signatures: &["goose", "block-goose", "goose-cli", "goose-desktop"],
        extension_ids: &[],
        tool_fingerprints: &["developer__shell", "developer__text_editor", "platform__manage_extensions"],
        env_markers: &["GOOSE_PROVIDER", "GOOSE_MODEL", "GOOSE_CLI"],
    })
}
