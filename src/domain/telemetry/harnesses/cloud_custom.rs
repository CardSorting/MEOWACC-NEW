// [LAYER: DOMAIN]
//! Cloud autonomous agent & Custom MCP harness adapters (Devin, OpenHands, Codex Cloud, Custom MCP).

use crate::domain::telemetry::harnesses::{
    descriptor_from_spec, HarnessCategory, HarnessStaticSpec, HarnessSyncTransport,
    IRankingHarnessAdapter, RankingHarnessDescriptor,
};

#[derive(Debug, Clone, Copy)]
pub struct CloudAndCustomHarnessAdapter {
    spec: HarnessStaticSpec,
}

impl CloudAndCustomHarnessAdapter {
    pub const ALL: &'static [Self] = &[
        Self {
            spec: HarnessStaticSpec {
                id: "openhands",
                display_name: "OpenHands",
                monogram: "OH",
                color_hex: "#6366f1",
                category: HarnessCategory::CloudAgent,
                sync_transport: HarnessSyncTransport::McpStreamableHttp,
                config_path: "config.toml [mcp]",
                summary: "Open-source autonomous software engineering agent synced via HTTP MCP.",
                aliases: &["open-hands", "opendevin", "all-hands"],
            },
        },
        Self {
            spec: HarnessStaticSpec {
                id: "devin",
                display_name: "Devin",
                monogram: "DV",
                color_hex: "#00b894",
                category: HarnessCategory::CloudAgent,
                sync_transport: HarnessSyncTransport::McpStreamableHttp,
                config_path: "Devin MCP Marketplace",
                summary: "Cloud autonomous software engineer synced via Streamable HTTP MCP.",
                aliases: &["cognition-devin", "devin-ai"],
            },
        },
        Self {
            spec: HarnessStaticSpec {
                id: "custom-mcp",
                display_name: "Custom MCP Harness",
                monogram: "MC",
                color_hex: "#64748b",
                category: HarnessCategory::CustomMcp,
                sync_transport: HarnessSyncTransport::McpStreamableHttp,
                config_path: "https://meowacc.com/mcp",
                summary:
                    "Any bespoke in-house, CI, or open-source coding agent speaking MCP 2025-03-26.",
                aliases: &["custom", "mcp", "custom_mcp", "unknown-harness"],
            },
        },
    ];

    pub fn all() -> &'static [Self] {
        Self::ALL
    }
}

impl IRankingHarnessAdapter for CloudAndCustomHarnessAdapter {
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
