CREATE TABLE IF NOT EXISTS inbounds (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    node_id INTEGER NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
    tag TEXT NOT NULL UNIQUE,
    core TEXT NOT NULL, -- xray | wireguard | sudoku_v1 | sudoku_v2
    protocol TEXT NOT NULL,
    listen TEXT NOT NULL,
    port INTEGER NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    settings_json TEXT NOT NULL,
    raw_config TEXT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS clients (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    username TEXT NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    sub_token TEXT NOT NULL UNIQUE,
    status TEXT NOT NULL DEFAULT 'active', -- active | disabled | limited | expired | on_hold
    quota_bytes INTEGER NOT NULL DEFAULT 0, -- 0 = unlimited
    used_bytes INTEGER NOT NULL DEFAULT 0,
    expires_at TEXT NULL,
    hold_duration_secs INTEGER NULL,
    device_limit INTEGER NOT NULL DEFAULT 0,
    reset_period TEXT NOT NULL DEFAULT 'none', -- none | daily | weekly | monthly
    last_reset_at TEXT NULL,
    note TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS client_credentials (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    client_id INTEGER NOT NULL REFERENCES clients(id) ON DELETE CASCADE,
    core TEXT NOT NULL,
    cred_json TEXT NOT NULL,
    UNIQUE(client_id, core)
);

CREATE TABLE IF NOT EXISTS usage_records (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    client_id INTEGER NOT NULL REFERENCES clients(id) ON DELETE CASCADE,
    node_id INTEGER NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
    core TEXT NOT NULL,
    last_raw_total INTEGER NOT NULL DEFAULT 0,
    total_delta INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL,
    UNIQUE(client_id, node_id, core)
);
