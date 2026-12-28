CREATE TABLE IF NOT EXISTS resellers (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    username TEXT NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    slug TEXT NOT NULL UNIQUE,
    balance_minor INTEGER NOT NULL DEFAULT 0,
    max_clients INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'active', -- active | suspended
    totp_secret_enc BLOB NULL,
    totp_enabled INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

ALTER TABLE clients ADD COLUMN reseller_id INTEGER NULL REFERENCES resellers(id) ON DELETE SET NULL;

CREATE TABLE IF NOT EXISTS reseller_sessions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    reseller_id INTEGER NOT NULL REFERENCES resellers(id) ON DELETE CASCADE,
    token_hash TEXT NOT NULL UNIQUE,
    csrf_token TEXT NOT NULL,
    expires_at TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS reseller_domains (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    reseller_id INTEGER NOT NULL REFERENCES resellers(id) ON DELETE CASCADE,
    domain TEXT NOT NULL UNIQUE,
    verified INTEGER NOT NULL DEFAULT 0,
    cert_status TEXT NOT NULL DEFAULT 'pending',
    expires_at TEXT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS branding (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    reseller_id INTEGER NOT NULL UNIQUE REFERENCES resellers(id) ON DELETE CASCADE,
    brand_name TEXT NOT NULL DEFAULT '',
    logo_url TEXT NOT NULL DEFAULT '',
    primary_color TEXT NOT NULL DEFAULT '#2563eb',
    accent_color TEXT NOT NULL DEFAULT '#1e293b',
    start_page_html TEXT NOT NULL DEFAULT '',
    support_url TEXT NOT NULL DEFAULT '',
    announcement TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS plans (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE,
    quota_bytes INTEGER NOT NULL DEFAULT 0,
    duration_secs INTEGER NOT NULL DEFAULT 2592000,
    price_minor INTEGER NOT NULL,
    allowed_cores_json TEXT NOT NULL,
    allowed_inbounds_json TEXT NOT NULL,
    device_limit INTEGER NOT NULL DEFAULT 0,
    visible_to_all INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS reseller_plan_prices (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    reseller_id INTEGER NOT NULL REFERENCES resellers(id) ON DELETE CASCADE,
    plan_id INTEGER NOT NULL REFERENCES plans(id) ON DELETE CASCADE,
    custom_price_minor INTEGER NOT NULL,
    visible INTEGER NOT NULL DEFAULT 1,
    UNIQUE(reseller_id, plan_id)
);

CREATE TABLE IF NOT EXISTS ledger_entries (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    reseller_id INTEGER NOT NULL REFERENCES resellers(id) ON DELETE CASCADE,
    entry_type TEXT NOT NULL, -- topup | purchase | refund | adjust
    amount_minor INTEGER NOT NULL,
    balance_after INTEGER NOT NULL,
    reference_id TEXT NOT NULL DEFAULT '',
    reason TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS purchases (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    reseller_id INTEGER NOT NULL REFERENCES resellers(id) ON DELETE CASCADE,
    plan_id INTEGER NOT NULL REFERENCES plans(id),
    client_id INTEGER NOT NULL REFERENCES clients(id) ON DELETE CASCADE,
    amount_minor INTEGER NOT NULL,
    status TEXT NOT NULL DEFAULT 'completed', -- completed | pending_apply | refunded
    retry_count INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS ton_invoices (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    reseller_id INTEGER NOT NULL REFERENCES resellers(id) ON DELETE CASCADE,
    amount_minor INTEGER NOT NULL,
    amount_nanoton INTEGER NOT NULL,
    memo TEXT NOT NULL UNIQUE,
    wallet_address TEXT NOT NULL,
    is_testnet INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'pending', -- pending | confirmed | expired
    tx_hash TEXT NULL UNIQUE,
    received_nanoton INTEGER NULL,
    locked_usd_rate TEXT NULL,
    created_at TEXT NOT NULL,
    expires_at TEXT NOT NULL,
    confirmed_at TEXT NULL
);

CREATE TABLE IF NOT EXISTS ton_transactions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    tx_hash TEXT NOT NULL UNIQUE,
    lt INTEGER NOT NULL,
    utime INTEGER NOT NULL,
    sender TEXT NOT NULL DEFAULT '',
    amount_nanoton INTEGER NOT NULL,
    memo_raw TEXT NOT NULL DEFAULT '',
    memo_norm TEXT NOT NULL DEFAULT '',
    matched_invoice_id INTEGER NULL REFERENCES ton_invoices(id),
    needs_manual_review INTEGER NOT NULL DEFAULT 0,
    raw_json TEXT NOT NULL,
    created_at TEXT NOT NULL
);
