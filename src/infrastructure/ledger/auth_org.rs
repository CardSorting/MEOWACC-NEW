// [LAYER: INFRASTRUCTURE]
//! Organization, team seat, user account, session, scoped API token, and billing
//! persistence operations for `D1Ledger`.

use crate::domain::{
    BillingCheckoutSession, BillingInvoiceRecord, BillingWebhookEventRecord, OrgAccount,
    OrgAuditEntry, OrgBillingRecord, ScopedApiToken, StoredOrgAccount, StoredUserAccount,
    StudioError, TeamSeat, UserAccount, UserSession,
};
use crate::infrastructure::ledger::state::{D1Ledger, LedgerWalEntry};
use crate::infrastructure::ledger_auth_sql::{
    sql_claim_webhook_event, sql_record_org_audit, sql_release_webhook_claim,
    sql_revoke_scoped_token, sql_revoke_session, sql_save_billing_invoice,
    sql_save_checkout_session, sql_save_org, sql_save_org_billing, sql_save_scoped_token,
    sql_save_seat, sql_save_session, sql_save_user, sql_update_webhook_outcome,
};
use crate::plumbing::constant_time_eq;

impl D1Ledger {
    pub(crate) fn save_org_inner(&self, org: OrgAccount) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        let stored = StoredOrgAccount::from(org);
        let mirror = vec![sql_save_org(&stored)];
        guard.orgs.insert(stored.org_id.clone(), stored.clone());
        self.commit_wal_and_mirror(&mut guard, LedgerWalEntry::SaveOrg { org: stored }, mirror)
    }

    pub(crate) fn get_org_inner(&self, org_id: &str) -> Result<OrgAccount, StudioError> {
        let guard = self.state.read();
        guard
            .orgs
            .get(org_id)
            .cloned()
            .map(OrgAccount::from)
            .ok_or_else(|| StudioError::NotFound(format!("organization '{org_id}' not found")))
    }

    pub(crate) fn find_org_by_desk_key_hash_inner(&self, sha256_hex: &str) -> Option<OrgAccount> {
        let guard = self.state.read();
        guard
            .orgs
            .values()
            .find(|o| constant_time_eq(o.desk_key_sha256.as_bytes(), sha256_hex.as_bytes()))
            .cloned()
            .map(OrgAccount::from)
    }

    pub(crate) fn list_orgs_inner(&self) -> Vec<OrgAccount> {
        let guard = self.state.read();
        let mut orgs: Vec<OrgAccount> =
            guard.orgs.values().cloned().map(OrgAccount::from).collect();
        orgs.sort_by(|a, b| a.created_at.cmp(&b.created_at));
        orgs
    }

    pub(crate) fn save_seat_inner(&self, seat: TeamSeat) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        let mirror = vec![sql_save_seat(&seat)];
        guard.seats.insert(seat.seat_id.clone(), seat.clone());
        self.commit_wal_and_mirror(&mut guard, LedgerWalEntry::SaveSeat { seat }, mirror)
    }

    pub(crate) fn get_seat_inner(
        &self,
        org_id: &str,
        seat_id: &str,
    ) -> Result<TeamSeat, StudioError> {
        let guard = self.state.read();
        guard
            .seats
            .get(seat_id)
            .filter(|s| s.org_id == org_id)
            .cloned()
            .ok_or_else(|| {
                StudioError::NotFound(format!("seat '{seat_id}' not found in org '{org_id}'"))
            })
    }

    pub(crate) fn list_seats_inner(&self, org_id: &str) -> Vec<TeamSeat> {
        let guard = self.state.read();
        let mut seats: Vec<TeamSeat> = guard
            .seats
            .values()
            .filter(|s| s.org_id == org_id)
            .cloned()
            .collect();
        seats.sort_by(|a, b| a.created_at.cmp(&b.created_at));
        seats
    }

    pub(crate) fn record_org_audit_inner(&self, entry: OrgAuditEntry) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        let mirror = vec![sql_record_org_audit(&entry)];
        guard.org_audit_log.push(entry.clone());
        if guard.org_audit_log.len() > 5000 {
            let drain = guard.org_audit_log.len() - 5000;
            guard.org_audit_log.drain(0..drain);
        }
        self.commit_wal_and_mirror(&mut guard, LedgerWalEntry::RecordOrgAudit { entry }, mirror)
    }

    pub(crate) fn list_org_audit_inner(&self, org_id: &str, limit: usize) -> Vec<OrgAuditEntry> {
        let guard = self.state.read();
        guard
            .org_audit_log
            .iter()
            .rev()
            .filter(|e| e.org_id == org_id)
            .take(limit.max(1))
            .cloned()
            .collect()
    }

    pub(crate) fn save_user_inner(&self, user: UserAccount) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        let stored = StoredUserAccount::from(user);
        let mirror = vec![sql_save_user(&stored)];
        guard
            .users
            .insert(stored.account_id.clone(), stored.clone());
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::SaveUser { user: stored },
            mirror,
        )
    }

    pub(crate) fn get_user_inner(&self, account_id: &str) -> Result<UserAccount, StudioError> {
        let guard = self.state.read();
        guard
            .users
            .get(account_id)
            .cloned()
            .map(UserAccount::from)
            .ok_or_else(|| StudioError::NotFound(format!("account '{account_id}' not found")))
    }

    pub(crate) fn find_user_by_email_inner(&self, email_lower: &str) -> Option<UserAccount> {
        let guard = self.state.read();
        guard
            .users
            .values()
            .find(|u| u.email.eq_ignore_ascii_case(email_lower))
            .cloned()
            .map(UserAccount::from)
    }

    pub(crate) fn save_session_inner(&self, session: UserSession) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        let mirror = vec![sql_save_session(&session)];
        guard
            .sessions
            .insert(session.session_id.clone(), session.clone());
        self.commit_wal_and_mirror(&mut guard, LedgerWalEntry::SaveSession { session }, mirror)
    }

    pub(crate) fn find_session_by_token_hash_inner(&self, sha256_hex: &str) -> Option<UserSession> {
        let guard = self.state.read();
        guard
            .sessions
            .values()
            .find(|s| constant_time_eq(s.token_hash.as_bytes(), sha256_hex.as_bytes()))
            .cloned()
    }

    pub(crate) fn list_user_sessions_inner(&self, account_id: &str) -> Vec<UserSession> {
        let guard = self.state.read();
        let mut list: Vec<UserSession> = guard
            .sessions
            .values()
            .filter(|s| s.account_id == account_id)
            .cloned()
            .collect();
        list.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        list
    }

    pub(crate) fn revoke_session_inner(
        &self,
        account_id: &str,
        session_id: &str,
    ) -> Result<bool, StudioError> {
        let mut guard = self.state.write();
        if let Some(sess) = guard.sessions.get_mut(session_id) {
            if sess.account_id == account_id {
                let now = chrono::Utc::now();
                sess.revoked_at = Some(now);
                let mirror = vec![sql_revoke_session(account_id, session_id, now)];
                self.commit_wal_and_mirror(
                    &mut guard,
                    LedgerWalEntry::RevokeSession {
                        account_id: account_id.to_string(),
                        session_id: session_id.to_string(),
                        revoked_at: now,
                    },
                    mirror,
                )?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub(crate) fn save_scoped_token_inner(&self, token: ScopedApiToken) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        let mirror = vec![sql_save_scoped_token(&token)];
        guard
            .scoped_tokens
            .insert(token.token_id.clone(), token.clone());
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::SaveScopedToken { token },
            mirror,
        )
    }

    pub(crate) fn find_scoped_token_by_hash_inner(
        &self,
        sha256_hex: &str,
    ) -> Option<ScopedApiToken> {
        let guard = self.state.read();
        guard
            .scoped_tokens
            .values()
            .find(|t| constant_time_eq(t.token_hash.as_bytes(), sha256_hex.as_bytes()))
            .cloned()
    }

    pub(crate) fn list_scoped_tokens_inner(&self, org_id: &str) -> Vec<ScopedApiToken> {
        let guard = self.state.read();
        let mut list: Vec<ScopedApiToken> = guard
            .scoped_tokens
            .values()
            .filter(|t| t.org_id == org_id)
            .cloned()
            .collect();
        list.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        list
    }

    pub(crate) fn revoke_scoped_token_inner(
        &self,
        org_id: &str,
        token_id: &str,
    ) -> Result<bool, StudioError> {
        let mut guard = self.state.write();
        if let Some(tok) = guard.scoped_tokens.get_mut(token_id) {
            if tok.org_id == org_id {
                let now = chrono::Utc::now();
                tok.revoked_at = Some(now);
                let mirror = vec![sql_revoke_scoped_token(org_id, token_id, now)];
                self.commit_wal_and_mirror(
                    &mut guard,
                    LedgerWalEntry::RevokeScopedToken {
                        org_id: org_id.to_string(),
                        token_id: token_id.to_string(),
                        revoked_at: now,
                    },
                    mirror,
                )?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub(crate) fn save_org_billing_inner(
        &self,
        record: OrgBillingRecord,
    ) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        let mirror = vec![sql_save_org_billing(&record)];
        guard
            .org_billing
            .insert(record.org_id.clone(), record.clone());
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::SaveOrgBilling { record },
            mirror,
        )
    }

    pub(crate) fn get_org_billing_inner(&self, org_id: &str) -> Option<OrgBillingRecord> {
        let guard = self.state.read();
        guard.org_billing.get(org_id).cloned()
    }

    pub(crate) fn list_all_org_billing_inner(&self) -> Vec<OrgBillingRecord> {
        let guard = self.state.read();
        guard.org_billing.values().cloned().collect()
    }

    pub(crate) fn find_org_billing_by_customer_inner(
        &self,
        customer_id: &str,
    ) -> Option<OrgBillingRecord> {
        let guard = self.state.read();
        guard
            .org_billing
            .values()
            .find(|r| r.stripe_customer_id.as_deref() == Some(customer_id))
            .cloned()
    }

    pub(crate) fn find_org_billing_by_subscription_inner(
        &self,
        subscription_id: &str,
    ) -> Option<OrgBillingRecord> {
        let guard = self.state.read();
        guard
            .org_billing
            .values()
            .find(|r| r.stripe_subscription_id.as_deref() == Some(subscription_id))
            .cloned()
    }

    pub(crate) fn save_checkout_session_inner(
        &self,
        session: BillingCheckoutSession,
    ) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        let mirror = vec![sql_save_checkout_session(&session)];
        guard
            .checkout_sessions
            .insert(session.session_id.clone(), session.clone());
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::SaveCheckoutSession { session },
            mirror,
        )
    }

    pub(crate) fn get_checkout_session_inner(
        &self,
        session_id: &str,
    ) -> Option<BillingCheckoutSession> {
        let guard = self.state.read();
        guard.checkout_sessions.get(session_id).cloned()
    }

    pub(crate) fn save_billing_invoice_inner(
        &self,
        invoice: BillingInvoiceRecord,
    ) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        let list = guard
            .billing_invoices
            .entry(invoice.org_id.clone())
            .or_default();
        list.retain(|existing| existing.invoice_id != invoice.invoice_id);
        list.insert(0, invoice.clone());
        list.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        if list.len() > 100 {
            list.truncate(100);
        }
        let mirror = vec![sql_save_billing_invoice(&invoice)];
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::SaveBillingInvoice { invoice },
            mirror,
        )
    }

    pub(crate) fn list_billing_invoices_inner(
        &self,
        org_id: &str,
        limit: usize,
    ) -> Vec<BillingInvoiceRecord> {
        let guard = self.state.read();
        guard
            .billing_invoices
            .get(org_id)
            .map(|list| list.iter().take(limit.clamp(1, 100)).cloned().collect())
            .unwrap_or_default()
    }

    pub(crate) fn claim_webhook_event_inner(
        &self,
        event: BillingWebhookEventRecord,
    ) -> Result<bool, StudioError> {
        let mut guard = self.state.write();
        if guard.webhook_events.contains_key(&event.event_id) {
            return Ok(false);
        }
        let mirror = vec![sql_claim_webhook_event(&event)];
        guard
            .webhook_events
            .insert(event.event_id.clone(), event.clone());
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::ClaimWebhookEvent { event },
            mirror,
        )?;
        Ok(true)
    }

    pub(crate) fn release_webhook_event_claim_inner(
        &self,
        event_id: &str,
    ) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        if guard.webhook_events.remove(event_id).is_some() {
            let mirror = vec![sql_release_webhook_claim(event_id)];
            self.commit_wal_and_mirror(
                &mut guard,
                LedgerWalEntry::ReleaseWebhookClaim {
                    event_id: event_id.to_string(),
                },
                mirror,
            )?;
        }
        Ok(())
    }

    pub(crate) fn update_webhook_event_outcome_inner(
        &self,
        event_id: &str,
        org_id: Option<String>,
        outcome: String,
        detail: Option<String>,
    ) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        if let Some(rec) = guard.webhook_events.get_mut(event_id) {
            rec.org_id = org_id.clone();
            rec.outcome = Some(outcome.clone());
            rec.detail = detail.clone();
            let mirror = vec![sql_update_webhook_outcome(
                event_id,
                org_id.as_deref(),
                &outcome,
                detail.as_deref(),
            )];
            self.commit_wal_and_mirror(
                &mut guard,
                LedgerWalEntry::UpdateWebhookOutcome {
                    event_id: event_id.to_string(),
                    org_id,
                    outcome,
                    detail,
                },
                mirror,
            )?;
        }
        Ok(())
    }

    pub(crate) fn list_webhook_events_inner(
        &self,
        org_id: Option<&str>,
        limit: usize,
    ) -> Vec<BillingWebhookEventRecord> {
        let guard = self.state.read();
        let mut items: Vec<BillingWebhookEventRecord> = guard
            .webhook_events
            .values()
            .filter(|ev| match org_id {
                Some(oid) => ev.org_id.as_deref() == Some(oid),
                None => true,
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| b.processed_at.cmp(&a.processed_at));
        items.truncate(limit.clamp(1, 200));
        items
    }
}
