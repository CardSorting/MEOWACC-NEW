// [LAYER: DOMAIN]
//! Cline-lineage autonomous IDE extension adapters (Cline, Roo Code, Kilo Code).

use crate::domain::telemetry::harnesses::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const ALL: &[StaticHarnessAdapter] = &[
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "cline",
        display_name: "Cline",
        monogram: "CL",
        color_hex: "#ec4899",
        category: HarnessCategory::IdeExtension,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::ByokAndLocal,
        native_providers: &["openrouter", "anthropic", "openai", "gemini", "ollama"],
        supports_byok: true,
        supports_local_models: true,
        config_path: "cline_mcp_settings.json",
        summary: "Autonomous VS Code coding agent with BYOK/OpenRouter/local routing and native Streamable HTTP MCP reporting.",
        aliases: &["claude-dev", "cline-vscode"],
    }),
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "roo-code",
        display_name: "Roo Code",
        monogram: "RC",
        color_hex: "#f43f5e",
        category: HarnessCategory::IdeExtension,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::ByokAndLocal,
        native_providers: &["openrouter", "anthropic", "openai", "deepseek", "ollama"],
        supports_byok: true,
        supports_local_models: true,
        config_path: ".roo/mcp.json",
        summary: "Multi-mode agentic VS Code extension synced via `.roo/mcp.json` with per-mode provider profiles.",
        aliases: &["roo", "roocode", "roo-cline", "roo_code"],
    }),
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "kilo-code",
        display_name: "Kilo Code",
        monogram: "KC",
        color_hex: "#eab308",
        category: HarnessCategory::IdeExtension,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::MultiProviderRouter,
        native_providers: &["openrouter", "anthropic", "openai", "gemini", "ollama"],
        supports_byok: true,
        supports_local_models: true,
        config_path: ".kilocode/mcp.json",
        summary: "Agentic IDE extension supporting multi-provider routing and live MEOW/ACC MCP turn telemetry.",
        aliases: &["kilo", "kilocode", "kilo_code"],
    }),
];

pub fn adapters() -> &'static [StaticHarnessAdapter] {
    ALL
}
