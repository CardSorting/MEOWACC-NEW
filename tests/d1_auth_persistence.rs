// [LAYER: UI]
//! End-to-end verification of Cloudflare D1 mirroring, cold-start hydration, and automatic
//! local-to-D1 backfill for user accounts, organizations, seats, sessions, tokens, and billing.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::{
    body::Bytes,
    extract::{Path as AxumPath, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use chrono::Utc;
use serde_json::{json, Value};

use meowacc::domain::{
    AccountSettings, AccountTier, BillingCheckoutSession, BillingInterval, BillingInvoiceRecord,
    BillingWebhookEventRecord, CatalogEntry, IObjectStore, IReleaseLedger, LegalConsentRecord,
    OrgAccount, OrgAuditEntry, OrgBillingRecord, ReleaseAuditEvent, ReleaseManifestRecord,
    ReleaseStatus, ScopedApiToken, SeatRole, SeatStatus, SubscriptionBillingStatus, TeamSeat,
    UserAccount, UserSession,
};
use meowacc::infrastructure::{
    CloudflareD1Client, CloudflareR2BridgeClient, D1Ledger, R2ObjectStore,
};

#[derive(Default)]
struct MockD1Tables {
    catalog: HashMap<String, Value>,
    manifests: HashMap<String, Value>,
    release_audit: HashMap<String, Value>,
    orgs: HashMap<String, Value>,
    seats: HashMap<String, Value>,
    org_audit: HashMap<String, Value>,
    users: HashMap<String, Value>,
    sessions: HashMap<String, Value>,
    tokens: HashMap<String, Value>,
    org_billing: HashMap<String, Value>,
    checkouts: HashMap<String, Value>,
    invoices: HashMap<String, Value>,
    webhooks: HashMap<String, Value>,
    checkpoints: HashMap<String, Value>,
    fail_table_query: Option<String>,
    sql_log: Vec<String>,
}

async fn mock_d1_query(
    State(state): State<Arc<Mutex<MockD1Tables>>>,
    Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    let sql = body
        .get("sql")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let params = body
        .get("params")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let mut db = state.lock().unwrap();
    db.sql_log.push(sql.clone());

    let upper = sql.to_ascii_uppercase();
    if let Some(ref fail_tbl) = db.fail_table_query {
        if upper.contains(&fail_tbl.to_ascii_uppercase()) {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({
                    "success": false,
                    "errors": [{ "code": 7500, "message": format!("injected failure on {fail_tbl}") }],
                    "messages": [],
                    "result": []
                })),
            );
        }
    }

    let results: Vec<Value> = if upper.contains(" AS T, COUNT(*) AS C FROM ") {
        let mut out = Vec::new();
        for part in sql.split(" UNION ALL ") {
            if let Some(after_quote) = part.split('\'').nth(1) {
                let count = match after_quote {
                    "catalog_releases" => db.catalog.len(),
                    "release_manifests" => db.manifests.len(),
                    "release_audit_log" => db.release_audit.len(),
                    "org_accounts" => db.orgs.len(),
                    "org_team_seats" => db.seats.len(),
                    "org_audit_log" => db.org_audit.len(),
                    "user_accounts" => db.users.len(),
                    "user_sessions" => db.sessions.len(),
                    "scoped_api_tokens" => db.tokens.len(),
                    "org_billing" => db.org_billing.len(),
                    "billing_checkout_sessions" => db.checkouts.len(),
                    "billing_invoices" => db.invoices.len(),
                    "billing_webhook_events" => db.webhooks.len(),
                    _ => 0,
                };
                out.push(json!({ "t": after_quote, "c": count }));
            }
        }
        out
    } else if upper.starts_with("INSERT INTO CATALOG_RELEASES") {
        let row = json!({
            "slug": params[0],
            "catalog": params[1],
            "name": params[2],
            "line": params[3],
            "status": params[4],
            "platform": params[5],
            "href": params[6],
            "field": params[7],
            "ink": params[8],
            "icon": params[9],
        });
        db.catalog
            .insert(params[0].as_str().unwrap().to_string(), row);
        vec![]
    } else if upper.starts_with("INSERT INTO RELEASE_MANIFESTS") {
        let row = json!({
            "slug": params[0],
            "tag": params[1],
            "version": params[2],
            "build": params[3],
            "payload_json": params[4],
            "source": params[5],
            "fetched_at": params[6],
        });
        db.manifests
            .insert(params[0].as_str().unwrap().to_string(), row);
        vec![]
    } else if upper.starts_with("INSERT INTO RELEASE_AUDIT_LOG") {
        let row = json!({
            "id": params[0],
            "slug": params[1],
            "event_type": params[2],
            "detail": params[3],
            "request_id": params[4],
            "created_at": params[5],
        });
        db.release_audit
            .insert(params[0].as_str().unwrap().to_string(), row);
        vec![]
    } else if upper.starts_with("INSERT INTO D1_MIRROR_CHECKPOINTS") {
        let row = json!({
            "node_id": params[0],
            "authoritative_seq": params[1],
            "mirrored_seq": params[2],
            "state_version": params[3],
        });
        db.checkpoints
            .insert(params[0].as_str().unwrap().to_string(), row);
        vec![]
    } else if upper.starts_with("INSERT INTO ORG_ACCOUNTS") {
        let row = json!({
            "org_id": params[0],
            "name": params[1],
            "tier": params[2],
            "cost_center_code": params[3],
            "accounting_category": params[4],
            "monthly_budget_usd": params[5],
            "seat_limit": params[6],
            "finops_enabled": params[7],
            "desk_key_sha256": params[8],
            "created_at": params[9],
        });
        db.orgs.insert(params[0].as_str().unwrap().to_string(), row);
        vec![]
    } else if upper.starts_with("INSERT INTO ORG_TEAM_SEATS") {
        let row = json!({
            "seat_id": params[0],
            "org_id": params[1],
            "display_handle": params[2],
            "role": params[3],
            "department": params[4],
            "status": params[5],
            "monthly_budget_cap_usd": params[6],
            "install_hash": params[7],
            "created_at": params[8],
            "last_active_ms": params[9],
        });
        db.seats
            .insert(params[0].as_str().unwrap().to_string(), row);
        vec![]
    } else if upper.starts_with("INSERT INTO ORG_AUDIT_LOG") {
        let row = json!({
            "id": params[0],
            "org_id": params[1],
            "action": params[2],
            "actor": params[3],
            "detail": params[4],
            "created_at": params[5],
        });
        db.org_audit
            .insert(params[0].as_str().unwrap().to_string(), row);
        vec![]
    } else if upper.starts_with("INSERT INTO USER_ACCOUNTS") {
        let row = json!({
            "account_id": params[0],
            "email": params[1],
            "display_name": params[2],
            "password_hash": params[3],
            "role": params[4],
            "active_org_id": params[5],
            "org_ids_json": params[6],
            "settings_json": params[7],
            "legal_consent_json": params[8],
            "created_at": params[9],
            "last_login_at": params[10],
        });
        db.users
            .insert(params[0].as_str().unwrap().to_string(), row);
        vec![]
    } else if upper.starts_with("INSERT INTO USER_SESSIONS") {
        let row = json!({
            "session_id": params[0],
            "token_hash": params[1],
            "account_id": params[2],
            "active_org_id": params[3],
            "role": params[4],
            "device_label": params[5],
            "created_at": params[6],
            "expires_at": params[7],
            "revoked_at": params[8],
        });
        db.sessions
            .insert(params[0].as_str().unwrap().to_string(), row);
        vec![]
    } else if upper.starts_with("UPDATE USER_SESSIONS SET REVOKED_AT") {
        let sid = params[1].as_str().unwrap();
        if let Some(row) = db.sessions.get_mut(sid) {
            row["revoked_at"] = params[0].clone();
        }
        vec![]
    } else if upper.starts_with("INSERT INTO SCOPED_API_TOKENS") {
        let row = json!({
            "token_id": params[0],
            "token_hash": params[1],
            "account_id": params[2],
            "org_id": params[3],
            "label": params[4],
            "role": params[5],
            "scopes_json": params[6],
            "bound_seat_id": params[7],
            "bound_install_hash": params[8],
            "created_at": params[9],
            "expires_at": params[10],
            "revoked_at": params[11],
        });
        db.tokens
            .insert(params[0].as_str().unwrap().to_string(), row);
        vec![]
    } else if upper.starts_with("UPDATE SCOPED_API_TOKENS SET REVOKED_AT") {
        let tid = params[1].as_str().unwrap();
        if let Some(row) = db.tokens.get_mut(tid) {
            row["revoked_at"] = params[0].clone();
        }
        vec![]
    } else if upper.starts_with("INSERT INTO ORG_BILLING") {
        let row = json!({
            "org_id": params[0],
            "stripe_customer_id": params[1],
            "stripe_subscription_id": params[2],
            "stripe_price_id": params[3],
            "plan_tier": params[4],
            "billing_interval": params[5],
            "subscription_status": params[6],
            "current_period_end": params[7],
            "cancel_at_period_end": params[8],
            "promo_code": params[9],
            "onboarding_completed": params[10],
            "archetype": params[11],
            "last_event_created": params[12],
            "updated_at": params[13],
        });
        db.org_billing
            .insert(params[0].as_str().unwrap().to_string(), row);
        vec![]
    } else if upper.starts_with("INSERT INTO BILLING_CHECKOUT_SESSIONS") {
        let row = json!({
            "session_id": params[0],
            "org_id": params[1],
            "target_tier": params[2],
            "billing_interval": params[3],
            "promo_code": params[4],
            "base_amount_cents": params[5],
            "discount_cents": params[6],
            "final_amount_cents": params[7],
            "currency": params[8],
            "mode": params[9],
            "status": params[10],
            "checkout_url": params[11],
            "success_url": params[12],
            "cancel_url": params[13],
            "created_at": params[14],
            "completed_at": params[15],
        });
        db.checkouts
            .insert(params[0].as_str().unwrap().to_string(), row);
        vec![]
    } else if upper.starts_with("INSERT INTO BILLING_INVOICES") {
        let row = json!({
            "invoice_id": params[0],
            "org_id": params[1],
            "stripe_subscription_id": params[2],
            "plan_tier": params[3],
            "billing_interval": params[4],
            "status": params[5],
            "amount_due_cents": params[6],
            "amount_paid_cents": params[7],
            "currency": params[8],
            "description": params[9],
            "hosted_invoice_url": params[10],
            "period_start": params[11],
            "period_end": params[12],
            "created_at": params[13],
        });
        db.invoices
            .insert(params[0].as_str().unwrap().to_string(), row);
        vec![]
    } else if upper.starts_with("INSERT INTO BILLING_WEBHOOK_EVENTS") {
        let row = json!({
            "event_id": params[0],
            "event_type": params[1],
            "livemode": params[2],
            "org_id": params[3],
            "outcome": params[4],
            "detail": params[5],
            "processed_at": params[6],
        });
        db.webhooks
            .insert(params[0].as_str().unwrap().to_string(), row);
        vec![]
    } else if upper.starts_with("UPDATE BILLING_WEBHOOK_EVENTS") {
        let eid = params[3].as_str().unwrap();
        if let Some(row) = db.webhooks.get_mut(eid) {
            row["org_id"] = params[0].clone();
            row["outcome"] = params[1].clone();
            row["detail"] = params[2].clone();
        }
        vec![]
    } else if upper.contains("FROM CATALOG_RELEASES") {
        db.catalog.values().cloned().collect()
    } else if upper.contains("FROM RELEASE_MANIFESTS") {
        db.manifests.values().cloned().collect()
    } else if upper.contains("FROM RELEASE_AUDIT_LOG") {
        db.release_audit.values().cloned().collect()
    } else if upper.contains("FROM ORG_ACCOUNTS") {
        db.orgs.values().cloned().collect()
    } else if upper.contains("FROM ORG_TEAM_SEATS") {
        db.seats.values().cloned().collect()
    } else if upper.contains("FROM ORG_AUDIT_LOG") {
        db.org_audit.values().cloned().collect()
    } else if upper.contains("FROM USER_ACCOUNTS") {
        db.users.values().cloned().collect()
    } else if upper.contains("FROM USER_SESSIONS") {
        db.sessions.values().cloned().collect()
    } else if upper.contains("FROM SCOPED_API_TOKENS") {
        db.tokens.values().cloned().collect()
    } else if upper.contains("FROM ORG_BILLING") {
        db.org_billing.values().cloned().collect()
    } else if upper.contains("FROM BILLING_CHECKOUT_SESSIONS") {
        db.checkouts.values().cloned().collect()
    } else if upper.contains("FROM BILLING_INVOICES") {
        db.invoices.values().cloned().collect()
    } else if upper.contains("FROM BILLING_WEBHOOK_EVENTS") {
        db.webhooks.values().cloned().collect()
    } else {
        vec![]
    };

    (
        StatusCode::OK,
        Json(json!({
            "success": true,
            "errors": [],
            "messages": [],
            "result": [{ "success": true, "results": results }]
        })),
    )
}

async fn spawn_mock_d1() -> (String, Arc<Mutex<MockD1Tables>>) {
    let tables = Arc::new(Mutex::new(MockD1Tables::default()));
    let app = Router::new()
        .route("/accounts/:acct/d1/database/:db/query", post(mock_d1_query))
        .with_state(Arc::clone(&tables));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (format!("http://{addr}"), tables)
}

#[tokio::test]
async fn auth_orgs_and_billing_mirror_to_d1_and_survive_cold_restart() {
    let (base_url, tables) = spawn_mock_d1().await;
    let client = CloudflareD1Client::with_base_url(&base_url, "acct_test", "db_test", "tok_test");
    let ledger_a = D1Ledger::new().with_cloudflare_d1(client.clone());

    let now = Utc::now();
    let org = OrgAccount {
        org_id: "org_willcruz".to_string(),
        name: "Will Cruz Studio".to_string(),
        tier: AccountTier::Enterprise,
        cost_center_code: "GL-6400-ENT".to_string(),
        accounting_category: "R&D Software Compute — OPEX".to_string(),
        monthly_budget_usd: 18_000.0,
        seat_limit: 250,
        finops_enabled: true,
        desk_key_sha256: "desk_hash_willcruz".to_string(),
        created_at: now,
    };
    ledger_a.save_org(org).unwrap();

    ledger_a
        .save_seat(TeamSeat {
            seat_id: "seat_1".to_string(),
            org_id: "org_willcruz".to_string(),
            display_handle: "willcruzanswers".to_string(),
            role: SeatRole::Owner,
            department: "Platform".to_string(),
            status: SeatStatus::Active,
            monthly_budget_cap_usd: Some(500.0),
            install_hash: "inst_abc".to_string(),
            created_at: now,
            last_active_ms: Some(123_456),
        })
        .unwrap();

    ledger_a
        .record_org_audit(OrgAuditEntry {
            id: "aud_1".to_string(),
            org_id: "org_willcruz".to_string(),
            action: "tier_upgraded".to_string(),
            actor: "system".to_string(),
            detail: "enterprise".to_string(),
            created_at: now,
        })
        .unwrap();

    ledger_a
        .save_user(UserAccount {
            account_id: "usr_willcruz".to_string(),
            email: "willcruzanswers@example.com".to_string(),
            display_name: "willcruzanswers".to_string(),
            password_hash: "scrypt$test$hash".to_string(),
            role: SeatRole::Owner,
            active_org_id: "org_willcruz".to_string(),
            org_ids: vec!["org_willcruz".to_string()],
            settings: AccountSettings::default(),
            legal_consent: Some(LegalConsentRecord {
                terms_version: "2026-12".to_string(),
                privacy_version: "2026-12".to_string(),
                telemetry_policy_version: "2026-12".to_string(),
                accepted_at: now,
            }),
            created_at: now,
            last_login_at: now,
        })
        .unwrap();

    ledger_a
        .save_session(UserSession {
            session_id: "sess_1".to_string(),
            token_hash: "tokhash_sess_1".to_string(),
            account_id: "usr_willcruz".to_string(),
            active_org_id: "org_willcruz".to_string(),
            role: SeatRole::Owner,
            device_label: "Web Signup".to_string(),
            created_at: now,
            expires_at: now + chrono::Duration::days(14),
            revoked_at: None,
        })
        .unwrap();

    ledger_a
        .save_scoped_token(ScopedApiToken {
            token_id: "pat_1".to_string(),
            token_hash: "tokhash_pat_1".to_string(),
            account_id: "usr_willcruz".to_string(),
            org_id: "org_willcruz".to_string(),
            label: "CLI Token".to_string(),
            role: SeatRole::Owner,
            scopes: vec!["mcp:read".to_string()],
            bound_seat_id: Some("seat_1".to_string()),
            bound_install_hash: Some("inst_abc".to_string()),
            created_at: now,
            expires_at: None,
            revoked_at: None,
        })
        .unwrap();

    ledger_a
        .save_org_billing(OrgBillingRecord {
            org_id: "org_willcruz".to_string(),
            stripe_customer_id: Some("cus_123".to_string()),
            stripe_subscription_id: Some("sub_123".to_string()),
            stripe_price_id: Some("price_ent".to_string()),
            plan_tier: AccountTier::Enterprise,
            billing_interval: BillingInterval::Annual,
            subscription_status: SubscriptionBillingStatus::Active,
            current_period_end: Some(now + chrono::Duration::days(365)),
            cancel_at_period_end: false,
            promo_code: None,
            onboarding_completed: true,
            archetype: Some("enterprise_org".to_string()),
            last_event_created: Some(1_797_984_000),
            updated_at: now,
        })
        .unwrap();

    ledger_a
        .save_checkout_session(BillingCheckoutSession {
            session_id: "cs_1".to_string(),
            org_id: "org_willcruz".to_string(),
            target_tier: AccountTier::Enterprise,
            billing_interval: BillingInterval::Annual,
            promo_code: None,
            base_amount_cents: 298_800,
            discount_cents: 0,
            final_amount_cents: 298_800,
            currency: "usd".to_string(),
            mode: "live".to_string(),
            status: "complete".to_string(),
            checkout_url: "https://checkout.stripe.com/c/cs_1".to_string(),
            success_url: "https://meowacc.com/billing?ok=1".to_string(),
            cancel_url: "https://meowacc.com/billing?cancel=1".to_string(),
            created_at: now,
            completed_at: Some(now),
        })
        .unwrap();

    ledger_a
        .save_billing_invoice(BillingInvoiceRecord {
            invoice_id: "in_1".to_string(),
            org_id: "org_willcruz".to_string(),
            stripe_subscription_id: Some("sub_123".to_string()),
            plan_tier: AccountTier::Enterprise,
            billing_interval: BillingInterval::Annual,
            status: "paid".to_string(),
            amount_due_cents: 298_800,
            amount_paid_cents: 298_800,
            currency: "usd".to_string(),
            description: Some("Enterprise Annual".to_string()),
            hosted_invoice_url: Some("https://invoice.stripe.com/in_1".to_string()),
            period_start: Some(now),
            period_end: Some(now + chrono::Duration::days(365)),
            created_at: now,
        })
        .unwrap();

    assert!(ledger_a
        .claim_webhook_event(BillingWebhookEventRecord {
            event_id: "evt_1".to_string(),
            event_type: "checkout.session.completed".to_string(),
            livemode: true,
            org_id: None,
            outcome: None,
            detail: None,
            processed_at: now,
        })
        .unwrap());
    ledger_a
        .update_webhook_event_outcome(
            "evt_1",
            Some("org_willcruz".to_string()),
            "applied".to_string(),
            Some("enterprise".to_string()),
        )
        .unwrap();

    assert!(ledger_a.drain_d1_mirror(Duration::from_secs(5)).await);

    {
        let db = tables.lock().unwrap();
        assert_eq!(db.orgs.len(), 1);
        assert_eq!(db.users.len(), 1);
        assert_eq!(db.org_billing.len(), 1);
    }

    // Cold-boot a completely fresh ledger (empty memory & empty disk) and hydrate from D1.
    let ledger_b = D1Ledger::new().with_cloudflare_d1(client);
    let hydrated = ledger_b.hydrate_from_remote_d1().await.unwrap();
    assert!(
        hydrated >= 10,
        "expected >=10 hydrated rows, got {hydrated}"
    );

    let user = ledger_b
        .find_user_by_email("willcruzanswers@example.com")
        .expect("user must hydrate from D1");
    assert_eq!(user.account_id, "usr_willcruz");
    assert_eq!(user.password_hash, "scrypt$test$hash");
    assert!(user.legal_consent.is_some());

    let org = ledger_b.get_org("org_willcruz").unwrap();
    assert_eq!(org.tier, AccountTier::Enterprise);
    assert_eq!(org.seat_limit, 250);
    assert!(org.finops_enabled);

    let billing = ledger_b.get_org_billing("org_willcruz").unwrap();
    assert_eq!(billing.plan_tier, AccountTier::Enterprise);
    assert_eq!(
        billing.subscription_status,
        SubscriptionBillingStatus::Active
    );
    assert!(billing.onboarding_completed);

    let sess = ledger_b
        .find_session_by_token_hash("tokhash_sess_1")
        .expect("session must hydrate");
    assert_eq!(sess.session_id, "sess_1");

    let tok = ledger_b
        .find_scoped_token_by_hash("tokhash_pat_1")
        .expect("token must hydrate");
    assert_eq!(tok.bound_seat_id.as_deref(), Some("seat_1"));
    assert_eq!(ledger_b.list_seats("org_willcruz").len(), 1);
    assert_eq!(ledger_b.list_billing_invoices("org_willcruz", 10).len(), 1);
    assert!(ledger_b.get_checkout_session("cs_1").is_some());
}

#[tokio::test]
async fn pre_existing_local_accounts_auto_backfill_to_d1_on_hydrate() {
    let (base_url, tables) = spawn_mock_d1().await;

    // Step 1: Create account & org while D1 mirroring is disabled (local-only WAL).
    let tmp = std::env::temp_dir().join(format!("meowacc_backfill_{}", uuid::Uuid::new_v4()));
    let local_only = D1Ledger::open_local(&tmp).unwrap();
    let now = Utc::now();
    local_only
        .save_org(OrgAccount {
            org_id: "org_preexisting".to_string(),
            name: "Pre-D1 Org".to_string(),
            tier: AccountTier::Native,
            cost_center_code: "PERSONAL".to_string(),
            accounting_category: "R&D".to_string(),
            monthly_budget_usd: 0.0,
            seat_limit: 1,
            finops_enabled: false,
            desk_key_sha256: "desk_hash_pre".to_string(),
            created_at: now,
        })
        .unwrap();
    local_only
        .save_user(UserAccount {
            account_id: "usr_preexisting".to_string(),
            email: "preexisting@example.com".to_string(),
            display_name: "Pre Existing".to_string(),
            password_hash: "scrypt$pre$hash".to_string(),
            role: SeatRole::Owner,
            active_org_id: "org_preexisting".to_string(),
            org_ids: vec!["org_preexisting".to_string()],
            settings: AccountSettings::default(),
            legal_consent: None,
            created_at: now,
            last_login_at: now,
        })
        .unwrap();
    drop(local_only);

    assert_eq!(tables.lock().unwrap().users.len(), 0);

    // Step 2: Re-open with Cloudflare D1 attached & run startup hydration -> auto-backfills missing rows!
    let client = CloudflareD1Client::with_base_url(&base_url, "acct_test", "db_test", "tok_test");
    let connected = D1Ledger::open_local(&tmp)
        .unwrap()
        .with_cloudflare_d1(client.clone());
    connected.hydrate_from_remote_d1().await.unwrap();

    {
        let db = tables.lock().unwrap();
        assert_eq!(db.orgs.len(), 1, "local-only org must auto-backfill to D1");
        assert_eq!(
            db.users.len(),
            1,
            "local-only user must auto-backfill to D1"
        );
    }

    // Step 3: Explicit backfill is idempotent and reports synced count (org + user + checkpoint).
    let synced = connected.backfill_local_state_to_d1().await.unwrap();
    assert_eq!(synced, 3);
    assert_eq!(tables.lock().unwrap().checkpoints.len(), 1);

    let _ = std::fs::remove_dir_all(&tmp);
}

#[tokio::test]
async fn control_plane_manifests_audit_parity_and_hydration_errors_are_visible() {
    let (base_url, tables) = spawn_mock_d1().await;
    let client = CloudflareD1Client::with_base_url(&base_url, "acct_test", "db_test", "tok_test");
    let ledger_a = D1Ledger::new().with_cloudflare_d1(client.clone());

    let now = Utc::now();
    ledger_a
        .upsert_catalog_entry(CatalogEntry {
            catalog: "MA-001".to_string(),
            slug: "heav3ns-code".to_string(),
            name: "HEAV3NS-CODE".to_string(),
            line: "Native workspace".to_string(),
            status: ReleaseStatus::OutNow,
            platform: "macOS 14+".to_string(),
            href: "/code".to_string(),
            field: "#2849bc".to_string(),
            ink: "#f7faff".to_string(),
            icon: "/icon.svg".to_string(),
        })
        .unwrap();
    ledger_a
        .save_manifest_snapshot(ReleaseManifestRecord {
            slug: "heav3ns-code".to_string(),
            tag: "v1.2.3".to_string(),
            version: "1.2.3".to_string(),
            build: 42,
            payload: json!({ "version": "1.2.3" }),
            source: "upstream".to_string(),
            fetched_at: now,
        })
        .unwrap();
    ledger_a
        .record_audit_event(ReleaseAuditEvent {
            id: "raud_1".to_string(),
            slug: "heav3ns-code".to_string(),
            event_type: "manifest_fetch".to_string(),
            detail: "ok".to_string(),
            request_id: "req_1".to_string(),
            created_at: now,
        })
        .unwrap();
    assert!(ledger_a.drain_d1_mirror(Duration::from_secs(5)).await);

    // Canonical kebab-case status is written to catalog_releases.
    assert_eq!(
        tables.lock().unwrap().catalog["heav3ns-code"]["status"],
        json!("out-now")
    );

    // Cold-start hydrate restores catalog, manifest snapshot, and audit log.
    let ledger_b = D1Ledger::new().with_cloudflare_d1(client.clone());
    let hydrated = ledger_b.hydrate_from_remote_d1().await.unwrap();
    assert_eq!(hydrated, 3);
    assert_eq!(
        ledger_b.get_catalog_entry("heav3ns-code").unwrap().status,
        ReleaseStatus::OutNow
    );
    assert_eq!(
        ledger_b
            .get_manifest_snapshot("heav3ns-code")
            .unwrap()
            .version,
        "1.2.3"
    );
    assert_eq!(ledger_b.list_audit_events("heav3ns-code", 10).len(), 1);

    // Parity check confirms 100% sync across all 28 tables.
    let parity = ledger_b.verify_d1_parity().await.unwrap();
    assert!(parity.d1_connected);
    assert!(
        parity.all_in_sync,
        "expected all tables in sync: {parity:?}"
    );
    assert_eq!(parity.mismatched_tables, 0);
    assert_eq!(parity.query_errors, 0);

    // Simulate invisible remote drift (an out-of-band D1 insert) -> parity MUST detect it!
    tables.lock().unwrap().release_audit.insert(
        "raud_out_of_band".to_string(),
        json!({
            "id": "raud_out_of_band",
            "slug": "heav3ns-code",
            "event_type": "manual_sql",
            "detail": "drift",
            "request_id": "req_oob",
            "created_at": now.to_rfc3339(),
        }),
    );
    let drifted = ledger_b.verify_d1_parity().await.unwrap();
    assert!(!drifted.all_in_sync);
    assert_eq!(drifted.mismatched_tables, 1);
    let audit_row = drifted
        .tables
        .iter()
        .find(|t| t.table == "release_audit_log")
        .unwrap();
    assert_eq!(audit_row.local_count, 1);
    assert_eq!(audit_row.remote_count, Some(2));
    assert_eq!(audit_row.delta, Some(1));

    // Inject a D1 query failure during hydration -> MUST surface in persistence_stats!
    tables.lock().unwrap().fail_table_query = Some("user_accounts".to_string());
    let _ = ledger_b.hydrate_from_remote_d1().await.unwrap();
    let stats = ledger_b.persistence_stats();
    assert_eq!(stats.mirror_recovery_status, "degraded_hydration");
    assert!(
        stats
            .last_hydration_errors
            .iter()
            .any(|e| e.contains("user_accounts")),
        "expected user_accounts error in {:?}",
        stats.last_hydration_errors
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn r2_object_store_mirrors_and_read_through_hydrates_via_bridge() {
    type MockR2Bucket = Arc<Mutex<HashMap<String, Vec<u8>>>>;
    let bucket: MockR2Bucket = Arc::new(Mutex::new(HashMap::new()));
    let app =
        Router::new()
            .route(
                "/object/*key",
                get(
                    |State(b): State<MockR2Bucket>, AxumPath(key): AxumPath<String>| async move {
                        match b.lock().unwrap().get(&key).cloned() {
                            Some(bytes) => (StatusCode::OK, bytes),
                            None => (StatusCode::NOT_FOUND, Vec::new()),
                        }
                    },
                )
                .put(
                    |State(b): State<MockR2Bucket>,
                     AxumPath(key): AxumPath<String>,
                     body: Bytes| async move {
                        b.lock().unwrap().insert(key, body.to_vec());
                        StatusCode::OK
                    },
                )
                .delete(
                    |State(b): State<MockR2Bucket>, AxumPath(key): AxumPath<String>| async move {
                        b.lock().unwrap().remove(&key);
                        StatusCode::OK
                    },
                ),
            )
            .with_state(Arc::clone(&bucket));

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let dir_a = std::env::temp_dir().join(format!("meowacc_r2_a_{}", uuid::Uuid::new_v4()));
    let dir_b = std::env::temp_dir().join(format!("meowacc_r2_b_{}", uuid::Uuid::new_v4()));
    let bridge = CloudflareR2BridgeClient::new(format!("http://{addr}"), "test-token");

    let store_a = R2ObjectStore::open_with_cache_limit(&dir_a, 1024 * 1024)
        .unwrap()
        .with_remote_r2(bridge.clone());
    store_a
        .put_bytes("telemetry/shards/shard_001.glxb", b"GLXB_TEST_BYTES")
        .unwrap();
    assert!(store_a.drain_remote_r2(Duration::from_secs(5)));
    assert_eq!(bridge.write_failures(), 0);
    assert_eq!(
        bucket
            .lock()
            .unwrap()
            .get("telemetry/shards/shard_001.glxb")
            .map(Vec::as_slice),
        Some(b"GLXB_TEST_BYTES".as_slice())
    );

    // Cold container with an empty disk reads through from remote R2 bridge and caches locally.
    let store_b = R2ObjectStore::open_with_cache_limit(&dir_b, 1024 * 1024)
        .unwrap()
        .with_remote_r2(bridge);
    let hydrated = store_b
        .get_bytes("telemetry/shards/shard_001.glxb")
        .unwrap()
        .expect("cold R2ObjectStore must read-through hydrate from R2 bridge");
    assert_eq!(hydrated, b"GLXB_TEST_BYTES");
    assert!(dir_b.join("telemetry/shards/shard_001.glxb").is_file());

    // Delete propagates to remote R2 bridge as well.
    assert!(store_b
        .delete_key("telemetry/shards/shard_001.glxb")
        .unwrap());
    assert!(store_b.drain_remote_r2(Duration::from_secs(5)));
    assert!(!bucket
        .lock()
        .unwrap()
        .contains_key("telemetry/shards/shard_001.glxb"));

    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);
}
