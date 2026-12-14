// [LAYER: CORE]
//! O(1) live 6-pillar telemetry rollups & fixed-memory HDR latency histograms.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::core::telemetry::kernel::dedup_and_overlay::{
    RICH_BILLING, RICH_DIAGNOSTICS, RICH_EXACT_TOKENS, RICH_REASONING, RICH_ROUNDTRIP,
    RICH_SUBPROC, RICH_TOOLS, RICH_TTFT, RICH_WATERFALL,
};
use crate::core::telemetry::session_insights::{
    extract_canonical_error_codes, resolve_crash_report,
};
use crate::domain::{
    BillingKind, CrashStage, ErrorCodeSource, ErrorSeverity, PostureKind, PrefixStabilityKind,
    TelemetryEvent, TurnKind, TurnOutcome,
};
use crate::plumbing::HdrHistogram;

#[derive(Debug, Default)]
pub(crate) struct CategoryAccum {
    pub(crate) turns: u64,
    pub(crate) verified_shipped_turns: u64,
    pub(crate) turn_latency: HdrHistogram,
    pub(crate) model_shipped: HashMap<String, u64>,
}

#[derive(Debug, Default)]
pub(crate) struct ToolAccum {
    pub(crate) calls: u64,
    pub(crate) successes: u64,
    pub(crate) denied: u64,
    pub(crate) truncated: u64,
    pub(crate) total_duration_ms: u64,
    pub(crate) max_duration_ms: u64,
}

#[derive(Debug, Default)]
pub(crate) struct ModelAccum {
    pub(crate) turns: u64,
    pub(crate) completed_turns: u64,
    pub(crate) verified_shipped_turns: u64,
    pub(crate) ci_gate_ran: u64,
    pub(crate) ci_gate_passed: u64,
    pub(crate) turn_latency: HdrHistogram,
    pub(crate) ttft_latency: HdrHistogram,
    pub(crate) total_duration_ms: u64,
    pub(crate) total_llm_wait_ms: u64,
    pub(crate) total_tool_exec_ms: u64,
    pub(crate) total_cas_ms: u64,
    pub(crate) total_approval_wait_ms: u64,
    pub(crate) total_llm_rounds: u64,
    pub(crate) total_max_parallel_tools: u64,
    pub(crate) total_coalesced_reads: u64,
    pub(crate) total_prompt_tokens: u64,
    pub(crate) total_cached_prompt_tokens: u64,
    pub(crate) total_completion_tokens: u64,
    pub(crate) total_reasoning_tokens: u64,
    pub(crate) exact_token_turns: u64,
    pub(crate) exact_prompt_tokens: u64,
    pub(crate) exact_cached_prompt_tokens: u64,
    pub(crate) exact_completion_tokens: u64,
    pub(crate) prefix_checked_turns: u64,
    pub(crate) prefix_stable_turns: u64,
    pub(crate) prefix_drift_turns: u64,
    pub(crate) verified_lines_changed: u64,
    pub(crate) friction_events: u64,
    pub(crate) metered_usd_total: f64,
    pub(crate) metered_waste_usd_total: f64,
    pub(crate) metered_turns: u64,
    pub(crate) metered_verified_shipped_turns: u64,
    pub(crate) local_no_bill_turns: u64,
    pub(crate) subscription_turns: u64,
    pub(crate) unknown_billing_turns: u64,
}

#[derive(Debug, Default)]
pub(crate) struct CrashStageAccum {
    pub(crate) crashes: u64,
    pub(crate) fatal_crashes: u64,
}

#[derive(Debug, Default)]
pub(crate) struct ErrorCodeAccum {
    pub(crate) source: ErrorCodeSource,
    pub(crate) severity: ErrorSeverity,
    pub(crate) occurrences: u64,
}

#[derive(Debug, Default)]
pub(crate) struct LiveTelemetryRollups {
    pub(crate) total_turns: u64,
    pub(crate) completed_turns: u64,
    pub(crate) verified_shipped_turns: u64,
    pub(crate) cancelled_turns: u64,
    pub(crate) failed_turns: u64,
    pub(crate) rolled_back_turns: u64,
    pub(crate) turn_latency: HdrHistogram,
    pub(crate) ttft_latency: HdrHistogram,
    pub(crate) llm_wait_latency: HdrHistogram,
    pub(crate) tool_exec_latency: HdrHistogram,
    pub(crate) cas_latency: HdrHistogram,
    pub(crate) dispatch_latency: HdrHistogram,
    pub(crate) orchestration_latency: HdrHistogram,
    pub(crate) active_turn_latency: HdrHistogram,
    pub(crate) measured_waterfall_turns: u64,
    pub(crate) total_active_ms: u64,
    pub(crate) total_prompt_tokens: u64,
    pub(crate) total_cached_prompt_tokens: u64,
    pub(crate) total_completion_tokens: u64,
    pub(crate) total_reasoning_tokens: u64,
    pub(crate) exact_token_turns: u64,
    pub(crate) exact_prompt_tokens: u64,
    pub(crate) exact_cached_prompt_tokens: u64,
    pub(crate) exact_completion_tokens: u64,
    pub(crate) metered_usd_total: f64,
    pub(crate) metered_waste_usd_total: f64,
    pub(crate) metered_turns: u64,
    pub(crate) metered_verified_shipped_turns: u64,
    pub(crate) prefix_checked_turns: u64,
    pub(crate) prefix_stable_turns: u64,
    pub(crate) total_tools_run: u64,
    pub(crate) total_parallel_tool_rounds: u64,
    pub(crate) total_max_parallel_tools: u64,
    pub(crate) total_coalesced_reads: u64,
    pub(crate) total_retries: u64,
    pub(crate) total_subprocesses_avoided: u64,
    pub(crate) roundtrip_hits: u64,
    pub(crate) roundtrip_origin_loads: u64,
    pub(crate) total_stale_file_saves: u64,
    pub(crate) approvals_requested: u64,
    pub(crate) approvals_granted: u64,
    pub(crate) approvals_denied: u64,
    pub(crate) total_lane_rejections: u64,
    pub(crate) posture_ask: u64,
    pub(crate) posture_accept_edits: u64,
    pub(crate) posture_auto: u64,
    pub(crate) last_ingest_at_ms: Option<u64>,
    pub(crate) arches: BTreeSet<String>,
    pub(crate) total_verified_files_changed: u64,
    pub(crate) total_verified_lines_changed: u64,
    pub(crate) total_commands_run: u64,
    pub(crate) total_commands_sandboxed: u64,
    pub(crate) ci_gate_ran: u64,
    pub(crate) ci_gate_passed: u64,
    pub(crate) per_model: HashMap<(String, String), ModelAccum>,
    pub(crate) per_tool: HashMap<String, ToolAccum>,
    pub(crate) per_category: BTreeMap<TurnKind, CategoryAccum>,
    pub(crate) seen_sessions: HashSet<String>,
    pub(crate) crashed_sessions: HashSet<String>,
    pub(crate) total_session_active_ms: u64,
    pub(crate) total_error_code_hits: u64,
    pub(crate) per_crash_stage: BTreeMap<CrashStage, CrashStageAccum>,
    pub(crate) per_error_code: HashMap<String, ErrorCodeAccum>,
}

impl LiveTelemetryRollups {
    pub(crate) fn record(&mut self, ev: &TelemetryEvent) {
        self.total_turns = self.total_turns.saturating_add(1);
        match ev.execution.outcome {
            TurnOutcome::Completed => self.completed_turns += 1,
            TurnOutcome::Cancelled => self.cancelled_turns += 1,
            TurnOutcome::Failed => self.failed_turns += 1,
            TurnOutcome::RolledBack => self.rolled_back_turns += 1,
            TurnOutcome::Deferred => {}
        }

        let timing = ev.resolved_timing();
        self.turn_latency.record(timing.duration_ms);
        self.active_turn_latency.record(timing.active_ms);
        self.total_active_ms = self.total_active_ms.saturating_add(timing.active_ms);
        if let Some(ttft) = timing.ttft_ms {
            self.ttft_latency.record(ttft);
        }
        if timing.precision.has_split() {
            self.measured_waterfall_turns = self.measured_waterfall_turns.saturating_add(1);
            if let Some(pw) = timing.provider_wait_ms {
                self.llm_wait_latency.record(pw);
            }
            if let Some(te) = timing.tool_exec_ms {
                self.tool_exec_latency.record(te);
            }
            if let Some(cm) = timing.cas_ms {
                self.cas_latency.record(cm);
            }
            if let Some(orch) = timing.orchestration_ms {
                self.orchestration_latency.record(orch);
            }
            if let Some(disp) = timing.dispatch_ms {
                self.dispatch_latency.record(disp);
            }
        }

        let cached_clamped = ev.tokens.cached_prompt_tokens.min(ev.tokens.prompt_tokens);
        self.total_prompt_tokens = self
            .total_prompt_tokens
            .saturating_add(ev.tokens.prompt_tokens);
        self.total_cached_prompt_tokens = self
            .total_cached_prompt_tokens
            .saturating_add(cached_clamped);
        self.total_completion_tokens = self
            .total_completion_tokens
            .saturating_add(ev.tokens.completion_tokens);
        self.total_reasoning_tokens = self
            .total_reasoning_tokens
            .saturating_add(ev.tokens.reasoning_tokens);
        if ev.tokens.tokens_exact {
            self.exact_token_turns = self.exact_token_turns.saturating_add(1);
            self.exact_prompt_tokens = self
                .exact_prompt_tokens
                .saturating_add(ev.tokens.prompt_tokens);
            self.exact_cached_prompt_tokens = self
                .exact_cached_prompt_tokens
                .saturating_add(cached_clamped);
            self.exact_completion_tokens = self
                .exact_completion_tokens
                .saturating_add(ev.tokens.completion_tokens);
        }

        self.prefix_checked_turns += 1;
        if matches!(
            ev.tokens.prefix_status,
            PrefixStabilityKind::PinnedInitial | PrefixStabilityKind::Stable
        ) {
            self.prefix_stable_turns += 1;
        }

        self.total_tools_run = self.total_tools_run.saturating_add(ev.dag.tools_run as u64);
        self.total_parallel_tool_rounds = self
            .total_parallel_tool_rounds
            .saturating_add(ev.dag.parallel_tool_rounds as u64);
        self.total_max_parallel_tools = self
            .total_max_parallel_tools
            .saturating_add(ev.dag.max_parallel_tools as u64);
        self.total_coalesced_reads = self
            .total_coalesced_reads
            .saturating_add(ev.dag.coalesced_reads as u64);
        self.total_retries = self.total_retries.saturating_add(ev.dag.retries as u64);

        let rt_hits = ev
            .ergonomics
            .direct_fast_path_hits
            .saturating_add(ev.ergonomics.fresh_cache_hits)
            .saturating_add(ev.ergonomics.not_modified_304_hits)
            .saturating_add(ev.ergonomics.negative_cache_hits)
            .saturating_add(ev.ergonomics.single_flight_coalesced);
        self.roundtrip_hits = self.roundtrip_hits.saturating_add(rt_hits);
        self.roundtrip_origin_loads = self
            .roundtrip_origin_loads
            .saturating_add(ev.ergonomics.origin_loads);
        self.total_subprocesses_avoided = self
            .total_subprocesses_avoided
            .saturating_add(ev.ergonomics.subprocesses_avoided);
        self.total_stale_file_saves = self
            .total_stale_file_saves
            .saturating_add(ev.ergonomics.stale_file_saves as u64);
        self.approvals_requested = self
            .approvals_requested
            .saturating_add(ev.ergonomics.approvals_requested as u64);
        self.approvals_granted = self
            .approvals_granted
            .saturating_add(ev.ergonomics.approvals_granted as u64);
        self.approvals_denied = self
            .approvals_denied
            .saturating_add(ev.ergonomics.approvals_denied as u64);
        self.total_lane_rejections = self
            .total_lane_rejections
            .saturating_add(ev.ergonomics.lane_rejections);
        match ev.ergonomics.posture {
            PostureKind::Ask => self.posture_ask += 1,
            PostureKind::AcceptEdits => self.posture_accept_edits += 1,
            PostureKind::Auto => self.posture_auto += 1,
        }
        self.last_ingest_at_ms = Some(
            self.last_ingest_at_ms
                .map_or(ev.timestamp_ms, |prev| prev.max(ev.timestamp_ms)),
        );
        let arch = ev.arch.trim();
        if !arch.is_empty() {
            self.arches.insert(arch.to_ascii_lowercase());
        }

        let ci_ok = !ev.safety.ci_gate_ran || ev.safety.ci_gate_passed;
        let verified_shipped =
            ev.execution.outcome == TurnOutcome::Completed && ci_ok && !ev.safety.cas_undo_invoked;
        let changed_lines =
            (ev.safety.lines_added as u64).saturating_add(ev.safety.lines_removed as u64);
        if verified_shipped {
            self.verified_shipped_turns = self.verified_shipped_turns.saturating_add(1);
            self.total_verified_files_changed = self
                .total_verified_files_changed
                .saturating_add(ev.safety.files_changed_count as u64);
            self.total_verified_lines_changed = self
                .total_verified_lines_changed
                .saturating_add(changed_lines);
        }
        self.total_commands_run = self
            .total_commands_run
            .saturating_add(ev.safety.commands_run as u64);
        self.total_commands_sandboxed = self
            .total_commands_sandboxed
            .saturating_add(ev.safety.commands_sandboxed as u64);
        if ev.safety.ci_gate_ran {
            self.ci_gate_ran += 1;
            if ev.safety.ci_gate_passed {
                self.ci_gate_passed += 1;
            }
        }

        for ts in &ev.dag.tool_summaries {
            let entry = self.per_tool.entry(ts.name.clone()).or_default();
            entry.calls = entry.calls.saturating_add(ts.calls as u64);
            entry.successes = entry.successes.saturating_add(ts.successes as u64);
            entry.denied = entry.denied.saturating_add(ts.denied as u64);
            entry.truncated = entry.truncated.saturating_add(ts.truncated as u64);
            entry.total_duration_ms = entry.total_duration_ms.saturating_add(ts.total_duration_ms);
            if ts.max_duration_ms > entry.max_duration_ms {
                entry.max_duration_ms = ts.max_duration_ms;
            }
        }

        let m = self
            .per_model
            .entry((ev.provider.clone(), ev.model.clone()))
            .or_default();
        m.turns += 1;
        if ev.execution.outcome == TurnOutcome::Completed {
            m.completed_turns += 1;
            if verified_shipped {
                m.verified_shipped_turns += 1;
            }
        }
        let cat = self.per_category.entry(ev.execution.turn_kind).or_default();
        cat.turns += 1;
        cat.turn_latency.record(ev.execution.duration_ms);
        if verified_shipped {
            cat.verified_shipped_turns += 1;
            *cat.model_shipped.entry(ev.model.clone()).or_insert(0) += 1;
        }
        if ev.safety.ci_gate_ran {
            m.ci_gate_ran += 1;
            if ev.safety.ci_gate_passed {
                m.ci_gate_passed += 1;
            }
        }
        m.turn_latency.record(ev.execution.duration_ms);
        if let Some(ttft) = ev.execution.ttft_ms {
            m.ttft_latency.record(ttft);
        }
        m.total_duration_ms = m.total_duration_ms.saturating_add(ev.execution.duration_ms);
        m.total_llm_wait_ms = m.total_llm_wait_ms.saturating_add(ev.execution.llm_wait_ms);
        m.total_tool_exec_ms = m
            .total_tool_exec_ms
            .saturating_add(ev.execution.tool_exec_ms);
        m.total_cas_ms = m.total_cas_ms.saturating_add(ev.execution.cas_ms);
        m.total_approval_wait_ms = m
            .total_approval_wait_ms
            .saturating_add(ev.execution.approval_wait_ms);
        m.total_llm_rounds = m
            .total_llm_rounds
            .saturating_add(ev.execution.llm_rounds as u64);
        m.total_max_parallel_tools = m
            .total_max_parallel_tools
            .saturating_add(ev.dag.max_parallel_tools as u64);
        m.total_coalesced_reads = m
            .total_coalesced_reads
            .saturating_add(ev.dag.coalesced_reads as u64);
        m.total_prompt_tokens = m
            .total_prompt_tokens
            .saturating_add(ev.tokens.prompt_tokens);
        m.total_cached_prompt_tokens = m.total_cached_prompt_tokens.saturating_add(cached_clamped);
        m.total_completion_tokens = m
            .total_completion_tokens
            .saturating_add(ev.tokens.completion_tokens);
        m.total_reasoning_tokens = m
            .total_reasoning_tokens
            .saturating_add(ev.tokens.reasoning_tokens);
        if ev.tokens.tokens_exact {
            m.exact_token_turns = m.exact_token_turns.saturating_add(1);
            m.exact_prompt_tokens = m
                .exact_prompt_tokens
                .saturating_add(ev.tokens.prompt_tokens);
            m.exact_cached_prompt_tokens =
                m.exact_cached_prompt_tokens.saturating_add(cached_clamped);
            m.exact_completion_tokens = m
                .exact_completion_tokens
                .saturating_add(ev.tokens.completion_tokens);
        }
        m.prefix_checked_turns += 1;
        match ev.tokens.prefix_status {
            PrefixStabilityKind::PinnedInitial | PrefixStabilityKind::Stable => {
                m.prefix_stable_turns += 1;
            }
            PrefixStabilityKind::Drift => {
                m.prefix_drift_turns += 1;
            }
            PrefixStabilityKind::Repinned => {}
        }
        if verified_shipped {
            m.verified_lines_changed = m.verified_lines_changed.saturating_add(changed_lines);
        }

        let friction = (ev.dag.retries as u64)
            .saturating_add(ev.ergonomics.approvals_denied as u64)
            .saturating_add(ev.ergonomics.lane_rejections)
            .saturating_add(if ev.tokens.prefix_status == PrefixStabilityKind::Drift {
                1
            } else {
                0
            })
            .saturating_add(if ev.safety.cas_undo_invoked { 1 } else { 0 })
            .saturating_add(if ev.execution.outcome == TurnOutcome::Failed {
                1
            } else {
                0
            });
        m.friction_events = m.friction_events.saturating_add(friction);

        let metered_usd_opt = if ev.tokens.billing_kind == BillingKind::Metered {
            ev.tokens
                .estimated_usd
                .filter(|u| u.is_finite() && *u >= 0.0)
        } else {
            None
        };
        match ev.tokens.billing_kind {
            BillingKind::Metered => {
                m.metered_turns = m.metered_turns.saturating_add(1);
                if verified_shipped {
                    m.metered_verified_shipped_turns =
                        m.metered_verified_shipped_turns.saturating_add(1);
                }
                if let Some(usd) = metered_usd_opt {
                    m.metered_usd_total += usd;
                    if !verified_shipped {
                        m.metered_waste_usd_total += usd;
                    }
                }
            }
            BillingKind::LocalNoBill => m.local_no_bill_turns += 1,
            BillingKind::Subscription => m.subscription_turns += 1,
            BillingKind::Unknown => m.unknown_billing_turns += 1,
        }
        if ev.tokens.billing_kind == BillingKind::Metered {
            self.metered_turns = self.metered_turns.saturating_add(1);
            if verified_shipped {
                self.metered_verified_shipped_turns =
                    self.metered_verified_shipped_turns.saturating_add(1);
            }
            if let Some(usd) = metered_usd_opt {
                self.metered_usd_total += usd;
                if !verified_shipped {
                    self.metered_waste_usd_total += usd;
                }
            }
        }

        // Pillar 8: Fleet-level session active duration, crash stages, and error-code counts
        let sess_key = if ev.session_hash.trim().is_empty() {
            ev.turn_id.as_str()
        } else {
            ev.session_hash.trim()
        };
        if self.seen_sessions.len() < 100_000 {
            self.seen_sessions.insert(sess_key.to_string());
        }
        let active_ms = if ev.diagnostics.session_active_ms > 0 {
            ev.diagnostics.session_active_ms
        } else {
            ev.execution.duration_ms
        };
        self.total_session_active_ms = self.total_session_active_ms.saturating_add(active_ms);
        self.record_diagnostics_signals(ev, sess_key);
    }

    pub(crate) fn record_diagnostics_signals(&mut self, ev: &TelemetryEvent, sess_key: &str) {
        let codes = extract_canonical_error_codes(ev);
        for ec in &codes {
            let hits = u64::from(ec.count.max(1));
            self.total_error_code_hits = self.total_error_code_hits.saturating_add(hits);
            if self.per_error_code.len() < 512 || self.per_error_code.contains_key(&ec.code) {
                let entry = self
                    .per_error_code
                    .entry(ec.code.clone())
                    .or_insert_with(|| ErrorCodeAccum {
                        source: ec.source,
                        severity: ec.severity,
                        occurrences: 0,
                    });
                entry.occurrences = entry.occurrences.saturating_add(hits);
                if ec.severity.rank() > entry.severity.rank() {
                    entry.severity = ec.severity;
                }
            }
        }
        if let Some(crash) = resolve_crash_report(ev, &codes) {
            if self.crashed_sessions.len() < 100_000 {
                self.crashed_sessions.insert(sess_key.to_string());
            }
            let st = self.per_crash_stage.entry(crash.stage).or_default();
            st.crashes = st.crashes.saturating_add(1);
            if crash.fatal && crash.recovered_via.is_none() {
                st.fatal_crashes = st.fatal_crashes.saturating_add(1);
            }
        }
    }

    /// Enriches an already-counted canonical turn with strictly missing supplementary signals
    /// (Pillar 2 `tool_summaries`, `ttft_ms` histograms, or roundtrip ergonomics counters)
    /// without double-counting `total_turns`, tokens, duration, or billing.
    pub(crate) fn enrich(&mut self, ev: &TelemetryEvent, missing_bits: u16) {
        if missing_bits & RICH_TOOLS != 0 {
            for ts in &ev.dag.tool_summaries {
                let entry = self.per_tool.entry(ts.name.clone()).or_default();
                entry.calls = entry.calls.saturating_add(ts.calls as u64);
                entry.successes = entry.successes.saturating_add(ts.successes as u64);
                entry.denied = entry.denied.saturating_add(ts.denied as u64);
                entry.truncated = entry.truncated.saturating_add(ts.truncated as u64);
                entry.total_duration_ms =
                    entry.total_duration_ms.saturating_add(ts.total_duration_ms);
                if ts.max_duration_ms > entry.max_duration_ms {
                    entry.max_duration_ms = ts.max_duration_ms;
                }
            }
        }
        if missing_bits & RICH_TTFT != 0 {
            if let Some(ttft) = ev.execution.ttft_ms {
                self.ttft_latency.record(ttft);
                if let Some(m) = self
                    .per_model
                    .get_mut(&(ev.provider.clone(), ev.model.clone()))
                {
                    m.ttft_latency.record(ttft);
                }
            }
        }
        if missing_bits & RICH_ROUNDTRIP != 0 {
            let rt_hits = ev
                .ergonomics
                .direct_fast_path_hits
                .saturating_add(ev.ergonomics.fresh_cache_hits)
                .saturating_add(ev.ergonomics.not_modified_304_hits)
                .saturating_add(ev.ergonomics.negative_cache_hits)
                .saturating_add(ev.ergonomics.single_flight_coalesced);
            self.roundtrip_hits = self.roundtrip_hits.saturating_add(rt_hits);
            self.roundtrip_origin_loads = self
                .roundtrip_origin_loads
                .saturating_add(ev.ergonomics.origin_loads);
        }
        if missing_bits & RICH_SUBPROC != 0 {
            self.total_subprocesses_avoided = self
                .total_subprocesses_avoided
                .saturating_add(ev.ergonomics.subprocesses_avoided);
        }
        if missing_bits & RICH_REASONING != 0 {
            self.total_reasoning_tokens = self
                .total_reasoning_tokens
                .saturating_add(ev.tokens.reasoning_tokens);
            if let Some(m) = self
                .per_model
                .get_mut(&(ev.provider.clone(), ev.model.clone()))
            {
                m.total_reasoning_tokens = m
                    .total_reasoning_tokens
                    .saturating_add(ev.tokens.reasoning_tokens);
            }
        }
        if missing_bits & RICH_DIAGNOSTICS != 0 {
            let sess_key = if ev.session_hash.trim().is_empty() {
                ev.turn_id.as_str()
            } else {
                ev.session_hash.trim()
            };
            self.record_diagnostics_signals(ev, sess_key);
        }
        if missing_bits & RICH_WATERFALL != 0 {
            let timing = ev.resolved_timing();
            if timing.precision.has_split() {
                self.measured_waterfall_turns = self.measured_waterfall_turns.saturating_add(1);
                if let Some(pw) = timing.provider_wait_ms {
                    self.llm_wait_latency.record(pw);
                }
                if let Some(te) = timing.tool_exec_ms {
                    self.tool_exec_latency.record(te);
                }
                if let Some(cm) = timing.cas_ms {
                    self.cas_latency.record(cm);
                }
                if let Some(orch) = timing.orchestration_ms {
                    self.orchestration_latency.record(orch);
                }
                if let Some(disp) = timing.dispatch_ms {
                    self.dispatch_latency.record(disp);
                }
            }
        }
        if missing_bits & RICH_EXACT_TOKENS != 0 && ev.tokens.tokens_exact {
            let cached_clamped = ev.tokens.cached_prompt_tokens.min(ev.tokens.prompt_tokens);
            self.exact_token_turns = self.exact_token_turns.saturating_add(1);
            self.exact_prompt_tokens = self
                .exact_prompt_tokens
                .saturating_add(ev.tokens.prompt_tokens);
            self.exact_cached_prompt_tokens = self
                .exact_cached_prompt_tokens
                .saturating_add(cached_clamped);
            self.exact_completion_tokens = self
                .exact_completion_tokens
                .saturating_add(ev.tokens.completion_tokens);
            if let Some(m) = self
                .per_model
                .get_mut(&(ev.provider.clone(), ev.model.clone()))
            {
                m.exact_token_turns = m.exact_token_turns.saturating_add(1);
                m.exact_prompt_tokens = m
                    .exact_prompt_tokens
                    .saturating_add(ev.tokens.prompt_tokens);
                m.exact_cached_prompt_tokens =
                    m.exact_cached_prompt_tokens.saturating_add(cached_clamped);
                m.exact_completion_tokens = m
                    .exact_completion_tokens
                    .saturating_add(ev.tokens.completion_tokens);
            }
        }
        if missing_bits & RICH_BILLING != 0 && ev.tokens.billing_kind == BillingKind::Metered {
            if let Some(usd) = ev
                .tokens
                .estimated_usd
                .filter(|u| u.is_finite() && *u > 0.0)
            {
                let ci_ok = !ev.safety.ci_gate_ran || ev.safety.ci_gate_passed;
                let verified_shipped = ev.execution.outcome == TurnOutcome::Completed
                    && ci_ok
                    && !ev.safety.cas_undo_invoked;
                self.metered_usd_total += usd;
                if !verified_shipped {
                    self.metered_waste_usd_total += usd;
                }
                if let Some(m) = self
                    .per_model
                    .get_mut(&(ev.provider.clone(), ev.model.clone()))
                {
                    m.metered_usd_total += usd;
                    if !verified_shipped {
                        m.metered_waste_usd_total += usd;
                    }
                    if m.unknown_billing_turns > 0 {
                        m.unknown_billing_turns -= 1;
                        m.metered_turns = m.metered_turns.saturating_add(1);
                        if verified_shipped {
                            m.metered_verified_shipped_turns =
                                m.metered_verified_shipped_turns.saturating_add(1);
                        }
                    }
                }
            }
        }
    }
}
