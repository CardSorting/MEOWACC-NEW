// [LAYER: DOMAIN]
//! GitHub Copilot, Continue, and Augment Code IDE extension adapters.

use crate::domain::telemetry::harnesses::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const ALL: &[StaticHarnessAdapter] = &[
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "github-copilot",
        display_name: "GitHub Copilot",
        monogram: "GH",
        color_hex: "#6e7681",
        category: HarnessCategory::IdeExtension,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::MultiProviderRouter,
        native_providers: &["openai", "anthropic", "gemini", "xai"],
        supports_byok: true,
        supports_local_models: false,
        config_path: ".vscode/mcp.json",
        summary: "VS Code Copilot Agent Mode synced via `.vscode/mcp.json` across OpenAI, Anthropic, Gemini, and xAI.",
        aliases: &["copilot", "vscode-copilot", "gh-copilot", "github_copilot"],
    }),
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "continue",
        display_name: "Continue",
        monogram: "CN",
        color_hex: "#a855f7",
        category: HarnessCategory::IdeExtension,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::ByokAndLocal,
        native_providers: &["ollama", "anthropic", "openai", "mistral", "openrouter"],
        supports_byok: true,
        supports_local_models: true,
        config_path: ".continue/mcpServers/meowacc.yaml",
        summary: "Open-source IDE autopilot with deep local/Ollama and BYOK provider configs synced via `.continue/mcpServers`.",
        aliases: &["continue-dev", "continuedev"],
    }),
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "augment-code",
        display_name: "Augment Code",
        monogram: "AU",
        color_hex: "#0ea5e9",
        category: HarnessCategory::IdeExtension,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::MultiProviderRouter,
        native_providers: &["anthropic", "openai"],
        supports_byok: false,
        supports_local_models: false,
        config_path: "Augment MCP Settings",
        summary: "Context-engine coding agent with remote Streamable HTTP MCP support across frontier labs.",
        aliases: &["augment", "augmentcode", "augment_code"],
    }),
];

pub fn adapters() -> &'static [StaticHarnessAdapter] {
    ALL
}
