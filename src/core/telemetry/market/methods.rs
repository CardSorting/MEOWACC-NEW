// [LAYER: CORE]
//! Category, auto-classification method, provider inference method & striped pool telemetry.

use std::collections::{BTreeMap, BTreeSet};

use chrono::Utc;

use crate::core::telemetry::kernel::TelemetryKernel;
use crate::domain::{
    canonical_model_slug, global_ranking_harness_factory, global_ranking_provider_factory,
    AttributionMethodRollup, MarketMethodsAndPoolResponse, RankingWindow, TurnOutcome,
    MARKET_METHODS_SCHEMA_V1,
};

impl TelemetryKernel {
    /// Returns live per-category, per-classification-method, per-provider-method, sync-transport,
    /// and striped JSONB shard/pool telemetry (`GET /api/market/v1/methods` & `shard_0010_methods.jsonb`).
    pub fn market_methods(&self, window: RankingWindow) -> MarketMethodsAndPoolResponse {
        let now_ms = Utc::now().timestamp_millis().max(0) as u64;
        let from_ms = match window {
            RankingWindow::Last24h => Some(now_ms.saturating_sub(24 * 3_600_000)),
            RankingWindow::Last7d => Some(now_ms.saturating_sub(7 * 24 * 3_600_000)),
            RankingWindow::Last30d => Some(now_ms.saturating_sub(30 * 24 * 3_600_000)),
            RankingWindow::All => None,
        };
        let events = self.merged_events_since(from_ms).unwrap_or_default();
        let schedule = self.schedule_metadata();
        let harness_factory = global_ranking_harness_factory();
        let provider_factory = global_ranking_provider_factory();

        #[derive(Default)]
        struct MethodAccum {
            label: String,
            turns: u64,
            completed_turns: u64,
            raw_tokens: u64,
            harnesses: BTreeSet<String>,
            providers: BTreeSet<String>,
            models: BTreeSet<String>,
        }

        let mut by_cat: BTreeMap<String, MethodAccum> = BTreeMap::new();
        let mut by_cls: BTreeMap<String, MethodAccum> = BTreeMap::new();
        let mut by_prov_m: BTreeMap<String, MethodAccum> = BTreeMap::new();
        let mut by_transport: BTreeMap<String, MethodAccum> = BTreeMap::new();
        let mut total_turns = 0u64;
        let mut total_raw_tokens = 0u64;

        let record = |map: &mut BTreeMap<String, MethodAccum>,
                      id: String,
                      label: String,
                      shipped: bool,
                      raw: u64,
                      h: &str,
                      p: &str,
                      m: &str| {
            let acc = map.entry(id).or_default();
            if acc.label.is_empty() {
                acc.label = label;
            }
            acc.turns += 1;
            if shipped {
                acc.completed_turns += 1;
            }
            acc.raw_tokens = acc.raw_tokens.saturating_add(raw);
            acc.harnesses.insert(h.to_string());
            acc.providers.insert(p.to_string());
            acc.models.insert(m.to_string());
        };

        for ev in &events {
            let resolved_h = harness_factory.resolve(&ev.harness);
            let norm_p = provider_factory.normalize_provider_id(&ev.provider);
            let slug = canonical_model_slug(&ev.model);
            let shipped = ev.execution.outcome == TurnOutcome::Completed
                && !ev.safety.cas_undo_invoked
                && (!ev.safety.ci_gate_ran || ev.safety.ci_gate_passed);
            let raw = ev
                .tokens
                .prompt_tokens
                .saturating_add(ev.tokens.completion_tokens);
            total_turns += 1;
            total_raw_tokens = total_raw_tokens.saturating_add(raw);

            record(
                &mut by_cat,
                resolved_h.category_slug.clone(),
                resolved_h.category.clone(),
                shipped,
                raw,
                &resolved_h.id,
                &norm_p,
                &slug,
            );

            let cls_id = if ev.classification_source.trim().is_empty() {
                if resolved_h.id == "heav3ns-code" {
                    "native_glxb".to_string()
                } else {
                    "explicit_arg".to_string()
                }
            } else {
                ev.classification_source.trim().to_ascii_lowercase()
            };
            record(
                &mut by_cls,
                cls_id.clone(),
                format_method_label(&cls_id),
                shipped,
                raw,
                &resolved_h.id,
                &norm_p,
                &slug,
            );

            let prov_m_id = if ev.provider_inference_source.trim().is_empty() {
                "explicit_provider".to_string()
            } else {
                ev.provider_inference_source.trim().to_ascii_lowercase()
            };
            record(
                &mut by_prov_m,
                prov_m_id.clone(),
                format_method_label(&prov_m_id),
                shipped,
                raw,
                &resolved_h.id,
                &norm_p,
                &slug,
            );

            let transport_id = resolved_h
                .sync_transport
                .to_ascii_lowercase()
                .replace(' ', "_");
            record(
                &mut by_transport,
                transport_id,
                resolved_h.sync_transport.clone(),
                shipped,
                raw,
                &resolved_h.id,
                &norm_p,
                &slug,
            );
        }

        let finalize = |map: BTreeMap<String, MethodAccum>| -> Vec<AttributionMethodRollup> {
            let mut list: Vec<AttributionMethodRollup> = map
                .into_iter()
                .map(|(id, acc)| AttributionMethodRollup {
                    id,
                    label: acc.label,
                    turns: acc.turns,
                    completed_turns: acc.completed_turns,
                    verified_ship_rate: if acc.turns > 0 {
                        acc.completed_turns as f64 / acc.turns as f64
                    } else {
                        0.0
                    },
                    raw_token_volume: acc.raw_tokens,
                    raw_token_share_pct: if total_raw_tokens > 0 {
                        ((acc.raw_tokens as f64 / total_raw_tokens as f64) * 1000.0).round() / 10.0
                    } else {
                        0.0
                    },
                    unique_harnesses: acc.harnesses.len(),
                    unique_providers: acc.providers.len(),
                    unique_models: acc.models.len(),
                })
                .collect();
            list.sort_by(|a, b| {
                b.raw_token_volume
                    .cmp(&a.raw_token_volume)
                    .then(b.turns.cmp(&a.turns))
                    .then(a.id.cmp(&b.id))
            });
            list
        };

        MarketMethodsAndPoolResponse {
            schema: MARKET_METHODS_SCHEMA_V1.to_string(),
            window: window.as_str().to_string(),
            schedule,
            total_turns,
            total_raw_tokens,
            harness_categories: finalize(by_cat),
            classification_methods: finalize(by_cls),
            provider_methods: finalize(by_prov_m),
            sync_transports: finalize(by_transport),
            pool: self.pool_stats(),
        }
    }
}

fn format_method_label(id: &str) -> String {
    match id {
        "native_glxb" => "Native GLXB v3 Receipt".to_string(),
        "explicit_arg" => "Explicit MCP Arg".to_string(),
        "explicit_header" => "X-MEOWACC-Harness Header".to_string(),
        "extension_id" => "IDE Extension ID".to_string(),
        "mcp_client_info" => "MCP Handshake clientInfo".to_string(),
        "mcp_capabilities" => "MCP Capabilities Fingerprint".to_string(),
        "http_user_agent" => "HTTP User-Agent / Sec-CH-UA".to_string(),
        "http_referer_origin" => "HTTP Origin / Referer / X-Title".to_string(),
        "env_marker" => "Safe Bridge Env Marker".to_string(),
        "runtime_tool_fingerprint" => "Canonical Tool Fingerprint".to_string(),
        "fallback" => "Fallback (Custom MCP)".to_string(),
        "explicit_provider" => "Explicit Provider Slug".to_string(),
        "api_host_endpoint" => "Sanitized API Host Endpoint".to_string(),
        "provider_header_hint" => "Upstream Gateway Header".to_string(),
        "model_wire_format" => "Wire Model ID Format".to_string(),
        "model_vendor_prefix" => "Vendor Prefix Slug".to_string(),
        "model_family_heuristic" => "Model Family + Harness Heuristic".to_string(),
        "harness_default_provider" => "Harness Native Default".to_string(),
        other => other
            .split(['_', '-'])
            .filter(|s| !s.is_empty())
            .map(|part| {
                let mut chars = part.chars();
                match chars.next() {
                    Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" "),
    }
}
