// [LAYER: DOMAIN]
//! OpenAI Codex CLI harness adapter.

use crate::domain::telemetry::harnesses::types::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const fn adapter() -> StaticHarnessAdapter {
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "codex-cli",
        display_name: "Codex CLI",
        monogram: "CX",
        color_hex: "#10b981",
        category: HarnessCategory::CliAgent,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::LabFirstByok,
        native_providers: &["openai-codex", "openai", "azure", "ollama"],
        supports_byok: true,
        supports_local_models: true,
        config_path: "~/.codex/config.toml",
        summary: "OpenAI local coding agent synced via `[mcp_servers.meowacc]`; routes through OpenAI Codex subscription, OpenAI Responses API, Azure, or local OpenAI-compatible runtimes.",
        aliases: &["codex", "openai-codex", "openai-codex-cli", "codex_cli"],
        match_priority: 96,
        client_signatures: &[
            "codex-cli",
            "codex-mcp",
            "codex-rs",
            "codex_cli_rs",
            "openai-codex",
            "codex/",
        ],
        extension_ids: &["openai.chatgpt"],
        tool_fingerprints: &["apply_patch", "shell_command", "update_plan", "exec_command"],
        env_markers: &["CODEX_HOME", "CODEX_SANDBOX", "CODEX_THREAD_ID"],
    })
}
