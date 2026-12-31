// [LAYER: DOMAIN]
//! Anthropic Claude Desktop MCP client adapter.

use crate::domain::telemetry::harnesses::types::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const fn adapter() -> StaticHarnessAdapter {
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
        match_priority: 94,
        client_signatures: &[
            "claude-desktop",
            "claude desktop",
            "claude-ai",
            "claude.ai",
        ],
        extension_ids: &[],
        tool_fingerprints: &["artifacts", "repl", "web_search"],
        env_markers: &["CLAUDE_DESKTOP"],
    })
}
