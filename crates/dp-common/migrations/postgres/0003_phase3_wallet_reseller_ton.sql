CREATE TABLE IF NOT EXISTS resellers (
    id BIGSERIAL PRIMARY KEY,
    username TEXT NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    slug TEXT NOT NULL UNIQUE,
    balance_minor BIGINT NOT NULL DEFAULT 0,
    max_clients INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'active',
    totp_secret_enc BYTEA NULL,
    totp_enabled BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL
);

ALTER TABLE clients ADD COLUMN IF NOT EXISTS reseller_id BIGINT NULL REFERENCES resellers(id) ON DELETE SET NULL;

CREATE TABLE IF NOT EXISTS reseller_sessions (
    id BIGSERIAL PRIMARY KEY,
    reseller_id BIGINT NOT NULL REFERENCES resellers(id) ON DELETE CASCADE,
    token_hash TEXT NOT NULL UNIQUE,
    csrf_token TEXT NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE IF NOT EXISTS reseller_domains (
    id BIGSERIAL PRIMARY KEY,
    reseller_id BIGINT NOT NULL REFERENCES resellers(id) ON DELETE CASCADE,
    domain TEXT NOT NULL UNIQUE,
    verified BOOLEAN NOT NULL DEFAULT FALSE,
    cert_status TEXT NOT NULL DEFAULT 'pending',
    expires_at TIMESTAMPTZ NULL,
    created_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE IF NOT EXISTS branding (
    id BIGSERIAL PRIMARY KEY,
    reseller_id BIGINT NOT NULL UNIQUE REFERENCES resellers(id) ON DELETE CASCADE,
    brand_name TEXT NOT NULL DEFAULT '',
    logo_url TEXT NOT NULL DEFAULT '',
    primary_color TEXT NOT NULL DEFAULT '#2563eb',
    accent_color TEXT NOT NULL DEFAULT '#1e293b',
    start_page_html TEXT NOT NULL DEFAULT '',
    support_url TEXT NOT NULL DEFAULT '',
    announcement TEXT NOT NULL DEFAULT '',
    updated_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE IF NOT EXISTS plans (
    id BIGSERIAL PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    quota_bytes BIGINT NOT NULL DEFAULT 0,
    duration_secs BIGINT NOT NULL DEFAULT 2592000,
    price_minor BIGINT NOT NULL,
    allowed_cores_json TEXT NOT NULL,
    allowed_inbounds_json TEXT NOT NULL,
    device_limit INTEGER NOT NULL DEFAULT 0,
    visible_to_all BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE IF NOT EXISTS reseller_plan_prices (
    id BIGSERIAL PRIMARY KEY,
    reseller_id BIGINT NOT NULL REFERENCES resellers(id) ON DELETE CASCADE,
    plan_id BIGINT NOT NULL REFERENCES plans(id) ON DELETE CASCADE,
    custom_price_minor BIGINT NOT NULL,
    visible BOOLEAN NOT NULL DEFAULT TRUE,
    UNIQUE(reseller_id, plan_id)
);

CREATE TABLE IF NOT EXISTS ledger_entries (
    id BIGSERIAL PRIMARY KEY,
    reseller_id BIGINT NOT NULL REFERENCES resellers(id) ON DELETE CASCADE,
    entry_type TEXT NOT NULL,
    amount_minor BIGINT NOT NULL,
    balance_after BIGINT NOT NULL,
    reference_id TEXT NOT NULL DEFAULT '',
    reason TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE IF NOT EXISTS purchases (
    id BIGSERIAL PRIMARY KEY,
    reseller_id BIGINT NOT NULL REFERENCES resellers(id) ON DELETE CASCADE,
    plan_id BIGINT NOT NULL REFERENCES plans(id),
    client_id BIGINT NOT NULL REFERENCES clients(id) ON DELETE CASCADE,
    amount_minor BIGINT NOT NULL,
    status TEXT NOT NULL DEFAULT 'completed',
    retry_count INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE IF NOT EXISTS ton_invoices (
    id BIGSERIAL PRIMARY KEY,
    reseller_id BIGINT NOT NULL REFERENCES resellers(id) ON DELETE CASCADE,
    amount_minor BIGINT NOT NULL,
    amount_nanoton BIGINT NOT NULL,
    memo TEXT NOT NULL UNIQUE,
    wallet_address TEXT NOT NULL,
    is_testnet BOOLEAN NOT NULL DEFAULT FALSE,
    status TEXT NOT NULL DEFAULT 'pending',
    tx_hash TEXT NULL UNIQUE,
    received_nanoton BIGINT NULL,
    locked_usd_rate TEXT NULL,
    created_at TIMESTAMPTZ NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    confirmed_at TIMESTAMPTZ NULL
);

CREATE TABLE IF NOT EXISTS ton_transactions (
    id BIGSERIAL PRIMARY KEY,
    tx_hash TEXT NOT NULL UNIQUE,
    lt BIGINT NOT NULL,
    utime BIGINT NOT NULL,
    sender TEXT NOT NULL DEFAULT '',
    amount_nanoton BIGINT NOT NULL,
    memo_raw TEXT NOT NULL DEFAULT '',
    memo_norm TEXT NOT NULL DEFAULT '',
    matched_invoice_id BIGINT NULL REFERENCES ton_invoices(id),
    needs_manual_review BOOLEAN NOT NULL DEFAULT FALSE,
    raw_json TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL
);
