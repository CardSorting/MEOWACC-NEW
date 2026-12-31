// [LAYER: DOMAIN]
//! Cline autonomous VS Code extension harness adapter.

use crate::domain::telemetry::harnesses::types::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const fn adapter() -> StaticHarnessAdapter {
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
        match_priority: 90,
        client_signatures: &["cline", "claude-dev", "saoudrizwan", "cline.bot"],
        extension_ids: &["saoudrizwan.claude-dev"],
        tool_fingerprints: &[
            "attempt_completion",
            "replace_in_file",
            "ask_followup_question",
            "execute_command",
        ],
        env_markers: &["CLINE_ACTIVE", "CLINE_TASK_ID"],
    })
}
