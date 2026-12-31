// [LAYER: DOMAIN]
//! Windsurf Cascade IDE harness adapter.

use crate::domain::telemetry::harnesses::types::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const fn adapter() -> StaticHarnessAdapter {
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "windsurf",
        display_name: "Windsurf",
        monogram: "WS",
        color_hex: "#06b6d4",
        category: HarnessCategory::AiIde,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::MultiProviderRouter,
        native_providers: &["anthropic", "openai", "gemini", "xai", "deepseek"],
        supports_byok: false,
        supports_local_models: false,
        config_path: "~/.codeium/windsurf/mcp_config.json",
        summary: "Cascade agentic IDE synced via remote MCP server configuration across frontier cloud providers.",
        aliases: &["codeium-windsurf", "cascade", "windsurf-ide"],
        match_priority: 92,
        client_signatures: &[
            "windsurf",
            "codeium",
            "cascade",
            "windsurf-ide",
            "codeium.com",
        ],
        extension_ids: &["codeium.windsurf", "codeium.codeium"],
        tool_fingerprints: &[
            "find_by_name",
            "grep_search",
            "write_to_file",
            "run_command",
            "command_status",
        ],
        env_markers: &["WINDSURF_SESSION", "CODEIUM_WINDSURF"],
    })
}
