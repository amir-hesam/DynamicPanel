CREATE TABLE IF NOT EXISTS inbounds (
    id BIGSERIAL PRIMARY KEY,
    node_id BIGINT NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
    tag TEXT NOT NULL UNIQUE,
    core TEXT NOT NULL,
    protocol TEXT NOT NULL,
    listen TEXT NOT NULL,
    port INTEGER NOT NULL,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    settings_json TEXT NOT NULL,
    raw_config TEXT NULL,
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE IF NOT EXISTS clients (
    id BIGSERIAL PRIMARY KEY,
    username TEXT NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    sub_token TEXT NOT NULL UNIQUE,
    status TEXT NOT NULL DEFAULT 'active',
    quota_bytes BIGINT NOT NULL DEFAULT 0,
    used_bytes BIGINT NOT NULL DEFAULT 0,
    expires_at TIMESTAMPTZ NULL,
    hold_duration_secs BIGINT NULL,
    device_limit INTEGER NOT NULL DEFAULT 0,
    reset_period TEXT NOT NULL DEFAULT 'none',
    last_reset_at TIMESTAMPTZ NULL,
    note TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE IF NOT EXISTS client_credentials (
    id BIGSERIAL PRIMARY KEY,
    client_id BIGINT NOT NULL REFERENCES clients(id) ON DELETE CASCADE,
    core TEXT NOT NULL,
    cred_json TEXT NOT NULL,
    UNIQUE(client_id, core)
);

CREATE TABLE IF NOT EXISTS usage_records (
    id BIGSERIAL PRIMARY KEY,
    client_id BIGINT NOT NULL REFERENCES clients(id) ON DELETE CASCADE,
    node_id BIGINT NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
    core TEXT NOT NULL,
    last_raw_total BIGINT NOT NULL DEFAULT 0,
    total_delta BIGINT NOT NULL DEFAULT 0,
    updated_at TIMESTAMPTZ NOT NULL,
    UNIQUE(client_id, node_id, core)
);
