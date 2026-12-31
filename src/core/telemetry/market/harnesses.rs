// [LAYER: CORE]
//! AI Coding Harness leaderboard, 6-measurement Plumbing vs. Water Heater attribution,
//! HDR percentile histograms, and controlled same-provider cohort normalization.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::core::telemetry::kernel::TelemetryKernel;
use crate::core::telemetry::market::helpers::{select_adaptive_chart_series, BucketAccum};
use crate::domain::{
    canonical_model_display_name, canonical_model_slug, derive_model_ticker,
    global_ranking_harness_factory, BillingKind, ContextLengthBucket, HarnessContextBucketSummary,
    HarnessLatencyAttribution, HarnessProviderModelPair, HarnessProviderShare, HarnessTopModel,
    MarketHarnessSummary, MarketHarnessesResponse, RankingWindow, TelemetryEvent, TimingPrecision,
    TurnOutcome,
};
use crate::plumbing::HdrHistogram;

type CohortKey = (String, String, ContextLengthBucket);

impl TelemetryKernel {
    /// Returns the dedicated `/api/market/v1/harnesses` ecosystem leaderboard powered by `RankingHarnessFactory`.
    pub fn market_harnesses(&self, window: RankingWindow) -> MarketHarnessesResponse {
        let snap = self.market_snapshot(window);
        let observed_harnesses = snap.harnesses.iter().filter(|h| h.observed_live).count();
        let catalog_harnesses = global_ranking_harness_factory().len();
        let total_raw_tokens: u64 = snap.harnesses.iter().map(|h| h.raw_token_volume).sum();
        let total_verified_cap: u64 = snap.harnesses.iter().map(|h| h.verified_token_cap).sum();
        let total_turns: u64 = snap.harnesses.iter().map(|h| h.turns).sum();
        let external_raw_tokens: u64 = snap
            .harnesses
            .iter()
            .filter(|h| h.id != "meowacc")
            .map(|h| h.raw_token_volume)
            .sum();
        let external_mcp_share_pct = if total_raw_tokens > 0 {
            ((external_raw_tokens as f64 / total_raw_tokens as f64) * 1000.0).round() / 10.0
        } else {
            0.0
        };

        MarketHarnessesResponse {
            schema: snap.schema,
            window: snap.window,
            schedule: snap.schedule,
            observed_harnesses,
            catalog_harnesses,
            total_raw_tokens,
            total_verified_cap,
            total_turns,
            external_mcp_share_pct,
            harnesses: snap.harnesses,
        }
    }
}

/// Fixed-memory HDR accumulator for all 6 Plumbing vs. Provider measurements.
#[derive(Default)]
struct AttributionAccum {
    turns: u64,
    completed_turns: u64,
    failed_or_undone: u64,
    measured_waterfall_turns: u64,
    partial_split_turns: u64,
    e2e_only_turns: u64,

    e2e_hist: HdrHistogram,
    active_hist: HdrHistogram,
    orchestration_hist: HdrHistogram,
    harness_control_hist: HdrHistogram,
    dispatch_hist: HdrHistogram,
    tool_exec_hist: HdrHistogram,
    cas_hist: HdrHistogram,
    provider_wait_hist: HdrHistogram,
    provider_per_round_hist: HdrHistogram,
    provider_ttft_hist: HdrHistogram,
    provider_stream_hist: HdrHistogram,

    total_duration_ms: u64,
    total_active_ms: u64,
    split_active_ms: u64,
    total_orchestration_ms: u64,
    total_provider_wait_ms: u64,
    total_backoff_wait_ms: u64,
    total_approval_wait_ms: u64,
    total_dark_time_residual_ms: u64,
    dark_time_active_ms: u64,

    total_llm_rounds: u64,
    total_tools_run: u64,
    total_stream_ms: u64,
    total_stream_completion_tokens: u64,

    total_prompt_tokens: u64,
    total_cached_tokens: u64,
    total_completion_tokens: u64,
    verified_lines_changed: u64,
}

impl AttributionAccum {
    fn record(&mut self, ev: &TelemetryEvent, shipped: bool, ev_lines: u64) {
        let timing = ev.resolved_timing();
        self.turns = self.turns.saturating_add(1);
        if shipped {
            self.completed_turns = self.completed_turns.saturating_add(1);
            self.verified_lines_changed = self.verified_lines_changed.saturating_add(ev_lines);
        } else {
            self.failed_or_undone = self.failed_or_undone.saturating_add(1);
        }

        match timing.precision {
            TimingPrecision::FullWaterfall => {
                self.measured_waterfall_turns = self.measured_waterfall_turns.saturating_add(1);
            }
            TimingPrecision::PartialSplit => {
                self.partial_split_turns = self.partial_split_turns.saturating_add(1);
            }
            TimingPrecision::E2eOnly | TimingPrecision::Unspecified => {
                self.e2e_only_turns = self.e2e_only_turns.saturating_add(1);
            }
        }

        if timing.duration_ms > 0 {
            self.e2e_hist.record(timing.duration_ms);
            self.total_duration_ms = self.total_duration_ms.saturating_add(timing.duration_ms);
        }
        if timing.active_ms > 0 {
            self.active_hist.record(timing.active_ms);
            self.total_active_ms = self.total_active_ms.saturating_add(timing.active_ms);
        }
        self.total_approval_wait_ms = self
            .total_approval_wait_ms
            .saturating_add(timing.approval_wait_ms);
        self.total_backoff_wait_ms = self
            .total_backoff_wait_ms
            .saturating_add(timing.backoff_wait_ms);

        if let Some(ttft) = timing.ttft_ms {
            if ttft > 0 {
                self.provider_ttft_hist.record(ttft);
            }
        }

        if timing.precision.has_split() {
            self.split_active_ms = self.split_active_ms.saturating_add(timing.active_ms);
            if let Some(orch) = timing.orchestration_ms {
                self.orchestration_hist.record(orch);
                self.total_orchestration_ms = self.total_orchestration_ms.saturating_add(orch);
            }
            if let Some(ctrl) = timing.harness_control_ms {
                self.harness_control_hist.record(ctrl);
            }
            if let Some(disp) = timing.dispatch_ms {
                self.dispatch_hist.record(disp);
            }
            if let Some(te) = timing.tool_exec_ms {
                self.tool_exec_hist.record(te);
            }
            if let Some(cm) = timing.cas_ms {
                self.cas_hist.record(cm);
            }
            if let Some(pw) = timing.provider_wait_ms {
                self.provider_wait_hist.record(pw);
                self.total_provider_wait_ms = self.total_provider_wait_ms.saturating_add(pw);
            }
            if let Some(pr) = timing.provider_per_round_ms {
                self.provider_per_round_hist.record(pr);
            }
            if let Some(stream_ms) = timing.provider_stream_ms {
                if stream_ms > 0 {
                    self.provider_stream_hist.record(stream_ms);
                    self.total_stream_ms = self.total_stream_ms.saturating_add(stream_ms);
                    self.total_stream_completion_tokens = self
                        .total_stream_completion_tokens
                        .saturating_add(ev.tokens.completion_tokens);
                }
            }
            if let Some(res) = timing.dark_time_residual_ms {
                self.total_dark_time_residual_ms =
                    self.total_dark_time_residual_ms.saturating_add(res);
                self.dark_time_active_ms =
                    self.dark_time_active_ms.saturating_add(timing.active_ms);
            }
        }

        self.total_llm_rounds = self
            .total_llm_rounds
            .saturating_add(ev.execution.llm_rounds as u64);
        self.total_tools_run = self.total_tools_run.saturating_add(ev.dag.tools_run as u64);

        let cached = ev.tokens.cached_prompt_tokens.min(ev.tokens.prompt_tokens);
        self.total_prompt_tokens = self
            .total_prompt_tokens
            .saturating_add(ev.tokens.prompt_tokens);
        self.total_cached_tokens = self.total_cached_tokens.saturating_add(cached);
        self.total_completion_tokens = self
            .total_completion_tokens
            .saturating_add(ev.tokens.completion_tokens);
    }

    fn qat_ships_per_active_hour(&self) -> f64 {
        if self.total_active_ms == 0 || self.completed_turns == 0 {
            return 0.0;
        }
        let active_hours = (self.total_active_ms as f64) / 3_600_000.0;
        round1((self.completed_turns as f64) / active_hours)
    }

    fn build(
        &self,
        verified_token_cap: u64,
        cohort_norm: Option<&ControlledCohortResult>,
        context_buckets: Vec<HarnessContextBucketSummary>,
    ) -> HarnessLatencyAttribution {
        let split_turns = self
            .measured_waterfall_turns
            .saturating_add(self.partial_split_turns);
        let timing_coverage_pct = if self.turns > 0 {
            round1((split_turns as f64 / self.turns as f64) * 100.0)
        } else {
            0.0
        };
        let attribution_confidence = if self.turns == 0 {
            "none"
        } else if self.measured_waterfall_turns >= 10 && timing_coverage_pct >= 80.0 {
            "high"
        } else if split_turns >= 5 && timing_coverage_pct >= 40.0 {
            "moderate"
        } else if split_turns > 0 {
            "low"
        } else {
            "e2e_only"
        }
        .to_string();

        let waterfall_residual_pct = if self.dark_time_active_ms > 0 {
            Some(round1(
                ((self.total_dark_time_residual_ms as f64 / self.dark_time_active_ms as f64)
                    * 100.0)
                    .clamp(0.0, 100.0),
            ))
        } else {
            None
        };

        let orchestration_p50_ms =
            (self.orchestration_hist.count() > 0).then(|| self.orchestration_hist.percentile(50.0));
        let orchestration_p95_ms =
            (self.orchestration_hist.count() > 0).then(|| self.orchestration_hist.percentile(95.0));
        let harness_control_p50_ms = (self.harness_control_hist.count() > 0)
            .then(|| self.harness_control_hist.percentile(50.0));
        let tool_exec_p50_ms =
            (self.tool_exec_hist.count() > 0).then(|| self.tool_exec_hist.percentile(50.0));
        let cas_p50_ms = (self.cas_hist.count() > 0).then(|| self.cas_hist.percentile(50.0));
        let orchestration_share_pct = if self.split_active_ms > 0 {
            Some(round1(
                ((self.total_orchestration_ms as f64 / self.split_active_ms as f64) * 100.0)
                    .clamp(0.0, 100.0),
            ))
        } else {
            None
        };

        let dispatch_p50_ms =
            (self.dispatch_hist.count() > 0).then(|| self.dispatch_hist.percentile(50.0));
        let dispatch_p95_ms =
            (self.dispatch_hist.count() > 0).then(|| self.dispatch_hist.percentile(95.0));

        let provider_wait_p50_ms =
            (self.provider_wait_hist.count() > 0).then(|| self.provider_wait_hist.percentile(50.0));
        let provider_wait_p95_ms =
            (self.provider_wait_hist.count() > 0).then(|| self.provider_wait_hist.percentile(95.0));
        let provider_per_round_p50_ms = (self.provider_per_round_hist.count() > 0)
            .then(|| self.provider_per_round_hist.percentile(50.0));
        let provider_ttft_p50_ms =
            (self.provider_ttft_hist.count() > 0).then(|| self.provider_ttft_hist.percentile(50.0));
        let provider_stream_p50_ms = (self.provider_stream_hist.count() > 0)
            .then(|| self.provider_stream_hist.percentile(50.0));
        let provider_output_tps =
            if self.total_stream_ms > 0 && self.total_stream_completion_tokens > 0 {
                Some(round1(
                    (self.total_stream_completion_tokens as f64)
                        / (self.total_stream_ms as f64 / 1000.0),
                ))
            } else {
                None
            };
        let provider_wait_share_pct = if self.split_active_ms > 0 {
            Some(round1(
                ((self.total_provider_wait_ms as f64 / self.split_active_ms as f64) * 100.0)
                    .clamp(0.0, 100.0),
            ))
        } else {
            None
        };
        let backoff_wait_share_pct = if self.total_active_ms > 0 && self.total_backoff_wait_ms > 0 {
            Some(round1(
                ((self.total_backoff_wait_ms as f64 / self.total_active_ms as f64) * 100.0)
                    .clamp(0.0, 100.0),
            ))
        } else if split_turns > 0 {
            Some(0.0)
        } else {
            None
        };
        let avg_llm_rounds = if self.turns > 0 {
            round2(self.total_llm_rounds as f64 / self.turns as f64)
        } else {
            0.0
        };

        let e2e_snap = self.e2e_hist.snapshot();
        let active_snap = self.active_hist.snapshot();
        let tail_jitter_ratio = if e2e_snap.p50_ms > 0 {
            round2(e2e_snap.p95_ms as f64 / e2e_snap.p50_ms as f64)
        } else {
            1.0
        };
        let approval_wait_share_pct =
            if self.total_duration_ms > 0 && (self.total_approval_wait_ms > 0 || split_turns > 0) {
                Some(round1(
                    ((self.total_approval_wait_ms as f64 / self.total_duration_ms as f64) * 100.0)
                        .clamp(0.0, 100.0),
                ))
            } else {
                None
            };

        let active_secs = (self.total_active_ms as f64) / 1000.0;
        let active_mins = active_secs / 60.0;
        let active_hours = active_secs / 3600.0;
        let raw_tokens = self
            .total_prompt_tokens
            .saturating_add(self.total_completion_tokens);

        let turns_per_active_hour = if active_hours > 0.0 {
            round1(self.turns as f64 / active_hours)
        } else {
            0.0
        };
        let tokens_per_active_sec = if active_secs > 0.0 {
            round1(raw_tokens as f64 / active_secs)
        } else {
            0.0
        };
        let tools_per_active_min = if active_mins > 0.0 {
            round2(self.total_tools_run as f64 / active_mins)
        } else {
            0.0
        };

        let qat_verified_ships_per_active_hour = self.qat_ships_per_active_hour();
        let qat_verified_lines_per_active_min = if active_mins > 0.0 {
            round1(self.verified_lines_changed as f64 / active_mins)
        } else {
            0.0
        };
        let qat_vtok_per_active_sec = if active_secs > 0.0 {
            round1(verified_token_cap as f64 / active_secs)
        } else {
            0.0
        };

        let ship_rate = if self.turns > 0 {
            self.completed_turns as f64 / self.turns as f64
        } else {
            0.0
        };
        let cache_rate = if self.total_prompt_tokens > 0 {
            self.total_cached_tokens as f64 / self.total_prompt_tokens as f64
        } else {
            0.0
        };
        let waste_rate = if self.turns > 0 {
            (self.failed_or_undone as f64 / self.turns as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };

        // Plumbing score: strictly measures harness-controlled execution efficiency (zero penalty for provider speed).
        let plumbing_speed_pts = match (orchestration_p50_ms, dispatch_p50_ms) {
            (Some(orch), Some(disp)) => {
                let orch_eff = 1.0 / (1.0 + (orch as f64) / 2_500.0);
                let disp_eff = 1.0 / (1.0 + (disp as f64) / 500.0);
                25.0 * (0.65 * orch_eff + 0.35 * disp_eff)
            }
            (Some(orch), None) => 25.0 / (1.0 + (orch as f64) / 2_500.0),
            (None, Some(disp)) => 25.0 / (1.0 + (disp as f64) / 500.0),
            (None, None) => 12.5, // neutral unmeasured prior for e2e_only harnesses
        };
        let plumbing_score = if self.turns > 0 {
            round1(
                (35.0 * ship_rate
                    + 25.0 * cache_rate
                    + plumbing_speed_pts
                    + 15.0 * (1.0 - waste_rate))
                    .clamp(0.0, 100.0),
            )
        } else {
            0.0
        };

        HarnessLatencyAttribution {
            measured_waterfall_turns: self.measured_waterfall_turns,
            partial_split_turns: self.partial_split_turns,
            e2e_only_turns: self.e2e_only_turns,
            timing_coverage_pct,
            waterfall_residual_pct,
            attribution_confidence,
            orchestration_p50_ms,
            orchestration_p95_ms,
            harness_control_p50_ms,
            tool_exec_p50_ms,
            cas_p50_ms,
            orchestration_share_pct,
            dispatch_p50_ms,
            dispatch_p95_ms,
            provider_wait_p50_ms,
            provider_wait_p95_ms,
            provider_per_round_p50_ms,
            provider_ttft_p50_ms,
            provider_stream_p50_ms,
            provider_output_tps,
            provider_wait_share_pct,
            backoff_wait_share_pct,
            avg_llm_rounds,
            e2e_p50_ms: e2e_snap.p50_ms,
            e2e_p90_ms: e2e_snap.p90_ms,
            e2e_p95_ms: e2e_snap.p95_ms,
            e2e_p99_ms: e2e_snap.p99_ms,
            active_p50_ms: active_snap.p50_ms,
            active_p95_ms: active_snap.p95_ms,
            tail_jitter_ratio,
            approval_wait_share_pct,
            total_active_ms: self.total_active_ms,
            turns_per_active_hour,
            tokens_per_active_sec,
            tools_per_active_min,
            qat_verified_ships_per_active_hour,
            qat_verified_lines_per_active_min,
            qat_vtok_per_active_sec,
            plumbing_score,
            matched_cohorts_count: cohort_norm.map_or(0, |c| c.matched_cohorts_count),
            plumbing_speedup_vs_fleet: cohort_norm.and_then(|c| c.plumbing_speedup_vs_fleet),
            dispatch_speedup_vs_fleet: cohort_norm.and_then(|c| c.dispatch_speedup_vs_fleet),
            qat_multiplier_vs_fleet: cohort_norm.and_then(|c| c.qat_multiplier_vs_fleet),
            context_buckets,
        }
    }
}

#[derive(Default)]
struct ControlledCohortResult {
    matched_cohorts_count: usize,
    plumbing_speedup_vs_fleet: Option<f64>,
    dispatch_speedup_vs_fleet: Option<f64>,
    qat_multiplier_vs_fleet: Option<f64>,
}

struct CohortBaseline {
    peer_count: usize,
    median_orch_ms: Option<f64>,
    median_dispatch_ms: Option<f64>,
    median_qat_ships_per_hr: Option<f64>,
}

#[derive(Default)]
struct HarnessProviderAccum {
    display_name: String,
    monogram: String,
    color_hex: String,
    wire_protocol: String,
    turns: u64,
    completed_turns: u64,
    prompt_tokens: u64,
    cached_tokens: u64,
    completion_tokens: u64,
    attribution: AttributionAccum,
    model_slugs: BTreeSet<String>,
}

#[derive(Default)]
struct HarnessPairAccum {
    provider: String,
    provider_display_name: String,
    provider_monogram: String,
    provider_color: String,
    model_slug: String,
    model_display_name: String,
    model_ticker: String,
    turns: u64,
    completed_turns: u64,
    failed_or_undone: u64,
    prompt_tokens: u64,
    cached_tokens: u64,
    completion_tokens: u64,
    verified_lines_changed: u64,
    metered_usd_total: f64,
    metered_waste_usd_total: f64,
    metered_turns: u64,
    local_turns: u64,
    subscription_turns: u64,
    attribution: AttributionAccum,
}

#[derive(Default)]
struct HarnessAccum {
    turns: u64,
    completed_turns: u64,
    failed_or_undone: u64,
    fresh_prompt_tokens: u64,
    cached_prompt_tokens: u64,
    completion_tokens: u64,
    reasoning_tokens: u64,
    verified_lines_changed: u64,
    metered_usd_total: f64,
    metered_waste_usd_total: f64,
    metered_turns: u64,
    local_turns: u64,
    subscription_turns: u64,
    telemetry_channels: BTreeSet<String>,
    attribution: AttributionAccum,
    context_buckets: BTreeMap<ContextLengthBucket, AttributionAccum>,
    cohorts: HashMap<CohortKey, AttributionAccum>,
    providers: HashMap<String, HarnessProviderAccum>,
    pairs: HashMap<(String, String), HarnessPairAccum>,
    day_buckets: BTreeMap<u64, BucketAccum>,
    hour_buckets: BTreeMap<u64, BucketAccum>,
    fine_buckets: BTreeMap<u64, BucketAccum>,
    observed_versions: BTreeSet<String>,
    classification_sources: BTreeSet<String>,
    auto_classified_turns: u64,
    first_seen_at_ms: Option<u64>,
    last_seen_at_ms: Option<u64>,
}

fn round1(v: f64) -> f64 {
    if !v.is_finite() {
        return 0.0;
    }
    (v * 10.0).round() / 10.0
}

fn round2(v: f64) -> f64 {
    if !v.is_finite() {
        return 0.0;
    }
    (v * 100.0).round() / 100.0
}

fn median_f64(vals: &mut [f64]) -> Option<f64> {
    if vals.is_empty() {
        return None;
    }
    vals.sort_by(|a, b| a.total_cmp(b));
    let mid = vals.len() / 2;
    if vals.len() % 2 == 1 {
        Some(vals[mid])
    } else {
        Some((vals[mid - 1] + vals[mid]) / 2.0)
    }
}

pub(super) fn detect_event_telemetry_channel(ev: &TelemetryEvent) -> &'static str {
    if ev.runtime_version.starts_with("mcp/") || ev.event_id.starts_with("mcp-") {
        "mcp_streamable_http"
    } else if ev.classification_source.eq_ignore_ascii_case("native_glxb")
        || (ev.classification_source.trim().is_empty()
            && (ev.harness.trim().is_empty()
                || ev.harness.eq_ignore_ascii_case("meowacc")
                || ev.harness.eq_ignore_ascii_case("heav3ns-code")))
    {
        "native_glxb"
    } else {
        "http_ingest"
    }
}

fn summarize_billing_mode(
    metered_turns: u64,
    local_turns: u64,
    subscription_turns: u64,
) -> &'static str {
    let active_kinds = usize::from(metered_turns > 0)
        + usize::from(local_turns > 0)
        + usize::from(subscription_turns > 0);
    if active_kinds > 1 {
        "mixed"
    } else if metered_turns > 0 {
        "metered"
    } else if local_turns > 0 {
        "local_no_bill"
    } else if subscription_turns > 0 {
        "subscription"
    } else {
        "unknown"
    }
}

fn compute_cost_per_turn_usd(
    metered_usd_total: f64,
    metered_turns: u64,
    local_turns: u64,
    subscription_turns: u64,
) -> Option<f64> {
    if metered_turns > 0 && metered_usd_total.is_finite() && metered_usd_total > 0.0 {
        let mean = metered_usd_total / (metered_turns as f64);
        Some((mean * 1_000_000.0).round() / 1_000_000.0)
    } else if local_turns > 0 || subscription_turns > 0 {
        Some(0.0)
    } else {
        None
    }
}

/// Computes fleet-wide median baselines per `(provider, model_slug, context_bucket)` across
/// distinct harnesses so every plumbing speedup multiplier holds upstream inference constant.
fn build_cohort_baselines(
    grouped: &HashMap<String, HarnessAccum>,
) -> HashMap<CohortKey, CohortBaseline> {
    let mut orch_samples: HashMap<CohortKey, Vec<f64>> = HashMap::new();
    let mut disp_samples: HashMap<CohortKey, Vec<f64>> = HashMap::new();
    let mut qat_samples: HashMap<CohortKey, Vec<f64>> = HashMap::new();
    let mut peer_counts: HashMap<CohortKey, usize> = HashMap::new();

    for acc in grouped.values() {
        for (key, cell) in &acc.cohorts {
            *peer_counts.entry(key.clone()).or_insert(0) += 1;
            if cell.orchestration_hist.count() > 0 {
                let p50 = (cell.orchestration_hist.percentile(50.0) as f64).max(1.0);
                orch_samples.entry(key.clone()).or_default().push(p50);
            }
            if cell.dispatch_hist.count() > 0 {
                let p50 = (cell.dispatch_hist.percentile(50.0) as f64).max(1.0);
                disp_samples.entry(key.clone()).or_default().push(p50);
            }
            let qat = cell.qat_ships_per_active_hour();
            if qat > 0.0 {
                qat_samples.entry(key.clone()).or_default().push(qat);
            }
        }
    }

    let mut baselines = HashMap::new();
    for (key, count) in peer_counts {
        if count < 2 {
            continue;
        }
        let median_orch_ms = orch_samples
            .get_mut(&key)
            .filter(|v| v.len() >= 2)
            .and_then(|v| median_f64(v));
        let median_dispatch_ms = disp_samples
            .get_mut(&key)
            .filter(|v| v.len() >= 2)
            .and_then(|v| median_f64(v));
        let median_qat_ships_per_hr = qat_samples
            .get_mut(&key)
            .filter(|v| v.len() >= 2)
            .and_then(|v| median_f64(v));
        if median_orch_ms.is_some()
            || median_dispatch_ms.is_some()
            || median_qat_ships_per_hr.is_some()
        {
            baselines.insert(
                key,
                CohortBaseline {
                    peer_count: count,
                    median_orch_ms,
                    median_dispatch_ms,
                    median_qat_ships_per_hr,
                },
            );
        }
    }
    baselines
}

/// Weighted geometric mean of multiplicative speedup ratios across matched
/// `(provider, model, context_bucket)` cells (scale-invariant & symmetric).
fn compute_controlled_cohort_result(
    cohorts: &HashMap<CohortKey, AttributionAccum>,
    baselines: &HashMap<CohortKey, CohortBaseline>,
) -> ControlledCohortResult {
    let mut matched = 0usize;
    let mut orch_log_sum = 0.0_f64;
    let mut orch_w_sum = 0.0_f64;
    let mut disp_log_sum = 0.0_f64;
    let mut disp_w_sum = 0.0_f64;
    let mut qat_log_sum = 0.0_f64;
    let mut qat_w_sum = 0.0_f64;

    for (key, cell) in cohorts {
        let Some(base) = baselines.get(key) else {
            continue;
        };
        if base.peer_count < 2 {
            continue;
        }
        let weight = (1.0 + cell.turns as f64).ln().max(0.5);
        let mut cell_matched = false;

        if let Some(fleet_orch) = base.median_orch_ms {
            if cell.orchestration_hist.count() > 0 {
                let h_orch = (cell.orchestration_hist.percentile(50.0) as f64).max(1.0);
                if fleet_orch > 0.0 {
                    orch_log_sum += weight * (fleet_orch / h_orch).ln();
                    orch_w_sum += weight;
                    cell_matched = true;
                }
            }
        }
        if let Some(fleet_disp) = base.median_dispatch_ms {
            if cell.dispatch_hist.count() > 0 {
                let h_disp = (cell.dispatch_hist.percentile(50.0) as f64).max(1.0);
                if fleet_disp > 0.0 {
                    disp_log_sum += weight * (fleet_disp / h_disp).ln();
                    disp_w_sum += weight;
                    cell_matched = true;
                }
            }
        }
        if let Some(fleet_qat) = base.median_qat_ships_per_hr {
            let h_qat = cell.qat_ships_per_active_hour();
            if h_qat > 0.0 && fleet_qat > 0.0 {
                qat_log_sum += weight * (h_qat / fleet_qat).ln();
                qat_w_sum += weight;
                cell_matched = true;
            }
        }
        if cell_matched {
            matched += 1;
        }
    }

    ControlledCohortResult {
        matched_cohorts_count: matched,
        plumbing_speedup_vs_fleet: (orch_w_sum > 0.0)
            .then(|| round2((orch_log_sum / orch_w_sum).exp().clamp(0.01, 500.0))),
        dispatch_speedup_vs_fleet: (disp_w_sum > 0.0)
            .then(|| round2((disp_log_sum / disp_w_sum).exp().clamp(0.01, 500.0))),
        qat_multiplier_vs_fleet: (qat_w_sum > 0.0)
            .then(|| round2((qat_log_sum / qat_w_sum).exp().clamp(0.01, 500.0))),
    }
}

fn build_context_bucket_summaries(
    buckets: &BTreeMap<ContextLengthBucket, AttributionAccum>,
) -> Vec<HarnessContextBucketSummary> {
    ContextLengthBucket::ALL
        .iter()
        .filter_map(|b| {
            let acc = buckets.get(b)?;
            if acc.turns == 0 {
                return None;
            }
            let kv_cache_hit_rate = if acc.total_prompt_tokens > 0 {
                acc.total_cached_tokens as f64 / acc.total_prompt_tokens as f64
            } else {
                0.0
            };
            Some(HarnessContextBucketSummary {
                bucket: b.as_str().to_string(),
                label: b.label().to_string(),
                turns: acc.turns,
                measured_waterfall_turns: acc
                    .measured_waterfall_turns
                    .saturating_add(acc.partial_split_turns),
                orchestration_p50_ms: (acc.orchestration_hist.count() > 0)
                    .then(|| acc.orchestration_hist.percentile(50.0)),
                dispatch_p50_ms: (acc.dispatch_hist.count() > 0)
                    .then(|| acc.dispatch_hist.percentile(50.0)),
                provider_wait_p50_ms: (acc.provider_wait_hist.count() > 0)
                    .then(|| acc.provider_wait_hist.percentile(50.0)),
                provider_ttft_p50_ms: (acc.provider_ttft_hist.count() > 0)
                    .then(|| acc.provider_ttft_hist.percentile(50.0)),
                e2e_p50_ms: acc.e2e_hist.percentile(50.0),
                kv_cache_hit_rate,
                qat_verified_ships_per_active_hour: acc.qat_ships_per_active_hour(),
            })
        })
        .collect()
}

fn compute_blended_speed_factor(attr: &HarnessLatencyAttribution, fallback_p50_ms: u64) -> f64 {
    let e2e_ms = if attr.active_p50_ms > 0 {
        attr.active_p50_ms
    } else {
        fallback_p50_ms
    };
    let e2e_factor = if e2e_ms == 0 {
        0.5
    } else {
        (1.0 / (1.0 + (e2e_ms as f64) / 15_000.0)).clamp(0.05, 1.0)
    };
    if attr.timing_coverage_pct >= 25.0 {
        if let Some(orch_ms) = attr.orchestration_p50_ms {
            let orch_factor = (1.0 / (1.0 + (orch_ms as f64) / 2_500.0)).clamp(0.05, 1.0);
            // Weight plumbing speed heavily (70%) when instrumented so slow providers don't mask fast harnesses.
            return (0.70 * orch_factor + 0.30 * e2e_factor).clamp(0.05, 1.0);
        }
    }
    e2e_factor
}

pub(super) fn build_market_harnesses(
    events: &[TelemetryEvent],
    provider_factory: &crate::domain::RankingProviderFactory,
) -> Vec<MarketHarnessSummary> {
    let harness_factory = global_ranking_harness_factory();
    let mut grouped: HashMap<String, HarnessAccum> = HashMap::new();

    for ev in events {
        let h_id = harness_factory.normalize_harness_id(&ev.harness);
        let acc = grouped.entry(h_id).or_default();
        acc.turns += 1;
        if !ev.harness_version.trim().is_empty() {
            acc.observed_versions
                .insert(ev.harness_version.trim().to_string());
        }
        let cls_src = if ev.classification_source.trim().is_empty() {
            if ev.harness.trim().is_empty()
                || ev.harness.eq_ignore_ascii_case("meowacc")
                || ev.harness.eq_ignore_ascii_case("heav3ns-code")
            {
                "native_glxb"
            } else {
                "explicit_arg"
            }
        } else {
            ev.classification_source.trim()
        };
        acc.classification_sources.insert(cls_src.to_string());
        if !matches!(cls_src, "fallback" | "explicit_arg" | "native_glxb") {
            acc.auto_classified_turns += 1;
        }

        let shipped = ev.execution.outcome == TurnOutcome::Completed
            && !ev.safety.cas_undo_invoked
            && (!ev.safety.ci_gate_ran || ev.safety.ci_gate_passed);
        let ev_lines = if shipped {
            (ev.safety.lines_added + ev.safety.lines_removed) as u64
        } else {
            0
        };
        if shipped {
            acc.completed_turns += 1;
            acc.verified_lines_changed = acc.verified_lines_changed.saturating_add(ev_lines);
        } else {
            acc.failed_or_undone += 1;
        }

        let cached = ev.tokens.cached_prompt_tokens.min(ev.tokens.prompt_tokens);
        let fresh = ev.tokens.prompt_tokens.saturating_sub(cached);

        acc.fresh_prompt_tokens = acc.fresh_prompt_tokens.saturating_add(fresh);
        acc.cached_prompt_tokens = acc.cached_prompt_tokens.saturating_add(cached);
        acc.completion_tokens = acc
            .completion_tokens
            .saturating_add(ev.tokens.completion_tokens);
        acc.reasoning_tokens = acc
            .reasoning_tokens
            .saturating_add(ev.tokens.reasoning_tokens);
        acc.telemetry_channels
            .insert(detect_event_telemetry_channel(ev).to_string());
        let ev_metered_usd = ev
            .tokens
            .estimated_usd
            .filter(|usd| usd.is_finite() && *usd >= 0.0);
        match ev.tokens.billing_kind {
            BillingKind::LocalNoBill => {
                acc.local_turns += 1;
            }
            BillingKind::Subscription => {
                acc.subscription_turns += 1;
            }
            BillingKind::Metered => {
                if let Some(usd) = ev_metered_usd {
                    acc.metered_usd_total += usd;
                    if !shipped {
                        acc.metered_waste_usd_total += usd;
                    }
                    acc.metered_turns += 1;
                }
            }
            BillingKind::Unknown => {
                if let Some(usd) = ev_metered_usd.filter(|u| *u > 0.0) {
                    acc.metered_usd_total += usd;
                    if !shipped {
                        acc.metered_waste_usd_total += usd;
                    }
                    acc.metered_turns += 1;
                }
            }
        }

        let ctx_bucket = ev.context_bucket();
        acc.attribution.record(ev, shipped, ev_lines);
        acc.context_buckets
            .entry(ctx_bucket)
            .or_default()
            .record(ev, shipped, ev_lines);

        let norm_p = provider_factory.normalize_provider_id(&ev.provider);
        let resolved_m = provider_factory.resolve_model(&norm_p, &ev.model);
        let slug = canonical_model_slug(&resolved_m.model_id);
        let display_name = canonical_model_display_name(&resolved_m.model_display_name);
        let ticker = derive_model_ticker(&norm_p, &resolved_m.model_id);

        acc.cohorts
            .entry((norm_p.clone(), slug.clone(), ctx_bucket))
            .or_default()
            .record(ev, shipped, ev_lines);

        let prov_acc =
            acc.providers
                .entry(norm_p.clone())
                .or_insert_with(|| HarnessProviderAccum {
                    display_name: resolved_m.provider_display_name.clone(),
                    monogram: resolved_m.provider_monogram.clone(),
                    color_hex: resolved_m.provider_color.clone(),
                    wire_protocol: resolved_m.wire_protocol.as_str().to_string(),
                    ..Default::default()
                });
        prov_acc.turns += 1;
        if shipped {
            prov_acc.completed_turns += 1;
        }
        prov_acc.prompt_tokens = prov_acc
            .prompt_tokens
            .saturating_add(ev.tokens.prompt_tokens);
        prov_acc.cached_tokens = prov_acc.cached_tokens.saturating_add(cached);
        prov_acc.completion_tokens = prov_acc
            .completion_tokens
            .saturating_add(ev.tokens.completion_tokens);
        prov_acc.attribution.record(ev, shipped, ev_lines);
        prov_acc.model_slugs.insert(slug.clone());

        let pair_acc = acc
            .pairs
            .entry((norm_p.clone(), slug.clone()))
            .or_insert_with(|| HarnessPairAccum {
                provider: norm_p.clone(),
                provider_display_name: resolved_m.provider_display_name.clone(),
                provider_monogram: resolved_m.provider_monogram.clone(),
                provider_color: resolved_m.provider_color.clone(),
                model_slug: slug.clone(),
                model_display_name: display_name.clone(),
                model_ticker: ticker.clone(),
                ..Default::default()
            });
        pair_acc.turns += 1;
        if shipped {
            pair_acc.completed_turns += 1;
            pair_acc.verified_lines_changed =
                pair_acc.verified_lines_changed.saturating_add(ev_lines);
        } else {
            pair_acc.failed_or_undone += 1;
        }
        match ev.tokens.billing_kind {
            BillingKind::LocalNoBill => {
                pair_acc.local_turns += 1;
            }
            BillingKind::Subscription => {
                pair_acc.subscription_turns += 1;
            }
            BillingKind::Metered => {
                if let Some(usd) = ev_metered_usd {
                    pair_acc.metered_usd_total += usd;
                    if !shipped {
                        pair_acc.metered_waste_usd_total += usd;
                    }
                    pair_acc.metered_turns += 1;
                }
            }
            BillingKind::Unknown => {
                if let Some(usd) = ev_metered_usd.filter(|u| *u > 0.0) {
                    pair_acc.metered_usd_total += usd;
                    if !shipped {
                        pair_acc.metered_waste_usd_total += usd;
                    }
                    pair_acc.metered_turns += 1;
                }
            }
        }
        pair_acc.prompt_tokens = pair_acc
            .prompt_tokens
            .saturating_add(ev.tokens.prompt_tokens);
        pair_acc.cached_tokens = pair_acc.cached_tokens.saturating_add(cached);
        pair_acc.completion_tokens = pair_acc
            .completion_tokens
            .saturating_add(ev.tokens.completion_tokens);
        pair_acc.attribution.record(ev, shipped, ev_lines);

        let day_bucket = (ev.timestamp_ms / (24 * 3_600_000)) * (24 * 3_600_000);
        let hour_bucket = (ev.timestamp_ms / 3_600_000) * 3_600_000;
        let fine_bucket = (ev.timestamp_ms / 600_000) * 600_000;
        acc.day_buckets.entry(day_bucket).or_default().record(ev);
        acc.hour_buckets.entry(hour_bucket).or_default().record(ev);
        acc.fine_buckets.entry(fine_bucket).or_default().record(ev);

        acc.first_seen_at_ms = Some(match acc.first_seen_at_ms {
            Some(prev) => prev.min(ev.timestamp_ms),
            None => ev.timestamp_ms,
        });
        acc.last_seen_at_ms = Some(match acc.last_seen_at_ms {
            Some(prev) => prev.max(ev.timestamp_ms),
            None => ev.timestamp_ms,
        });
    }

    // Pass 2: Build controlled fleet baselines per (provider, model_slug, context_bucket)
    let cohort_baselines = build_cohort_baselines(&grouped);

    let mut total_raw_all: u64 = 0;
    let mut total_cap_all: u64 = 0;
    let mut raw_entries: Vec<MarketHarnessSummary> = Vec::new();
    let mut seen_ids: BTreeSet<String> = BTreeSet::new();

    for desc in harness_factory.catalog() {
        seen_ids.insert(desc.id.clone());
        let entry = materialize_harness_summary(
            desc.id.clone(),
            desc.display_name,
            desc.monogram,
            desc.color_hex,
            desc.category,
            desc.category_slug,
            desc.sync_transport,
            desc.provider_strategy,
            desc.provider_strategy_label,
            desc.native_providers,
            desc.supports_byok,
            desc.supports_local_models,
            desc.config_path,
            desc.summary,
            grouped.remove(&desc.id),
            &cohort_baselines,
        );
        total_raw_all = total_raw_all.saturating_add(entry.raw_token_volume);
        total_cap_all = total_cap_all.saturating_add(entry.verified_token_cap);
        raw_entries.push(entry);
    }

    for (custom_id, acc) in grouped {
        if seen_ids.contains(&custom_id) {
            continue;
        }
        let meta = harness_factory.resolve(&custom_id);
        let entry = materialize_harness_summary(
            meta.id,
            meta.display_name,
            meta.monogram,
            meta.color_hex,
            meta.category,
            meta.category_slug,
            meta.sync_transport,
            meta.provider_strategy,
            meta.provider_strategy_label,
            meta.native_providers,
            meta.supports_byok,
            meta.supports_local_models,
            meta.config_path,
            meta.summary,
            Some(acc),
            &cohort_baselines,
        );
        total_raw_all = total_raw_all.saturating_add(entry.raw_token_volume);
        total_cap_all = total_cap_all.saturating_add(entry.verified_token_cap);
        raw_entries.push(entry);
    }

    for entry in &mut raw_entries {
        entry.raw_token_share_pct = if total_raw_all > 0 {
            ((entry.raw_token_volume as f64 / total_raw_all as f64) * 1000.0).round() / 10.0
        } else {
            0.0
        };
        entry.verified_cap_share_pct = if total_cap_all > 0 {
            ((entry.verified_token_cap as f64 / total_cap_all as f64) * 1000.0).round() / 10.0
        } else {
            0.0
        };
    }

    raw_entries.sort_by(|a, b| {
        b.observed_live
            .cmp(&a.observed_live)
            .then(b.raw_token_volume.cmp(&a.raw_token_volume))
            .then(b.verified_token_cap.cmp(&a.verified_token_cap))
            .then(b.turns.cmp(&a.turns))
            .then(a.display_name.cmp(&b.display_name))
    });

    let mut live_rank = 0usize;
    for entry in &mut raw_entries {
        if entry.observed_live {
            live_rank += 1;
            entry.rank_harness = Some(live_rank);
        } else {
            entry.rank_harness = None;
        }
    }

    raw_entries
}

#[allow(clippy::too_many_arguments)]
fn materialize_harness_summary(
    id: String,
    display_name: String,
    monogram: String,
    color_hex: String,
    category: String,
    category_slug: String,
    sync_transport: String,
    provider_strategy: String,
    provider_strategy_label: String,
    native_providers: Vec<String>,
    supports_byok: bool,
    supports_local_models: bool,
    config_path: String,
    summary: String,
    acc_opt: Option<HarnessAccum>,
    cohort_baselines: &HashMap<CohortKey, CohortBaseline>,
) -> MarketHarnessSummary {
    let Some(acc) = acc_opt else {
        return MarketHarnessSummary {
            id,
            display_name,
            monogram,
            color_hex,
            category,
            category_slug,
            sync_transport,
            provider_strategy,
            provider_strategy_label,
            native_providers,
            supports_byok,
            supports_local_models,
            config_path,
            summary,
            observed_live: false,
            rank_harness: None,
            turns: 0,
            completed_turns: 0,
            verified_ship_rate: 0.0,
            verified_token_cap: 0,
            verified_cap_share_pct: 0.0,
            raw_token_volume: 0,
            raw_token_share_pct: 0.0,
            fresh_prompt_tokens: 0,
            cached_prompt_tokens: 0,
            completion_tokens: 0,
            reasoning_tokens: 0,
            avg_kv_cache_hit_rate: 0.0,
            median_p50_ms: 0,
            p95_ms: 0,
            verified_lines_changed: 0,
            tokens_per_turn: 0,
            velocity_score: 0.0,
            failure_waste_tax_pct: None,
            metered_usd_total: 0.0,
            metered_turns: 0,
            local_turns: 0,
            subscription_turns: 0,
            cost_per_turn_usd: None,
            billing_mode: "unknown".to_string(),
            telemetry_channels: Vec::new(),
            unique_models_count: 0,
            unique_providers_count: 0,
            top_models: Vec::new(),
            top_providers: Vec::new(),
            provider_breakdown: Vec::new(),
            provider_model_matrix: Vec::new(),
            chart_series: Vec::new(),
            observed_versions: Vec::new(),
            classification_sources: Vec::new(),
            auto_classified_pct: 0.0,
            first_seen_at_ms: None,
            last_seen_at_ms: None,
            attribution: HarnessLatencyAttribution {
                attribution_confidence: "none".to_string(),
                ..Default::default()
            },
        };
    };

    let observed_live = acc.turns > 0;
    let prompt_total = acc
        .fresh_prompt_tokens
        .saturating_add(acc.cached_prompt_tokens);
    let raw_token_volume = prompt_total.saturating_add(acc.completion_tokens);
    let verified_ship_rate = if observed_live {
        acc.completed_turns as f64 / acc.turns as f64
    } else {
        0.0
    };
    let avg_kv_cache_hit_rate = if prompt_total > 0 {
        acc.cached_prompt_tokens as f64 / prompt_total as f64
    } else {
        0.0
    };

    let cohort_norm = compute_controlled_cohort_result(&acc.cohorts, cohort_baselines);
    let context_buckets = build_context_bucket_summaries(&acc.context_buckets);
    let prelim_attr = acc.attribution.build(0, Some(&cohort_norm), Vec::new());

    let median_p50_ms = prelim_attr.e2e_p50_ms;
    let p95_ms = prelim_attr.e2e_p95_ms;
    let tokens_per_turn = if observed_live {
        raw_token_volume / acc.turns
    } else {
        0
    };

    let failure_waste_tax_pct = if acc.metered_usd_total > 0.0 {
        Some(
            (((acc.metered_waste_usd_total / acc.metered_usd_total).clamp(0.0, 1.0)) * 1000.0)
                .round()
                / 10.0,
        )
    } else if observed_live {
        Some(((acc.failed_or_undone as f64 / acc.turns as f64) * 1000.0).round() / 10.0)
    } else {
        None
    };

    let speed_factor = compute_blended_speed_factor(&prelim_attr, median_p50_ms);
    let velocity_score = if observed_live {
        round1(
            (verified_ship_rate * 55.0 + avg_kv_cache_hit_rate * 25.0 + speed_factor * 20.0)
                .clamp(0.0, 100.0),
        )
    } else {
        0.0
    };
    let vel_mult = 0.5 + 0.5 * (velocity_score / 100.0);
    let verified_token_cap =
        ((raw_token_volume as f64) * verified_ship_rate * vel_mult).round() as u64;

    let attribution =
        acc.attribution
            .build(verified_token_cap, Some(&cohort_norm), context_buckets);

    let mut provider_breakdown: Vec<HarnessProviderShare> = acc
        .providers
        .into_iter()
        .map(|(prov_id, p)| {
            let p_raw = p.prompt_tokens.saturating_add(p.completion_tokens);
            let p_ship = if p.turns > 0 {
                p.completed_turns as f64 / p.turns as f64
            } else {
                0.0
            };
            let p_cache = if p.prompt_tokens > 0 {
                p.cached_tokens as f64 / p.prompt_tokens as f64
            } else {
                0.0
            };
            let p_prelim = p.attribution.build(0, None, Vec::new());
            let p_p50 = p_prelim.e2e_p50_ms;
            let p_speed = compute_blended_speed_factor(&p_prelim, p_p50);
            let p_vel = (p_ship * 55.0 + p_cache * 25.0 + p_speed * 20.0).clamp(0.0, 100.0);
            let p_cap = ((p_raw as f64) * p_ship * (0.5 + 0.5 * (p_vel / 100.0))).round() as u64;
            let p_attr = p.attribution.build(p_cap, None, Vec::new());
            let p_share = if raw_token_volume > 0 {
                ((p_raw as f64 / raw_token_volume as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            };
            HarnessProviderShare {
                provider: prov_id,
                provider_display_name: p.display_name,
                provider_monogram: p.monogram,
                provider_color: p.color_hex,
                wire_protocol: p.wire_protocol,
                turns: p.turns,
                completed_turns: p.completed_turns,
                verified_ship_rate: p_ship,
                raw_token_volume: p_raw,
                raw_token_share_pct: p_share,
                verified_token_cap: p_cap,
                avg_kv_cache_hit_rate: p_cache,
                median_p50_ms: p_p50,
                unique_models_count: p.model_slugs.len(),
                attribution: p_attr,
            }
        })
        .collect();
    provider_breakdown.sort_by(|a, b| {
        b.raw_token_volume
            .cmp(&a.raw_token_volume)
            .then(b.turns.cmp(&a.turns))
            .then(a.provider.cmp(&b.provider))
    });
    let unique_providers_count = provider_breakdown.len();
    let top_providers: Vec<String> = provider_breakdown
        .iter()
        .take(3)
        .map(|p| p.provider.clone())
        .collect();

    let mut distinct_models = BTreeSet::new();
    let mut provider_model_matrix: Vec<HarnessProviderModelPair> = acc
        .pairs
        .into_values()
        .map(|pair| {
            distinct_models.insert(pair.model_slug.clone());
            let m_raw = pair.prompt_tokens.saturating_add(pair.completion_tokens);
            let m_ship = if pair.turns > 0 {
                pair.completed_turns as f64 / pair.turns as f64
            } else {
                0.0
            };
            let m_cache = if pair.prompt_tokens > 0 {
                pair.cached_tokens as f64 / pair.prompt_tokens as f64
            } else {
                0.0
            };
            let m_prelim = pair.attribution.build(0, None, Vec::new());
            let m_p50 = m_prelim.e2e_p50_ms;
            let m_p95 = m_prelim.e2e_p95_ms;
            let m_speed = compute_blended_speed_factor(&m_prelim, m_p50);
            let m_vel = round1((m_ship * 55.0 + m_cache * 25.0 + m_speed * 20.0).clamp(0.0, 100.0));
            let m_cap = ((m_raw as f64) * m_ship * (0.5 + 0.5 * (m_vel / 100.0))).round() as u64;
            let m_attr = pair.attribution.build(m_cap, None, Vec::new());
            let m_share = if raw_token_volume > 0 {
                ((m_raw as f64 / raw_token_volume as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            };
            let m_tokens_per_turn = if pair.turns > 0 {
                m_raw / pair.turns
            } else {
                0
            };
            let m_waste = if pair.metered_usd_total > 0.0 {
                Some(
                    (((pair.metered_waste_usd_total / pair.metered_usd_total).clamp(0.0, 1.0))
                        * 1000.0)
                        .round()
                        / 10.0,
                )
            } else if pair.turns > 0 {
                Some(((pair.failed_or_undone as f64 / pair.turns as f64) * 1000.0).round() / 10.0)
            } else {
                None
            };
            let m_cost_per_turn = compute_cost_per_turn_usd(
                pair.metered_usd_total,
                pair.metered_turns,
                pair.local_turns,
                pair.subscription_turns,
            );
            let m_billing = summarize_billing_mode(
                pair.metered_turns,
                pair.local_turns,
                pair.subscription_turns,
            )
            .to_string();
            HarnessProviderModelPair {
                key: format!("{}:{}", pair.provider, pair.model_slug),
                provider: pair.provider,
                provider_display_name: pair.provider_display_name,
                provider_monogram: pair.provider_monogram,
                provider_color: pair.provider_color,
                model_slug: pair.model_slug,
                model_display_name: pair.model_display_name,
                model_ticker: pair.model_ticker,
                turns: pair.turns,
                completed_turns: pair.completed_turns,
                verified_ship_rate: m_ship,
                raw_token_volume: m_raw,
                raw_token_share_pct: m_share,
                verified_token_cap: m_cap,
                avg_kv_cache_hit_rate: m_cache,
                median_p50_ms: m_p50,
                p95_ms: m_p95,
                tokens_per_turn: m_tokens_per_turn,
                velocity_score: m_vel,
                failure_waste_tax_pct: m_waste,
                metered_usd_total: (pair.metered_usd_total * 10_000.0).round() / 10_000.0,
                metered_turns: pair.metered_turns,
                cost_per_turn_usd: m_cost_per_turn,
                billing_mode: m_billing,
                verified_lines_changed: pair.verified_lines_changed,
                attribution: m_attr,
            }
        })
        .collect();
    provider_model_matrix.sort_by(|a, b| {
        b.raw_token_volume
            .cmp(&a.raw_token_volume)
            .then(b.turns.cmp(&a.turns))
            .then(a.key.cmp(&b.key))
    });
    let unique_models_count = distinct_models.len();

    let top_models: Vec<HarnessTopModel> = provider_model_matrix
        .iter()
        .take(4)
        .map(|pm| HarnessTopModel {
            slug: pm.model_slug.clone(),
            display_name: pm.model_display_name.clone(),
            ticker: pm.model_ticker.clone(),
            provider: pm.provider.clone(),
            provider_display_name: pm.provider_display_name.clone(),
            raw_token_volume: pm.raw_token_volume,
            raw_token_share_pct: pm.raw_token_share_pct,
            turns: pm.turns,
        })
        .collect();

    let chart_series = select_adaptive_chart_series(
        Some(&acc.day_buckets),
        Some(&acc.hour_buckets),
        Some(&acc.fine_buckets),
    );

    MarketHarnessSummary {
        id,
        display_name,
        monogram,
        color_hex,
        category,
        category_slug,
        sync_transport,
        provider_strategy,
        provider_strategy_label,
        native_providers,
        supports_byok,
        supports_local_models,
        config_path,
        summary,
        observed_live,
        rank_harness: None,
        turns: acc.turns,
        completed_turns: acc.completed_turns,
        verified_ship_rate,
        verified_token_cap,
        verified_cap_share_pct: 0.0,
        raw_token_volume,
        raw_token_share_pct: 0.0,
        fresh_prompt_tokens: acc.fresh_prompt_tokens,
        cached_prompt_tokens: acc.cached_prompt_tokens,
        completion_tokens: acc.completion_tokens,
        reasoning_tokens: acc.reasoning_tokens,
        avg_kv_cache_hit_rate,
        median_p50_ms,
        p95_ms,
        verified_lines_changed: acc.verified_lines_changed,
        tokens_per_turn,
        velocity_score,
        failure_waste_tax_pct,
        metered_usd_total: (acc.metered_usd_total * 10_000.0).round() / 10_000.0,
        metered_turns: acc.metered_turns,
        local_turns: acc.local_turns,
        subscription_turns: acc.subscription_turns,
        cost_per_turn_usd: compute_cost_per_turn_usd(
            acc.metered_usd_total,
            acc.metered_turns,
            acc.local_turns,
            acc.subscription_turns,
        ),
        billing_mode: summarize_billing_mode(
            acc.metered_turns,
            acc.local_turns,
            acc.subscription_turns,
        )
        .to_string(),
        telemetry_channels: acc.telemetry_channels.into_iter().collect(),
        unique_models_count,
        unique_providers_count,
        top_models,
        top_providers,
        provider_breakdown,
        provider_model_matrix,
        chart_series,
        observed_versions: acc.observed_versions.into_iter().take(6).collect(),
        classification_sources: acc.classification_sources.into_iter().take(6).collect(),
        auto_classified_pct: if observed_live {
            ((acc.auto_classified_turns as f64 / acc.turns as f64) * 1000.0).round() / 10.0
        } else {
            0.0
        },
        first_seen_at_ms: acc.first_seen_at_ms,
        last_seen_at_ms: acc.last_seen_at_ms,
        attribution,
    }
}
