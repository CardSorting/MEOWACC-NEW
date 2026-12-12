// [LAYER: DOMAIN]
//! AI-native IDE harness adapters (Cursor, Windsurf, Antigravity, Zed AI, Kiro, Trae).

use crate::domain::telemetry::harnesses::{
    descriptor_from_spec, HarnessCategory, HarnessStaticSpec, HarnessSyncTransport,
    IRankingHarnessAdapter, RankingHarnessDescriptor,
};

#[derive(Debug, Clone, Copy)]
pub struct AiIdeHarnessAdapter {
    spec: HarnessStaticSpec,
}

impl AiIdeHarnessAdapter {
    pub const ALL: &'static [Self] = &[
        Self {
            spec: HarnessStaticSpec {
                id: "cursor",
                display_name: "Cursor",
                monogram: "CR",
                color_hex: "#4c73ff",
                category: HarnessCategory::AiIde,
                sync_transport: HarnessSyncTransport::McpStreamableHttp,
                config_path: ".cursor/mcp.json",
                summary: "AI-first code editor synced via Streamable HTTP in `.cursor/mcp.json`.",
                aliases: &["cursor-ide", "cursor-agent", "cursor_ide"],
            },
        },
        Self {
            spec: HarnessStaticSpec {
                id: "windsurf",
                display_name: "Windsurf",
                monogram: "WS",
                color_hex: "#06b6d4",
                category: HarnessCategory::AiIde,
                sync_transport: HarnessSyncTransport::McpStreamableHttp,
                config_path: "~/.codeium/windsurf/mcp_config.json",
                summary: "Cascade agentic IDE synced via remote MCP server configuration.",
                aliases: &["codeium-windsurf", "cascade", "windsurf-ide"],
            },
        },
        Self {
            spec: HarnessStaticSpec {
                id: "antigravity",
                display_name: "Antigravity",
                monogram: "AG",
                color_hex: "#8b5cf6",
                category: HarnessCategory::AiIde,
                sync_transport: HarnessSyncTransport::McpStreamableHttp,
                config_path: "~/.gemini/antigravity/mcp_config.json",
                summary:
                    "Google DeepMind agentic IDE & CLI synced natively via MCP Streamable HTTP.",
                aliases: &["antigravity-ide", "agy", "agy-cli", "google-antigravity"],
            },
        },
        Self {
            spec: HarnessStaticSpec {
                id: "zed-ai",
                display_name: "Zed AI",
                monogram: "ZD",
                color_hex: "#3b82f6",
                category: HarnessCategory::AiIde,
                sync_transport: HarnessSyncTransport::McpStreamableHttp,
                config_path: "~/.config/zed/settings.json",
                summary: "High-speed native Rust editor with built-in MCP context server support.",
                aliases: &["zed", "zed-editor", "zed_ai"],
            },
        },
        Self {
            spec: HarnessStaticSpec {
                id: "kiro",
                display_name: "Kiro",
                monogram: "KR",
                color_hex: "#9333ea",
                category: HarnessCategory::AiIde,
                sync_transport: HarnessSyncTransport::McpStreamableHttp,
                config_path: ".kiro/settings/mcp.json",
                summary: "Spec-driven agentic IDE synced via workspace `.kiro/settings/mcp.json`.",
                aliases: &["kiro-ide", "aws-kiro"],
            },
        },
        Self {
            spec: HarnessStaticSpec {
                id: "trae",
                display_name: "Trae",
                monogram: "TR",
                color_hex: "#e11d48",
                category: HarnessCategory::AiIde,
                sync_transport: HarnessSyncTransport::McpStreamableHttp,
                config_path: ".trae/mcp.json",
                summary: "Adaptive AI IDE with Streamable HTTP MCP server integration.",
                aliases: &["trae-ide", "trae-ai"],
            },
        },
    ];

    pub fn all() -> &'static [Self] {
        Self::ALL
    }
}

impl IRankingHarnessAdapter for AiIdeHarnessAdapter {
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
