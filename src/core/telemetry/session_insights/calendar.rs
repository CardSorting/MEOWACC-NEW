// [LAYER: CORE]
//! GitHub-inspired contribution square calendar computation, quartile intensity ramps,
//! streak calculation, and peak weekday derivation.

use std::collections::HashMap;

use chrono::{Datelike, Duration, NaiveDate};

use crate::domain::{ContributionCalendar, ContributionDayCell, UserDailyActivityRecord};

pub(super) struct BuiltCalendar {
    pub(super) calendar: ContributionCalendar,
    pub(super) current_streak: u32,
    pub(super) longest_streak: u32,
    pub(super) active_days: usize,
    pub(super) peak_weekday: String,
}

/// Computes a 0..=4 intensity bucket using quartile thresholds over non-zero values
/// (same perceptual scaling principle as GitHub's contribution graph, guarded against 0/outliers).
fn intensity_level(value: u64, thresholds: [u64; 4]) -> u8 {
    if value == 0 {
        return 0;
    }
    if value >= thresholds[3] {
        4
    } else if value >= thresholds[2] {
        3
    } else if value >= thresholds[1] {
        2
    } else {
        1
    }
}

fn compute_quartile_thresholds(values: &[u64]) -> [u64; 4] {
    let mut nz: Vec<u64> = values.iter().copied().filter(|&v| v > 0).collect();
    if nz.is_empty() {
        return [1, 2, 3, 4];
    }
    nz.sort_unstable();
    let pick = |pct: f64| -> u64 {
        let idx = ((nz.len() - 1) as f64 * pct).round() as usize;
        nz[idx.min(nz.len() - 1)].max(1)
    };
    let q1 = pick(0.25);
    let q2 = pick(0.50).max(q1);
    let q3 = pick(0.75).max(q2);
    let q4 = pick(0.92).max(q3);
    [q1, q2, q3, q4]
}

pub(super) fn build_contribution_calendar(
    all_days: Vec<UserDailyActivityRecord>,
    from_date: NaiveDate,
    today: NaiveDate,
    window_days: u32,
) -> BuiltCalendar {
    let mut day_map: HashMap<String, UserDailyActivityRecord> = HashMap::new();
    for d in all_days {
        if let Ok(parsed) = NaiveDate::parse_from_str(&d.day_utc, "%Y-%m-%d") {
            if parsed < from_date || parsed > today {
                continue;
            }
        }
        day_map
            .entry(d.day_utc.clone())
            .and_modify(|existing| {
                existing.sessions_count = existing.sessions_count.saturating_add(d.sessions_count);
                existing.crashed_sessions_count = existing
                    .crashed_sessions_count
                    .saturating_add(d.crashed_sessions_count);
                existing.turns_count = existing.turns_count.saturating_add(d.turns_count);
                existing.verified_ships_count = existing
                    .verified_ships_count
                    .saturating_add(d.verified_ships_count);
                existing.active_time_ms = existing.active_time_ms.saturating_add(d.active_time_ms);
                existing.total_tokens = existing.total_tokens.saturating_add(d.total_tokens);
                existing.prompt_tokens = existing.prompt_tokens.saturating_add(d.prompt_tokens);
                existing.cached_prompt_tokens = existing
                    .cached_prompt_tokens
                    .saturating_add(d.cached_prompt_tokens);
                existing.completion_tokens = existing
                    .completion_tokens
                    .saturating_add(d.completion_tokens);
                existing.reasoning_tokens =
                    existing.reasoning_tokens.saturating_add(d.reasoning_tokens);
                existing.estimated_usd += d.estimated_usd;
                existing.error_events_count = existing
                    .error_events_count
                    .saturating_add(d.error_events_count);
                existing.lines_changed = existing.lines_changed.saturating_add(d.lines_changed);
                if existing.top_model.is_empty() && !d.top_model.is_empty() {
                    existing.top_model = d.top_model.clone();
                }
                if existing.top_harness.is_empty() && !d.top_harness.is_empty() {
                    existing.top_harness = d.top_harness.clone();
                }
            })
            .or_insert(d);
    }

    // Build full calendar days array + quantile intensity ramps.
    let mut raw_day_rows: Vec<(NaiveDate, Option<&UserDailyActivityRecord>)> =
        Vec::with_capacity(window_days as usize);
    for offset in 0..i64::from(window_days) {
        let d = from_date + Duration::days(offset);
        let key = d.format("%Y-%m-%d").to_string();
        raw_day_rows.push((d, day_map.get(&key)));
    }

    let activity_vals: Vec<u64> = raw_day_rows
        .iter()
        .map(|(_, rec)| {
            rec.map_or(0, |r| {
                r.turns_count
                    .saturating_add(r.sessions_count.saturating_mul(2))
            })
        })
        .collect();
    let token_vals: Vec<u64> = raw_day_rows
        .iter()
        .map(|(_, rec)| rec.map_or(0, |r| r.total_tokens))
        .collect();
    let time_vals: Vec<u64> = raw_day_rows
        .iter()
        .map(|(_, rec)| rec.map_or(0, |r| r.active_time_ms))
        .collect();
    let error_vals: Vec<u64> = raw_day_rows
        .iter()
        .map(|(_, rec)| {
            rec.map_or(0, |r| {
                r.error_events_count
                    .saturating_add(r.crashed_sessions_count.saturating_mul(3))
            })
        })
        .collect();

    let act_thresh = compute_quartile_thresholds(&activity_vals);
    let tok_thresh = compute_quartile_thresholds(&token_vals);
    let time_thresh = compute_quartile_thresholds(&time_vals);
    let err_thresh = compute_quartile_thresholds(&error_vals);

    let mut calendar_days = Vec::with_capacity(raw_day_rows.len());
    let mut active_days = 0usize;
    let mut max_day_tokens = 0u64;
    let mut max_day_time_ms = 0u64;
    let mut max_day_sessions = 0u64;
    let mut weekday_time = [0u64; 7];
    let mut longest_streak = 0u32;
    let mut running_streak = 0u32;

    for (d, rec_opt) in raw_day_rows {
        let weekday = d.weekday().num_days_from_sunday() as u8;
        let day_utc = d.format("%Y-%m-%d").to_string();
        let (
            sessions,
            crashed_sessions,
            turns,
            verified_ships,
            active_time_ms,
            total_tokens,
            cached_prompt_tokens,
            estimated_usd,
            error_count,
            lines_changed,
            top_model,
            top_harness,
        ) = match rec_opt {
            Some(r) => (
                r.sessions_count,
                r.crashed_sessions_count,
                r.turns_count,
                r.verified_ships_count,
                r.active_time_ms,
                r.total_tokens,
                r.cached_prompt_tokens,
                r.estimated_usd,
                r.error_events_count,
                r.lines_changed,
                r.top_model.clone(),
                r.top_harness.clone(),
            ),
            None => (0, 0, 0, 0, 0, 0, 0, 0.0, 0, 0, String::new(), String::new()),
        };

        let is_active = sessions > 0 || turns > 0 || total_tokens > 0;
        if is_active {
            active_days += 1;
            running_streak = running_streak.saturating_add(1);
            longest_streak = longest_streak.max(running_streak);
            weekday_time[weekday as usize] = weekday_time[weekday as usize]
                .saturating_add(active_time_ms.max(turns.saturating_mul(1000)));
        } else {
            running_streak = 0;
        }
        max_day_tokens = max_day_tokens.max(total_tokens);
        max_day_time_ms = max_day_time_ms.max(active_time_ms);
        max_day_sessions = max_day_sessions.max(sessions);

        let act_score = turns.saturating_add(sessions.saturating_mul(2));
        let err_score = error_count.saturating_add(crashed_sessions.saturating_mul(3));

        calendar_days.push(ContributionDayCell {
            day_utc,
            weekday,
            sessions,
            crashed_sessions,
            turns,
            verified_ships,
            active_time_ms,
            total_tokens,
            cached_prompt_tokens,
            estimated_usd: (estimated_usd * 10_000.0).round() / 10_000.0,
            error_count,
            lines_changed,
            activity_level: intensity_level(act_score, act_thresh),
            tokens_level: intensity_level(total_tokens, tok_thresh),
            time_level: intensity_level(active_time_ms, time_thresh),
            error_level: intensity_level(err_score, err_thresh),
            has_crash: crashed_sessions > 0,
            top_model,
            top_harness,
        });
    }

    // Current streak: count backwards from today (allowing today to be 0 if yesterday was active).
    let mut current_streak = 0u32;
    if let Some(last) = calendar_days.last() {
        let start_idx = if last.sessions > 0 || last.turns > 0 {
            calendar_days.len()
        } else {
            calendar_days.len().saturating_sub(1)
        };
        for cell in calendar_days[..start_idx].iter().rev() {
            if cell.sessions > 0 || cell.turns > 0 {
                current_streak = current_streak.saturating_add(1);
            } else {
                break;
            }
        }
    }

    let weekday_names = [
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
    ];
    let peak_weekday_idx = weekday_time
        .iter()
        .enumerate()
        .max_by_key(|(_, &v)| v)
        .filter(|(_, &v)| v > 0)
        .map(|(i, _)| i);
    let peak_weekday = peak_weekday_idx
        .map(|i| weekday_names[i].to_string())
        .unwrap_or_else(|| "—".to_string());

    let calendar = ContributionCalendar {
        from_day_utc: from_date.format("%Y-%m-%d").to_string(),
        to_day_utc: today.format("%Y-%m-%d").to_string(),
        total_days: calendar_days.len(),
        active_days,
        max_day_tokens,
        max_day_time_ms,
        max_day_sessions,
        days: calendar_days,
    };

    BuiltCalendar {
        calendar,
        current_streak,
        longest_streak,
        active_days,
        peak_weekday,
    }
}
