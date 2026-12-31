// [LAYER: DOMAIN]
//! Anthropic Claude Code CLI harness adapter.

use crate::domain::telemetry::harnesses::types::{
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
        match_priority: 96,
        client_signatures: &[
            "claude-code",
            "claudecode",
            "claude_code",
            "claude-cli",
            "anthropic/claude-code",
            "claude.ai/code",
        ],
        extension_ids: &["anthropic.claude-code"],
        tool_fingerprints: &[
            "MultiEdit",
            "TodoWrite",
            "NotebookEdit",
            "Bash",
            "WebFetch",
            "LS",
        ],
        env_markers: &["CLAUDE_CODE", "CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT"],
    })
}
