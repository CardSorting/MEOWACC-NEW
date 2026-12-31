// [LAYER: DOMAIN]
//! GitHub Copilot Agent Mode harness adapter.

use crate::domain::telemetry::harnesses::types::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const fn adapter() -> StaticHarnessAdapter {
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "github-copilot",
        display_name: "GitHub Copilot",
        monogram: "GH",
        color_hex: "#6e7681",
        category: HarnessCategory::IdeExtension,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::MultiProviderRouter,
        native_providers: &["openai", "anthropic", "gemini", "xai"],
        supports_byok: true,
        supports_local_models: false,
        config_path: ".vscode/mcp.json",
        summary: "VS Code Copilot Agent Mode synced via `.vscode/mcp.json` across OpenAI, Anthropic, Gemini, and xAI.",
        aliases: &["copilot", "vscode-copilot", "gh-copilot", "github_copilot"],
        // Broad fallback priority (25) so specific VS Code forks/extensions (Cursor, Cline, Roo) win first!
        match_priority: 25,
        client_signatures: &[
            "github-copilot",
            "copilot-chat",
            "vscode-copilot",
            "visual studio code",
            "vscode-webview",
            "vscode",
        ],
        extension_ids: &["github.copilot-chat", "github.copilot"],
        tool_fingerprints: &[
            "copilot_readFile",
            "copilot_replaceString",
            "run_in_terminal",
            "semantic_search",
        ],
        env_markers: &["GITHUB_COPILOT_CLI", "VSCODE_COPILOT"],
    })
}
