CREATE TABLE IF NOT EXISTS inbounds (
    id BIGINT AUTO_INCREMENT PRIMARY KEY,
    node_id BIGINT NOT NULL,
    tag VARCHAR(128) NOT NULL UNIQUE,
    core VARCHAR(32) NOT NULL,
    protocol VARCHAR(64) NOT NULL,
    listen VARCHAR(128) NOT NULL,
    port INT NOT NULL,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    settings_json LONGTEXT NOT NULL,
    raw_config LONGTEXT NULL,
    created_at DATETIME(6) NOT NULL,
    updated_at DATETIME(6) NOT NULL,
    CONSTRAINT fk_inbounds_node FOREIGN KEY (node_id) REFERENCES nodes(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS clients (
    id BIGINT AUTO_INCREMENT PRIMARY KEY,
    username VARCHAR(128) NOT NULL UNIQUE,
    password_hash VARCHAR(255) NOT NULL,
    sub_token VARCHAR(128) NOT NULL UNIQUE,
    status VARCHAR(32) NOT NULL DEFAULT 'active',
    quota_bytes BIGINT NOT NULL DEFAULT 0,
    used_bytes BIGINT NOT NULL DEFAULT 0,
    expires_at DATETIME(6) NULL,
    hold_duration_secs BIGINT NULL,
    device_limit INT NOT NULL DEFAULT 0,
    reset_period VARCHAR(32) NOT NULL DEFAULT 'none',
    last_reset_at DATETIME(6) NULL,
    note TEXT NOT NULL,
    created_at DATETIME(6) NOT NULL,
    updated_at DATETIME(6) NOT NULL
);

CREATE TABLE IF NOT EXISTS client_credentials (
    id BIGINT AUTO_INCREMENT PRIMARY KEY,
    client_id BIGINT NOT NULL,
    core VARCHAR(32) NOT NULL,
    cred_json LONGTEXT NOT NULL,
    UNIQUE KEY uq_cred (client_id, core),
    CONSTRAINT fk_cred_client FOREIGN KEY (client_id) REFERENCES clients(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS usage_records (
    id BIGINT AUTO_INCREMENT PRIMARY KEY,
    client_id BIGINT NOT NULL,
    node_id BIGINT NOT NULL,
    core VARCHAR(32) NOT NULL,
    last_raw_total BIGINT NOT NULL DEFAULT 0,
    total_delta BIGINT NOT NULL DEFAULT 0,
    updated_at DATETIME(6) NOT NULL,
    UNIQUE KEY uq_usage (client_id, node_id, core),
    CONSTRAINT fk_usage_client FOREIGN KEY (client_id) REFERENCES clients(id) ON DELETE CASCADE,
    CONSTRAINT fk_usage_node FOREIGN KEY (node_id) REFERENCES nodes(id) ON DELETE CASCADE
);
