// [LAYER: CORE]
//! Idempotent bounded-memory deduplication ring & lossless late-arrival richness overlay merge.

use std::collections::{HashMap, VecDeque};

use crate::domain::{BillingKind, TelemetryEvent};

pub(crate) const RICH_TOOLS: u16 = 1 << 0;
pub(crate) const RICH_TTFT: u16 = 1 << 1;
pub(crate) const RICH_ROUNDTRIP: u16 = 1 << 2;
pub(crate) const RICH_SUBPROC: u16 = 1 << 3;
pub(crate) const RICH_REASONING: u16 = 1 << 4;
pub(crate) const RICH_PROVIDER_CREDIT: u16 = 1 << 5;
pub(crate) const RICH_DIAGNOSTICS: u16 = 1 << 6;
pub(crate) const RICH_WATERFALL: u16 = 1 << 7;
pub(crate) const RICH_EXACT_TOKENS: u16 = 1 << 8;
pub(crate) const RICH_CACHE_CREATION: u16 = 1 << 9;
pub(crate) const RICH_BILLING: u16 = 1 << 10;

pub(crate) fn event_richness_bits(ev: &TelemetryEvent) -> u16 {
    let mut bits = 0u16;
    if !ev.dag.tool_summaries.is_empty() {
        bits |= RICH_TOOLS;
    }
    if ev.execution.ttft_ms.is_some() {
        bits |= RICH_TTFT;
    }
    if ev.ergonomics.direct_fast_path_hits > 0
        || ev.ergonomics.fresh_cache_hits > 0
        || ev.ergonomics.not_modified_304_hits > 0
        || ev.ergonomics.negative_cache_hits > 0
        || ev.ergonomics.single_flight_coalesced > 0
        || ev.ergonomics.origin_loads > 0
    {
        bits |= RICH_ROUNDTRIP;
    }
    if ev.ergonomics.subprocesses_avoided > 0 {
        bits |= RICH_SUBPROC;
    }
    if ev.tokens.reasoning_tokens > 0 {
        bits |= RICH_REASONING;
    }
    if ev.provider_credit.has_any_signal() {
        bits |= RICH_PROVIDER_CREDIT;
    }
    if ev.diagnostics.has_any_signal() {
        bits |= RICH_DIAGNOSTICS;
    }
    if ev.effective_timing_precision().has_split()
        || ev.execution.dispatch_ms.is_some()
        || ev.execution.orchestration_ms.is_some()
    {
        bits |= RICH_WATERFALL;
    }
    if ev.tokens.tokens_exact && (ev.tokens.prompt_tokens > 0 || ev.tokens.completion_tokens > 0) {
        bits |= RICH_EXACT_TOKENS;
    }
    if ev.tokens.cache_creation_tokens > 0 {
        bits |= RICH_CACHE_CREATION;
    }
    if ev.tokens.billing_kind == BillingKind::Metered
        && ev
            .tokens
            .estimated_usd
            .is_some_and(|u| u.is_finite() && u > 0.0)
    {
        bits |= RICH_BILLING;
    }
    bits
}

pub(crate) fn merge_telemetry_event_overlay(base: &mut TelemetryEvent, incoming: TelemetryEvent) {
    let base_prec = base.effective_timing_precision();
    let inc_prec = incoming.effective_timing_precision();
    if base.dag.tool_summaries.is_empty() && !incoming.dag.tool_summaries.is_empty() {
        base.dag.tool_summaries = incoming.dag.tool_summaries;
    }
    if base.execution.ttft_ms.is_none() && incoming.execution.ttft_ms.is_some() {
        base.execution.ttft_ms = incoming.execution.ttft_ms;
    }
    if (!base_prec.has_split() && inc_prec.has_split())
        || (base_prec != crate::domain::TimingPrecision::FullWaterfall
            && inc_prec == crate::domain::TimingPrecision::FullWaterfall)
    {
        base.execution.timing_precision = inc_prec;
        if incoming.execution.llm_wait_ms > 0 {
            base.execution.llm_wait_ms = incoming.execution.llm_wait_ms;
        }
        if incoming.execution.tool_exec_ms > 0 {
            base.execution.tool_exec_ms = incoming.execution.tool_exec_ms;
        }
        if incoming.execution.cas_ms > 0 {
            base.execution.cas_ms = incoming.execution.cas_ms;
        }
        if incoming.execution.approval_wait_ms > 0 {
            base.execution.approval_wait_ms = incoming.execution.approval_wait_ms;
        }
    }
    if base.execution.dispatch_ms.is_none() && incoming.execution.dispatch_ms.is_some() {
        base.execution.dispatch_ms = incoming.execution.dispatch_ms;
    }
    if base.execution.orchestration_ms.is_none() && incoming.execution.orchestration_ms.is_some() {
        base.execution.orchestration_ms = incoming.execution.orchestration_ms;
    }
    if base.execution.local_overhead_ms.is_none() && incoming.execution.local_overhead_ms.is_some()
    {
        base.execution.local_overhead_ms = incoming.execution.local_overhead_ms;
    }
    if base.execution.provider_stream_ms.is_none()
        && incoming.execution.provider_stream_ms.is_some()
    {
        base.execution.provider_stream_ms = incoming.execution.provider_stream_ms;
    }
    if base.execution.network_rtt_ms.is_none() && incoming.execution.network_rtt_ms.is_some() {
        base.execution.network_rtt_ms = incoming.execution.network_rtt_ms;
    }
    if base.execution.streaming.is_none() && incoming.execution.streaming.is_some() {
        base.execution.streaming = incoming.execution.streaming;
    }
    if base.ergonomics.direct_fast_path_hits == 0
        && base.ergonomics.fresh_cache_hits == 0
        && base.ergonomics.not_modified_304_hits == 0
        && base.ergonomics.negative_cache_hits == 0
        && base.ergonomics.single_flight_coalesced == 0
        && base.ergonomics.origin_loads == 0
    {
        base.ergonomics.direct_fast_path_hits = incoming.ergonomics.direct_fast_path_hits;
        base.ergonomics.fresh_cache_hits = incoming.ergonomics.fresh_cache_hits;
        base.ergonomics.not_modified_304_hits = incoming.ergonomics.not_modified_304_hits;
        base.ergonomics.negative_cache_hits = incoming.ergonomics.negative_cache_hits;
        base.ergonomics.single_flight_coalesced = incoming.ergonomics.single_flight_coalesced;
        base.ergonomics.origin_loads = incoming.ergonomics.origin_loads;
    }
    if base.ergonomics.subprocesses_avoided == 0 && incoming.ergonomics.subprocesses_avoided > 0 {
        base.ergonomics.subprocesses_avoided = incoming.ergonomics.subprocesses_avoided;
    }
    if !base.tokens.tokens_exact
        && incoming.tokens.tokens_exact
        && (incoming.tokens.prompt_tokens > 0 || incoming.tokens.completion_tokens > 0)
    {
        base.tokens.prompt_tokens = incoming.tokens.prompt_tokens;
        base.tokens.cached_prompt_tokens = incoming
            .tokens
            .cached_prompt_tokens
            .min(incoming.tokens.prompt_tokens);
        base.tokens.cache_creation_tokens = incoming
            .tokens
            .cache_creation_tokens
            .min(incoming.tokens.prompt_tokens);
        base.tokens.completion_tokens = incoming.tokens.completion_tokens;
        if incoming.tokens.reasoning_tokens > 0 {
            base.tokens.reasoning_tokens = incoming.tokens.reasoning_tokens;
        }
        base.tokens.tokens_exact = true;
    }
    if base.tokens.cache_creation_tokens == 0 && incoming.tokens.cache_creation_tokens > 0 {
        base.tokens.cache_creation_tokens = incoming
            .tokens
            .cache_creation_tokens
            .min(base.tokens.prompt_tokens.max(incoming.tokens.prompt_tokens));
    }
    if base.tokens.reasoning_tokens == 0 && incoming.tokens.reasoning_tokens > 0 {
        base.tokens.reasoning_tokens = incoming.tokens.reasoning_tokens;
    }
    if !base.tokens.compaction_triggered && incoming.tokens.compaction_triggered {
        base.tokens.compaction_triggered = true;
        base.tokens.compaction_input_tokens = incoming.tokens.compaction_input_tokens;
        base.tokens.compaction_output_tokens = incoming.tokens.compaction_output_tokens;
    }
    if base.tokens.billing_kind == BillingKind::Unknown
        && incoming.tokens.billing_kind != BillingKind::Unknown
    {
        base.tokens.billing_kind = incoming.tokens.billing_kind;
    }
    if base
        .tokens
        .estimated_usd
        .is_none_or(|u| !u.is_finite() || u <= 0.0)
        && incoming
            .tokens
            .estimated_usd
            .is_some_and(|u| u.is_finite() && u > 0.0)
    {
        base.tokens.estimated_usd = incoming.tokens.estimated_usd;
    }
    if !base.provider_credit.has_any_signal() && incoming.provider_credit.has_any_signal() {
        base.provider_credit = incoming.provider_credit;
    }
    if !base.diagnostics.has_any_signal() && incoming.diagnostics.has_any_signal() {
        base.diagnostics = incoming.diagnostics;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DedupDecision {
    New,
    Enrich(u16),
    Duplicate,
}

#[derive(Debug)]
pub(crate) struct DeduplicationRing {
    capacity: usize,
    seen: HashMap<String, u16>,
    order: VecDeque<String>,
}

impl DeduplicationRing {
    pub(crate) fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(64),
            seen: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    pub(crate) fn insert_or_enrich(&mut self, id: &str, bits: u16) -> DedupDecision {
        if let Some(existing) = self.seen.get_mut(id) {
            let missing = bits & !*existing;
            if missing != 0 {
                *existing |= missing;
                return DedupDecision::Enrich(missing);
            }
            return DedupDecision::Duplicate;
        }
        if self.order.len() >= self.capacity {
            if let Some(oldest) = self.order.pop_front() {
                self.seen.remove(&oldest);
            }
        }
        let owned = id.to_string();
        self.seen.insert(owned.clone(), bits);
        self.order.push_back(owned);
        DedupDecision::New
    }
}
