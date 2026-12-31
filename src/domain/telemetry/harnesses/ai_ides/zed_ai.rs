// [LAYER: DOMAIN]
//! Zed AI native Rust editor harness adapter.

use crate::domain::telemetry::harnesses::types::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const fn adapter() -> StaticHarnessAdapter {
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
        match_priority: 90,
        client_signatures: &["zed-editor", "zed-assistant", "zed.dev", "zed-ai", "zed/"],
        extension_ids: &[],
        tool_fingerprints: &["diagnostics", "fetch", "terminal", "edit_file"],
        env_markers: &["ZED_TERM", "ZED_ENVIRONMENT"],
    })
}
