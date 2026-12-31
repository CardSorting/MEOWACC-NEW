// [LAYER: DOMAIN]
//! Aider Git-native terminal AI pair programmer adapter.

use crate::domain::telemetry::harnesses::types::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const fn adapter() -> StaticHarnessAdapter {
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
        aliases: &["aider-chat", "aider_chat", "aider-desk"],
        match_priority: 92,
        client_signatures: &["aider", "aider-desk", "aider.chat", "aider-chat"],
        extension_ids: &[],
        tool_fingerprints: &["search_replace_block", "repo_map", "git_commit"],
        env_markers: &["AIDER_MODEL", "AIDER_DARK_MODE", "AIDER_CONFIG"],
    })
}
