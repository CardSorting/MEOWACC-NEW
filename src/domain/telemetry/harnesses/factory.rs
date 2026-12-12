// [LAYER: DOMAIN]
//! Canonical `RankingHarnessFactory`: registers and resolves all 23 built-in AI coding
//! harness adapters across 6 families (`NativeRuntime`, `CliAgent`, `AiIde`,
//! `IdeExtension`, `CloudAgent`, `CustomMcp`), normalizes aliases, blocks placeholder
//! fixtures, and preserves valid custom team harness slugs.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use crate::domain::telemetry::harnesses::ai_ides::AiIdeHarnessAdapter;
use crate::domain::telemetry::harnesses::cli_agents::CliAgentHarnessAdapter;
use crate::domain::telemetry::harnesses::cloud_custom::CloudAndCustomHarnessAdapter;
use crate::domain::telemetry::harnesses::ide_extensions::IdeExtensionHarnessAdapter;
use crate::domain::telemetry::harnesses::native::NativeHarnessAdapter;
use crate::domain::telemetry::harnesses::{
    IRankingHarnessAdapter, RankingHarnessDescriptor, ResolvedHarness,
};

const FORBIDDEN_PLACEHOLDER_HARNESSES: &[&str] = &[
    "test",
    "mock",
    "demo",
    "dummy",
    "fake",
    "synthetic",
    "placeholder",
    "scripted",
];

/// Returns `true` if a raw harness identifier looks like a synthetic/test fixture.
pub fn is_placeholder_harness(raw: &str) -> bool {
    let lower = raw.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return false;
    }
    FORBIDDEN_PLACEHOLDER_HARNESSES.iter().any(|p| {
        lower == *p || lower.starts_with(&format!("{p}-")) || lower.starts_with(&format!("{p}_"))
    })
}

fn normalize_plain_slug(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push('-');
        }
    }
    out.split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

fn normalize_slug_key(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let mut camel_kebab = String::with_capacity(trimmed.len() + 6);
    let mut prev_lower = false;
    for ch in trimmed.chars() {
        if ch.is_ascii_uppercase() && prev_lower {
            camel_kebab.push('-');
        }
        if ch.is_ascii_alphanumeric() {
            camel_kebab.push(ch.to_ascii_lowercase());
            prev_lower = ch.is_ascii_lowercase() || ch.is_ascii_digit();
        } else {
            camel_kebab.push('-');
            prev_lower = false;
        }
    }
    camel_kebab
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// Factory managing all built-in AI coding harness adapters and resolving custom MCP harnesses.
#[derive(Clone)]
pub struct RankingHarnessFactory {
    adapters: HashMap<&'static str, Arc<dyn IRankingHarnessAdapter>>,
    aliases: HashMap<String, &'static str>,
    order: Vec<&'static str>,
}

impl Default for RankingHarnessFactory {
    fn default() -> Self {
        Self::new()
    }
}

impl RankingHarnessFactory {
    pub fn new() -> Self {
        let mut factory = Self {
            adapters: HashMap::new(),
            aliases: HashMap::new(),
            order: Vec::new(),
        };
        for h in NativeHarnessAdapter::all() {
            factory.register(Arc::new(*h));
        }
        for h in CliAgentHarnessAdapter::all() {
            factory.register(Arc::new(*h));
        }
        for h in AiIdeHarnessAdapter::all() {
            factory.register(Arc::new(*h));
        }
        for h in IdeExtensionHarnessAdapter::all() {
            factory.register(Arc::new(*h));
        }
        for h in CloudAndCustomHarnessAdapter::all() {
            factory.register(Arc::new(*h));
        }
        factory
    }

    pub fn register(&mut self, adapter: Arc<dyn IRankingHarnessAdapter>) {
        let id = adapter.id();
        if !self.adapters.contains_key(id) {
            self.order.push(id);
        }
        self.aliases.insert(id.to_ascii_lowercase(), id);
        self.aliases.insert(normalize_slug_key(id), id);
        for alias in adapter.aliases() {
            self.aliases.insert(alias.to_ascii_lowercase(), id);
            self.aliases.insert(normalize_slug_key(alias), id);
        }
        self.adapters.insert(id, adapter);
    }

    /// Resolves a raw harness string to its canonical factory slug.
    /// Empty strings default to `"heav3ns-code"` (legacy HEAV3NS-MICRO receipts).
    pub fn normalize_harness_id(&self, raw: &str) -> String {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return "heav3ns-code".to_string();
        }
        let lower = trimmed.to_ascii_lowercase();
        if let Some(canonical) = self.aliases.get(&lower) {
            return (*canonical).to_string();
        }
        let plain = normalize_plain_slug(trimmed);
        if let Some(canonical) = self.aliases.get(&plain) {
            return (*canonical).to_string();
        }
        let slug = normalize_slug_key(trimmed);
        if let Some(canonical) = self.aliases.get(&slug) {
            return (*canonical).to_string();
        }
        if plain.is_empty() {
            "custom-mcp".to_string()
        } else {
            plain.chars().take(48).collect()
        }
    }

    /// Returns the registered adapter for `raw`, falling back to `"custom-mcp"`.
    pub fn create(&self, raw: &str) -> Arc<dyn IRankingHarnessAdapter> {
        let normalized = self.normalize_harness_id(raw);
        self.adapters
            .get(normalized.as_str())
            .or_else(|| self.adapters.get("custom-mcp"))
            .expect("custom-mcp harness must always be registered")
            .clone()
    }

    /// Resolves complete display & category metadata for any built-in or custom MCP harness.
    pub fn resolve(&self, raw: &str) -> ResolvedHarness {
        let normalized = self.normalize_harness_id(raw);
        if let Some(adapter) = self.adapters.get(normalized.as_str()) {
            let desc = adapter.descriptor();
            return ResolvedHarness {
                id: desc.id,
                display_name: desc.display_name,
                monogram: desc.monogram,
                color_hex: desc.color_hex,
                category: desc.category,
                category_slug: desc.category_slug,
                sync_transport: desc.sync_transport,
                config_path: desc.config_path,
                summary: desc.summary,
                is_registered: normalized != "custom-mcp",
            };
        }

        let display_name = normalized
            .split('-')
            .filter(|s| !s.is_empty())
            .map(|part| {
                let mut chars = part.chars();
                match chars.next() {
                    Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" ");

        let monogram: String = normalized
            .split('-')
            .filter_map(|p| p.chars().next())
            .take(2)
            .collect::<String>()
            .to_ascii_uppercase();

        ResolvedHarness {
            id: normalized.clone(),
            display_name: if display_name.is_empty() {
                "Custom MCP Harness".to_string()
            } else {
                display_name
            },
            monogram: if monogram.len() >= 2 {
                monogram
            } else {
                normalized
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric())
                    .take(2)
                    .collect::<String>()
                    .to_ascii_uppercase()
            },
            color_hex: "#7c5cff".to_string(),
            category: "Custom MCP".to_string(),
            category_slug: "custom_mcp".to_string(),
            sync_transport: "MCP Streamable HTTP".to_string(),
            config_path: "https://meowacc.com/mcp".to_string(),
            summary: "Community coding harness synced via MEOW/ACC Streamable HTTP MCP."
                .to_string(),
            is_registered: false,
        }
    }

    /// Returns all built-in registered harness descriptors in canonical display order.
    pub fn catalog(&self) -> Vec<RankingHarnessDescriptor> {
        self.order
            .iter()
            .filter_map(|id| self.adapters.get(id).map(|a| a.descriptor()))
            .collect()
    }

    pub fn len(&self) -> usize {
        self.order.len()
    }

    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }
}

pub fn global_ranking_harness_factory() -> &'static RankingHarnessFactory {
    static FACTORY: OnceLock<RankingHarnessFactory> = OnceLock::new();
    FACTORY.get_or_init(RankingHarnessFactory::new)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn harness_factory_registers_all_families_and_resolves_aliases() {
        let factory = global_ranking_harness_factory();
        assert!(factory.len() >= 22);
        assert_eq!(factory.normalize_harness_id(""), "heav3ns-code");
        assert_eq!(
            factory.normalize_harness_id("HEAV3NS-MICRO"),
            "heav3ns-code"
        );
        assert_eq!(factory.normalize_harness_id("ClaudeCode"), "claude-code");
        assert_eq!(factory.normalize_harness_id("Claude Code"), "claude-code");
        assert_eq!(
            factory.normalize_harness_id("OpenAI Codex CLI"),
            "codex-cli"
        );
        assert_eq!(factory.normalize_harness_id("Cursor IDE"), "cursor");
        assert_eq!(factory.normalize_harness_id("agy"), "antigravity");
        assert_eq!(factory.normalize_harness_id("copilot"), "github-copilot");
        assert_eq!(
            factory.normalize_harness_id("my_team_agent"),
            "my-team-agent"
        );

        let custom = factory.resolve("my_team_agent");
        assert_eq!(custom.id, "my-team-agent");
        assert_eq!(custom.display_name, "My Team Agent");
        assert_eq!(custom.monogram, "MT");
        assert!(!custom.is_registered);

        assert!(is_placeholder_harness("mock"));
        assert!(is_placeholder_harness("test-agent"));
        assert!(!is_placeholder_harness("claude-code"));
    }
}
