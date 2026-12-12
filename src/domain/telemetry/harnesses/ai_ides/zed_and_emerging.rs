// [LAYER: DOMAIN]
//! Zed AI, Kiro, and Trae AI IDE harness adapters.

use crate::domain::telemetry::harnesses::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const ALL: &[StaticHarnessAdapter] = &[
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "zed-ai",
        display_name: "Zed AI",
        monogram: "ZD",
        color_hex: "#3b82f6",
        category: HarnessCategory::AiIde,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::ByokAndLocal,
        native_providers: &["anthropic", "openai", "gemini", "ollama", "openrouter"],
        supports_byok: true,
        supports_local_models: true,
        config_path: "~/.config/zed/settings.json",
        summary: "High-speed native Rust editor with built-in MCP context servers, BYOK keys, and local Ollama routing.",
        aliases: &["zed", "zed-editor", "zed_ai"],
    }),
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "kiro",
        display_name: "Kiro",
        monogram: "KR",
        color_hex: "#9333ea",
        category: HarnessCategory::AiIde,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::LabFirstByok,
        native_providers: &["amazon-bedrock", "anthropic"],
        supports_byok: false,
        supports_local_models: false,
        config_path: ".kiro/settings/mcp.json",
        summary: "Spec-driven agentic IDE synced via workspace `.kiro/settings/mcp.json`, routed via AWS Bedrock & Anthropic.",
        aliases: &["kiro-ide", "aws-kiro"],
    }),
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "trae",
        display_name: "Trae",
        monogram: "TR",
        color_hex: "#e11d48",
        category: HarnessCategory::AiIde,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::MultiProviderRouter,
        native_providers: &["anthropic", "openai", "deepseek", "gemini"],
        supports_byok: true,
        supports_local_models: false,
        config_path: ".trae/mcp.json",
        summary: "Adaptive AI IDE with Streamable HTTP MCP server integration across frontier and DeepSeek models.",
        aliases: &["trae-ide", "trae-ai"],
    }),
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "jetbrains-junie",
        display_name: "JetBrains Junie",
        monogram: "JB",
        color_hex: "#fe315d",
        category: HarnessCategory::AiIde,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::MultiProviderRouter,
        native_providers: &["anthropic", "openai", "gemini"],
        supports_byok: true,
        supports_local_models: false,
        config_path: "Settings -> Tools -> MCP Servers",
        summary: "JetBrains autonomous coding agent across IntelliJ, PyCharm, WebStorm, and RustRover synced via MCP.",
        aliases: &["junie", "jetbrains", "intellij", "pycharm", "webstorm", "rustrover"],
    }),
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "claude-desktop",
        display_name: "Claude Desktop",
        monogram: "CD",
        color_hex: "#c26d27",
        category: HarnessCategory::AiIde,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::LabFirstByok,
        native_providers: &["anthropic", "claude-subscription"],
        supports_byok: false,
        supports_local_models: false,
        config_path: "claude_desktop_config.json",
        summary: "Anthropic desktop client with native MCP connector support for coding & research workflows.",
        aliases: &["claude-ai", "claude_desktop", "anthropic-desktop"],
    }),
];

pub fn adapters() -> &'static [StaticHarnessAdapter] {
    ALL
}
