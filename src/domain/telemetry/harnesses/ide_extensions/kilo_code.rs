// [LAYER: DOMAIN]
//! Kilo Code agentic VS Code extension harness adapter.

use crate::domain::telemetry::harnesses::types::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const fn adapter() -> StaticHarnessAdapter {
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
        match_priority: 96,
        client_signatures: &["kilo-code", "kilocode", "kilocode.ai"],
        extension_ids: &["kilocode.kilo-code"],
        tool_fingerprints: &["switch_mode", "attempt_completion", "kilo_task"],
        env_markers: &["KILOCODE_ACTIVE"],
    })
}
