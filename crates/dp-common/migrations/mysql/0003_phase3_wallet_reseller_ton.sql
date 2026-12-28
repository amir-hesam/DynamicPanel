CREATE TABLE IF NOT EXISTS resellers (
    id BIGINT AUTO_INCREMENT PRIMARY KEY,
    username VARCHAR(128) NOT NULL UNIQUE,
    password_hash VARCHAR(255) NOT NULL,
    slug VARCHAR(64) NOT NULL UNIQUE,
    balance_minor BIGINT NOT NULL DEFAULT 0,
    max_clients INT NOT NULL DEFAULT 0,
    status VARCHAR(32) NOT NULL DEFAULT 'active',
    totp_secret_enc BLOB NULL,
    totp_enabled BOOLEAN NOT NULL DEFAULT FALSE,
    created_at DATETIME(6) NOT NULL,
    updated_at DATETIME(6) NOT NULL
);

ALTER TABLE clients ADD COLUMN reseller_id BIGINT NULL;

CREATE TABLE IF NOT EXISTS reseller_sessions (
    id BIGINT AUTO_INCREMENT PRIMARY KEY,
    reseller_id BIGINT NOT NULL,
    token_hash VARCHAR(128) NOT NULL UNIQUE,
    csrf_token VARCHAR(128) NOT NULL,
    expires_at DATETIME(6) NOT NULL,
    created_at DATETIME(6) NOT NULL,
    CONSTRAINT fk_rs_sess FOREIGN KEY (reseller_id) REFERENCES resellers(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS reseller_domains (
    id BIGINT AUTO_INCREMENT PRIMARY KEY,
    reseller_id BIGINT NOT NULL,
    domain VARCHAR(255) NOT NULL UNIQUE,
    verified BOOLEAN NOT NULL DEFAULT FALSE,
    cert_status VARCHAR(32) NOT NULL DEFAULT 'pending',
    expires_at DATETIME(6) NULL,
    created_at DATETIME(6) NOT NULL,
    CONSTRAINT fk_rs_dom FOREIGN KEY (reseller_id) REFERENCES resellers(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS branding (
    id BIGINT AUTO_INCREMENT PRIMARY KEY,
    reseller_id BIGINT NOT NULL UNIQUE,
    brand_name VARCHAR(255) NOT NULL DEFAULT '',
    logo_url TEXT NOT NULL,
    primary_color VARCHAR(32) NOT NULL DEFAULT '#2563eb',
    accent_color VARCHAR(32) NOT NULL DEFAULT '#1e293b',
    start_page_html LONGTEXT NOT NULL,
    support_url TEXT NOT NULL,
    announcement TEXT NOT NULL,
    updated_at DATETIME(6) NOT NULL,
    CONSTRAINT fk_rs_brand FOREIGN KEY (reseller_id) REFERENCES resellers(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS plans (
    id BIGINT AUTO_INCREMENT PRIMARY KEY,
    name VARCHAR(128) NOT NULL UNIQUE,
    quota_bytes BIGINT NOT NULL DEFAULT 0,
    duration_secs BIGINT NOT NULL DEFAULT 2592000,
    price_minor BIGINT NOT NULL,
    allowed_cores_json TEXT NOT NULL,
    allowed_inbounds_json TEXT NOT NULL,
    device_limit INT NOT NULL DEFAULT 0,
    visible_to_all BOOLEAN NOT NULL DEFAULT TRUE,
    created_at DATETIME(6) NOT NULL
);

CREATE TABLE IF NOT EXISTS reseller_plan_prices (
    id BIGINT AUTO_INCREMENT PRIMARY KEY,
    reseller_id BIGINT NOT NULL,
    plan_id BIGINT NOT NULL,
    custom_price_minor BIGINT NOT NULL,
    visible BOOLEAN NOT NULL DEFAULT TRUE,
    UNIQUE KEY uq_rs_plan (reseller_id, plan_id),
    CONSTRAINT fk_rpp_rs FOREIGN KEY (reseller_id) REFERENCES resellers(id) ON DELETE CASCADE,
    CONSTRAINT fk_rpp_pl FOREIGN KEY (plan_id) REFERENCES plans(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS ledger_entries (
    id BIGINT AUTO_INCREMENT PRIMARY KEY,
    reseller_id BIGINT NOT NULL,
    entry_type VARCHAR(32) NOT NULL,
    amount_minor BIGINT NOT NULL,
    balance_after BIGINT NOT NULL,
    reference_id VARCHAR(128) NOT NULL DEFAULT '',
    reason TEXT NOT NULL,
    created_at DATETIME(6) NOT NULL,
    CONSTRAINT fk_ledger_rs FOREIGN KEY (reseller_id) REFERENCES resellers(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS purchases (
    id BIGINT AUTO_INCREMENT PRIMARY KEY,
    reseller_id BIGINT NOT NULL,
    plan_id BIGINT NOT NULL,
    client_id BIGINT NOT NULL,
    amount_minor BIGINT NOT NULL,
    status VARCHAR(32) NOT NULL DEFAULT 'completed',
    retry_count INT NOT NULL DEFAULT 0,
    created_at DATETIME(6) NOT NULL,
    CONSTRAINT fk_purch_rs FOREIGN KEY (reseller_id) REFERENCES resellers(id) ON DELETE CASCADE,
    CONSTRAINT fk_purch_pl FOREIGN KEY (plan_id) REFERENCES plans(id),
    CONSTRAINT fk_purch_cl FOREIGN KEY (client_id) REFERENCES clients(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS ton_invoices (
    id BIGINT AUTO_INCREMENT PRIMARY KEY,
    reseller_id BIGINT NOT NULL,
    amount_minor BIGINT NOT NULL,
    amount_nanoton BIGINT NOT NULL,
    memo VARCHAR(32) NOT NULL UNIQUE,
    wallet_address VARCHAR(128) NOT NULL,
    is_testnet BOOLEAN NOT NULL DEFAULT FALSE,
    status VARCHAR(32) NOT NULL DEFAULT 'pending',
    tx_hash VARCHAR(128) NULL UNIQUE,
    received_nanoton BIGINT NULL,
    locked_usd_rate VARCHAR(64) NULL,
    created_at DATETIME(6) NOT NULL,
    expires_at DATETIME(6) NOT NULL,
    confirmed_at DATETIME(6) NULL,
    CONSTRAINT fk_inv_rs FOREIGN KEY (reseller_id) REFERENCES resellers(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS ton_transactions (
    id BIGINT AUTO_INCREMENT PRIMARY KEY,
    tx_hash VARCHAR(128) NOT NULL UNIQUE,
    lt BIGINT NOT NULL,
    utime BIGINT NOT NULL,
    sender VARCHAR(128) NOT NULL DEFAULT '',
    amount_nanoton BIGINT NOT NULL,
    memo_raw TEXT NOT NULL,
    memo_norm VARCHAR(128) NOT NULL,
    matched_invoice_id BIGINT NULL,
    needs_manual_review BOOLEAN NOT NULL DEFAULT FALSE,
    raw_json LONGTEXT NOT NULL,
    created_at DATETIME(6) NOT NULL
);
