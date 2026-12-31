// [LAYER: CORE]
//! Personalized account & workspace insights dashboard orchestrator (`StudioService::build_account_insights`).

use std::collections::HashMap;

use chrono::{Duration, Utc};

use crate::core::studio_service::StudioService;
use crate::core::telemetry::session_insights::breakdowns::{
    build_crash_location_breakdown, build_personal_harness_usage, build_personal_model_usage,
    build_plain_english_story, session_to_timeline_entry,
};
use crate::core::telemetry::session_insights::calendar::build_contribution_calendar;
use crate::core::telemetry::session_insights::formatting::enrich_error_code_record;
use crate::domain::{
    AccountInsightsKpis, AccountInsightsQuery, AccountInsightsResponse, AuthPrincipal,
    DurationBucket, EnrichedErrorCodeDiagnostic, ErrorResolutionStatus, ErrorSeverity,
    SessionLifecycleStatus, SessionTimelineEntry, StudioError, UserErrorCodeRecord,
    UserTelemetrySessionRecord, PERSONAL_INSIGHTS_SCHEMA_V1,
};

impl StudioService {
    /// Builds the complete personalized analytics, GitHub-inspired contribution squares,
    /// crash location forensics, and actionable error-code triage dashboard (`meowacc.account.insights/v1`).
    ///
    /// Enforces fail-closed RBAC: `scope=workspace` requires the `ops:read` permission on the active workspace.
    pub fn build_account_insights(
        &self,
        principal: &AuthPrincipal,
        query: &AccountInsightsQuery,
    ) -> Result<AccountInsightsResponse, StudioError> {
        let now = Utc::now();
        let now_ms = now.timestamp_millis().max(1) as u64;
        let window_days = query.days.unwrap_or(365).clamp(7, 365);
        let scope = match query
            .scope
            .as_deref()
            .map(str::trim)
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("workspace") => {
                self.authorize_org_principal(&principal.active_org_id, principal, "ops:read")?;
                "workspace"
            }
            _ => "personal",
        };

        let account_filter = if scope == "workspace" {
            None
        } else {
            Some(principal.account_id.as_str())
        };
        let org_filter = Some(principal.active_org_id.as_str());

        let today = now.date_naive();
        let from_date = today - Duration::days(i64::from(window_days) - 1);
        let from_ms = from_date
            .and_hms_opt(0, 0, 0)
            .map(|dt| dt.and_utc().timestamp_millis().max(0) as u64)
            .unwrap_or(0);

        let all_sessions =
            self.ledger()
                .list_user_telemetry_sessions(account_filter, org_filter, 2000);
        let window_sessions: Vec<UserTelemetrySessionRecord> = all_sessions
            .into_iter()
            .filter(|s| s.last_event_at_ms >= from_ms)
            .collect();

        let all_days = self
            .ledger()
            .list_user_daily_activity(account_filter, org_filter);
        let built_calendar = build_contribution_calendar(all_days, from_date, today, window_days);

        // Merge error codes (aggregating across accounts when scope=workspace)
        let raw_errors = self
            .ledger()
            .list_user_error_codes(account_filter, org_filter);
        let mut merged_errors: HashMap<String, UserErrorCodeRecord> = HashMap::new();
        for err in raw_errors {
            merged_errors
                .entry(err.code.clone())
                .and_modify(|existing| {
                    existing.occurrences = existing.occurrences.saturating_add(err.occurrences);
                    existing.affected_sessions = existing
                        .affected_sessions
                        .saturating_add(err.affected_sessions);
                    existing.crashed_sessions = existing
                        .crashed_sessions
                        .saturating_add(err.crashed_sessions);
                    existing.first_seen_ms = existing.first_seen_ms.min(err.first_seen_ms);
                    if err.last_seen_ms > existing.last_seen_ms {
                        existing.last_seen_ms = err.last_seen_ms;
                        existing.last_session_id = err.last_session_id.clone();
                        existing.last_provider = err.last_provider.clone();
                        existing.last_model = err.last_model.clone();
                        existing.last_harness = err.last_harness.clone();
                    }
                    if err.severity.rank() > existing.severity.rank() {
                        existing.severity = err.severity;
                    }
                    if err.resolution_status == ErrorResolutionStatus::NeedsAttention {
                        existing.resolution_status = ErrorResolutionStatus::NeedsAttention;
                    }
                })
                .or_insert(err);
        }

        let mut enriched_errors: Vec<EnrichedErrorCodeDiagnostic> = merged_errors
            .into_values()
            .map(enrich_error_code_record)
            .collect();
        enriched_errors.sort_by(|a, b| {
            let status_ord = |s: ErrorResolutionStatus| match s {
                ErrorResolutionStatus::NeedsAttention => 0u8,
                ErrorResolutionStatus::Acknowledged => 1u8,
                ErrorResolutionStatus::Resolved => 2u8,
            };
            status_ord(a.resolution_status)
                .cmp(&status_ord(b.resolution_status))
                .then(b.severity.rank().cmp(&a.severity.rank()))
                .then(b.occurrences.cmp(&a.occurrences))
                .then(b.last_seen_ms.cmp(&a.last_seen_ms))
        });

        let crashes = self
            .ledger()
            .list_session_crash_events(account_filter, org_filter, 2000)
            .into_iter()
            .filter(|c| c.occurred_at_ms >= from_ms)
            .collect::<Vec<_>>();

        // Aggregate KPIs, duration buckets, model breakdown, and harness breakdown from sessions.
        let total_sessions = window_sessions.len() as u64;
        let crashed_sessions = window_sessions.iter().filter(|s| s.crashed).count() as u64;
        let completed_sessions = window_sessions
            .iter()
            .filter(|s| !s.crashed && s.status != SessionLifecycleStatus::Aborted)
            .count() as u64;
        let active_time_ms: u64 = window_sessions.iter().map(|s| s.active_duration_ms).sum();
        let avg_session_ms = if total_sessions > 0 {
            active_time_ms / total_sessions
        } else {
            0
        };
        let longest_session_ms = window_sessions
            .iter()
            .map(|s| s.active_duration_ms)
            .max()
            .unwrap_or(0);
        let total_turns: u64 = window_sessions.iter().map(|s| s.turn_count).sum();
        let verified_ships: u64 = window_sessions
            .iter()
            .map(|s| s.verified_shipped_turns)
            .sum();
        let prompt_tokens: u64 = window_sessions.iter().map(|s| s.prompt_tokens).sum();
        let cached_prompt_tokens: u64 =
            window_sessions.iter().map(|s| s.cached_prompt_tokens).sum();
        let completion_tokens: u64 = window_sessions.iter().map(|s| s.completion_tokens).sum();
        let reasoning_tokens: u64 = window_sessions.iter().map(|s| s.reasoning_tokens).sum();
        let metered_prompt_tokens: u64 = window_sessions
            .iter()
            .map(|s| s.metered_prompt_tokens)
            .sum();
        let metered_cached_prompt_tokens: u64 = window_sessions
            .iter()
            .map(|s| s.metered_cached_prompt_tokens)
            .sum();
        let metered_tokens: u64 = window_sessions.iter().map(|s| s.metered_tokens).sum();
        let non_metered_tokens: u64 = window_sessions.iter().map(|s| s.non_metered_tokens).sum();
        let total_tokens = prompt_tokens.saturating_add(completion_tokens);
        let estimated_usd: f64 = window_sessions.iter().map(|s| s.estimated_usd).sum();
        let lines_changed: u64 = window_sessions
            .iter()
            .map(|s| s.lines_added.saturating_add(s.lines_removed))
            .sum();

        let cache_reuse_pct = if prompt_tokens > 0 {
            ((cached_prompt_tokens as f64 / prompt_tokens as f64) * 1000.0).round() / 10.0
        } else {
            0.0
        };
        let verified_ship_rate_pct = if total_turns > 0 {
            ((verified_ships as f64 / total_turns as f64) * 1000.0).round() / 10.0
        } else {
            0.0
        };
        let crash_free_session_rate_pct = if total_sessions > 0 {
            (((total_sessions.saturating_sub(crashed_sessions)) as f64 / total_sessions as f64)
                * 1000.0)
                .round()
                / 10.0
        } else {
            100.0
        };
        // Honest Billing Invariant: NEVER guess USD savings from a hardcoded price constant.
        // Only derive cache savings algebraically from actual metered USD + metered cached prompt tokens;
        // return None when usage is subscription or local-no-bill.
        let estimated_cache_saved_usd =
            if estimated_usd > 0.0 && metered_cached_prompt_tokens > 0 && metered_prompt_tokens > 0
            {
                let uncached_prompt =
                    metered_prompt_tokens.saturating_sub(metered_cached_prompt_tokens) as f64;
                let cached = metered_cached_prompt_tokens as f64;
                let metered_comp = metered_tokens.saturating_sub(metered_prompt_tokens) as f64;
                let billed_prompt_equiv = uncached_prompt + (cached * 0.1) + (metered_comp * 4.0);
                if billed_prompt_equiv > 0.0 {
                    let effective_prompt_rate = estimated_usd / billed_prompt_equiv;
                    let saved = cached * 0.9 * effective_prompt_rate;
                    if saved.is_finite() && saved > 0.0 {
                        Some((saved * 100.0).round() / 100.0)
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            };

        let total_error_hits: u64 = enriched_errors.iter().map(|e| e.occurrences).sum();
        let open_error_codes_count = enriched_errors
            .iter()
            .filter(|e| e.resolution_status == ErrorResolutionStatus::NeedsAttention)
            .count();
        let critical_open_errors_count = enriched_errors
            .iter()
            .filter(|e| {
                e.resolution_status == ErrorResolutionStatus::NeedsAttention
                    && matches!(e.severity, ErrorSeverity::Critical | ErrorSeverity::High)
            })
            .count();

        let kpis = AccountInsightsKpis {
            total_sessions,
            completed_sessions,
            crashed_sessions,
            crash_free_session_rate_pct,
            active_time_ms,
            avg_session_ms,
            longest_session_ms,
            total_turns,
            verified_ships,
            verified_ship_rate_pct,
            total_tokens,
            prompt_tokens,
            cached_prompt_tokens,
            completion_tokens,
            reasoning_tokens,
            cache_reuse_pct,
            metered_tokens,
            non_metered_tokens,
            estimated_usd: (estimated_usd * 100.0).round() / 100.0,
            estimated_cache_saved_usd,
            lines_changed,
            total_error_hits,
            open_error_codes_count,
            critical_open_errors_count,
            current_streak_days: built_calendar.current_streak,
            longest_streak_days: built_calendar.longest_streak,
            active_days_count: built_calendar.active_days as u32,
            peak_weekday: built_calendar.peak_weekday,
        };

        // Session length rhythm buckets
        let mut b_quick = 0u64;
        let mut b_feature = 0u64;
        let mut b_deep = 0u64;
        let mut b_marathon = 0u64;
        for s in &window_sessions {
            let mins = s.active_duration_ms / 60_000;
            if mins < 5 {
                b_quick += 1;
            } else if mins < 20 {
                b_feature += 1;
            } else if mins < 60 {
                b_deep += 1;
            } else {
                b_marathon += 1;
            }
        }
        let share = |n: u64| -> f64 {
            if total_sessions > 0 {
                ((n as f64 / total_sessions as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            }
        };
        let duration_buckets = vec![
            DurationBucket {
                id: "quick".to_string(),
                label: "Quick Fixes".to_string(),
                range_label: "Under 5 min".to_string(),
                sessions: b_quick,
                share_pct: share(b_quick),
            },
            DurationBucket {
                id: "feature".to_string(),
                label: "Focused Bursts".to_string(),
                range_label: "5–20 min".to_string(),
                sessions: b_feature,
                share_pct: share(b_feature),
            },
            DurationBucket {
                id: "deep".to_string(),
                label: "Deep Builds".to_string(),
                range_label: "20–60 min".to_string(),
                sessions: b_deep,
                share_pct: share(b_deep),
            },
            DurationBucket {
                id: "marathon".to_string(),
                label: "Marathon Sessions".to_string(),
                range_label: "60+ min".to_string(),
                sessions: b_marathon,
                share_pct: share(b_marathon),
            },
        ];

        // Crash stage breakdown ("Where sessions crashed")
        let crash_locations = build_crash_location_breakdown(&crashes, &window_sessions);

        // Model & Harness personal usage breakdowns
        let models = build_personal_model_usage(&window_sessions, total_tokens);
        let harnesses = build_personal_harness_usage(&window_sessions, total_sessions);

        // Filtered session timeline
        let status_filter = query
            .status
            .as_deref()
            .map(|s| s.trim().to_ascii_lowercase());
        let harness_filter = query
            .harness
            .as_deref()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty());
        let model_filter = query
            .model
            .as_deref()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty());
        let q_filter = query
            .q
            .as_deref()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty());
        let session_limit = query.limit.unwrap_or(40).clamp(1, 200);

        let recent_sessions: Vec<SessionTimelineEntry> = window_sessions
            .iter()
            .filter(|s| {
                if let Some(ref st) = status_filter {
                    match st.as_str() {
                        "crashed" => {
                            if !s.crashed {
                                return false;
                            }
                        }
                        "healthy" | "clean" => {
                            if s.crashed || !s.error_codes.is_empty() {
                                return false;
                            }
                        }
                        "errors" => {
                            if s.error_codes.is_empty() {
                                return false;
                            }
                        }
                        _ => {}
                    }
                }
                if let Some(ref hf) = harness_filter {
                    if !s.harness.to_ascii_lowercase().contains(hf) {
                        return false;
                    }
                }
                if let Some(ref mf) = model_filter {
                    if !s.primary_model.to_ascii_lowercase().contains(mf)
                        && !s.primary_provider.to_ascii_lowercase().contains(mf)
                    {
                        return false;
                    }
                }
                if let Some(ref q) = q_filter {
                    let matches_code = s
                        .error_codes
                        .iter()
                        .any(|c| c.to_ascii_lowercase().contains(q));
                    let matches_stage = s
                        .crash_stage
                        .map(|st| st.plain_label().to_ascii_lowercase().contains(q))
                        .unwrap_or(false);
                    if !s.session_id.to_ascii_lowercase().contains(q)
                        && !s.primary_model.to_ascii_lowercase().contains(q)
                        && !s.harness.to_ascii_lowercase().contains(q)
                        && !matches_code
                        && !matches_stage
                    {
                        return false;
                    }
                }
                true
            })
            .take(session_limit)
            .map(session_to_timeline_entry)
            .collect();

        let has_personal_data = total_sessions > 0 || !enriched_errors.is_empty();
        let (health_grade, headline_story, takeaways) = build_plain_english_story(
            has_personal_data,
            window_days,
            &kpis,
            &crash_locations,
            &enriched_errors,
            &models,
        );

        Ok(AccountInsightsResponse {
            schema: PERSONAL_INSIGHTS_SCHEMA_V1.to_string(),
            generated_at_ms: now_ms,
            account_id: principal.account_id.clone(),
            org_id: principal.active_org_id.clone(),
            scope: scope.to_string(),
            window_days,
            has_personal_data,
            health_grade,
            headline_story,
            takeaways,
            kpis,
            calendar: built_calendar.calendar,
            duration_buckets,
            crash_locations,
            error_codes: enriched_errors,
            recent_sessions,
            models,
            harnesses,
        })
    }
}
