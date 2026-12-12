// [LAYER: DOMAIN]
//! Open-source & multi-provider terminal coding agent adapters (OpenCode, Aider, Amp, Goose).

use crate::domain::telemetry::harnesses::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const ALL: &[StaticHarnessAdapter] = &[
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "opencode",
        display_name: "OpenCode",
        monogram: "OC",
        color_hex: "#38bdf8",
        category: HarnessCategory::CliAgent,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::MultiProviderRouter,
        native_providers: &["openrouter", "anthropic", "openai", "gemini", "ollama"],
        supports_byok: true,
        supports_local_models: true,
        config_path: "opencode.json",
        summary: "Open-source terminal TUI coding agent with multi-provider routing and native remote MCP server support.",
        aliases: &["open-code", "open_code", "sst-opencode"],
    }),
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "aider",
        display_name: "Aider",
        monogram: "AD",
        color_hex: "#22c55e",
        category: HarnessCategory::CliAgent,
        sync_transport: HarnessSyncTransport::McpStdioBridge,
        provider_strategy: HarnessProviderStrategy::ByokAndLocal,
        native_providers: &["anthropic", "openai", "deepseek", "openrouter", "ollama"],
        supports_byok: true,
        supports_local_models: true,
        config_path: ".aider.conf.yml",
        summary: "Git-native terminal AI pair programmer supporting 50+ BYOK and local providers via MEOW/ACC MCP stdio bridge.",
        aliases: &["aider-chat", "aider_chat"],
    }),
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
        summary: "Sourcegraph coding agent synced via `amp.mcpServers` with multi-frontier routing.",
        aliases: &["sourcegraph-amp", "amp-cli"],
    }),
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
        aliases: &["block-goose", "goose-cli"],
    }),
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "amazon-q",
        display_name: "Amazon Q CLI",
        monogram: "AQ",
        color_hex: "#ff9900",
        category: HarnessCategory::CliAgent,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::LabFirstByok,
        native_providers: &["amazon-bedrock", "anthropic"],
        supports_byok: false,
        supports_local_models: false,
        config_path: "~/.aws/amazonq/mcp.json",
        summary: "AWS terminal developer agent synced via `~/.aws/amazonq/mcp.json`, routed via Amazon Bedrock.",
        aliases: &["amazonq", "aws-q-developer", "q-cli", "q-developer"],
    }),
];

pub fn adapters() -> &'static [StaticHarnessAdapter] {
    ALL
}
