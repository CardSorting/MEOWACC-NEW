// [LAYER: DOMAIN]
//! Cloud autonomous software engineering harness adapters (OpenHands, Devin).

use crate::domain::telemetry::harnesses::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const ALL: &[StaticHarnessAdapter] = &[
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "openhands",
        display_name: "OpenHands",
        monogram: "OH",
        color_hex: "#6366f1",
        category: HarnessCategory::CloudAgent,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::ByokAndLocal,
        native_providers: &["anthropic", "openai", "openrouter", "litellm", "ollama"],
        supports_byok: true,
        supports_local_models: true,
        config_path: "config.toml [mcp]",
        summary: "Open-source autonomous software engineering agent synced via HTTP MCP across LiteLLM, OpenRouter, and direct APIs.",
        aliases: &["open-hands", "opendevin", "all-hands"],
    }),
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "devin",
        display_name: "Devin",
        monogram: "DV",
        color_hex: "#00b894",
        category: HarnessCategory::CloudAgent,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::CloudManaged,
        native_providers: &["anthropic", "openai"],
        supports_byok: false,
        supports_local_models: false,
        config_path: "Devin MCP Marketplace",
        summary: "Cloud autonomous software engineer synced via Streamable HTTP MCP.",
        aliases: &["cognition-devin", "devin-ai"],
    }),
];

pub fn adapters() -> &'static [StaticHarnessAdapter] {
    ALL
}
