-- [LAYER: INFRASTRUCTURE]
-- Cloudflare D1 migration: Subscription billing, Stripe Checkout sessions, invoices, and webhook deduplication.

CREATE TABLE IF NOT EXISTS org_billing (
    org_id TEXT PRIMARY KEY,
    stripe_customer_id TEXT,
    stripe_subscription_id TEXT,
    stripe_price_id TEXT,
    plan_tier TEXT NOT NULL DEFAULT 'solo',
    billing_interval TEXT NOT NULL DEFAULT 'monthly',
    subscription_status TEXT NOT NULL DEFAULT 'free',
    current_period_end TEXT,
    cancel_at_period_end INTEGER NOT NULL DEFAULT 0,
    promo_code TEXT,
    onboarding_completed INTEGER NOT NULL DEFAULT 0,
    archetype TEXT,
    last_event_created INTEGER,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (org_id) REFERENCES org_accounts(org_id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_org_billing_customer
    ON org_billing(stripe_customer_id);
CREATE INDEX IF NOT EXISTS idx_org_billing_subscription
    ON org_billing(stripe_subscription_id);

CREATE TABLE IF NOT EXISTS billing_checkout_sessions (
    session_id TEXT PRIMARY KEY,
    org_id TEXT NOT NULL,
    target_tier TEXT NOT NULL,
    billing_interval TEXT NOT NULL,
    promo_code TEXT,
    base_amount_cents INTEGER NOT NULL,
    discount_cents INTEGER NOT NULL DEFAULT 0,
    final_amount_cents INTEGER NOT NULL,
    currency TEXT NOT NULL DEFAULT 'usd',
    mode TEXT NOT NULL DEFAULT 'simulated',
    status TEXT NOT NULL DEFAULT 'open',
    checkout_url TEXT NOT NULL,
    success_url TEXT NOT NULL,
    cancel_url TEXT NOT NULL,
    created_at TEXT NOT NULL,
    completed_at TEXT,
    FOREIGN KEY (org_id) REFERENCES org_accounts(org_id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_billing_checkout_org
    ON billing_checkout_sessions(org_id, created_at DESC);

CREATE TABLE IF NOT EXISTS billing_invoices (
    invoice_id TEXT PRIMARY KEY,
    org_id TEXT NOT NULL,
    stripe_subscription_id TEXT,
    plan_tier TEXT NOT NULL,
    billing_interval TEXT NOT NULL,
    status TEXT NOT NULL,
    amount_due_cents INTEGER NOT NULL,
    amount_paid_cents INTEGER NOT NULL,
    currency TEXT NOT NULL DEFAULT 'usd',
    description TEXT,
    hosted_invoice_url TEXT,
    period_start TEXT,
    period_end TEXT,
    created_at TEXT NOT NULL,
    FOREIGN KEY (org_id) REFERENCES org_accounts(org_id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_billing_invoices_org
    ON billing_invoices(org_id, created_at DESC);

CREATE TABLE IF NOT EXISTS billing_webhook_events (
    event_id TEXT PRIMARY KEY,
    event_type TEXT NOT NULL,
    livemode INTEGER NOT NULL DEFAULT 0,
    processed_at TEXT NOT NULL
);
