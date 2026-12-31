// [LAYER: DOMAIN]
//! Emerging open-source AI IDE adapters: Void Editor and PearAI.

use crate::domain::telemetry::harnesses::types::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const ALL: &[StaticHarnessAdapter] = &[
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "void-editor",
        display_name: "Void Editor",
        monogram: "VD",
        color_hex: "#6366f1",
        category: HarnessCategory::AiIde,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::ByokAndLocal,
        native_providers: &["anthropic", "openai", "ollama", "openrouter", "deepseek"],
        supports_byok: true,
        supports_local_models: true,
        config_path: "~/.void/mcp.json",
        summary: "Open-source VS Code AI fork prioritizing BYOK keys, private local Ollama/vLLM routing, and direct MCP tools.",
        aliases: &["void", "void-ide", "voideditor", "void_editor"],
        match_priority: 91,
        client_signatures: &["void-editor", "void-ide", "voideditor.com", "void/"],
        extension_ids: &["voideditor.void"],
        tool_fingerprints: &["rewrite_file", "edit_file", "run_command", "read_lint_errors"],
        env_markers: &["VOID_EDITOR", "VOID_IDE"],
    }),
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "pearai",
        display_name: "PearAI",
        monogram: "PA",
        color_hex: "#84cc16",
        category: HarnessCategory::AiIde,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::MultiProviderRouter,
        native_providers: &["anthropic", "openai", "openrouter", "ollama"],
        supports_byok: true,
        supports_local_models: true,
        config_path: ".pearai/mcp.json",
        summary: "Open-source AI code editor combining Roo/Continue workflows with Streamable HTTP MCP routing.",
        aliases: &["pear-ai", "pearai-ide", "trypear"],
        match_priority: 91,
        client_signatures: &["pearai", "pear-ai", "trypear.ai"],
        extension_ids: &["pearai.pearai"],
        tool_fingerprints: &["pearai_search", "pearai_edit"],
        env_markers: &["PEARAI_SESSION"],
    }),
];

pub fn adapters() -> &'static [StaticHarnessAdapter] {
    ALL
}
