// [LAYER: DOMAIN]
//! Pure organization accounts, team seats, audit log, reconciliation guarantees, and
//! quarterly/annual FinOps accounting contracts (0% I/O).

use chrono::{DateTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountTier {
    #[serde(alias = "classic", alias = "free")]
    Solo,
    #[serde(alias = "pro", alias = "cockpit")]
    Native,
    Studio,
    Enterprise,
}

impl AccountTier {
    pub fn default_seat_limit(self) -> usize {
        match self {
            Self::Solo | Self::Native => 1,
            Self::Studio => 15,
            Self::Enterprise => 250,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Solo => "Classic",
            Self::Native => "Native",
            Self::Studio => "Small Studio",
            Self::Enterprise => "Enterprise",
        }
    }

    /// FinOps budgets, GL cost centers, and accounting packets are opt-in (optional) on Classic and Native,
    /// and enabled by default on multi-seat Studio and Enterprise tiers.
    pub fn finops_enabled_by_default(self) -> bool {
        matches!(self, Self::Studio | Self::Enterprise)
    }

    pub fn default_cost_center_code(self) -> &'static str {
        match self {
            Self::Solo | Self::Native => "PERSONAL",
            Self::Studio | Self::Enterprise => "R&D-6240",
        }
    }

    pub fn default_accounting_category(self) -> &'static str {
        match self {
            Self::Solo | Self::Native => "Personal Development (Optional FinOps)",
            Self::Studio | Self::Enterprise => "R&D Software Compute — OPEX",
        }
    }

    /// Computes authoritative native desktop & runtime permissions for `(tier, role)`.
    /// FinOps spend thresholds (`_cap_breached`) are strictly advisory observability and NEVER
    /// restrict execution postures or block users from operating the product.
    /// Single source of truth synced to `HEAV3NS-MICRO` and `HEAV3NS-CODE` macOS app.
    pub fn native_permissions(
        self,
        role: SeatRole,
        _cap_breached: bool,
    ) -> NativeClientPermissions {
        let max_concurrent_workspaces = match self {
            Self::Solo => 2,
            Self::Native => 4,
            Self::Studio => 6,
            Self::Enterprise => 32,
        };
        let allowed_postures: Vec<String> = match role {
            SeatRole::Finance => vec!["plan".to_string(), "ask".to_string()],
            _ => match self {
                Self::Solo => vec![
                    "plan".to_string(),
                    "ask".to_string(),
                    "accept_edits".to_string(),
                ],
                Self::Native | Self::Studio => vec![
                    "plan".to_string(),
                    "ask".to_string(),
                    "accept_edits".to_string(),
                    "auto_review".to_string(),
                ],
                Self::Enterprise => vec![
                    "plan".to_string(),
                    "ask".to_string(),
                    "accept_edits".to_string(),
                    "auto_review".to_string(),
                    "full_access".to_string(),
                ],
            },
        };

        let is_finance = role == SeatRole::Finance;
        let agent_swarm_enabled =
            !is_finance && matches!(self, Self::Native | Self::Studio | Self::Enterprise);
        let specialist_teams_enabled =
            !is_finance && matches!(self, Self::Native | Self::Studio | Self::Enterprise);
        let critical_review_enabled = !is_finance && matches!(self, Self::Enterprise);
        let swarm_radar_enabled =
            !is_finance && matches!(self, Self::Native | Self::Studio | Self::Enterprise);
        let studio_projects_enabled =
            !is_finance && matches!(self, Self::Native | Self::Studio | Self::Enterprise);
        let studio_bots_enabled =
            !is_finance && matches!(self, Self::Native | Self::Studio | Self::Enterprise);
        let overlay_enabled =
            !is_finance && matches!(self, Self::Native | Self::Studio | Self::Enterprise);

        NativeClientPermissions {
            tier: self,
            tier_label: self.label().to_string(),
            seat_limit: self.default_seat_limit(),
            max_concurrent_workspaces,
            allowed_postures,
            agent_swarm_enabled,
            specialist_teams_enabled,
            critical_review_enabled,
            swarm_radar_enabled,
            studio_projects_enabled,
            studio_bots_enabled,
            overlay_enabled,
            pro_desk_rankings: true,
            can_manage_seats: matches!(role, SeatRole::Owner | SeatRole::Lead),
            can_manage_budgets: matches!(role, SeatRole::Owner | SeatRole::Finance),
            can_view_statements: matches!(
                role,
                SeatRole::Owner | SeatRole::Finance | SeatRole::Lead
            ),
            can_rotate_desk_key: role == SeatRole::Owner,
            // FinOps guardrails are strictly advisory observability, never operational blockers.
            org_guardrails_enforced: false,
        }
    }
}

/// Authoritative native desktop & runtime capability contract synced from MEOW/ACC to HEAV3NS-CODE.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NativeClientPermissions {
    pub tier: AccountTier,
    pub tier_label: String,
    pub seat_limit: usize,
    pub max_concurrent_workspaces: usize,
    pub allowed_postures: Vec<String>,
    pub agent_swarm_enabled: bool,
    pub specialist_teams_enabled: bool,
    pub critical_review_enabled: bool,
    pub swarm_radar_enabled: bool,
    #[serde(default)]
    pub studio_projects_enabled: bool,
    #[serde(default)]
    pub studio_bots_enabled: bool,
    #[serde(default)]
    pub overlay_enabled: bool,
    pub pro_desk_rankings: bool,
    pub can_manage_seats: bool,
    pub can_manage_budgets: bool,
    pub can_view_statements: bool,
    pub can_rotate_desk_key: bool,
    pub org_guardrails_enforced: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeatRole {
    Owner,
    Finance,
    Lead,
    Engineer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeatStatus {
    Active,
    Invited,
    Idle,
    Suspended,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrgAccount {
    pub org_id: String,
    pub name: String,
    pub tier: AccountTier,
    pub cost_center_code: String,
    pub accounting_category: String,
    pub monthly_budget_usd: f64,
    pub seat_limit: usize,
    /// Whether FinOps budgets, GL cost centers, and spend-cap guardrails are active.
    /// Optional (off by default) for Solo Maker; enabled by default for Studio & Enterprise.
    #[serde(default)]
    pub finops_enabled: bool,
    /// Constant-time verified SHA-256 digest of the org's Desk Key; never serialized in API responses.
    #[serde(default, skip_serializing)]
    pub desk_key_sha256: String,
    pub created_at: DateTime<Utc>,
}

/// Internal durable representation preserving `desk_key_sha256` on disk snapshots.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredOrgAccount {
    pub org_id: String,
    pub name: String,
    pub tier: AccountTier,
    pub cost_center_code: String,
    pub accounting_category: String,
    pub monthly_budget_usd: f64,
    pub seat_limit: usize,
    #[serde(default)]
    pub finops_enabled: Option<bool>,
    pub desk_key_sha256: String,
    pub created_at: DateTime<Utc>,
}

impl From<OrgAccount> for StoredOrgAccount {
    fn from(o: OrgAccount) -> Self {
        Self {
            org_id: o.org_id,
            name: o.name,
            tier: o.tier,
            cost_center_code: o.cost_center_code,
            accounting_category: o.accounting_category,
            monthly_budget_usd: o.monthly_budget_usd,
            seat_limit: o.seat_limit,
            finops_enabled: Some(o.finops_enabled),
            desk_key_sha256: o.desk_key_sha256,
            created_at: o.created_at,
        }
    }
}

impl From<StoredOrgAccount> for OrgAccount {
    fn from(s: StoredOrgAccount) -> Self {
        let finops_enabled = s
            .finops_enabled
            .unwrap_or_else(|| s.tier.finops_enabled_by_default());
        Self {
            org_id: s.org_id,
            name: s.name,
            tier: s.tier,
            cost_center_code: s.cost_center_code,
            accounting_category: s.accounting_category,
            monthly_budget_usd: s.monthly_budget_usd,
            seat_limit: s.seat_limit,
            finops_enabled,
            desk_key_sha256: s.desk_key_sha256,
            created_at: s.created_at,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeamSeat {
    pub seat_id: String,
    pub org_id: String,
    pub display_handle: String,
    pub role: SeatRole,
    pub department: String,
    pub status: SeatStatus,
    pub monthly_budget_cap_usd: Option<f64>,
    /// Salted non-PII install identifier linking telemetry turns to this seat.
    pub install_hash: String,
    pub created_at: DateTime<Utc>,
    pub last_active_ms: Option<u64>,
}

/// Immutable governance audit log entry for seat provisioning, cap edits, reclamation, and key rotation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrgAuditEntry {
    pub id: String,
    pub org_id: String,
    pub action: String,
    pub actor: String,
    pub detail: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateOrgRequest {
    pub name: String,
    #[serde(default = "default_studio_tier")]
    pub tier: AccountTier,
    #[serde(default)]
    pub cost_center_code: Option<String>,
    #[serde(default)]
    pub accounting_category: Option<String>,
    #[serde(default)]
    pub monthly_budget_usd: Option<f64>,
    #[serde(default)]
    pub finops_enabled: Option<bool>,
    #[serde(default)]
    pub owner_handle: Option<String>,
    #[serde(default)]
    pub owner_department: Option<String>,
}

fn default_studio_tier() -> AccountTier {
    AccountTier::Studio
}

#[derive(Debug, Clone, Serialize)]
pub struct CreatedOrgResponse {
    pub org: OrgAccount,
    pub owner_seat: TeamSeat,
    /// Returned exactly once at provisioning time; store securely.
    pub desk_key: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RotatedKeyResponse {
    pub org_id: String,
    pub desk_key: String,
    pub rotated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BatchReclaimResponse {
    pub org_id: String,
    pub reclaimed_count: usize,
    pub reclaimed_handles: Vec<String>,
    pub freed_monthly_cap_usd: f64,
    pub reclaimed_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateSeatRequest {
    pub display_handle: String,
    #[serde(default = "default_engineer_role")]
    pub role: SeatRole,
    #[serde(default)]
    pub department: Option<String>,
    #[serde(default)]
    pub monthly_budget_cap_usd: Option<f64>,
    #[serde(default)]
    pub install_hash: Option<String>,
}

fn default_engineer_role() -> SeatRole {
    SeatRole::Engineer
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateSeatRequest {
    #[serde(default)]
    pub role: Option<SeatRole>,
    #[serde(default)]
    pub department: Option<String>,
    #[serde(default)]
    pub status: Option<SeatStatus>,
    #[serde(default)]
    pub monthly_budget_cap_usd: Option<Option<f64>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateOrgFinopsRequest {
    #[serde(default)]
    pub monthly_budget_usd: Option<f64>,
    #[serde(default)]
    pub cost_center_code: Option<String>,
    #[serde(default)]
    pub accounting_category: Option<String>,
    #[serde(default)]
    pub finops_enabled: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum AccountingPeriod {
    Q1,
    Q2,
    Q3,
    Q4,
    FY,
}

impl AccountingPeriod {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_uppercase().as_str() {
            "Q1" => Some(Self::Q1),
            "Q2" => Some(Self::Q2),
            "Q3" => Some(Self::Q3),
            "Q4" => Some(Self::Q4),
            "FY" | "YEAR" | "ANNUAL" => Some(Self::FY),
            _ => None,
        }
    }

    pub fn months_in_period(self) -> u32 {
        match self {
            Self::FY => 12,
            _ => 3,
        }
    }

    pub fn label(self, year: i32) -> String {
        match self {
            Self::Q1 => format!("Q1 {year}"),
            Self::Q2 => format!("Q2 {year}"),
            Self::Q3 => format!("Q3 {year}"),
            Self::Q4 => format!("Q4 {year}"),
            Self::FY => format!("FY {year}"),
        }
    }

    /// Returns `(start_ms, end_ms, prior_start_ms, prior_end_ms)` in UTC milliseconds.
    pub fn utc_bounds(self, year: i32) -> (u64, u64, u64, u64) {
        let (start_m, end_y, end_m, prior_y, prior_sm) = match self {
            Self::Q1 => (1, year, 4, year - 1, 10),
            Self::Q2 => (4, year, 7, year, 1),
            Self::Q3 => (7, year, 10, year, 4),
            Self::Q4 => (10, year + 1, 1, year, 7),
            Self::FY => (1, year + 1, 1, year - 1, 1),
        };
        let start = Utc
            .with_ymd_and_hms(year, start_m, 1, 0, 0, 0)
            .single()
            .unwrap()
            .timestamp_millis()
            .max(0) as u64;
        let end = Utc
            .with_ymd_and_hms(end_y, end_m, 1, 0, 0, 0)
            .single()
            .unwrap()
            .timestamp_millis()
            .max(0) as u64;
        let prior_start = Utc
            .with_ymd_and_hms(prior_y, prior_sm, 1, 0, 0, 0)
            .single()
            .unwrap()
            .timestamp_millis()
            .max(0) as u64;
        (
            start,
            end.saturating_sub(1),
            prior_start,
            start.saturating_sub(1),
        )
    }
    /// Returns `(month_start_ms, month_end_ms)` in UTC milliseconds for the calendar month of `now`.
    pub fn current_utc_month_bounds(now: DateTime<Utc>) -> (u64, u64) {
        use chrono::Datelike;
        let year = now.year();
        let month = now.month();
        let (next_year, next_month) = if month == 12 {
            (year + 1, 1)
        } else {
            (year, month + 1)
        };
        let start = Utc
            .with_ymd_and_hms(year, month, 1, 0, 0, 0)
            .single()
            .unwrap()
            .timestamp_millis()
            .max(0) as u64;
        let end = Utc
            .with_ymd_and_hms(next_year, next_month, 1, 0, 0, 0)
            .single()
            .unwrap()
            .timestamp_millis()
            .max(0) as u64;
        (start, end.saturating_sub(1))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderSpendLine {
    pub provider: String,
    pub billing_mode: String,
    pub gl_classification: String,
    pub turns: u64,
    pub verified_shipped_turns: u64,
    pub metered_usd: f64,
    pub productive_usd: f64,
    pub failure_waste_usd: f64,
    pub total_tokens: u64,
    pub cached_tokens: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DepartmentChargeback {
    pub department: String,
    pub cost_center_code: String,
    pub seat_count: usize,
    pub active_seats: usize,
    pub turns: u64,
    pub verified_ship_rate: f64,
    pub metered_usd: f64,
    pub failure_waste_usd: f64,
    /// Exact measured wall-clock wait hours across all turns in this department (zero guesses).
    pub measured_wait_hours: f64,
    pub verified_lines_shipped: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeatUtilizationEntry {
    pub seat_id: String,
    pub display_handle: String,
    pub role: SeatRole,
    pub department: String,
    pub status: SeatStatus,
    pub turns: u64,
    pub verified_ship_rate: f64,
    pub metered_usd: f64,
    pub monthly_budget_cap_usd: Option<f64>,
    pub budget_utilization_pct: Option<f64>,
    pub cap_breached: bool,
    pub reclamation_recommended: bool,
}

/// Automated operational & FinOps governance alert raised from real statement invariants.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpsGuardrailAlert {
    pub kind: String,
    pub severity: String,
    pub headline: String,
    pub action: String,
}

/// Mathematical reconciliation, estimation confidence, and privacy proofs attached to every quarterly accounting statement.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountingGuarantees {
    /// True iff provider sum, productive+waste sum, and seat sum all equal `total_metered_api_usd` within $0.0001.
    pub ledger_balanced: bool,
    pub provider_sum_delta_usd: f64,
    pub seat_sum_delta_usd: f64,
    /// Number of turns with `BillingKind::Unknown` that require price verification before close.
    pub unpriced_turns_count: u64,
    pub honest_billing_verified: bool,
    /// Count of turns with exact provider-reported token counts (`tokens_exact == true`).
    #[serde(default)]
    pub exact_token_turns: u64,
    /// Count of turns that fell back to heuristic token estimation (`tokens_exact == false`).
    #[serde(default)]
    pub estimated_token_turns: u64,
    /// Percentage (`0..=100`) of turns backed by exact provider-reported token counts.
    #[serde(default)]
    pub exact_token_coverage_pct: f64,
    /// Always `true`: FinOps thresholds and cost estimates are purely advisory observability and never block execution.
    #[serde(default = "default_advisory_only")]
    pub advisory_only: bool,
    /// Honest methodology note disclosing list-rate / heuristic estimation boundaries.
    #[serde(default)]
    pub estimation_basis_note: String,
    /// Statistical confidence (`turns / (turns + 25)`) so small pilots are never mistaken for mature benchmarks.
    pub sample_confidence_pct: f64,
    /// Exact minutes saved per verified shipped edit required to break even on API OPEX at $100/hr loaded cost.
    pub break_even_minutes_at_100_hr: Option<f64>,
    pub privacy_attestation: String,
}

fn default_advisory_only() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuarterlyOpsStatement {
    pub org_id: String,
    pub org_name: String,
    pub tier: AccountTier,
    #[serde(default)]
    pub finops_enabled: bool,
    pub cost_center_code: String,
    pub accounting_category: String,
    pub period_label: String,
    pub period_start_iso: String,
    pub period_end_iso: String,
    pub progress_status: String,
    pub progress_headline: String,
    pub turns_total: u64,
    pub verified_shipped_turns: u64,
    pub verified_ship_rate: f64,
    pub prior_verified_ship_rate: Option<f64>,
    pub ci_verified_pass_rate: Option<f64>,
    pub median_p50_ms: u64,
    /// Exact measured wall-clock wait hours across all turns in the period (zero assumed constants).
    pub measured_wait_hours: f64,
    pub verified_lines_shipped: u64,
    pub total_metered_api_usd: f64,
    pub productive_compute_usd: f64,
    pub failure_waste_usd: f64,
    pub failure_waste_pct: f64,
    pub local_zero_cost_turns: u64,
    pub subscription_turns: u64,
    pub cost_per_verified_shipped_turn_usd: Option<f64>,
    pub cost_per_100_verified_lines_usd: Option<f64>,
    pub period_budget_usd: f64,
    pub budget_utilization_pct: f64,
    pub provisioned_seats: usize,
    pub active_seats: usize,
    pub idle_seats: usize,
    pub suspended_seats: usize,
    pub seat_utilization_rate: f64,
    pub reclaimable_seats: usize,
    pub guarantees: AccountingGuarantees,
    pub guardrails: Vec<OpsGuardrailAlert>,
    pub provider_lines: Vec<ProviderSpendLine>,
    pub department_chargebacks: Vec<DepartmentChargeback>,
    pub seat_ledger: Vec<SeatUtilizationEntry>,
    /// Full-ledger canonical SHA-256 covering metadata, all provider lines, chargebacks, and seat ledger rows.
    pub statement_sha256: String,
}
