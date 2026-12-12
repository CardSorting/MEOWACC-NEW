// [LAYER: DOMAIN]
//! IDE Extension coding harness adapters (Cline, Roo Code, Continue, Kilo Code, GitHub Copilot, Augment Code).

use crate::domain::telemetry::harnesses::{
    descriptor_from_spec, HarnessCategory, HarnessStaticSpec, HarnessSyncTransport,
    IRankingHarnessAdapter, RankingHarnessDescriptor,
};

#[derive(Debug, Clone, Copy)]
pub struct IdeExtensionHarnessAdapter {
    spec: HarnessStaticSpec,
}

impl IdeExtensionHarnessAdapter {
    pub const ALL: &'static [Self] = &[
        Self {
            spec: HarnessStaticSpec {
                id: "cline",
                display_name: "Cline",
                monogram: "CL",
                color_hex: "#ec4899",
                category: HarnessCategory::IdeExtension,
                sync_transport: HarnessSyncTransport::McpStreamableHttp,
                config_path: "cline_mcp_settings.json",
                summary:
                    "Autonomous VS Code coding agent with native Streamable HTTP MCP reporting.",
                aliases: &["claude-dev", "cline-vscode"],
            },
        },
        Self {
            spec: HarnessStaticSpec {
                id: "roo-code",
                display_name: "Roo Code",
                monogram: "RC",
                color_hex: "#f43f5e",
                category: HarnessCategory::IdeExtension,
                sync_transport: HarnessSyncTransport::McpStreamableHttp,
                config_path: ".roo/mcp.json",
                summary: "Multi-mode agentic VS Code extension synced via `.roo/mcp.json`.",
                aliases: &["roo", "roocode", "roo-cline", "roo_code"],
            },
        },
        Self {
            spec: HarnessStaticSpec {
                id: "github-copilot",
                display_name: "GitHub Copilot",
                monogram: "GH",
                color_hex: "#6e7681",
                category: HarnessCategory::IdeExtension,
                sync_transport: HarnessSyncTransport::McpStreamableHttp,
                config_path: ".vscode/mcp.json",
                summary: "VS Code Copilot Agent Mode synced via `.vscode/mcp.json` HTTP server.",
                aliases: &["copilot", "vscode-copilot", "gh-copilot", "github_copilot"],
            },
        },
        Self {
            spec: HarnessStaticSpec {
                id: "continue",
                display_name: "Continue",
                monogram: "CN",
                color_hex: "#a855f7",
                category: HarnessCategory::IdeExtension,
                sync_transport: HarnessSyncTransport::McpStreamableHttp,
                config_path: ".continue/mcpServers/meowacc.yaml",
                summary: "Open-source IDE autopilot synced via `.continue/mcpServers`.",
                aliases: &["continue-dev", "continuedev"],
            },
        },
        Self {
            spec: HarnessStaticSpec {
                id: "kilo-code",
                display_name: "Kilo Code",
                monogram: "KC",
                color_hex: "#eab308",
                category: HarnessCategory::IdeExtension,
                sync_transport: HarnessSyncTransport::McpStreamableHttp,
                config_path: ".kilocode/mcp.json",
                summary: "Agentic IDE extension supporting live MEOW/ACC MCP turn telemetry.",
                aliases: &["kilo", "kilocode", "kilo_code"],
            },
        },
        Self {
            spec: HarnessStaticSpec {
                id: "augment-code",
                display_name: "Augment Code",
                monogram: "AU",
                color_hex: "#0ea5e9",
                category: HarnessCategory::IdeExtension,
                sync_transport: HarnessSyncTransport::McpStreamableHttp,
                config_path: "Augment MCP Settings",
                summary: "Context-engine coding agent with remote Streamable HTTP MCP support.",
                aliases: &["augment", "augmentcode", "augment_code"],
            },
        },
    ];

    pub fn all() -> &'static [Self] {
        Self::ALL
    }
}

impl IRankingHarnessAdapter for IdeExtensionHarnessAdapter {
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
