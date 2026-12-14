// [LAYER: DOMAIN]
//! Canonical `RankingHarnessFactory`: registers and resolves all 39 built-in AI coding
//! harness adapters across 5 modular family packages (`native/`, `cli_agents/`, `ai_ides/`,
//! `ide_extensions/`, `cloud_custom/`), exposes priority-ordered adapters to the
//! Factory-driven auto-classifier, infers upstream provider + model via `provider_classifier`,
//! and blocks synthetic/placeholder fixtures.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use crate::domain::telemetry::harnesses::{
    ai_ides, cli_agents, cloud_custom, ide_extensions, native,
    provider_classifier::{classify_provider_and_model, ProviderClassificationSignals},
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
    priority_order: Vec<Arc<dyn IRankingHarnessAdapter>>,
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
            priority_order: Vec::new(),
        };
        for adapter in native::adapters()
            .into_iter()
            .chain(cli_agents::adapters())
            .chain(ai_ides::adapters())
            .chain(ide_extensions::adapters())
            .chain(cloud_custom::adapters())
        {
            factory.register(adapter);
        }
        factory
    }

    pub fn register(&mut self, adapter: Arc<dyn IRankingHarnessAdapter>) {
        let id = adapter.id();
        if !self.adapters.contains_key(id) {
            self.order.push(id);
        }
        self.aliases.insert(id.to_ascii_lowercase(), id);
        self.aliases.insert(normalize_plain_slug(id), id);
        self.aliases.insert(normalize_slug_key(id), id);
        for alias in adapter.aliases() {
            self.aliases.insert(alias.to_ascii_lowercase(), id);
            self.aliases.insert(normalize_plain_slug(alias), id);
            self.aliases.insert(normalize_slug_key(alias), id);
        }
        self.adapters.insert(id, adapter);
        self.rebuild_priority_order();
    }

    fn rebuild_priority_order(&mut self) {
        let mut list: Vec<Arc<dyn IRankingHarnessAdapter>> = self
            .order
            .iter()
            .filter_map(|id| self.adapters.get(id).cloned())
            .collect();
        list.sort_by_key(|b| std::cmp::Reverse(b.match_priority()));
        self.priority_order = list;
    }

    /// Returns all registered adapters sorted by descending `match_priority` for deterministic auto-classification.
    pub fn adapters_by_priority(&self) -> &[Arc<dyn IRankingHarnessAdapter>] {
        &self.priority_order
    }

    /// Resolves `raw` to a registered static canonical harness ID if and only if it matches a Factory adapter.
    pub fn resolve_registered_static_id(&self, raw: &str) -> Option<&'static str> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        let lower = trimmed.to_ascii_lowercase();
        if let Some(canonical) = self.aliases.get(&lower) {
            return Some(*canonical);
        }
        let plain = normalize_plain_slug(trimmed);
        if let Some(canonical) = self.aliases.get(&plain) {
            return Some(*canonical);
        }
        let slug = normalize_slug_key(trimmed);
        self.aliases.get(&slug).copied()
    }

    /// Resolves a raw harness string to its canonical factory slug.
    /// Empty strings default to `"meowacc"` (legacy native runtime receipts).
    pub fn normalize_harness_id(&self, raw: &str) -> String {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return "meowacc".to_string();
        }
        if let Some(canonical) = self.resolve_registered_static_id(trimmed) {
            return canonical.to_string();
        }
        let plain = normalize_plain_slug(trimmed);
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

    /// Infers the most accurate upstream inference provider slug when an external MCP
    /// harness omits `provider` or supplies a generic placeholder like `"auto"`/`"default"`.
    pub fn infer_provider_for_harness_and_model(
        &self,
        raw_harness: &str,
        raw_provider: Option<&str>,
        raw_model: &str,
    ) -> String {
        classify_provider_and_model(&ProviderClassificationSignals {
            harness_id: raw_harness,
            explicit_provider: raw_provider,
            api_host: None,
            provider_header_hint: None,
            raw_model,
        })
        .provider_id
    }

    /// Resolves complete display & provider-strategy metadata for any built-in or custom harness.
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
                provider_strategy: desc.provider_strategy,
                provider_strategy_label: desc.provider_strategy_label,
                native_providers: desc.native_providers,
                supports_byok: desc.supports_byok,
                supports_local_models: desc.supports_local_models,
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
            provider_strategy: "multi_provider_router".to_string(),
            provider_strategy_label: "Multi-Provider Router".to_string(),
            native_providers: vec![
                "openrouter".to_string(),
                "openai".to_string(),
                "anthropic".to_string(),
            ],
            supports_byok: true,
            supports_local_models: true,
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
        assert!(factory.len() >= 36);
        assert_eq!(factory.normalize_harness_id(""), "meowacc");
        assert_eq!(factory.normalize_harness_id("HEAV3NS-MICRO"), "meowacc");
        assert_eq!(factory.normalize_harness_id("heav3ns-code"), "meowacc");
        assert_eq!(factory.normalize_harness_id("ClaudeCode"), "claude-code");
        assert_eq!(factory.normalize_harness_id("Claude Code"), "claude-code");
        assert_eq!(
            factory.normalize_harness_id("OpenAI Codex CLI"),
            "codex-cli"
        );
        assert_eq!(factory.normalize_harness_id("Cursor IDE"), "cursor");
        assert_eq!(factory.normalize_harness_id("agy"), "antigravity");
        assert_eq!(factory.normalize_harness_id("copilot"), "github-copilot");
        assert_eq!(factory.normalize_harness_id("droid"), "factory-droid");
        assert_eq!(factory.normalize_harness_id("bolt.new"), "bolt-new");
        assert_eq!(factory.normalize_harness_id("vercel-v0"), "v0");
        assert_eq!(
            factory.normalize_harness_id("my_team_agent"),
            "my-team-agent"
        );

        // Harness + Model provider inference
        assert_eq!(
            factory.infer_provider_for_harness_and_model("claude-code", None, "claude-sonnet-4.5"),
            "anthropic"
        );
        assert_eq!(
            factory.infer_provider_for_harness_and_model(
                "codex-cli",
                Some("auto"),
                "gpt-5.6-terra"
            ),
            "openai-codex"
        );
        assert_eq!(
            factory.infer_provider_for_harness_and_model("cursor", None, "gemini-2.5-pro"),
            "gemini"
        );
        assert_eq!(
            factory.infer_provider_for_harness_and_model(
                "cursor",
                Some("openrouter"),
                "claude-sonnet-4.5"
            ),
            "openrouter"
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
