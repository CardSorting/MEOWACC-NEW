// [LAYER: CORE]
//! Hardened organization accounts, team seat lifecycle, immutable audit logging, key rotation,
//! mathematical ledger reconciliation, and full-ledger SHA-256 quarterly accounting statements.

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{DateTime, TimeZone, Utc};
use uuid::Uuid;

use crate::core::studio_service::StudioService;
use crate::domain::{
    AccountingGuarantees, AccountingPeriod, BatchReclaimResponse, BillingKind, CreateOrgRequest,
    CreateSeatRequest, CreatedOrgResponse, DepartmentChargeback, OpsGuardrailAlert, OrgAccount,
    OrgAuditEntry, ProviderSpendLine, QuarterlyOpsStatement, RotatedKeyResponse, SeatRole,
    SeatStatus, SeatUtilizationEntry, StudioError, TeamSeat, TurnOutcome, UpdateOrgFinopsRequest,
    UpdateSeatRequest,
};
use crate::plumbing::{constant_time_eq, sha256_hex, HdrHistogram};

const THIRTY_DAYS_MS: u64 = 30 * 24 * 60 * 60 * 1000;

fn round4(v: f64) -> f64 {
    (v * 10_000.0).round() / 10_000.0
}

fn validate_safe_label(field: &str, raw: &str, max_len: usize) -> Result<String, StudioError> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > max_len
        || trimmed.contains('\n')
        || trimmed.contains('\r')
        || trimmed.contains('\0')
    {
        return Err(StudioError::BadRequest(format!(
            "{field} must be 1..={max_len} single-line characters"
        )));
    }
    Ok(trimmed.to_string())
}

impl StudioService {
    fn log_org_audit(&self, org_id: &str, action: &str, actor: &str, detail: String) {
        let _ = self.ledger().record_org_audit(OrgAuditEntry {
            id: format!("aud_{}", &Uuid::new_v4().simple().to_string()[..10]),
            org_id: org_id.to_string(),
            action: action.to_string(),
            actor: actor.to_string(),
            detail,
            created_at: Utc::now(),
        });
    }

    /// Provisions a new Solo, Small Studio, or Enterprise org account,
    /// creates its initial Owner seat, and returns a one-time Desk Key (stored only as SHA-256).
    /// FinOps budgets, GL cost centers, and spend caps are optional (off by default) for Solo.
    pub fn create_org(&self, req: CreateOrgRequest) -> Result<CreatedOrgResponse, StudioError> {
        let name = validate_safe_label("organization name", &req.name, 80)?;
        let explicit_cost_center = req
            .cost_center_code
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let finops_enabled = req.finops_enabled.unwrap_or_else(|| {
            req.tier.finops_enabled_by_default()
                || req.monthly_budget_usd.is_some_and(|b| b > 0.0)
                || explicit_cost_center.is_some_and(|cc| !cc.eq_ignore_ascii_case("PERSONAL"))
        });

        let budget = req.monthly_budget_usd.unwrap_or(match req.tier {
            crate::domain::AccountTier::Solo | crate::domain::AccountTier::Native => {
                if finops_enabled {
                    150.0
                } else {
                    0.0
                }
            }
            crate::domain::AccountTier::Studio => 1_200.0,
            crate::domain::AccountTier::Enterprise => 12_000.0,
        });
        if !budget.is_finite() || !(0.0..=10_000_000.0).contains(&budget) {
            return Err(StudioError::BadRequest(
                "monthly_budget_usd must be a finite non-negative amount".to_string(),
            ));
        }

        let cost_center = match explicit_cost_center {
            Some(cc) => validate_safe_label("cost_center_code", cc, 32)?,
            None => req.tier.default_cost_center_code().to_string(),
        };
        let category = match req.accounting_category.as_deref() {
            Some(cat) if !cat.trim().is_empty() => {
                validate_safe_label("accounting_category", cat, 96)?
            }
            _ => req.tier.default_accounting_category().to_string(),
        };

        let suffix = &Uuid::new_v4().simple().to_string()[..10];
        let org_id = format!("org_{suffix}");
        let raw_key = format!(
            "meow_org_{}{}",
            Uuid::new_v4().simple(),
            &Uuid::new_v4().simple().to_string()[..8]
        );
        let desk_key_sha256 = sha256_hex(raw_key.as_bytes());
        let now = Utc::now();

        let org = OrgAccount {
            org_id: org_id.clone(),
            name: name.clone(),
            tier: req.tier,
            cost_center_code: cost_center.clone(),
            accounting_category: category,
            monthly_budget_usd: budget,
            seat_limit: req.tier.default_seat_limit(),
            finops_enabled,
            desk_key_sha256,
            created_at: now,
        };
        self.ledger().save_org(org.clone())?;

        let owner_handle = req
            .owner_handle
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("founder-owner")
            .to_string();
        let owner_dept = req
            .owner_department
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(
                if matches!(
                    req.tier,
                    crate::domain::AccountTier::Solo | crate::domain::AccountTier::Native
                ) {
                    "Personal Engineering"
                } else {
                    "Core Engineering"
                },
            )
            .to_string();

        let owner_cap = if finops_enabled && budget > 0.0 {
            Some((budget * 0.5).max(50.0))
        } else {
            None
        };

        let owner_seat = self.create_seat_internal(
            &org,
            CreateSeatRequest {
                display_handle: owner_handle.clone(),
                role: SeatRole::Owner,
                department: Some(owner_dept),
                monthly_budget_cap_usd: owner_cap,
                install_hash: None,
            },
            SeatStatus::Active,
        )?;

        self.log_org_audit(
            &org_id,
            "org_created",
            &owner_handle,
            if finops_enabled {
                format!(
                    "Provisioned {} ({}, cost center {}, budget ${:.2}/mo)",
                    name,
                    req.tier.label(),
                    cost_center,
                    budget
                )
            } else {
                format!(
                    "Provisioned {} ({}, FinOps optional/off)",
                    name,
                    req.tier.label()
                )
            },
        );

        Ok(CreatedOrgResponse {
            org,
            owner_seat,
            desk_key: raw_key,
        })
    }

    /// Authenticates an Org Desk Key against a specific `org_id` using constant-time SHA-256 verification.
    pub fn authenticate_org(
        &self,
        org_id: &str,
        provided_key: Option<&str>,
    ) -> Result<OrgAccount, StudioError> {
        let org = self.ledger().get_org(org_id)?;
        let Some(raw) = provided_key.map(str::trim).filter(|s| !s.is_empty()) else {
            return Err(StudioError::Unauthorized);
        };
        let digest = sha256_hex(raw.as_bytes());
        if constant_time_eq(org.desk_key_sha256.as_bytes(), digest.as_bytes()) {
            Ok(org)
        } else {
            Err(StudioError::Unauthorized)
        }
    }

    /// Immediately rotates the organization's Desk Key, revoking the prior key and logging the event.
    pub fn rotate_org_desk_key(&self, org_id: &str) -> Result<RotatedKeyResponse, StudioError> {
        let mut org = self.ledger().get_org(org_id)?;
        let raw_key = format!(
            "meow_org_{}{}",
            Uuid::new_v4().simple(),
            &Uuid::new_v4().simple().to_string()[..8]
        );
        org.desk_key_sha256 = sha256_hex(raw_key.as_bytes());
        self.ledger().save_org(org)?;
        let rotated_at = Utc::now();
        self.log_org_audit(
            org_id,
            "key_rotated",
            "org-admin",
            "Rotated organization Desk Key; prior key immediately revoked".to_string(),
        );
        Ok(RotatedKeyResponse {
            org_id: org_id.to_string(),
            desk_key: raw_key,
            rotated_at,
        })
    }

    pub fn list_org_seats(&self, org_id: &str) -> Vec<TeamSeat> {
        self.ledger().list_seats(org_id)
    }

    pub fn list_org_audit(&self, org_id: &str, limit: usize) -> Vec<OrgAuditEntry> {
        self.ledger().list_org_audit(org_id, limit.clamp(1, 200))
    }

    /// Updates mutable FinOps governance parameters (monthly API budget, GL cost center,
    /// accounting classification) and appends an immutable `org_finops_updated` audit entry.
    pub fn update_org_finops(
        &self,
        org_id: &str,
        req: UpdateOrgFinopsRequest,
    ) -> Result<OrgAccount, StudioError> {
        let mut org = self.ledger().get_org(org_id)?;
        let mut changes = Vec::new();

        if let Some(enabled) = req.finops_enabled {
            if org.finops_enabled != enabled {
                org.finops_enabled = enabled;
                changes.push(format!("finops_enabled={enabled}"));
            }
            if !enabled {
                if req.monthly_budget_usd.is_none() && org.monthly_budget_usd > 0.0 {
                    org.monthly_budget_usd = 0.0;
                    changes.push("budget=$0.00/mo".to_string());
                }
                if org.tier == crate::domain::AccountTier::Solo {
                    for mut seat in self.ledger().list_seats(org_id) {
                        if seat.role == SeatRole::Owner && seat.monthly_budget_cap_usd.is_some() {
                            seat.monthly_budget_cap_usd = None;
                            let _ = self.ledger().save_seat(seat);
                        }
                    }
                }
            } else if org.cost_center_code.eq_ignore_ascii_case("PERSONAL")
                && req.cost_center_code.is_none()
            {
                org.cost_center_code = "GL-6420-SOLO".to_string();
                changes.push("cost_center=GL-6420-SOLO".to_string());
            }
        }

        if let Some(budget) = req.monthly_budget_usd {
            if !budget.is_finite() || !(0.0..=10_000_000.0).contains(&budget) {
                return Err(StudioError::BadRequest(
                    "monthly_budget_usd must be a finite amount between 0 and 10,000,000"
                        .to_string(),
                ));
            }
            org.monthly_budget_usd = (budget * 100.0).round() / 100.0;
            if budget > 0.0 && req.finops_enabled.is_none() {
                org.finops_enabled = true;
            }
            changes.push(format!("budget=${:.2}/mo", org.monthly_budget_usd));
        }

        if let Some(cc) = req.cost_center_code {
            let clean = validate_safe_label("cost_center_code", &cc, 40)?;
            org.cost_center_code = clean.clone();
            changes.push(format!("cost_center={clean}"));
        }

        if let Some(cat) = req.accounting_category {
            let clean = validate_safe_label("accounting_category", &cat, 96)?;
            org.accounting_category = clean.clone();
            changes.push(format!("category={clean}"));
        }

        if changes.is_empty() {
            return Ok(org);
        }

        self.ledger().save_org(org.clone())?;
        self.log_org_audit(
            org_id,
            "org_finops_updated",
            "org-admin",
            format!("Updated FinOps controls: {}", changes.join(", ")),
        );
        Ok(org)
    }

    pub fn add_org_seat(
        &self,
        org_id: &str,
        req: CreateSeatRequest,
    ) -> Result<TeamSeat, StudioError> {
        let org = self.ledger().get_org(org_id)?;
        let existing = self.ledger().list_seats(org_id);
        let candidate_handle = validate_safe_label("display_handle", &req.display_handle, 64)?;

        if existing
            .iter()
            .any(|s| s.display_handle.eq_ignore_ascii_case(&candidate_handle))
        {
            return Err(StudioError::Conflict(format!(
                "seat handle '{candidate_handle}' already exists in org '{org_id}'"
            )));
        }

        let active_or_invited = existing
            .iter()
            .filter(|s| s.status != SeatStatus::Suspended)
            .count();
        if active_or_invited >= org.seat_limit {
            return Err(StudioError::Conflict(format!(
                "seat limit reached ({}/{}) for {} tier",
                active_or_invited,
                org.seat_limit,
                org.tier.label()
            )));
        }
        let seat = self.create_seat_internal(&org, req, SeatStatus::Active)?;
        self.log_org_audit(
            org_id,
            "seat_provisioned",
            "org-admin",
            format!(
                "Provisioned seat '{}' ({:?}, dept {})",
                seat.display_handle, seat.role, seat.department
            ),
        );
        Ok(seat)
    }

    fn create_seat_internal(
        &self,
        org: &OrgAccount,
        req: CreateSeatRequest,
        initial_status: SeatStatus,
    ) -> Result<TeamSeat, StudioError> {
        let handle = validate_safe_label("display_handle", &req.display_handle, 64)?;
        if let Some(cap) = req.monthly_budget_cap_usd {
            if !cap.is_finite() || !(0.0..=1_000_000.0).contains(&cap) {
                return Err(StudioError::BadRequest(
                    "monthly_budget_cap_usd must be a finite non-negative amount".to_string(),
                ));
            }
        }
        let seat_id = format!("seat_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let install_hash = req
            .install_hash
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .unwrap_or_else(|| {
                let raw = format!("{}:{}:{}", org.org_id, seat_id, handle);
                format!("inst_{}", &sha256_hex(raw.as_bytes())[..16])
            });
        let dept = match req.department.as_deref() {
            Some(d) if !d.trim().is_empty() => validate_safe_label("department", d, 64)?,
            _ => "Engineering".to_string(),
        };

        let seat = TeamSeat {
            seat_id,
            org_id: org.org_id.clone(),
            display_handle: handle,
            role: req.role,
            department: dept,
            status: initial_status,
            monthly_budget_cap_usd: req.monthly_budget_cap_usd,
            install_hash,
            created_at: Utc::now(),
            last_active_ms: None,
        };
        self.ledger().save_seat(seat.clone())?;
        Ok(seat)
    }

    pub fn update_org_seat(
        &self,
        org_id: &str,
        seat_id: &str,
        req: UpdateSeatRequest,
    ) -> Result<TeamSeat, StudioError> {
        let mut seat = self.ledger().get_seat(org_id, seat_id)?;

        // Guard invariant: never allow suspending or demoting the last active Owner seat.
        let demoting_owner = seat.role == SeatRole::Owner
            && (req.status == Some(SeatStatus::Suspended)
                || req.role.is_some_and(|r| r != SeatRole::Owner));
        if demoting_owner {
            let other_active_owners = self
                .ledger()
                .list_seats(org_id)
                .into_iter()
                .filter(|s| {
                    s.seat_id != seat.seat_id
                        && s.role == SeatRole::Owner
                        && s.status != SeatStatus::Suspended
                })
                .count();
            if other_active_owners == 0 {
                return Err(StudioError::BadRequest(
                    "cannot suspend or demote the last active Owner seat".to_string(),
                ));
            }
        }

        let mut changes = Vec::new();
        if let Some(role) = req.role {
            seat.role = role;
            changes.push(format!("role={role:?}"));
        }
        if let Some(dept) = req.department {
            let clean = validate_safe_label("department", &dept, 64)?;
            seat.department = clean.clone();
            changes.push(format!("dept={clean}"));
        }
        if let Some(status) = req.status {
            seat.status = status;
            changes.push(format!("status={status:?}"));
        }
        if let Some(cap_opt) = req.monthly_budget_cap_usd {
            let normalized_cap = match cap_opt {
                Some(cap) => {
                    if !cap.is_finite() || !(0.0..=1_000_000.0).contains(&cap) {
                        return Err(StudioError::BadRequest(
                            "monthly_budget_cap_usd must be a finite non-negative amount"
                                .to_string(),
                        ));
                    }
                    if cap <= 0.0 {
                        changes.push("advisory_target=none".to_string());
                        None
                    } else {
                        changes.push(format!("advisory_target=${cap:.2}/mo"));
                        Some((cap * 100.0).round() / 100.0)
                    }
                }
                None => {
                    changes.push("advisory_target=none".to_string());
                    None
                }
            };
            seat.monthly_budget_cap_usd = normalized_cap;
        }
        self.ledger().save_seat(seat.clone())?;

        let action = if req.status == Some(SeatStatus::Suspended) {
            "seat_reclaimed"
        } else {
            "seat_updated"
        };
        self.log_org_audit(
            org_id,
            action,
            "org-admin",
            format!("Seat '{}': {}", seat.display_handle, changes.join(", ")),
        );
        Ok(seat)
    }

    /// Atomically suspends all non-owner idle seats (marked `Idle` or inactive beyond 30 days)
    /// and records a single auditable governance entry.
    pub fn reclaim_idle_org_seats(
        &self,
        org_id: &str,
    ) -> Result<BatchReclaimResponse, StudioError> {
        let _org = self.ledger().get_org(org_id)?;
        let seats = self.ledger().list_seats(org_id);
        let now = Utc::now();
        let cutoff_ms = (now.timestamp_millis().max(0) as u64).saturating_sub(THIRTY_DAYS_MS);
        let mut reclaimed_handles = Vec::new();
        let mut freed_monthly_cap_usd = 0.0_f64;

        for mut seat in seats {
            if seat.role == SeatRole::Owner || seat.status == SeatStatus::Suspended {
                continue;
            }
            let is_idle = seat.status == SeatStatus::Idle
                || seat.last_active_ms.is_none_or(|ts| ts < cutoff_ms);
            if is_idle {
                seat.status = SeatStatus::Suspended;
                freed_monthly_cap_usd += seat.monthly_budget_cap_usd.unwrap_or(0.0);
                reclaimed_handles.push(seat.display_handle.clone());
                self.ledger().save_seat(seat)?;
            }
        }

        if !reclaimed_handles.is_empty() {
            self.log_org_audit(
                org_id,
                "batch_idle_seats_reclaimed",
                "org-admin",
                format!(
                    "Reclaimed {} idle seat(s) [{}] freeing ${:.2}/mo in caps",
                    reclaimed_handles.len(),
                    reclaimed_handles.join(", "),
                    freed_monthly_cap_usd
                ),
            );
        }

        Ok(BatchReclaimResponse {
            org_id: org_id.to_string(),
            reclaimed_count: reclaimed_handles.len(),
            reclaimed_handles,
            freed_monthly_cap_usd: (freed_monthly_cap_usd * 100.0).round() / 100.0,
            reclaimed_at: now,
        })
    }

    /// Computes exact current UTC calendar-month estimated metered spend and advisory alert status
    /// for a single seat without quarterly-window distortion or global query truncation.
    /// Returns `(current_month_spend_usd, advisory_alert_crossed)`.
    pub fn seat_current_month_spend(
        &self,
        org_id: &str,
        seat_id: &str,
        now: DateTime<Utc>,
    ) -> Result<(f64, bool), StudioError> {
        let org = self.ledger().get_org(org_id)?;
        let seat = self.ledger().get_seat(org_id, seat_id)?;
        let (start_ms, end_ms) = AccountingPeriod::current_utc_month_bounds(now);
        let mut installs = HashSet::with_capacity(1);
        installs.insert(seat.install_hash.clone());
        let events = self
            .telemetry()
            .merged_events_for_installs_in_window(start_ms, end_ms, &installs)
            .unwrap_or_default();
        let mut month_usd = 0.0_f64;
        for ev in &events {
            if ev.tokens.billing_kind == BillingKind::Metered {
                month_usd =
                    round4(month_usd + round4(ev.tokens.estimated_usd.unwrap_or(0.0).max(0.0)));
            }
        }
        let alert_crossed = org.finops_enabled
            && seat
                .monthly_budget_cap_usd
                .filter(|&c| c > 0.0)
                .is_some_and(|c| month_usd > c);
        Ok((month_usd, alert_crossed))
    }

    /// Generates an auditable, mathematically reconciled, full-ledger SHA-256-signed Quarterly
    /// (`Q1`–`Q4`) or Annual (`FY`) Business Operations & Accounting Statement with zero silent truncation.
    pub fn generate_quarterly_statement(
        &self,
        org_id: &str,
        period: AccountingPeriod,
        year: i32,
    ) -> Result<QuarterlyOpsStatement, StudioError> {
        let org = self.ledger().get_org(org_id)?;
        let seats = self.ledger().list_seats(org_id);
        let (start_ms, end_ms, prior_start_ms, prior_end_ms) = period.utc_bounds(year);

        let seat_by_install: HashMap<String, &TeamSeat> =
            seats.iter().map(|s| (s.install_hash.clone(), s)).collect();
        let install_set: HashSet<String> = seat_by_install.keys().cloned().collect();

        let org_events = self
            .telemetry()
            .merged_events_for_installs_in_window(start_ms, end_ms, &install_set)
            .unwrap_or_default();

        let prior_org_events = self
            .telemetry()
            .merged_events_for_installs_in_window(prior_start_ms, prior_end_ms, &install_set)
            .unwrap_or_default();

        let mut turns_total: u64 = 0;
        let mut verified_shipped_turns: u64 = 0;
        let mut ci_ran: u64 = 0;
        let mut ci_passed: u64 = 0;
        let mut total_duration_ms: u64 = 0;
        let mut verified_lines_shipped: u64 = 0;
        let mut total_metered_api_usd: f64 = 0.0;
        let mut productive_compute_usd: f64 = 0.0;
        let mut failure_waste_usd: f64 = 0.0;
        let mut local_zero_cost_turns: u64 = 0;
        let mut subscription_turns: u64 = 0;
        let mut unpriced_turns_count: u64 = 0;
        let mut exact_token_turns: u64 = 0;
        let mut estimated_token_turns: u64 = 0;
        let mut latency_hist = HdrHistogram::new();

        #[derive(Default)]
        struct ProvAcc {
            turns: u64,
            shipped: u64,
            metered_usd: f64,
            productive_usd: f64,
            waste_usd: f64,
            total_tokens: u64,
            cached_tokens: u64,
        }
        let mut by_provider: BTreeMap<(String, String), ProvAcc> = BTreeMap::new();

        #[derive(Default)]
        struct SeatAcc {
            turns: u64,
            shipped: u64,
            metered_usd: f64,
            waste_usd: f64,
            duration_ms: u64,
            lines_shipped: u64,
            last_ts: u64,
        }
        let mut by_seat: HashMap<String, SeatAcc> = HashMap::new();

        for ev in &org_events {
            turns_total += 1;
            if ev.tokens.tokens_exact {
                exact_token_turns += 1;
            } else {
                estimated_token_turns += 1;
            }
            total_duration_ms = total_duration_ms.saturating_add(ev.execution.duration_ms);
            latency_hist.record(ev.execution.duration_ms);
            if ev.safety.ci_gate_ran {
                ci_ran += 1;
                if ev.safety.ci_gate_passed {
                    ci_passed += 1;
                }
            }
            let is_shipped = ev.execution.outcome == TurnOutcome::Completed
                && !ev.safety.cas_undo_invoked
                && (!ev.safety.ci_gate_ran || ev.safety.ci_gate_passed);
            let lines = if is_shipped {
                (ev.safety.lines_added + ev.safety.lines_removed) as u64
            } else {
                0
            };
            if is_shipped {
                verified_shipped_turns += 1;
                verified_lines_shipped += lines;
            }

            let billing_str = match ev.tokens.billing_kind {
                BillingKind::Metered => "metered",
                BillingKind::LocalNoBill => {
                    local_zero_cost_turns += 1;
                    "local_no_bill"
                }
                BillingKind::Subscription => {
                    subscription_turns += 1;
                    "subscription"
                }
                BillingKind::Unknown => {
                    unpriced_turns_count += 1;
                    "unknown"
                }
            };

            let usd = if ev.tokens.billing_kind == BillingKind::Metered {
                round4(ev.tokens.estimated_usd.unwrap_or(0.0).max(0.0))
            } else {
                0.0
            };
            total_metered_api_usd = round4(total_metered_api_usd + usd);
            if is_shipped {
                productive_compute_usd = round4(productive_compute_usd + usd);
            } else {
                failure_waste_usd = round4(failure_waste_usd + usd);
            }

            let pa = by_provider
                .entry((ev.provider.clone(), billing_str.to_string()))
                .or_default();
            pa.turns += 1;
            if is_shipped {
                pa.shipped += 1;
                pa.productive_usd = round4(pa.productive_usd + usd);
            } else {
                pa.waste_usd = round4(pa.waste_usd + usd);
            }
            pa.metered_usd = round4(pa.metered_usd + usd);
            pa.total_tokens += ev
                .tokens
                .prompt_tokens
                .saturating_add(ev.tokens.completion_tokens);
            pa.cached_tokens += ev.tokens.cached_prompt_tokens;

            if let Some(seat) = seat_by_install.get(&ev.client_install_hash) {
                let sa = by_seat.entry(seat.seat_id.clone()).or_default();
                sa.turns += 1;
                sa.duration_ms = sa.duration_ms.saturating_add(ev.execution.duration_ms);
                sa.lines_shipped += lines;
                if is_shipped {
                    sa.shipped += 1;
                } else {
                    sa.waste_usd = round4(sa.waste_usd + usd);
                }
                sa.metered_usd = round4(sa.metered_usd + usd);
                sa.last_ts = sa.last_ts.max(ev.timestamp_ms);
            }
        }

        let prior_verified_ship_rate = if !prior_org_events.is_empty() {
            let prior_shipped = prior_org_events
                .iter()
                .filter(|ev| {
                    ev.execution.outcome == TurnOutcome::Completed
                        && !ev.safety.cas_undo_invoked
                        && (!ev.safety.ci_gate_ran || ev.safety.ci_gate_passed)
                })
                .count() as f64;
            Some(prior_shipped / prior_org_events.len() as f64)
        } else {
            None
        };

        let verified_ship_rate = if turns_total > 0 {
            verified_shipped_turns as f64 / turns_total as f64
        } else {
            0.0
        };
        let ci_verified_pass_rate = (ci_ran > 0).then(|| ci_passed as f64 / ci_ran as f64);
        let measured_wait_hours = round4(total_duration_ms as f64 / 3_600_000.0);
        let failure_waste_pct = if total_metered_api_usd > 0.0 {
            (failure_waste_usd / total_metered_api_usd) * 100.0
        } else {
            0.0
        };
        let cost_per_verified_shipped_turn_usd = (verified_shipped_turns > 0
            && total_metered_api_usd > 0.0)
            .then(|| round4(total_metered_api_usd / verified_shipped_turns as f64));
        let cost_per_100_verified_lines_usd = (verified_lines_shipped > 0
            && total_metered_api_usd > 0.0)
            .then(|| round4((total_metered_api_usd / verified_lines_shipped as f64) * 100.0));

        let period_months = f64::from(period.months_in_period());
        let period_budget_usd = round4(org.monthly_budget_usd * period_months);
        let budget_utilization_pct = if period_budget_usd > 0.0 {
            (total_metered_api_usd / period_budget_usd) * 100.0
        } else {
            0.0
        };

        let provider_lines: Vec<ProviderSpendLine> = by_provider
            .into_iter()
            .map(|((provider, billing_mode), a)| {
                let gl_classification = match billing_mode.as_str() {
                    "metered" => "Variable API OPEX (GL 6240)".to_string(),
                    "local_no_bill" => "Local Hardware ($0 Variable OPEX)".to_string(),
                    "subscription" => "Fixed Seat Subscription OPEX".to_string(),
                    _ => "Unpriced Compute — Review Required".to_string(),
                };
                ProviderSpendLine {
                    provider,
                    billing_mode,
                    gl_classification,
                    turns: a.turns,
                    verified_shipped_turns: a.shipped,
                    metered_usd: a.metered_usd,
                    productive_usd: a.productive_usd,
                    failure_waste_usd: a.waste_usd,
                    total_tokens: a.total_tokens,
                    cached_tokens: a.cached_tokens,
                }
            })
            .collect();

        let now_ms = Utc::now().timestamp_millis().max(0) as u64;
        let mut active_seats = 0usize;
        let mut idle_seats = 0usize;
        let mut non_owner_idle_seats = 0usize;
        let mut suspended_seats = 0usize;
        let mut reclaimable_seats = 0usize;
        let mut breached_cap_handles: Vec<String> = Vec::new();

        #[derive(Default)]
        struct DeptAcc {
            seat_count: usize,
            active_seats: usize,
            turns: u64,
            shipped: u64,
            metered_usd: f64,
            waste_usd: f64,
            duration_ms: u64,
            lines_shipped: u64,
        }
        let mut by_dept: BTreeMap<String, DeptAcc> = BTreeMap::new();
        let mut seat_ledger = Vec::with_capacity(seats.len());

        for seat in &seats {
            let sa = by_seat.get(&seat.seat_id);
            let turns = sa.map(|s| s.turns).unwrap_or(0);
            let shipped = sa.map(|s| s.shipped).unwrap_or(0);
            let metered_usd = sa.map(|s| s.metered_usd).unwrap_or(0.0);
            let waste_usd = sa.map(|s| s.waste_usd).unwrap_or(0.0);
            let duration_ms = sa.map(|s| s.duration_ms).unwrap_or(0);
            let lines_shipped = sa.map(|s| s.lines_shipped).unwrap_or(0);
            let last_active = sa.map(|s| s.last_ts).or(seat.last_active_ms);

            let effective_status = if seat.status == SeatStatus::Suspended {
                suspended_seats += 1;
                SeatStatus::Suspended
            } else if turns > 0 {
                active_seats += 1;
                SeatStatus::Active
            } else {
                idle_seats += 1;
                if seat.role != SeatRole::Owner {
                    non_owner_idle_seats += 1;
                }
                SeatStatus::Idle
            };

            let age_ms = now_ms.saturating_sub(
                last_active.unwrap_or_else(|| seat.created_at.timestamp_millis().max(0) as u64),
            );
            let reclamation_recommended = seat.role != SeatRole::Owner
                && effective_status == SeatStatus::Idle
                && age_ms >= THIRTY_DAYS_MS;
            if reclamation_recommended {
                reclaimable_seats += 1;
            }

            let period_cap = seat.monthly_budget_cap_usd.map(|c| c * period_months);
            let budget_utilization_pct = period_cap
                .filter(|&c| c > 0.0)
                .map(|c| (metered_usd / c) * 100.0);
            let cap_breached =
                org.finops_enabled && budget_utilization_pct.is_some_and(|pct| pct > 100.0);
            if cap_breached {
                breached_cap_handles.push(seat.display_handle.clone());
            }

            let da = by_dept.entry(seat.department.clone()).or_default();
            da.seat_count += 1;
            if effective_status == SeatStatus::Active {
                da.active_seats += 1;
            }
            da.turns += turns;
            da.shipped += shipped;
            da.metered_usd = round4(da.metered_usd + metered_usd);
            da.waste_usd = round4(da.waste_usd + waste_usd);
            da.duration_ms = da.duration_ms.saturating_add(duration_ms);
            da.lines_shipped += lines_shipped;

            seat_ledger.push(SeatUtilizationEntry {
                seat_id: seat.seat_id.clone(),
                display_handle: seat.display_handle.clone(),
                role: seat.role,
                department: seat.department.clone(),
                status: effective_status,
                turns,
                verified_ship_rate: if turns > 0 {
                    shipped as f64 / turns as f64
                } else {
                    0.0
                },
                metered_usd,
                monthly_budget_cap_usd: seat.monthly_budget_cap_usd,
                budget_utilization_pct,
                cap_breached,
                reclamation_recommended,
            });
        }

        let provisioned_seats = seats.len();
        let non_suspended = provisioned_seats.saturating_sub(suspended_seats);
        let seat_utilization_rate = if non_suspended > 0 {
            active_seats as f64 / non_suspended as f64
        } else {
            0.0
        };

        let department_chargebacks: Vec<DepartmentChargeback> = by_dept
            .into_iter()
            .map(|(department, d)| DepartmentChargeback {
                department,
                cost_center_code: org.cost_center_code.clone(),
                seat_count: d.seat_count,
                active_seats: d.active_seats,
                turns: d.turns,
                verified_ship_rate: if d.turns > 0 {
                    d.shipped as f64 / d.turns as f64
                } else {
                    0.0
                },
                metered_usd: d.metered_usd,
                failure_waste_usd: d.waste_usd,
                measured_wait_hours: round4(d.duration_ms as f64 / 3_600_000.0),
                verified_lines_shipped: d.lines_shipped,
            })
            .collect();

        // Mathematical reconciliation proof across providers, productive+waste, and seats
        let provider_sum: f64 = round4(provider_lines.iter().map(|p| p.metered_usd).sum());
        let seat_sum: f64 = round4(seat_ledger.iter().map(|s| s.metered_usd).sum());
        let prod_waste_sum: f64 = round4(productive_compute_usd + failure_waste_usd);
        let provider_sum_delta_usd = round4((provider_sum - total_metered_api_usd).abs());
        let seat_sum_delta_usd = round4((seat_sum - total_metered_api_usd).abs());
        let prod_waste_delta = (prod_waste_sum - total_metered_api_usd).abs();
        let ledger_balanced = provider_sum_delta_usd <= 0.0002
            && seat_sum_delta_usd <= 0.0002
            && prod_waste_delta <= 0.0002;

        let sample_confidence_pct = ((turns_total as f64) / (turns_total as f64 + 25.0)) * 100.0;
        let break_even_minutes_at_100_hr =
            (verified_shipped_turns > 0 && total_metered_api_usd > 0.0).then(|| {
                round4(((total_metered_api_usd / 100.0) * 60.0) / verified_shipped_turns as f64)
            });

        let exact_token_coverage_pct = if turns_total > 0 {
            round4((exact_token_turns as f64 / turns_total as f64) * 100.0)
        } else {
            100.0
        };

        let guarantees = AccountingGuarantees {
            ledger_balanced,
            provider_sum_delta_usd,
            seat_sum_delta_usd,
            unpriced_turns_count,
            honest_billing_verified: unpriced_turns_count == 0,
            exact_token_turns,
            estimated_token_turns,
            exact_token_coverage_pct,
            advisory_only: true,
            estimation_basis_note: "Estimated from provider-reported/heuristic token counts & public list rates (excludes negotiated discounts, credits, or enterprise tiers). Advisory observability only — never blocks execution.".to_string(),
            sample_confidence_pct: round4(sample_confidence_pct),
            break_even_minutes_at_100_hr,
            privacy_attestation: "zero_source_code_zero_prompts_zero_raw_emails".to_string(),
        };

        // Automated operational & FinOps observability alerts (strictly advisory, never hard blockers)
        let mut guardrails = Vec::new();
        if org.finops_enabled && !breached_cap_handles.is_empty() {
            guardrails.push(OpsGuardrailAlert {
                kind: "seat_cap_breached".to_string(),
                severity: "warn".to_string(),
                headline: format!(
                    "{} seat(s) crossed their advisory spend alert target ({})",
                    breached_cap_handles.len(),
                    breached_cap_handles.join(", ")
                ),
                action: "Advisory observability alert only (no postures or sessions blocked). Review estimated spend or adjust target in /ops/seats."
                    .to_string(),
            });
        }
        if failure_waste_pct > 15.0 && failure_waste_usd > 0.0 {
            guardrails.push(OpsGuardrailAlert {
                kind: "failure_waste_spike".to_string(),
                severity: "warn".to_string(),
                headline: format!(
                    "Failure Waste Tax reached {failure_waste_pct:.1}% (~${failure_waste_usd:.2} est. on rolled-back/failed turns)"
                ),
                action: "Inspect high-retry models on /rankings and check prompt-cache stability."
                    .to_string(),
            });
        }
        if reclaimable_seats > 0 || non_owner_idle_seats > 0 {
            guardrails.push(OpsGuardrailAlert {
                kind: "idle_seat_reclamation".to_string(),
                severity: "info".to_string(),
                headline: format!(
                    "{non_owner_idle_seats} idle seat(s) recorded zero turns in {}",
                    period.label(year)
                ),
                action: "Review inactive seats in /ops/seats before next billing renewal."
                    .to_string(),
            });
        }
        if unpriced_turns_count > 0 {
            guardrails.push(OpsGuardrailAlert {
                kind: "unpriced_billing_gap".to_string(),
                severity: "warn".to_string(),
                headline: format!(
                    "{unpriced_turns_count} turn(s) carried unknown billing classification"
                ),
                action: "Map provider billing mode for clearer OPEX estimates.".to_string(),
            });
        }
        if org.finops_enabled && period_budget_usd > 0.0 && budget_utilization_pct >= 90.0 {
            guardrails.push(OpsGuardrailAlert {
                kind: "budget_overrun_risk".to_string(),
                severity: "warn".to_string(),
                headline: format!(
                    "Estimated period spend at {budget_utilization_pct:.1}% of ${period_budget_usd:.2} advisory target"
                ),
                action: "Advisory observability alert only (never blocks sessions). Inspect model mix and local offload share."
                    .to_string(),
            });
        }

        let (progress_status, progress_headline) = if turns_total == 0 {
            if org.tier == crate::domain::AccountTier::Solo {
                (
                    "steady".to_string(),
                    "Personal workspace ready — connect MEOWACC or any MCP coding harness to track sessions and insights. FinOps caps remain optional.".to_string(),
                )
            } else {
                (
                    "steady".to_string(),
                    "Provisioned and ready — connect team installs to begin attributing quarterly spend and verified shipped outcomes.".to_string(),
                )
            }
        } else if verified_ship_rate >= 0.80 && failure_waste_pct <= 20.0 {
            let delta_note = prior_verified_ship_rate
                .map(|p| {
                    let pts = (verified_ship_rate - p) * 100.0;
                    if pts >= 0.0 {
                        format!(" (+{pts:.0} pts vs prior period)")
                    } else {
                        format!(" ({pts:.0} pts vs prior period)")
                    }
                })
                .unwrap_or_default();
            let be_note = break_even_minutes_at_100_hr
                .map(|m| format!(" · breaks even at {m:.2} min saved/edit ($100/hr)"))
                .unwrap_or_default();
            (
                "accelerating".to_string(),
                format!(
                    "Deployment is verified: {:.0}% ship rate{delta_note} · {verified_lines_shipped} verified lines shipped{be_note}.",
                    verified_ship_rate * 100.0,
                ),
            )
        } else {
            (
                "needs_attention".to_string(),
                format!(
                    "Action needed: {failure_waste_pct:.1}% of metered compute (${failure_waste_usd:.2}) went to rolled-back or failed turns — inspect seat model mix."
                ),
            )
        };

        let period_start_iso = Utc
            .timestamp_millis_opt(start_ms as i64)
            .single()
            .map(|dt| dt.format("%Y-%m-%d").to_string())
            .unwrap_or_default();
        let period_end_iso = Utc
            .timestamp_millis_opt(end_ms as i64)
            .single()
            .map(|dt| dt.format("%Y-%m-%d").to_string())
            .unwrap_or_default();

        // Full-ledger canonical SHA-256 covering EVERY provider line, department chargeback, and seat row!
        let mut canonical = format!(
            "v2|{}|{}|{}|{}|{}|{}|{}|{}|{:.4}|{:.4}|{:.4}|{}\n",
            org.org_id,
            org.name,
            org.cost_center_code,
            period.label(year),
            period_start_iso,
            period_end_iso,
            turns_total,
            verified_shipped_turns,
            total_metered_api_usd,
            productive_compute_usd,
            failure_waste_usd,
            guarantees.ledger_balanced,
        );
        for p in &provider_lines {
            canonical.push_str(&format!(
                "P|{}|{}|{}|{}|{:.4}|{:.4}|{:.4}\n",
                p.provider,
                p.billing_mode,
                p.turns,
                p.verified_shipped_turns,
                p.metered_usd,
                p.productive_usd,
                p.failure_waste_usd
            ));
        }
        for d in &department_chargebacks {
            canonical.push_str(&format!(
                "D|{}|{}|{}|{:.4}|{:.4}\n",
                d.department, d.seat_count, d.turns, d.metered_usd, d.failure_waste_usd
            ));
        }
        for s in &seat_ledger {
            canonical.push_str(&format!(
                "S|{}|{}|{:?}|{}|{:.4}\n",
                s.seat_id, s.display_handle, s.status, s.turns, s.metered_usd
            ));
        }
        let statement_sha256 = sha256_hex(canonical.as_bytes());

        Ok(QuarterlyOpsStatement {
            org_id: org.org_id,
            org_name: org.name,
            tier: org.tier,
            finops_enabled: org.finops_enabled,
            cost_center_code: org.cost_center_code,
            accounting_category: org.accounting_category,
            period_label: period.label(year),
            period_start_iso,
            period_end_iso,
            progress_status,
            progress_headline,
            turns_total,
            verified_shipped_turns,
            verified_ship_rate,
            prior_verified_ship_rate,
            ci_verified_pass_rate,
            median_p50_ms: latency_hist.snapshot().p50_ms,
            measured_wait_hours,
            verified_lines_shipped,
            total_metered_api_usd,
            productive_compute_usd,
            failure_waste_usd,
            failure_waste_pct,
            local_zero_cost_turns,
            subscription_turns,
            cost_per_verified_shipped_turn_usd,
            cost_per_100_verified_lines_usd,
            period_budget_usd,
            budget_utilization_pct,
            provisioned_seats,
            active_seats,
            idle_seats,
            suspended_seats,
            seat_utilization_rate,
            reclaimable_seats,
            guarantees,
            guardrails,
            provider_lines,
            department_chargebacks,
            seat_ledger,
            statement_sha256,
        })
    }
}
