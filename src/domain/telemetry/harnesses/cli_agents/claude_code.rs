// [LAYER: DOMAIN]
//! Anthropic Claude Code CLI harness adapter.

use crate::domain::telemetry::harnesses::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const fn adapter() -> StaticHarnessAdapter {
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "claude-code",
        display_name: "Claude Code",
        monogram: "CC",
        color_hex: "#d97706",
        category: HarnessCategory::CliAgent,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::LabFirstByok,
        native_providers: &[
            "anthropic",
            "claude-subscription",
            "amazon-bedrock",
            "google-vertex",
        ],
        supports_byok: true,
        supports_local_models: false,
        config_path: "~/.claude.json",
        summary: "Anthropic terminal coding agent synced via `claude mcp add --transport http`; routes primarily through Anthropic API, Claude Subscription, Bedrock, and Vertex.",
        aliases: &["claude", "claudecode", "claude_code", "anthropic-claude-code"],
    })
}
