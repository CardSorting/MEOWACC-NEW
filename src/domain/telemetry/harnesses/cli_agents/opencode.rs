// [LAYER: DOMAIN]
//! OpenCode terminal TUI coding agent adapter.

use crate::domain::telemetry::harnesses::types::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const fn adapter() -> StaticHarnessAdapter {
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
        match_priority: 93,
        client_signatures: &["opencode", "open-code", "sst-opencode", "opencode.ai"],
        extension_ids: &["sst-dev.opencode"],
        tool_fingerprints: &["patch", "todowrite", "todoread", "lsp_diagnostics"],
        env_markers: &["OPENCODE", "OPENCODE_CONFIG", "OPENCODE_CONFIG_CONTENT"],
    })
}
