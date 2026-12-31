// [LAYER: DOMAIN]
//! Continue open-source IDE autopilot harness adapter.

use crate::domain::telemetry::harnesses::types::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const fn adapter() -> StaticHarnessAdapter {
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "continue",
        display_name: "Continue",
        monogram: "CN",
        color_hex: "#a855f7",
        category: HarnessCategory::IdeExtension,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::ByokAndLocal,
        native_providers: &["ollama", "anthropic", "openai", "mistral", "openrouter"],
        supports_byok: true,
        supports_local_models: true,
        config_path: ".continue/mcpServers/meowacc.yaml",
        summary: "Open-source IDE autopilot with deep local/Ollama and BYOK provider configs synced via `.continue/mcpServers`.",
        aliases: &["continue-dev", "continuedev"],
        match_priority: 91,
        client_signatures: &[
            "continue.dev",
            "continuedev",
            "continue-dev",
            "continue/",
            "continue-cli",
        ],
        extension_ids: &["continue.continue"],
        tool_fingerprints: &[
            "builtin_read_file",
            "builtin_edit_existing_file",
            "builtin_run_terminal_command",
        ],
        env_markers: &["CONTINUE_GLOBAL_DIR", "CONTINUE_CLI"],
    })
}
