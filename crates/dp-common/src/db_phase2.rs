use crate::db::Database;
use crate::models::{ClientCredentialRow, ClientRow, ClientStatus, InboundRow};
use anyhow::{anyhow, Result};
use chrono::{DateTime, Duration, Utc};
use sqlx::Row;

fn parse_dt(s: &str) -> Result<DateTime<Utc>> {
    Ok(DateTime::parse_from_rfc3339(s)?.with_timezone(&Utc))
}

impl Database {
    pub async fn get_local_node_id(&self) -> Result<i64> {
        match self {
            Self::Sqlite(p) => {
                let r = sqlx::query("SELECT id FROM nodes WHERE is_local = 1 LIMIT 1")
                    .fetch_one(p)
                    .await?;
                Ok(r.try_get("id")?)
            }
            Self::Postgres(p) => {
                let r = sqlx::query("SELECT id FROM nodes WHERE is_local = TRUE LIMIT 1")
                    .fetch_one(p)
                    .await?;
                Ok(r.try_get("id")?)
            }
            Self::Mysql(p) => {
                let r = sqlx::query("SELECT id FROM nodes WHERE is_local = TRUE LIMIT 1")
                    .fetch_one(p)
                    .await?;
                Ok(r.try_get("id")?)
            }
        }
    }

    pub async fn create_inbound(
        &self,
        node_id: i64,
        tag: &str,
        core: &str,
        protocol: &str,
        listen: &str,
        port: i32,
        enabled: bool,
        settings_json: &str,
        raw_config: Option<&str>,
    ) -> Result<i64> {
        let now = Utc::now();
        match self {
            Self::Sqlite(p) => {
                let r = sqlx::query(
                    "INSERT INTO inbounds (node_id, tag, core, protocol, listen, port, enabled, settings_json, raw_config, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                )
                .bind(node_id)
                .bind(tag)
                .bind(core)
                .bind(protocol)
                .bind(listen)
                .bind(port)
                .bind(if enabled { 1i64 } else { 0i64 })
                .bind(settings_json)
                .bind(raw_config)
                .bind(now.to_rfc3339())
                .bind(now.to_rfc3339())
                .execute(p)
                .await?;
                Ok(r.last_insert_rowid())
            }
            Self::Postgres(p) => {
                let r = sqlx::query(
                    "INSERT INTO inbounds (node_id, tag, core, protocol, listen, port, enabled, settings_json, raw_config, created_at, updated_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11) RETURNING id",
                )
                .bind(node_id)
                .bind(tag)
                .bind(core)
                .bind(protocol)
                .bind(listen)
                .bind(port)
                .bind(enabled)
                .bind(settings_json)
                .bind(raw_config)
                .bind(now)
                .bind(now)
                .fetch_one(p)
                .await?;
                Ok(r.try_get("id")?)
            }
            Self::Mysql(p) => {
                let r = sqlx::query(
                    "INSERT INTO inbounds (node_id, tag, core, protocol, listen, port, enabled, settings_json, raw_config, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                )
                .bind(node_id)
                .bind(tag)
                .bind(core)
                .bind(protocol)
                .bind(listen)
                .bind(port)
                .bind(enabled)
                .bind(settings_json)
                .bind(raw_config)
                .bind(now.naive_utc())
                .bind(now.naive_utc())
                .execute(p)
                .await?;
                Ok(r.last_insert_id() as i64)
            }
        }
    }

    pub async fn list_inbounds(&self) -> Result<Vec<InboundRow>> {
        match self {
            Self::Sqlite(p) => {
                let rows = sqlx::query(
                    "SELECT id, node_id, tag, core, protocol, listen, port, enabled, settings_json, raw_config FROM inbounds ORDER BY id ASC",
                )
                .fetch_all(p)
                .await?;
                rows.into_iter()
                    .map(|r| {
                        Ok(InboundRow {
                            id: r.try_get("id")?,
                            node_id: r.try_get("node_id")?,
                            tag: r.try_get("tag")?,
                            core: r.try_get("core")?,
                            protocol: r.try_get("protocol")?,
                            listen: r.try_get("listen")?,
                            port: r.try_get("port")?,
                            enabled: r.try_get::<i64, _>("enabled")? != 0,
                            settings_json: r.try_get("settings_json")?,
                            raw_config: r.try_get("raw_config")?,
                        })
                    })
                    .collect()
            }
            Self::Postgres(p) => {
                let rows = sqlx::query(
                    "SELECT id, node_id, tag, core, protocol, listen, port, enabled, settings_json, raw_config FROM inbounds ORDER BY id ASC",
                )
                .fetch_all(p)
                .await?;
                rows.into_iter()
                    .map(|r| {
                        Ok(InboundRow {
                            id: r.try_get("id")?,
                            node_id: r.try_get("node_id")?,
                            tag: r.try_get("tag")?,
                            core: r.try_get("core")?,
                            protocol: r.try_get("protocol")?,
                            listen: r.try_get("listen")?,
                            port: r.try_get("port")?,
                            enabled: r.try_get("enabled")?,
                            settings_json: r.try_get("settings_json")?,
                            raw_config: r.try_get("raw_config")?,
                        })
                    })
                    .collect()
            }
            Self::Mysql(p) => {
                let rows = sqlx::query(
                    "SELECT id, node_id, tag, core, protocol, listen, port, enabled, settings_json, raw_config FROM inbounds ORDER BY id ASC",
                )
                .fetch_all(p)
                .await?;
                rows.into_iter()
                    .map(|r| {
                        Ok(InboundRow {
                            id: r.try_get("id")?,
                            node_id: r.try_get("node_id")?,
                            tag: r.try_get("tag")?,
                            core: r.try_get("core")?,
                            protocol: r.try_get("protocol")?,
                            listen: r.try_get("listen")?,
                            port: r.try_get("port")?,
                            enabled: r.try_get("enabled")?,
                            settings_json: r.try_get("settings_json")?,
                            raw_config: r.try_get("raw_config")?,
                        })
                    })
                    .collect()
            }
        }
    }

    pub async fn update_inbound(
        &self,
        id: i64,
        tag: &str,
        core: &str,
        protocol: &str,
        listen: &str,
        port: i32,
        enabled: bool,
        settings_json: &str,
        raw_config: Option<&str>,
    ) -> Result<bool> {
        let now = Utc::now();
        let affected = match self {
            Self::Sqlite(p) => sqlx::query(
                "UPDATE inbounds SET tag = ?, core = ?, protocol = ?, listen = ?, port = ?, enabled = ?, settings_json = ?, raw_config = ?, updated_at = ? WHERE id = ?",
            )
            .bind(tag)
            .bind(core)
            .bind(protocol)
            .bind(listen)
            .bind(port)
            .bind(if enabled { 1i64 } else { 0i64 })
            .bind(settings_json)
            .bind(raw_config)
            .bind(now.to_rfc3339())
            .bind(id)
            .execute(p)
            .await?
            .rows_affected(),
            Self::Postgres(p) => sqlx::query(
                "UPDATE inbounds SET tag = $1, core = $2, protocol = $3, listen = $4, port = $5, enabled = $6, settings_json = $7, raw_config = $8, updated_at = $9 WHERE id = $10",
            )
            .bind(tag)
            .bind(core)
            .bind(protocol)
            .bind(listen)
            .bind(port)
            .bind(enabled)
            .bind(settings_json)
            .bind(raw_config)
            .bind(now)
            .bind(id)
            .execute(p)
            .await?
            .rows_affected(),
            Self::Mysql(p) => sqlx::query(
                "UPDATE inbounds SET tag = ?, core = ?, protocol = ?, listen = ?, port = ?, enabled = ?, settings_json = ?, raw_config = ?, updated_at = ? WHERE id = ?",
            )
            .bind(tag)
            .bind(core)
            .bind(protocol)
            .bind(listen)
            .bind(port)
            .bind(enabled)
            .bind(settings_json)
            .bind(raw_config)
            .bind(now.naive_utc())
            .bind(id)
            .execute(p)
            .await?
            .rows_affected(),
        };
        Ok(affected > 0)
    }

    pub async fn set_inbound_enabled(&self, id: i64, enabled: bool) -> Result<bool> {
        let now = Utc::now();
        let affected = match self {
            Self::Sqlite(p) => sqlx::query("UPDATE inbounds SET enabled = ?, updated_at = ? WHERE id = ?")
                .bind(if enabled { 1i64 } else { 0i64 })
                .bind(now.to_rfc3339())
                .bind(id)
                .execute(p)
                .await?
                .rows_affected(),
            Self::Postgres(p) => sqlx::query("UPDATE inbounds SET enabled = $1, updated_at = $2 WHERE id = $3")
                .bind(enabled)
                .bind(now)
                .bind(id)
                .execute(p)
                .await?
                .rows_affected(),
            Self::Mysql(p) => sqlx::query("UPDATE inbounds SET enabled = ?, updated_at = ? WHERE id = ?")
                .bind(enabled)
                .bind(now.naive_utc())
                .bind(id)
                .execute(p)
                .await?
                .rows_affected(),
        };
        Ok(affected > 0)
    }

    pub async fn delete_inbound(&self, id: i64) -> Result<bool> {
        let affected = match self {
            Self::Sqlite(p) => sqlx::query("DELETE FROM inbounds WHERE id = ?")
                .bind(id)
                .execute(p)
                .await?
                .rows_affected(),
            Self::Postgres(p) => sqlx::query("DELETE FROM inbounds WHERE id = $1")
                .bind(id)
                .execute(p)
                .await?
                .rows_affected(),
            Self::Mysql(p) => sqlx::query("DELETE FROM inbounds WHERE id = ?")
                .bind(id)
                .execute(p)
                .await?
                .rows_affected(),
        };
        Ok(affected > 0)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn create_client(
        &self,
        username: &str,
        password_hash: &str,
        sub_token: &str,
        status: ClientStatus,
        quota_bytes: i64,
        expires_at: Option<DateTime<Utc>>,
        hold_duration_secs: Option<i64>,
        device_limit: i32,
        reset_period: &str,
        note: &str,
    ) -> Result<i64> {
        let now = Utc::now();
        match self {
            Self::Sqlite(p) => {
                let r = sqlx::query(
                    "INSERT INTO clients (username, password_hash, sub_token, status, quota_bytes, used_bytes, expires_at, hold_duration_secs, device_limit, reset_period, note, created_at, updated_at) VALUES (?, ?, ?, ?, ?, 0, ?, ?, ?, ?, ?, ?, ?)",
                )
                .bind(username)
                .bind(password_hash)
                .bind(sub_token)
                .bind(status.as_str())
                .bind(quota_bytes)
                .bind(expires_at.map(|d| d.to_rfc3339()))
                .bind(hold_duration_secs)
                .bind(device_limit)
                .bind(reset_period)
                .bind(note)
                .bind(now.to_rfc3339())
                .bind(now.to_rfc3339())
                .execute(p)
                .await?;
                Ok(r.last_insert_rowid())
            }
            Self::Postgres(p) => {
                let r = sqlx::query(
                    "INSERT INTO clients (username, password_hash, sub_token, status, quota_bytes, used_bytes, expires_at, hold_duration_secs, device_limit, reset_period, note, created_at, updated_at) VALUES ($1, $2, $3, $4, $5, 0, $6, $7, $8, $9, $10, $11, $12) RETURNING id",
                )
                .bind(username)
                .bind(password_hash)
                .bind(sub_token)
                .bind(status.as_str())
                .bind(quota_bytes)
                .bind(expires_at)
                .bind(hold_duration_secs)
                .bind(device_limit)
                .bind(reset_period)
                .bind(note)
                .bind(now)
                .bind(now)
                .fetch_one(p)
                .await?;
                Ok(r.try_get("id")?)
            }
            Self::Mysql(p) => {
                let r = sqlx::query(
                    "INSERT INTO clients (username, password_hash, sub_token, status, quota_bytes, used_bytes, expires_at, hold_duration_secs, device_limit, reset_period, note, created_at, updated_at) VALUES (?, ?, ?, ?, ?, 0, ?, ?, ?, ?, ?, ?, ?)",
                )
                .bind(username)
                .bind(password_hash)
                .bind(sub_token)
                .bind(status.as_str())
                .bind(quota_bytes)
                .bind(expires_at.map(|d| d.naive_utc()))
                .bind(hold_duration_secs)
                .bind(device_limit)
                .bind(reset_period)
                .bind(note)
                .bind(now.naive_utc())
                .bind(now.naive_utc())
                .execute(p)
                .await?;
                Ok(r.last_insert_id() as i64)
            }
        }
    }

    pub async fn list_clients(&self) -> Result<Vec<ClientRow>> {
        match self {
            Self::Sqlite(p) => {
                let rows = sqlx::query(
                    "SELECT id, username, sub_token, status, quota_bytes, used_bytes, expires_at, hold_duration_secs, device_limit, reset_period, last_reset_at, note, created_at FROM clients ORDER BY id DESC",
                )
                .fetch_all(p)
                .await?;
                rows.into_iter().map(|r| row_to_client_sqlite(&r)).collect()
            }
            Self::Postgres(p) => {
                let rows = sqlx::query(
                    "SELECT id, username, sub_token, status, quota_bytes, used_bytes, expires_at, hold_duration_secs, device_limit, reset_period, last_reset_at, note, created_at FROM clients ORDER BY id DESC",
                )
                .fetch_all(p)
                .await?;
                rows.into_iter().map(|r| row_to_client_pg(&r)).collect()
            }
            Self::Mysql(p) => {
                let rows = sqlx::query(
                    "SELECT id, username, sub_token, status, quota_bytes, used_bytes, expires_at, hold_duration_secs, device_limit, reset_period, last_reset_at, note, created_at FROM clients ORDER BY id DESC",
                )
                .fetch_all(p)
                .await?;
                rows.into_iter().map(|r| row_to_client_mysql(&r)).collect()
            }
        }
    }

    pub async fn get_client_by_id(&self, id: i64) -> Result<Option<ClientRow>> {
        match self {
            Self::Sqlite(p) => {
                let r = sqlx::query(
                    "SELECT id, username, sub_token, status, quota_bytes, used_bytes, expires_at, hold_duration_secs, device_limit, reset_period, last_reset_at, note, created_at FROM clients WHERE id = ?",
                )
                .bind(id)
                .fetch_optional(p)
                .await?;
                r.map(|row| row_to_client_sqlite(&row)).transpose()
            }
            Self::Postgres(p) => {
                let r = sqlx::query(
                    "SELECT id, username, sub_token, status, quota_bytes, used_bytes, expires_at, hold_duration_secs, device_limit, reset_period, last_reset_at, note, created_at FROM clients WHERE id = $1",
                )
                .bind(id)
                .fetch_optional(p)
                .await?;
                r.map(|row| row_to_client_pg(&row)).transpose()
            }
            Self::Mysql(p) => {
                let r = sqlx::query(
                    "SELECT id, username, sub_token, status, quota_bytes, used_bytes, expires_at, hold_duration_secs, device_limit, reset_period, last_reset_at, note, created_at FROM clients WHERE id = ?",
                )
                .bind(id)
                .fetch_optional(p)
                .await?;
                r.map(|row| row_to_client_mysql(&row)).transpose()
            }
        }
    }

    pub async fn get_client_by_sub_token(&self, token: &str) -> Result<Option<ClientRow>> {
        match self {
            Self::Sqlite(p) => {
                let r = sqlx::query(
                    "SELECT id, username, sub_token, status, quota_bytes, used_bytes, expires_at, hold_duration_secs, device_limit, reset_period, last_reset_at, note, created_at FROM clients WHERE sub_token = ?",
                )
                .bind(token)
                .fetch_optional(p)
                .await?;
                r.map(|row| row_to_client_sqlite(&row)).transpose()
            }
            Self::Postgres(p) => {
                let r = sqlx::query(
                    "SELECT id, username, sub_token, status, quota_bytes, used_bytes, expires_at, hold_duration_secs, device_limit, reset_period, last_reset_at, note, created_at FROM clients WHERE sub_token = $1",
                )
                .bind(token)
                .fetch_optional(p)
                .await?;
                r.map(|row| row_to_client_pg(&row)).transpose()
            }
            Self::Mysql(p) => {
                let r = sqlx::query(
                    "SELECT id, username, sub_token, status, quota_bytes, used_bytes, expires_at, hold_duration_secs, device_limit, reset_period, last_reset_at, note, created_at FROM clients WHERE sub_token = ?",
                )
                .bind(token)
                .fetch_optional(p)
                .await?;
                r.map(|row| row_to_client_mysql(&row)).transpose()
            }
        }
    }

    pub async fn set_client_status(&self, id: i64, status: ClientStatus) -> Result<bool> {
        let now = Utc::now();
        let affected = match self {
            Self::Sqlite(p) => sqlx::query("UPDATE clients SET status = ?, updated_at = ? WHERE id = ?")
                .bind(status.as_str())
                .bind(now.to_rfc3339())
                .bind(id)
                .execute(p)
                .await?
                .rows_affected(),
            Self::Postgres(p) => sqlx::query("UPDATE clients SET status = $1, updated_at = $2 WHERE id = $3")
                .bind(status.as_str())
                .bind(now)
                .bind(id)
                .execute(p)
                .await?
                .rows_affected(),
            Self::Mysql(p) => sqlx::query("UPDATE clients SET status = ?, updated_at = ? WHERE id = ?")
                .bind(status.as_str())
                .bind(now.naive_utc())
                .bind(id)
                .execute(p)
                .await?
                .rows_affected(),
        };
        Ok(affected > 0)
    }

    pub async fn reset_client_usage(&self, id: i64) -> Result<bool> {
        let now = Utc::now();
        let affected = match self {
            Self::Sqlite(p) => {
                let res = sqlx::query(
                    "UPDATE clients SET used_bytes = 0, last_reset_at = ?, status = CASE WHEN status = 'limited' THEN 'active' ELSE status END, updated_at = ? WHERE id = ?",
                )
                .bind(now.to_rfc3339())
                .bind(now.to_rfc3339())
                .bind(id)
                .execute(p)
                .await?
                .rows_affected();
                sqlx::query("UPDATE usage_records SET total_delta = 0 WHERE client_id = ?")
                    .bind(id)
                    .execute(p)
                    .await?;
                res
            }
            Self::Postgres(p) => {
                let res = sqlx::query(
                    "UPDATE clients SET used_bytes = 0, last_reset_at = $1, status = CASE WHEN status = 'limited' THEN 'active' ELSE status END, updated_at = $2 WHERE id = $3",
                )
                .bind(now)
                .bind(now)
                .bind(id)
                .execute(p)
                .await?
                .rows_affected();
                sqlx::query("UPDATE usage_records SET total_delta = 0 WHERE client_id = $1")
                    .bind(id)
                    .execute(p)
                    .await?;
                res
            }
            Self::Mysql(p) => {
                let res = sqlx::query(
                    "UPDATE clients SET used_bytes = 0, last_reset_at = ?, status = CASE WHEN status = 'limited' THEN 'active' ELSE status END, updated_at = ? WHERE id = ?",
                )
                .bind(now.naive_utc())
                .bind(now.naive_utc())
                .bind(id)
                .execute(p)
                .await?
                .rows_affected();
                sqlx::query("UPDATE usage_records SET total_delta = 0 WHERE client_id = ?")
                    .bind(id)
                    .execute(p)
                    .await?;
                res
            }
        };
        Ok(affected > 0)
    }

    pub async fn update_client_sub_token(&self, id: i64, new_token: &str) -> Result<bool> {
        let now = Utc::now();
        let affected = match self {
            Self::Sqlite(p) => sqlx::query("UPDATE clients SET sub_token = ?, updated_at = ? WHERE id = ?")
                .bind(new_token)
                .bind(now.to_rfc3339())
                .bind(id)
                .execute(p)
                .await?
                .rows_affected(),
            Self::Postgres(p) => sqlx::query("UPDATE clients SET sub_token = $1, updated_at = $2 WHERE id = $3")
                .bind(new_token)
                .bind(now)
                .bind(id)
                .execute(p)
                .await?
                .rows_affected(),
            Self::Mysql(p) => sqlx::query("UPDATE clients SET sub_token = ?, updated_at = ? WHERE id = ?")
                .bind(new_token)
                .bind(now.naive_utc())
                .bind(id)
                .execute(p)
                .await?
                .rows_affected(),
        };
        Ok(affected > 0)
    }

    pub async fn delete_client(&self, id: i64) -> Result<bool> {
        let affected = match self {
            Self::Sqlite(p) => sqlx::query("DELETE FROM clients WHERE id = ?")
                .bind(id)
                .execute(p)
                .await?
                .rows_affected(),
            Self::Postgres(p) => sqlx::query("DELETE FROM clients WHERE id = $1")
                .bind(id)
                .execute(p)
                .await?
                .rows_affected(),
            Self::Mysql(p) => sqlx::query("DELETE FROM clients WHERE id = ?")
                .bind(id)
                .execute(p)
                .await?
                .rows_affected(),
        };
        Ok(affected > 0)
    }

    pub async fn upsert_client_credential(
        &self,
        client_id: i64,
        core: &str,
        cred_json: &str,
    ) -> Result<()> {
        match self {
            Self::Sqlite(p) => {
                sqlx::query(
                    "INSERT INTO client_credentials (client_id, core, cred_json) VALUES (?, ?, ?) ON CONFLICT(client_id, core) DO UPDATE SET cred_json = excluded.cred_json",
                )
                .bind(client_id)
                .bind(core)
                .bind(cred_json)
                .execute(p)
                .await?;
            }
            Self::Postgres(p) => {
                sqlx::query(
                    "INSERT INTO client_credentials (client_id, core, cred_json) VALUES ($1, $2, $3) ON CONFLICT (client_id, core) DO UPDATE SET cred_json = EXCLUDED.cred_json",
                )
                .bind(client_id)
                .bind(core)
                .bind(cred_json)
                .execute(p)
                .await?;
            }
            Self::Mysql(p) => {
                sqlx::query(
                    "INSERT INTO client_credentials (client_id, core, cred_json) VALUES (?, ?, ?) ON DUPLICATE KEY UPDATE cred_json = VALUES(cred_json)",
                )
                .bind(client_id)
                .bind(core)
                .bind(cred_json)
                .execute(p)
                .await?;
            }
        }
        Ok(())
    }

    pub async fn list_client_credentials(&self, client_id: i64) -> Result<Vec<ClientCredentialRow>> {
        match self {
            Self::Sqlite(p) => {
                let rows = sqlx::query(
                    "SELECT id, client_id, core, cred_json FROM client_credentials WHERE client_id = ?",
                )
                .bind(client_id)
                .fetch_all(p)
                .await?;
                rows.into_iter()
                    .map(|r| {
                        Ok(ClientCredentialRow {
                            id: r.try_get("id")?,
                            client_id: r.try_get("client_id")?,
                            core: r.try_get("core")?,
                            cred_json: r.try_get("cred_json")?,
                        })
                    })
                    .collect()
            }
            Self::Postgres(p) => {
                let rows = sqlx::query(
                    "SELECT id, client_id, core, cred_json FROM client_credentials WHERE client_id = $1",
                )
                .bind(client_id)
                .fetch_all(p)
                .await?;
                rows.into_iter()
                    .map(|r| {
                        Ok(ClientCredentialRow {
                            id: r.try_get("id")?,
                            client_id: r.try_get("client_id")?,
                            core: r.try_get("core")?,
                            cred_json: r.try_get("cred_json")?,
                        })
                    })
                    .collect()
            }
            Self::Mysql(p) => {
                let rows = sqlx::query(
                    "SELECT id, client_id, core, cred_json FROM client_credentials WHERE client_id = ?",
                )
                .bind(client_id)
                .fetch_all(p)
                .await?;
                rows.into_iter()
                    .map(|r| {
                        Ok(ClientCredentialRow {
                            id: r.try_get("id")?,
                            client_id: r.try_get("client_id")?,
                            core: r.try_get("core")?,
                            cred_json: r.try_get("cred_json")?,
                        })
                    })
                    .collect()
            }
        }
    }

    /// CORE-05: Record per-client per-core usage as a monotonic delta so core restarts
    /// neither lose nor double-count traffic. Returns the computed delta.
    pub async fn record_usage_delta(
        &self,
        username: &str,
        node_id: i64,
        core: &str,
        raw_total: i64,
    ) -> Result<i64> {
        let now = Utc::now();
        match self {
            Self::Sqlite(p) => {
                let mut tx = p.begin().await?;
                let client_row = sqlx::query("SELECT id, status, hold_duration_secs FROM clients WHERE username = ?")
                    .bind(username)
                    .fetch_optional(&mut *tx)
                    .await?;
                let Some(cr) = client_row else {
                    return Ok(0);
                };
                let client_id: i64 = cr.try_get("id")?;
                let status: String = cr.try_get("status")?;
                let hold_secs: Option<i64> = cr.try_get("hold_duration_secs")?;

                let prev = sqlx::query(
                    "SELECT last_raw_total FROM usage_records WHERE client_id = ? AND node_id = ? AND core = ?",
                )
                .bind(client_id)
                .bind(node_id)
                .bind(core)
                .fetch_optional(&mut *tx)
                .await?;

                let last_raw = prev.map(|r| r.get::<i64, _>("last_raw_total")).unwrap_or(0);
                let delta = if raw_total >= last_raw {
                    raw_total - last_raw
                } else {
                    // Core restarted and its counter reset to 0
                    raw_total
                };

                sqlx::query(
                    "INSERT INTO usage_records (client_id, node_id, core, last_raw_total, total_delta, updated_at) VALUES (?, ?, ?, ?, ?, ?) ON CONFLICT(client_id, node_id, core) DO UPDATE SET last_raw_total = excluded.last_raw_total, total_delta = usage_records.total_delta + excluded.total_delta, updated_at = excluded.updated_at",
                )
                .bind(client_id)
                .bind(node_id)
                .bind(core)
                .bind(raw_total)
                .bind(delta)
                .bind(now.to_rfc3339())
                .execute(&mut *tx)
                .await?;

                if delta > 0 {
                    if status == "on_hold" {
                        let exp = hold_secs.map(|s| (now + Duration::seconds(s)).to_rfc3339());
                        sqlx::query(
                            "UPDATE clients SET used_bytes = used_bytes + ?, status = 'active', expires_at = COALESCE(expires_at, ?), updated_at = ? WHERE id = ?",
                        )
                        .bind(delta)
                        .bind(exp)
                        .bind(now.to_rfc3339())
                        .bind(client_id)
                        .execute(&mut *tx)
                        .await?;
                    } else {
                        sqlx::query("UPDATE clients SET used_bytes = used_bytes + ?, updated_at = ? WHERE id = ?")
                            .bind(delta)
                            .bind(now.to_rfc3339())
                            .bind(client_id)
                            .execute(&mut *tx)
                            .await?;
                    }
                }
                tx.commit().await?;
                Ok(delta)
            }
            Self::Postgres(p) => {
                let mut tx = p.begin().await?;
                let client_row = sqlx::query("SELECT id, status, hold_duration_secs FROM clients WHERE username = $1")
                    .bind(username)
                    .fetch_optional(&mut *tx)
                    .await?;
                let Some(cr) = client_row else {
                    return Ok(0);
                };
                let client_id: i64 = cr.try_get("id")?;
                let status: String = cr.try_get("status")?;
                let hold_secs: Option<i64> = cr.try_get("hold_duration_secs")?;

                let prev = sqlx::query(
                    "SELECT last_raw_total FROM usage_records WHERE client_id = $1 AND node_id = $2 AND core = $3",
                )
                .bind(client_id)
                .bind(node_id)
                .bind(core)
                .fetch_optional(&mut *tx)
                .await?;

                let last_raw = prev.map(|r| r.get::<i64, _>("last_raw_total")).unwrap_or(0);
                let delta = if raw_total >= last_raw {
                    raw_total - last_raw
                } else {
                    raw_total
                };

                sqlx::query(
                    "INSERT INTO usage_records (client_id, node_id, core, last_raw_total, total_delta, updated_at) VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT (client_id, node_id, core) DO UPDATE SET last_raw_total = EXCLUDED.last_raw_total, total_delta = usage_records.total_delta + EXCLUDED.total_delta, updated_at = EXCLUDED.updated_at",
                )
                .bind(client_id)
                .bind(node_id)
                .bind(core)
                .bind(raw_total)
                .bind(delta)
                .bind(now)
                .execute(&mut *tx)
                .await?;

                if delta > 0 {
                    if status == "on_hold" {
                        let exp = hold_secs.map(|s| now + Duration::seconds(s));
                        sqlx::query(
                            "UPDATE clients SET used_bytes = used_bytes + $1, status = 'active', expires_at = COALESCE(expires_at, $2), updated_at = $3 WHERE id = $4",
                        )
                        .bind(delta)
                        .bind(exp)
                        .bind(now)
                        .bind(client_id)
                        .execute(&mut *tx)
                        .await?;
                    } else {
                        sqlx::query("UPDATE clients SET used_bytes = used_bytes + $1, updated_at = $2 WHERE id = $3")
                            .bind(delta)
                            .bind(now)
                            .bind(client_id)
                            .execute(&mut *tx)
                            .await?;
                    }
                }
                tx.commit().await?;
                Ok(delta)
            }
            Self::Mysql(p) => {
                let mut tx = p.begin().await?;
                let client_row = sqlx::query("SELECT id, status, hold_duration_secs FROM clients WHERE username = ?")
                    .bind(username)
                    .fetch_optional(&mut *tx)
                    .await?;
                let Some(cr) = client_row else {
                    return Ok(0);
                };
                let client_id: i64 = cr.try_get("id")?;
                let status: String = cr.try_get("status")?;
                let hold_secs: Option<i64> = cr.try_get("hold_duration_secs")?;

                let prev = sqlx::query(
                    "SELECT last_raw_total FROM usage_records WHERE client_id = ? AND node_id = ? AND core = ?",
                )
                .bind(client_id)
                .bind(node_id)
                .bind(core)
                .fetch_optional(&mut *tx)
                .await?;

                let last_raw = prev.map(|r| r.get::<i64, _>("last_raw_total")).unwrap_or(0);
                let delta = if raw_total >= last_raw {
                    raw_total - last_raw
                } else {
                    raw_total
                };

                sqlx::query(
                    "INSERT INTO usage_records (client_id, node_id, core, last_raw_total, total_delta, updated_at) VALUES (?, ?, ?, ?, ?, ?) ON DUPLICATE KEY UPDATE last_raw_total = VALUES(last_raw_total), total_delta = total_delta + VALUES(total_delta), updated_at = VALUES(updated_at)",
                )
                .bind(client_id)
                .bind(node_id)
                .bind(core)
                .bind(raw_total)
                .bind(delta)
                .bind(now.naive_utc())
                .execute(&mut *tx)
                .await?;

                if delta > 0 {
                    if status == "on_hold" {
                        let exp = hold_secs.map(|s| (now + Duration::seconds(s)).naive_utc());
                        sqlx::query(
                            "UPDATE clients SET used_bytes = used_bytes + ?, status = 'active', expires_at = COALESCE(expires_at, ?), updated_at = ? WHERE id = ?",
                        )
                        .bind(delta)
                        .bind(exp)
                        .bind(now.naive_utc())
                        .bind(client_id)
                        .execute(&mut *tx)
                        .await?;
                    } else {
                        sqlx::query("UPDATE clients SET used_bytes = used_bytes + ?, updated_at = ? WHERE id = ?")
                            .bind(delta)
                            .bind(now.naive_utc())
                            .bind(client_id)
                            .execute(&mut *tx)
                            .await?;
                    }
                }
                tx.commit().await?;
                Ok(delta)
            }
        }
    }

    /// Enforce quota and expiry limits across all active clients (CL-02, CL-03).
    /// Returns usernames of clients newly transitioned to `limited` or `expired`.
    pub async fn enforce_limits(&self) -> Result<Vec<(String, ClientStatus)>> {
        let now = Utc::now();
        let clients = self.list_clients().await?;
        let mut deactivated = Vec::new();
        for c in clients {
            if c.status != "active" {
                continue;
            }
            if c.quota_bytes > 0 && c.used_bytes >= c.quota_bytes {
                self.set_client_status(c.id, ClientStatus::Limited).await?;
                deactivated.push((c.username, ClientStatus::Limited));
                continue;
            }
            if let Some(exp) = c.expires_at {
                if now >= exp {
                    self.set_client_status(c.id, ClientStatus::Expired).await?;
                    deactivated.push((c.username, ClientStatus::Expired));
                }
            }
        }
        Ok(deactivated)
    }
}

fn row_to_client_sqlite(r: &sqlx::sqlite::SqliteRow) -> Result<ClientRow> {
    let exp: Option<String> = r.try_get("expires_at")?;
    let last_reset: Option<String> = r.try_get("last_reset_at")?;
    let created: String = r.try_get("created_at")?;
    Ok(ClientRow {
        id: r.try_get("id")?,
        username: r.try_get("username")?,
        sub_token: r.try_get("sub_token")?,
        status: r.try_get("status")?,
        quota_bytes: r.try_get("quota_bytes")?,
        used_bytes: r.try_get("used_bytes")?,
        expires_at: exp.as_deref().map(parse_dt).transpose()?,
        hold_duration_secs: r.try_get("hold_duration_secs")?,
        device_limit: r.try_get("device_limit")?,
        reset_period: r.try_get("reset_period")?,
        last_reset_at: last_reset.as_deref().map(parse_dt).transpose()?,
        note: r.try_get("note")?,
        created_at: parse_dt(&created).map_err(|e| anyhow!("parse created_at: {e}"))?,
    })
}

fn row_to_client_pg(r: &sqlx::postgres::PgRow) -> Result<ClientRow> {
    Ok(ClientRow {
        id: r.try_get("id")?,
        username: r.try_get("username")?,
        sub_token: r.try_get("sub_token")?,
        status: r.try_get("status")?,
        quota_bytes: r.try_get("quota_bytes")?,
        used_bytes: r.try_get("used_bytes")?,
        expires_at: r.try_get("expires_at")?,
        hold_duration_secs: r.try_get("hold_duration_secs")?,
        device_limit: r.try_get("device_limit")?,
        reset_period: r.try_get("reset_period")?,
        last_reset_at: r.try_get("last_reset_at")?,
        note: r.try_get("note")?,
        created_at: r.try_get("created_at")?,
    })
}

fn row_to_client_mysql(r: &sqlx::mysql::MySqlRow) -> Result<ClientRow> {
    let exp: Option<chrono::NaiveDateTime> = r.try_get("expires_at")?;
    let last_reset: Option<chrono::NaiveDateTime> = r.try_get("last_reset_at")?;
    let created: chrono::NaiveDateTime = r.try_get("created_at")?;
    Ok(ClientRow {
        id: r.try_get("id")?,
        username: r.try_get("username")?,
        sub_token: r.try_get("sub_token")?,
        status: r.try_get("status")?,
        quota_bytes: r.try_get("quota_bytes")?,
        used_bytes: r.try_get("used_bytes")?,
        expires_at: exp.map(|d| DateTime::from_naive_utc_and_offset(d, Utc)),
        hold_duration_secs: r.try_get("hold_duration_secs")?,
        device_limit: r.try_get("device_limit")?,
        reset_period: r.try_get("reset_period")?,
        last_reset_at: last_reset.map(|d| DateTime::from_naive_utc_and_offset(d, Utc)),
        note: r.try_get("note")?,
        created_at: DateTime::from_naive_utc_and_offset(created, Utc),
    })
}
