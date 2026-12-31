// [LAYER: DOMAIN]
//! OpenHands autonomous software engineering agent adapter.

use crate::domain::telemetry::harnesses::types::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const fn adapter() -> StaticHarnessAdapter {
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
        match_priority: 93,
        client_signatures: &[
            "openhands",
            "open-hands",
            "all-hands",
            "opendevin",
            "all-hands.dev",
        ],
        extension_ids: &[],
        tool_fingerprints: &["execute_bash", "str_replace_editor", "finish", "think"],
        env_markers: &["OPENHANDS_RUNTIME", "OH_SESSION_ID"],
    })
}
