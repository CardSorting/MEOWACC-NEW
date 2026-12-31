// [LAYER: DOMAIN]
//! Custom & Community MCP harness adapter.

use crate::domain::telemetry::harnesses::types::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const fn adapter() -> StaticHarnessAdapter {
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "custom-mcp",
        display_name: "Custom MCP Harness",
        monogram: "MC",
        color_hex: "#64748b",
        category: HarnessCategory::CustomMcp,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::MultiProviderRouter,
        native_providers: &["openrouter", "openai", "anthropic", "gemini", "ollama"],
        supports_byok: true,
        supports_local_models: true,
        config_path: "https://meowacc.com/mcp",
        summary: "Any bespoke in-house, CI, or open-source coding agent speaking MCP 2025-03-26.",
        aliases: &["custom", "mcp", "custom_mcp", "unknown-harness"],
        match_priority: 1,
        client_signatures: &[],
        extension_ids: &[],
        tool_fingerprints: &[],
        env_markers: &[],
    })
}
