// [LAYER: CORE]
//! Single-pass unclamped time-series bucketing and raw metric aggregation for `market_snapshot`.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::core::telemetry::market::helpers::BucketAccum;
use crate::domain::{
    canonical_model_slug, global_ranking_harness_factory, global_ranking_provider_factory,
    BillingKind, RankingWindow, TelemetryEvent, TurnOutcome,
};

#[derive(Default)]
pub(super) struct AssetEventMetrics {
    pub(super) durations_ms: Vec<u64>,
    pub(super) ttfts_ms: Vec<u64>,
    pub(super) exact_prompt_tokens: u64,
    pub(super) exact_cached_prompt_tokens: u64,
    pub(super) metered_usd: f64,
    pub(super) metered_waste_usd: f64,
    pub(super) metered_raw_tokens: u64,
}

#[derive(Default)]
pub(super) struct ProviderEventMetrics {
    pub(super) durations_ms: Vec<u64>,
    pub(super) ttfts_ms: Vec<u64>,
    pub(super) prompt_tokens: u64,
    pub(super) cached_prompt_tokens: u64,
    pub(super) metered_usd: f64,
    pub(super) metered_waste_usd: f64,
}

#[derive(Default)]
pub(super) struct WindowEventMetrics {
    pub(super) turns: u64,
    pub(super) raw_completed_turns: u64,
    pub(super) verified_shipped_turns: u64,
    pub(super) verified_lines: u64,
    pub(super) prompt_tokens: u64,
    pub(super) cached_prompt_tokens: u64,
    pub(super) completion_tokens: u64,
    pub(super) reasoning_tokens: u64,
    pub(super) exact_token_turns: u64,
    pub(super) exact_prompt_tokens: u64,
    pub(super) exact_cached_prompt_tokens: u64,
    pub(super) exact_completion_tokens: u64,
    pub(super) durations_ms: Vec<u64>,
    pub(super) metered_usd: f64,
    pub(super) waste_usd: f64,
    pub(super) cloud_ships: u64,
    pub(super) subscription_ships: u64,
    pub(super) local_ships: u64,
    pub(super) last_event_at_ms: Option<u64>,
    pub(super) observed_harnesses: BTreeSet<String>,
    pub(super) native_heav3ns_turns: u64,
}

pub(super) struct SnapshotEventRollup {
    pub(super) global_day: BTreeMap<u64, BucketAccum>,
    pub(super) global_hour: BTreeMap<u64, BucketAccum>,
    pub(super) global_fine: BTreeMap<u64, BucketAccum>,
    pub(super) venue_7d: HashMap<(String, String), BTreeMap<u64, BucketAccum>>,
    pub(super) venue_24h: HashMap<(String, String), BTreeMap<u64, BucketAccum>>,
    pub(super) venue_fine: HashMap<(String, String), BTreeMap<u64, BucketAccum>>,
    pub(super) asset_7d: HashMap<String, BTreeMap<u64, BucketAccum>>,
    pub(super) asset_24h: HashMap<String, BTreeMap<u64, BucketAccum>>,
    pub(super) asset_fine: HashMap<String, BTreeMap<u64, BucketAccum>>,
    pub(super) prov_7d: HashMap<String, BTreeMap<u64, BucketAccum>>,
    pub(super) prov_24h: HashMap<String, BTreeMap<u64, BucketAccum>>,
    pub(super) prov_fine: HashMap<String, BTreeMap<u64, BucketAccum>>,
    pub(super) asset_seen_bounds: HashMap<String, (u64, u64)>,
    pub(super) asset_raw_metrics: HashMap<String, AssetEventMetrics>,
    pub(super) prov_raw_metrics: HashMap<String, ProviderEventMetrics>,
    pub(super) win_metrics: WindowEventMetrics,
}

pub(super) fn exact_percentile_u64(sorted: &[u64], pct: f64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = (((sorted.len().saturating_sub(1)) as f64) * pct.clamp(0.0, 1.0)).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

pub(super) fn rollup_snapshot_events(
    all_events: &[TelemetryEvent],
    window: RankingWindow,
    now_ms: u64,
) -> SnapshotEventRollup {
    let factory = global_ranking_provider_factory();
    let harness_factory = global_ranking_harness_factory();
    let cutoff_24h = now_ms.saturating_sub(24 * 3_600_000);
    let cutoff_7d = now_ms.saturating_sub(7 * 24 * 3_600_000);

    let mut global_day: BTreeMap<u64, BucketAccum> = BTreeMap::new();
    let mut global_hour: BTreeMap<u64, BucketAccum> = BTreeMap::new();
    let mut global_fine: BTreeMap<u64, BucketAccum> = BTreeMap::new();
    let mut venue_7d: HashMap<(String, String), BTreeMap<u64, BucketAccum>> = HashMap::new();
    let mut venue_24h: HashMap<(String, String), BTreeMap<u64, BucketAccum>> = HashMap::new();
    let mut venue_fine: HashMap<(String, String), BTreeMap<u64, BucketAccum>> = HashMap::new();
    let mut asset_7d: HashMap<String, BTreeMap<u64, BucketAccum>> = HashMap::new();
    let mut asset_24h: HashMap<String, BTreeMap<u64, BucketAccum>> = HashMap::new();
    let mut asset_fine: HashMap<String, BTreeMap<u64, BucketAccum>> = HashMap::new();
    let mut prov_7d: HashMap<String, BTreeMap<u64, BucketAccum>> = HashMap::new();
    let mut prov_24h: HashMap<String, BTreeMap<u64, BucketAccum>> = HashMap::new();
    let mut prov_fine: HashMap<String, BTreeMap<u64, BucketAccum>> = HashMap::new();
    let mut asset_seen_bounds: HashMap<String, (u64, u64)> = HashMap::new();
    let mut asset_raw_metrics: HashMap<String, AssetEventMetrics> = HashMap::new();
    let mut prov_raw_metrics: HashMap<String, ProviderEventMetrics> = HashMap::new();
    let mut win_metrics = WindowEventMetrics::default();

    for ev in all_events {
        let norm_p = factory.normalize_provider_id(&ev.provider);
        let norm_m = factory.resolve_model(&norm_p, &ev.model).model_id;
        let vkey = (norm_p.to_ascii_lowercase(), norm_m.to_ascii_lowercase());
        let cslug = canonical_model_slug(&norm_m);
        let norm_h = harness_factory.normalize_harness_id(&ev.harness);

        let ci_ok = !ev.safety.ci_gate_ran || ev.safety.ci_gate_passed;
        let verified_shipped =
            ev.execution.outcome == TurnOutcome::Completed && !ev.safety.cas_undo_invoked && ci_ok;
        let cached_clamped = ev.tokens.cached_prompt_tokens.min(ev.tokens.prompt_tokens);
        let raw_tok = ev
            .tokens
            .prompt_tokens
            .saturating_add(ev.tokens.completion_tokens);

        win_metrics.turns += 1;
        if ev.execution.outcome == TurnOutcome::Completed {
            win_metrics.raw_completed_turns += 1;
        }
        win_metrics.observed_harnesses.insert(norm_h.clone());
        if norm_h == "meowacc" {
            win_metrics.native_heav3ns_turns += 1;
        }
        win_metrics.last_event_at_ms = Some(
            win_metrics
                .last_event_at_ms
                .map_or(ev.timestamp_ms, |prev| prev.max(ev.timestamp_ms)),
        );
        win_metrics.prompt_tokens = win_metrics
            .prompt_tokens
            .saturating_add(ev.tokens.prompt_tokens);
        win_metrics.cached_prompt_tokens = win_metrics
            .cached_prompt_tokens
            .saturating_add(cached_clamped);
        win_metrics.completion_tokens = win_metrics
            .completion_tokens
            .saturating_add(ev.tokens.completion_tokens);
        win_metrics.reasoning_tokens = win_metrics
            .reasoning_tokens
            .saturating_add(ev.tokens.reasoning_tokens);
        if ev.tokens.tokens_exact {
            win_metrics.exact_token_turns += 1;
            win_metrics.exact_prompt_tokens = win_metrics
                .exact_prompt_tokens
                .saturating_add(ev.tokens.prompt_tokens);
            win_metrics.exact_cached_prompt_tokens = win_metrics
                .exact_cached_prompt_tokens
                .saturating_add(cached_clamped);
            win_metrics.exact_completion_tokens = win_metrics
                .exact_completion_tokens
                .saturating_add(ev.tokens.completion_tokens);
        }
        win_metrics.durations_ms.push(ev.execution.duration_ms);
        if verified_shipped {
            win_metrics.verified_shipped_turns += 1;
            win_metrics.verified_lines = win_metrics.verified_lines.saturating_add(
                (ev.safety.lines_added as u64).saturating_add(ev.safety.lines_removed as u64),
            );
            match ev.tokens.billing_kind {
                BillingKind::Metered => win_metrics.cloud_ships += 1,
                BillingKind::Subscription => win_metrics.subscription_ships += 1,
                BillingKind::LocalNoBill => win_metrics.local_ships += 1,
                BillingKind::Unknown => {}
            }
        }
        let metered_usd = if ev.tokens.billing_kind == BillingKind::Metered {
            ev.tokens
                .estimated_usd
                .filter(|u| u.is_finite() && *u > 0.0)
                .unwrap_or(0.0)
        } else {
            0.0
        };
        if metered_usd > 0.0 {
            win_metrics.metered_usd += metered_usd;
            if !verified_shipped {
                win_metrics.waste_usd += metered_usd;
            }
        }

        let am = asset_raw_metrics.entry(cslug.clone()).or_default();
        am.durations_ms.push(ev.execution.duration_ms);
        if let Some(ttft) = ev.execution.ttft_ms {
            if ttft > 0 {
                am.ttfts_ms.push(ttft);
            }
        }
        if ev.tokens.tokens_exact {
            am.exact_prompt_tokens = am
                .exact_prompt_tokens
                .saturating_add(ev.tokens.prompt_tokens);
            am.exact_cached_prompt_tokens =
                am.exact_cached_prompt_tokens.saturating_add(cached_clamped);
        }
        if metered_usd > 0.0 {
            am.metered_usd += metered_usd;
            am.metered_raw_tokens = am.metered_raw_tokens.saturating_add(raw_tok);
            if !verified_shipped {
                am.metered_waste_usd += metered_usd;
            }
        }

        let pm = prov_raw_metrics.entry(norm_p.clone()).or_default();
        pm.durations_ms.push(ev.execution.duration_ms);
        if let Some(ttft) = ev.execution.ttft_ms {
            if ttft > 0 {
                pm.ttfts_ms.push(ttft);
            }
        }
        pm.prompt_tokens = pm.prompt_tokens.saturating_add(ev.tokens.prompt_tokens);
        pm.cached_prompt_tokens = pm.cached_prompt_tokens.saturating_add(cached_clamped);
        if metered_usd > 0.0 {
            pm.metered_usd += metered_usd;
            if !verified_shipped {
                pm.metered_waste_usd += metered_usd;
            }
        }

        let day_bucket = (ev.timestamp_ms / (24 * 3_600_000)) * (24 * 3_600_000);
        let hour_bucket = (ev.timestamp_ms / 3_600_000) * 3_600_000;
        let fine_bucket = (ev.timestamp_ms / 600_000) * 600_000;

        asset_seen_bounds
            .entry(cslug.clone())
            .and_modify(|(first, last)| {
                if ev.timestamp_ms < *first {
                    *first = ev.timestamp_ms;
                }
                if ev.timestamp_ms > *last {
                    *last = ev.timestamp_ms;
                }
            })
            .or_insert((ev.timestamp_ms, ev.timestamp_ms));

        global_day.entry(day_bucket).or_default().record(ev);
        global_hour.entry(hour_bucket).or_default().record(ev);
        global_fine.entry(fine_bucket).or_default().record(ev);

        if ev.timestamp_ms >= cutoff_7d || window == RankingWindow::All {
            venue_7d
                .entry(vkey.clone())
                .or_default()
                .entry(day_bucket)
                .or_default()
                .record(ev);
            asset_7d
                .entry(cslug.clone())
                .or_default()
                .entry(day_bucket)
                .or_default()
                .record(ev);
            prov_7d
                .entry(norm_p.clone())
                .or_default()
                .entry(day_bucket)
                .or_default()
                .record(ev);
        }
        if ev.timestamp_ms >= cutoff_24h || all_events.len() <= 200 {
            venue_24h
                .entry(vkey.clone())
                .or_default()
                .entry(hour_bucket)
                .or_default()
                .record(ev);
            asset_24h
                .entry(cslug.clone())
                .or_default()
                .entry(hour_bucket)
                .or_default()
                .record(ev);
            prov_24h
                .entry(norm_p.clone())
                .or_default()
                .entry(hour_bucket)
                .or_default()
                .record(ev);
        }
        venue_fine
            .entry(vkey)
            .or_default()
            .entry(fine_bucket)
            .or_default()
            .record(ev);
        asset_fine
            .entry(cslug)
            .or_default()
            .entry(fine_bucket)
            .or_default()
            .record(ev);
        prov_fine
            .entry(norm_p)
            .or_default()
            .entry(fine_bucket)
            .or_default()
            .record(ev);
    }

    SnapshotEventRollup {
        global_day,
        global_hour,
        global_fine,
        venue_7d,
        venue_24h,
        venue_fine,
        asset_7d,
        asset_24h,
        asset_fine,
        prov_7d,
        prov_24h,
        prov_fine,
        asset_seen_bounds,
        asset_raw_metrics,
        prov_raw_metrics,
        win_metrics,
    }
}
