// [LAYER: DOMAIN]
//! Cursor AI IDE harness adapter.

use crate::domain::telemetry::harnesses::types::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const fn adapter() -> StaticHarnessAdapter {
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "cursor",
        display_name: "Cursor",
        monogram: "CR",
        color_hex: "#4c73ff",
        category: HarnessCategory::AiIde,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::MultiProviderRouter,
        native_providers: &["anthropic", "openai", "gemini", "xai", "deepseek"],
        supports_byok: true,
        supports_local_models: false,
        config_path: ".cursor/mcp.json",
        summary: "AI-first code editor synced via Streamable HTTP in `.cursor/mcp.json`, routing across Claude, GPT, Gemini, Grok, and DeepSeek.",
        aliases: &["cursor-ide", "cursor-agent", "cursor_ide"],
        match_priority: 92,
        client_signatures: &[
            "cursor-vscode",
            "cursor-agent",
            "cursor-ide",
            "cursor.sh",
            "cursor.com",
            "cursor/",
            "cursor",
        ],
        extension_ids: &["anysphere.cursor", "anysphere.cursor-always-local"],
        tool_fingerprints: &[
            "codebase_search",
            "run_terminal_cmd",
            "edit_file",
            "list_dir",
            "grep_search",
        ],
        env_markers: &["CURSOR_TRACE_ID", "CURSOR_CLI", "CURSOR_AGENT"],
    })
}
