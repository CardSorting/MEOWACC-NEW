// [LAYER: DOMAIN]
//! Terminal & CLI coding agent harness adapters (Claude Code, Codex CLI, OpenCode, Aider, Amp, Goose, Gemini CLI).

use crate::domain::telemetry::harnesses::{
    descriptor_from_spec, HarnessCategory, HarnessStaticSpec, HarnessSyncTransport,
    IRankingHarnessAdapter, RankingHarnessDescriptor,
};

#[derive(Debug, Clone, Copy)]
pub struct CliAgentHarnessAdapter {
    spec: HarnessStaticSpec,
}

impl CliAgentHarnessAdapter {
    pub const ALL: &'static [Self] = &[
        Self {
            spec: HarnessStaticSpec {
                id: "claude-code",
                display_name: "Claude Code",
                monogram: "CC",
                color_hex: "#d97706",
                category: HarnessCategory::CliAgent,
                sync_transport: HarnessSyncTransport::McpStreamableHttp,
                config_path: "~/.claude.json",
                summary:
                    "Anthropic terminal coding agent synced via `claude mcp add --transport http`.",
                aliases: &[
                    "claude",
                    "claudecode",
                    "claude_code",
                    "anthropic-claude-code",
                ],
            },
        },
        Self {
            spec: HarnessStaticSpec {
                id: "codex-cli",
                display_name: "Codex CLI",
                monogram: "CX",
                color_hex: "#10b981",
                category: HarnessCategory::CliAgent,
                sync_transport: HarnessSyncTransport::McpStreamableHttp,
                config_path: "~/.codex/config.toml",
                summary:
                    "OpenAI local coding agent synced via `[mcp_servers.meowacc]` in config.toml.",
                aliases: &["codex", "openai-codex", "openai-codex-cli", "codex_cli"],
            },
        },
        Self {
            spec: HarnessStaticSpec {
                id: "opencode",
                display_name: "OpenCode",
                monogram: "OC",
                color_hex: "#38bdf8",
                category: HarnessCategory::CliAgent,
                sync_transport: HarnessSyncTransport::McpStreamableHttp,
                config_path: "opencode.json",
                summary:
                    "Open-source terminal TUI coding agent with native remote MCP server support.",
                aliases: &["open-code", "open_code", "sst-opencode"],
            },
        },
        Self {
            spec: HarnessStaticSpec {
                id: "gemini-cli",
                display_name: "Gemini CLI",
                monogram: "GM",
                color_hex: "#4285f4",
                category: HarnessCategory::CliAgent,
                sync_transport: HarnessSyncTransport::McpStreamableHttp,
                config_path: "~/.gemini/settings.json",
                summary:
                    "Google open-source terminal agent synced via `mcpServers` remote HTTP config.",
                aliases: &["gemini", "google-gemini-cli", "gemini_cli"],
            },
        },
        Self {
            spec: HarnessStaticSpec {
                id: "aider",
                display_name: "Aider",
                monogram: "AD",
                color_hex: "#22c55e",
                category: HarnessCategory::CliAgent,
                sync_transport: HarnessSyncTransport::McpStdioBridge,
                config_path: ".aider.conf.yml",
                summary:
                    "Git-native terminal AI pair programmer synced via MEOW/ACC MCP stdio bridge.",
                aliases: &["aider-chat", "aider_chat"],
            },
        },
        Self {
            spec: HarnessStaticSpec {
                id: "amp",
                display_name: "Amp",
                monogram: "AM",
                color_hex: "#f97316",
                category: HarnessCategory::CliAgent,
                sync_transport: HarnessSyncTransport::McpStreamableHttp,
                config_path: "~/.config/amp/settings.json",
                summary: "Sourcegraph coding agent synced via `amp.mcpServers`.",
                aliases: &["sourcegraph-amp", "amp-cli"],
            },
        },
        Self {
            spec: HarnessStaticSpec {
                id: "goose",
                display_name: "Goose",
                monogram: "GS",
                color_hex: "#14b8a6",
                category: HarnessCategory::CliAgent,
                sync_transport: HarnessSyncTransport::McpStreamableHttp,
                config_path: "~/.config/goose/config.yaml",
                summary: "Block extensible open-source developer agent with MCP extension support.",
                aliases: &["block-goose", "goose-cli"],
            },
        },
    ];

    pub fn all() -> &'static [Self] {
        Self::ALL
    }
}

impl IRankingHarnessAdapter for CliAgentHarnessAdapter {
    fn id(&self) -> &'static str {
        self.spec.id
    }

    fn aliases(&self) -> &'static [&'static str] {
        self.spec.aliases
    }

    fn descriptor(&self) -> RankingHarnessDescriptor {
        descriptor_from_spec(self.spec)
    }
}
