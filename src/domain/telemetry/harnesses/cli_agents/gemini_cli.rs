// [LAYER: DOMAIN]
//! Google Gemini CLI harness adapter.

use crate::domain::telemetry::harnesses::types::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const fn adapter() -> StaticHarnessAdapter {
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "gemini-cli",
        display_name: "Gemini CLI",
        monogram: "GM",
        color_hex: "#4285f4",
        category: HarnessCategory::CliAgent,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::LabFirstByok,
        native_providers: &["gemini", "google-vertex"],
        supports_byok: true,
        supports_local_models: false,
        config_path: "~/.gemini/settings.json",
        summary: "Google open-source terminal agent synced via `mcpServers` remote HTTP config; routes through Gemini API and Vertex AI.",
        aliases: &["gemini", "google-gemini-cli", "gemini_cli"],
        match_priority: 95,
        client_signatures: &[
            "gemini-cli",
            "google-gemini-cli",
            "gemini-cli-mcp",
            "@google/gemini-cli",
        ],
        extension_ids: &[],
        tool_fingerprints: &[
            "read_many_files",
            "run_shell_command",
            "save_memory",
            "google_web_search",
        ],
        env_markers: &["GEMINI_CLI", "GEMINI_CLI_SYSTEM_SETTINGS_PATH"],
    })
}
