// [LAYER: CORE]
//! Crash-location forensics, personal model & harness usage breakdowns, session timeline
//! projection, and plain-English pedagogical storytelling for `meowacc.account.insights/v1`.

use std::collections::{BTreeMap, HashMap};

use crate::core::telemetry::session_insights::formatting::{
    format_duration_plain, format_tokens_plain,
};
use crate::domain::{
    AccountInsightsKpis, CrashLocationBreakdown, CrashStage, EnrichedErrorCodeDiagnostic,
    ErrorResolutionStatus, ErrorSeverity, InsightsHealthGrade, PersonalHarnessUsage,
    PersonalModelUsage, PlainEnglishInsight, SessionCrashEventRecord, SessionTimelineEntry,
    UserTelemetrySessionRecord,
};

pub(super) fn build_crash_location_breakdown(
    crashes: &[SessionCrashEventRecord],
    sessions: &[UserTelemetrySessionRecord],
) -> Vec<CrashLocationBreakdown> {
    struct Acc {
        count: u64,
        fatal: u64,
        recovered: u64,
        last_ms: u64,
        components: HashMap<String, u64>,
        codes: HashMap<String, u64>,
    }
    let mut by_stage: BTreeMap<CrashStage, Acc> = BTreeMap::new();

    if !crashes.is_empty() {
        for c in crashes {
            let entry = by_stage.entry(c.stage).or_insert_with(|| Acc {
                count: 0,
                fatal: 0,
                recovered: 0,
                last_ms: 0,
                components: HashMap::new(),
                codes: HashMap::new(),
            });
            entry.count += 1;
            if c.fatal && c.recovered_via.is_none() {
                entry.fatal += 1;
            } else {
                entry.recovered += 1;
            }
            entry.last_ms = entry.last_ms.max(c.occurred_at_ms);
            if let Some(ref comp) = c.component {
                *entry.components.entry(comp.clone()).or_insert(0) += 1;
            }
            if let Some(ref code) = c.error_code {
                *entry.codes.entry(code.clone()).or_insert(0) += 1;
            }
        }
    } else {
        for s in sessions.iter().filter(|s| s.crashed) {
            let stage = s.crash_stage.unwrap_or(CrashStage::Unknown);
            let entry = by_stage.entry(stage).or_insert_with(|| Acc {
                count: 0,
                fatal: 0,
                recovered: 0,
                last_ms: 0,
                components: HashMap::new(),
                codes: HashMap::new(),
            });
            entry.count += 1;
            if s.crash_fatal && s.recovered_via.is_none() {
                entry.fatal += 1;
            } else {
                entry.recovered += 1;
            }
            entry.last_ms = entry
                .last_ms
                .max(s.crash_at_ms.unwrap_or(s.last_event_at_ms));
            if let Some(ref comp) = s.crash_component {
                *entry.components.entry(comp.clone()).or_insert(0) += 1;
            }
            if let Some(ref code) = s.crash_error_code {
                *entry.codes.entry(code.clone()).or_insert(0) += 1;
            }
        }
    }

    let total: u64 = by_stage.values().map(|a| a.count).sum();
    let mut rows: Vec<CrashLocationBreakdown> = by_stage
        .into_iter()
        .map(|(stage, acc)| {
            let top_component = acc
                .components
                .into_iter()
                .max_by_key(|(_, c)| *c)
                .map(|(k, _)| k);
            let top_error_code = acc
                .codes
                .into_iter()
                .max_by_key(|(_, c)| *c)
                .map(|(k, _)| k);
            let share_pct = if total > 0 {
                ((acc.count as f64 / total as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            };
            CrashLocationBreakdown {
                stage,
                plain_label: stage.plain_label().to_string(),
                plain_explanation: stage.plain_explanation().to_string(),
                recommended_action: stage.recommended_action().to_string(),
                crash_count: acc.count,
                fatal_count: acc.fatal,
                recovered_count: acc.recovered,
                share_pct,
                top_component,
                top_error_code,
                last_crashed_at_ms: acc.last_ms,
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        b.crash_count
            .cmp(&a.crash_count)
            .then(b.last_crashed_at_ms.cmp(&a.last_crashed_at_ms))
    });
    rows
}

pub(super) fn build_personal_model_usage(
    sessions: &[UserTelemetrySessionRecord],
    grand_total_tokens: u64,
) -> Vec<PersonalModelUsage> {
    struct Acc {
        sessions: u64,
        turns: u64,
        prompt_tokens: u64,
        cached_prompt_tokens: u64,
        completion_tokens: u64,
        active_time_ms: u64,
        estimated_usd: f64,
        crashed_sessions: u64,
    }
    let mut map: HashMap<(String, String), Acc> = HashMap::new();
    for s in sessions {
        let e = map
            .entry((s.primary_provider.clone(), s.primary_model.clone()))
            .or_insert_with(|| Acc {
                sessions: 0,
                turns: 0,
                prompt_tokens: 0,
                cached_prompt_tokens: 0,
                completion_tokens: 0,
                active_time_ms: 0,
                estimated_usd: 0.0,
                crashed_sessions: 0,
            });
        e.sessions += 1;
        e.turns = e.turns.saturating_add(s.turn_count);
        e.prompt_tokens = e.prompt_tokens.saturating_add(s.prompt_tokens);
        e.cached_prompt_tokens = e
            .cached_prompt_tokens
            .saturating_add(s.cached_prompt_tokens);
        e.completion_tokens = e.completion_tokens.saturating_add(s.completion_tokens);
        e.active_time_ms = e.active_time_ms.saturating_add(s.active_duration_ms);
        e.estimated_usd += s.estimated_usd;
        if s.crashed {
            e.crashed_sessions += 1;
        }
    }

    let mut rows: Vec<PersonalModelUsage> = map
        .into_iter()
        .map(|((provider, model), a)| {
            let total_tokens = a.prompt_tokens.saturating_add(a.completion_tokens);
            let cache_reuse_pct = if a.prompt_tokens > 0 {
                ((a.cached_prompt_tokens as f64 / a.prompt_tokens as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            };
            let token_share_pct = if grand_total_tokens > 0 {
                ((total_tokens as f64 / grand_total_tokens as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            };
            PersonalModelUsage {
                provider,
                model,
                sessions: a.sessions,
                turns: a.turns,
                total_tokens,
                cached_prompt_tokens: a.cached_prompt_tokens,
                cache_reuse_pct,
                active_time_ms: a.active_time_ms,
                estimated_usd: (a.estimated_usd * 100.0).round() / 100.0,
                crashed_sessions: a.crashed_sessions,
                token_share_pct,
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        b.total_tokens
            .cmp(&a.total_tokens)
            .then(b.sessions.cmp(&a.sessions))
    });
    rows.truncate(12);
    rows
}

pub(super) fn build_personal_harness_usage(
    sessions: &[UserTelemetrySessionRecord],
    grand_total_sessions: u64,
) -> Vec<PersonalHarnessUsage> {
    struct Acc {
        sessions: u64,
        turns: u64,
        active_time_ms: u64,
        total_tokens: u64,
        crashed_sessions: u64,
    }
    let mut map: HashMap<String, Acc> = HashMap::new();
    for s in sessions {
        let e = map.entry(s.harness.clone()).or_insert_with(|| Acc {
            sessions: 0,
            turns: 0,
            active_time_ms: 0,
            total_tokens: 0,
            crashed_sessions: 0,
        });
        e.sessions += 1;
        e.turns = e.turns.saturating_add(s.turn_count);
        e.active_time_ms = e.active_time_ms.saturating_add(s.active_duration_ms);
        e.total_tokens = e
            .total_tokens
            .saturating_add(s.prompt_tokens.saturating_add(s.completion_tokens));
        if s.crashed {
            e.crashed_sessions += 1;
        }
    }
    let mut rows: Vec<PersonalHarnessUsage> = map
        .into_iter()
        .map(|(harness, a)| PersonalHarnessUsage {
            harness,
            sessions: a.sessions,
            turns: a.turns,
            active_time_ms: a.active_time_ms,
            total_tokens: a.total_tokens,
            crashed_sessions: a.crashed_sessions,
            session_share_pct: if grand_total_sessions > 0 {
                ((a.sessions as f64 / grand_total_sessions as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            },
        })
        .collect();
    rows.sort_by(|a, b| {
        b.sessions
            .cmp(&a.sessions)
            .then(b.active_time_ms.cmp(&a.active_time_ms))
    });
    rows
}

pub(super) fn session_to_timeline_entry(s: &UserTelemetrySessionRecord) -> SessionTimelineEntry {
    let total_tokens = s.prompt_tokens.saturating_add(s.completion_tokens);
    let cache_reuse_pct = if s.prompt_tokens > 0 {
        ((s.cached_prompt_tokens as f64 / s.prompt_tokens as f64) * 1000.0).round() / 10.0
    } else {
        0.0
    };
    let lines_changed = s.lines_added.saturating_add(s.lines_removed);
    let plain_verdict = if s.crashed {
        let stage_name = s.crash_stage.unwrap_or(CrashStage::Unknown).plain_label();
        if let Some(ref rec) = s.recovered_via {
            format!("Hit a snag at {stage_name}, then recovered via {rec}.")
        } else {
            format!("Stopped unexpectedly during {stage_name}.")
        }
    } else if !s.error_codes.is_empty() {
        format!(
            "Finished in {}, with {} error code{} logged along the way.",
            format_duration_plain(s.active_duration_ms),
            s.error_codes.len(),
            if s.error_codes.len() == 1 { "" } else { "s" }
        )
    } else if s.verified_shipped_turns > 0 {
        format!(
            "Smooth {} session — shipped {} verified turn{} ({} lines).",
            format_duration_plain(s.active_duration_ms),
            s.verified_shipped_turns,
            if s.verified_shipped_turns == 1 {
                ""
            } else {
                "s"
            },
            lines_changed
        )
    } else {
        format!(
            "Active {} session across {} turn{}.",
            format_duration_plain(s.active_duration_ms),
            s.turn_count,
            if s.turn_count == 1 { "" } else { "s" }
        )
    };

    SessionTimelineEntry {
        session_id: s.session_id.clone(),
        harness: s.harness.clone(),
        primary_provider: s.primary_provider.clone(),
        primary_model: s.primary_model.clone(),
        started_at_ms: s.started_at_ms,
        last_event_at_ms: s.last_event_at_ms,
        active_duration_ms: s.active_duration_ms,
        wall_duration_ms: s.wall_duration_ms,
        llm_wait_ms: s.llm_wait_ms,
        tool_exec_ms: s.tool_exec_ms,
        approval_wait_ms: s.approval_wait_ms,
        turn_count: s.turn_count,
        verified_shipped_turns: s.verified_shipped_turns,
        total_tokens,
        cached_prompt_tokens: s.cached_prompt_tokens,
        cache_reuse_pct,
        estimated_usd: (s.estimated_usd * 10_000.0).round() / 10_000.0,
        lines_changed,
        status: s.status,
        status_label: s.status.plain_label().to_string(),
        crashed: s.crashed,
        crash_stage: s.crash_stage,
        crash_stage_label: s.crash_stage.map(|st| st.plain_label().to_string()),
        crash_component: s.crash_component.clone(),
        crash_signal: s.crash_signal.clone(),
        crash_error_code: s.crash_error_code.clone(),
        crash_fatal: s.crash_fatal,
        recovered_via: s.recovered_via.clone(),
        error_codes: s.error_codes.clone(),
        plain_verdict,
    }
}

pub(super) fn build_plain_english_story(
    has_data: bool,
    window_days: u32,
    kpis: &AccountInsightsKpis,
    crash_locations: &[CrashLocationBreakdown],
    error_codes: &[EnrichedErrorCodeDiagnostic],
    models: &[PersonalModelUsage],
) -> (InsightsHealthGrade, String, Vec<PlainEnglishInsight>) {
    if !has_data {
        return (
            InsightsHealthGrade::GettingStarted,
            "No coding sessions have reported to your account yet. Connect HEAV3NS-CODE or any MCP coding harness to fill your activity squares, track session time, and catch crashes automatically.".to_string(),
            vec![
                PlainEnglishInsight {
                    id: "connect-harness".to_string(),
                    tone: "info".to_string(),
                    headline: "Connect your first coding harness".to_string(),
                    plain_summary: "Every turn synced with your scoped API token automatically logs time spent, token cache reuse, crash locations, and error codes — without ever uploading your source code or prompts.".to_string(),
                    metric_badge: "Zero-PII telemetry".to_string(),
                    next_step: "Create a scoped token in Account -> API Tokens or log a test session below.".to_string(),
                    target_section: Some("quickstart".to_string()),
                },
            ],
        );
    }

    let grade = if kpis.critical_open_errors_count > 0 || kpis.crash_free_session_rate_pct < 80.0 {
        InsightsHealthGrade::NeedsAttention
    } else if kpis.crash_free_session_rate_pct >= 95.0 && kpis.open_error_codes_count == 0 {
        InsightsHealthGrade::Thriving
    } else {
        InsightsHealthGrade::Steady
    };

    let open_phrase = if kpis.open_error_codes_count == 0 {
        "no open error codes".to_string()
    } else if kpis.open_error_codes_count == 1 {
        "1 error code waiting to be addressed".to_string()
    } else {
        format!(
            "{} error codes waiting to be addressed",
            kpis.open_error_codes_count
        )
    };

    let headline = format!(
        "You spent {} across {} coding session{} in the last {} days ({} tokens). {:.1}% ran crash-free, with {}.",
        format_duration_plain(kpis.active_time_ms),
        kpis.total_sessions,
        if kpis.total_sessions == 1 { "" } else { "s" },
        window_days,
        format_tokens_plain(kpis.total_tokens),
        kpis.crash_free_session_rate_pct,
        open_phrase,
    );

    let mut takeaways = Vec::new();

    // 1. Crash hotspot or clean stability celebration
    if let Some(top_crash) = crash_locations.first() {
        takeaways.push(PlainEnglishInsight {
            id: "crash-hotspot".to_string(),
            tone: "action".to_string(),
            headline: format!("Most crashes happened during {}", top_crash.plain_label),
            plain_summary: format!(
                "{} of your crashes ({:.0}%) occurred at {}. {}",
                top_crash.crash_count,
                top_crash.share_pct,
                top_crash.plain_label,
                top_crash.plain_explanation
            ),
            metric_badge: format!(
                "{} crash{}",
                top_crash.crash_count,
                if top_crash.crash_count == 1 { "" } else { "es" }
            ),
            next_step: top_crash.recommended_action.clone(),
            target_section: Some("crashes".to_string()),
        });
    } else {
        takeaways.push(PlainEnglishInsight {
            id: "crash-free".to_string(),
            tone: "positive".to_string(),
            headline: "Zero session crashes in this window".to_string(),
            plain_summary: format!(
                "All {} sessions completed without a fatal runtime, tool, or provider crash. Your average session lasted {}.",
                kpis.total_sessions,
                format_duration_plain(kpis.avg_session_ms)
            ),
            metric_badge: "100% crash-free".to_string(),
            next_step: "Keep your current harness and checkpoint posture active.".to_string(),
            target_section: Some("sessions".to_string()),
        });
    }

    // 2. Prompt cache reuse plain-English insight
    if kpis.prompt_tokens > 0 {
        let tone = if kpis.cache_reuse_pct >= 50.0 {
            "positive"
        } else {
            "warning"
        };
        let headline_cache = if kpis.cache_reuse_pct >= 50.0 {
            format!(
                "Prompt caching reused {:.0}% of your context",
                kpis.cache_reuse_pct
            )
        } else {
            format!(
                "Only {:.0}% of your prompt tokens hit cache",
                kpis.cache_reuse_pct
            )
        };
        let summary_cache = if kpis.cache_reuse_pct >= 50.0 {
            if let Some(saved_usd) = kpis.estimated_cache_saved_usd {
                format!(
                    "{} out of {} prompt tokens were served from cache, saving roughly ${:.2} on metered runs and cutting wait time.",
                    format_tokens_plain(kpis.cached_prompt_tokens),
                    format_tokens_plain(kpis.prompt_tokens),
                    saved_usd
                )
            } else {
                format!(
                    "{} out of {} prompt tokens were served directly from cache, cutting wait time across your sessions.",
                    format_tokens_plain(kpis.cached_prompt_tokens),
                    format_tokens_plain(kpis.prompt_tokens)
                )
            }
        } else {
            "Most turns are re-sending full repository context at full token cost. Keeping sessions focused instead of editing system prompts mid-run lifts cache reuse quickly.".to_string()
        };
        takeaways.push(PlainEnglishInsight {
            id: "cache-economics".to_string(),
            tone: tone.to_string(),
            headline: headline_cache,
            plain_summary: summary_cache,
            metric_badge: format!("{:.1}% cached", kpis.cache_reuse_pct),
            next_step: if kpis.cache_reuse_pct >= 50.0 {
                "Your prefix stability is paying off — keep long feature work in steady sessions."
                    .to_string()
            } else {
                "Compact long threads before context drift resets your prompt cache.".to_string()
            },
            target_section: Some("models".to_string()),
        });
    }

    // 3. Top open error code OR rhythm/model insight
    if let Some(top_err) = error_codes
        .iter()
        .find(|e| e.resolution_status == ErrorResolutionStatus::NeedsAttention)
    {
        takeaways.push(PlainEnglishInsight {
            id: format!("err-{}", top_err.code.to_ascii_lowercase()),
            tone: if matches!(
                top_err.severity,
                ErrorSeverity::Critical | ErrorSeverity::High
            ) {
                "action"
            } else {
                "warning"
            }
            .to_string(),
            headline: format!("{}: {}", top_err.code, top_err.plain_title),
            plain_summary: format!(
                "Seen {} time{} across {} session{}. {}",
                top_err.occurrences,
                if top_err.occurrences == 1 { "" } else { "s" },
                top_err.affected_sessions,
                if top_err.affected_sessions == 1 {
                    ""
                } else {
                    "s"
                },
                top_err.what_happened
            ),
            metric_badge: format!("{}× open", top_err.occurrences),
            next_step: top_err.how_to_fix.clone(),
            target_section: Some("errors".to_string()),
        });
    } else if let Some(top_model) = models.first() {
        takeaways.push(PlainEnglishInsight {
            id: "top-model-rhythm".to_string(),
            tone: "info".to_string(),
            headline: format!("Your go-to model is {}", top_model.model),
            plain_summary: format!(
                "It powered {:.0}% of your token spend across {} session{} ({} active time). Your peak coding day is {}.",
                top_model.token_share_pct,
                top_model.sessions,
                if top_model.sessions == 1 { "" } else { "s" },
                format_duration_plain(top_model.active_time_ms),
                kpis.peak_weekday
            ),
            metric_badge: format!(
                "{} streak: {}d",
                if kpis.current_streak_days > 0 {
                    "Current"
                } else {
                    "Best"
                },
                kpis.current_streak_days.max(kpis.longest_streak_days)
            ),
            next_step: "Compare this model against alternatives on the Rankings leaderboard."
                .to_string(),
            target_section: Some("models".to_string()),
        });
    }

    (grade, headline, takeaways)
}
