use crate::config::DbKind;
use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{
    mysql::{MySqlConnectOptions, MySqlPoolOptions},
    postgres::{PgConnectOptions, PgPoolOptions},
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
    MySqlPool, PgPool, Row, SqlitePool,
};
use std::str::FromStr;

static SQLITE_0001: &str = include_str!("../migrations/sqlite/0001_init.sql");
static SQLITE_0002: &str = include_str!("../migrations/sqlite/0002_phase2_cores_clients.sql");
static SQLITE_0003: &str = include_str!("../migrations/sqlite/0003_phase3_wallet_reseller_ton.sql");
static SQLITE_0004: &str = include_str!("../migrations/sqlite/0004_phase4_api_webhooks.sql");
static SQLITE_0005: &str = include_str!("../migrations/sqlite/0005_phase5_devices.sql");
static SQLITE_0006: &str = include_str!("../migrations/sqlite/0006_phase6_import_jobs.sql");
static PG_0001: &str = include_str!("../migrations/postgres/0001_init.sql");
static PG_0002: &str = include_str!("../migrations/postgres/0002_phase2_cores_clients.sql");
static PG_0003: &str = include_str!("../migrations/postgres/0003_phase3_wallet_reseller_ton.sql");
static PG_0004: &str = include_str!("../migrations/postgres/0004_phase4_api_webhooks.sql");
static PG_0005: &str = include_str!("../migrations/postgres/0005_phase5_devices.sql");
static PG_0006: &str = include_str!("../migrations/postgres/0006_phase6_import_jobs.sql");
static MYSQL_0001: &str = include_str!("../migrations/mysql/0001_init.sql");
static MYSQL_0002: &str = include_str!("../migrations/mysql/0002_phase2_cores_clients.sql");
static MYSQL_0003: &str = include_str!("../migrations/mysql/0003_phase3_wallet_reseller_ton.sql");
static MYSQL_0004: &str = include_str!("../migrations/mysql/0004_phase4_api_webhooks.sql");
static MYSQL_0005: &str = include_str!("../migrations/mysql/0005_phase5_devices.sql");
static MYSQL_0006: &str = include_str!("../migrations/mysql/0006_phase6_import_jobs.sql");

#[derive(Clone)]
pub enum Database {
    Sqlite(SqlitePool),
    Postgres(PgPool),
    Mysql(MySqlPool),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminRow {
    pub id: i64,
    pub username: String,
    pub password_hash: String,
    pub totp_secret_enc: Option<Vec<u8>>,
    pub totp_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionRow {
    pub id: i64,
    pub admin_id: i64,
    pub csrf_token: String,
    pub expires_at: DateTime<Utc>,
}

impl Database {
    pub async fn test_connection(kind: DbKind, url: &str) -> Result<()> {
        match kind {
            DbKind::Sqlite => {
                let opts = SqliteConnectOptions::from_str(url)?
                    .create_if_missing(true);
                let pool = SqlitePoolOptions::new().max_connections(1).connect_with(opts).await?;
                sqlx::query("SELECT 1").execute(&pool).await?;
                pool.close().await;
            }
            DbKind::Postgres => {
                let opts = PgConnectOptions::from_str(url)?;
                let pool = PgPoolOptions::new().max_connections(1).connect_with(opts).await?;
                sqlx::query("SELECT 1").execute(&pool).await?;
                pool.close().await;
            }
            DbKind::Mysql => {
                let opts = MySqlConnectOptions::from_str(url)?;
                let pool = MySqlPoolOptions::new().max_connections(1).connect_with(opts).await?;
                sqlx::query("SELECT 1").execute(&pool).await?;
                pool.close().await;
            }
        }
        Ok(())
    }

    pub async fn connect_and_migrate(kind: DbKind, url: &str) -> Result<Self> {
        match kind {
            DbKind::Sqlite => {
                let opts = SqliteConnectOptions::from_str(url)?
                    .create_if_missing(true)
                    .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
                    .foreign_keys(true);
                let pool = SqlitePoolOptions::new()
                    .max_connections(10)
                    .connect_with(opts)
                    .await
                    .context("connect sqlite")?;
                sqlx::raw_sql(SQLITE_0001).execute(&pool).await.context("migrate sqlite 0001")?;
                sqlx::raw_sql(SQLITE_0002).execute(&pool).await.context("migrate sqlite 0002")?;
                let has_reseller_col: i64 = sqlx::query_scalar(
                    "SELECT COUNT(*) FROM pragma_table_info('clients') WHERE name = 'reseller_id'",
                )
                .fetch_one(&pool)
                .await
                .unwrap_or(0);
                if has_reseller_col == 0 {
                    sqlx::raw_sql(SQLITE_0003).execute(&pool).await.context("migrate sqlite 0003")?;
                }
                sqlx::raw_sql(SQLITE_0004).execute(&pool).await.context("migrate sqlite 0004")?;
                sqlx::raw_sql(SQLITE_0005).execute(&pool).await.context("migrate sqlite 0005")?;
                sqlx::raw_sql(SQLITE_0006).execute(&pool).await.context("migrate sqlite 0006")?;
                Ok(Self::Sqlite(pool))
            }
            DbKind::Postgres => {
                let opts = PgConnectOptions::from_str(url)?;
                let pool = PgPoolOptions::new()
                    .max_connections(20)
                    .connect_with(opts)
                    .await
                    .context("connect postgres")?;
                sqlx::raw_sql(PG_0001).execute(&pool).await.context("migrate postgres 0001")?;
                sqlx::raw_sql(PG_0002).execute(&pool).await.context("migrate postgres 0002")?;
                sqlx::raw_sql(PG_0003).execute(&pool).await.context("migrate postgres 0003")?;
                sqlx::raw_sql(PG_0004).execute(&pool).await.context("migrate postgres 0004")?;
                sqlx::raw_sql(PG_0005).execute(&pool).await.context("migrate postgres 0005")?;
                sqlx::raw_sql(PG_0006).execute(&pool).await.context("migrate postgres 0006")?;
                Ok(Self::Postgres(pool))
            }
            DbKind::Mysql => {
                let opts = MySqlConnectOptions::from_str(url)?;
                let pool = MySqlPoolOptions::new()
                    .max_connections(20)
                    .connect_with(opts)
                    .await
                    .context("connect mysql")?;
                sqlx::raw_sql(MYSQL_0001).execute(&pool).await.context("migrate mysql 0001")?;
                sqlx::raw_sql(MYSQL_0002).execute(&pool).await.context("migrate mysql 0002")?;
                let has_reseller_col: i64 = sqlx::query_scalar(
                    "SELECT COUNT(*) FROM information_schema.COLUMNS WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'clients' AND COLUMN_NAME = 'reseller_id'",
                )
                .fetch_one(&pool)
                .await
                .unwrap_or(0);
                if has_reseller_col == 0 {
                    sqlx::raw_sql(MYSQL_0003).execute(&pool).await.context("migrate mysql 0003")?;
                }
                sqlx::raw_sql(MYSQL_0004).execute(&pool).await.context("migrate mysql 0004")?;
                sqlx::raw_sql(MYSQL_0005).execute(&pool).await.context("migrate mysql 0005")?;
                sqlx::raw_sql(MYSQL_0006).execute(&pool).await.context("migrate mysql 0006")?;
                Ok(Self::Mysql(pool))
            }
        }
    }

    pub async fn ensure_local_node(&self, address: &str) -> Result<()> {
        let now = Utc::now();
        match self {
            Self::Sqlite(p) => {
                sqlx::query(
                    "INSERT OR IGNORE INTO nodes (name, address, is_local, status, created_at) VALUES ('local', ?, 1, 'active', ?)",
                )
                .bind(address)
                .bind(now.to_rfc3339())
                .execute(p)
                .await?;
            }
            Self::Postgres(p) => {
                sqlx::query(
                    "INSERT INTO nodes (name, address, is_local, status, created_at) VALUES ('local', $1, TRUE, 'active', $2) ON CONFLICT (name) DO NOTHING",
                )
                .bind(address)
                .bind(now)
                .execute(p)
                .await?;
            }
            Self::Mysql(p) => {
                sqlx::query(
                    "INSERT IGNORE INTO nodes (name, address, is_local, status, created_at) VALUES ('local', ?, TRUE, 'active', ?)",
                )
                .bind(address)
                .bind(now.naive_utc())
                .execute(p)
                .await?;
            }
        }
        Ok(())
    }

    pub async fn create_admin(
        &self,
        username: &str,
        password_hash: &str,
        totp_secret_enc: Option<&[u8]>,
        totp_enabled: bool,
    ) -> Result<i64> {
        let now = Utc::now();
        match self {
            Self::Sqlite(p) => {
                let res = sqlx::query(
                    "INSERT INTO admins (username, password_hash, totp_secret_enc, totp_enabled, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?)",
                )
                .bind(username)
                .bind(password_hash)
                .bind(totp_secret_enc)
                .bind(if totp_enabled { 1i64 } else { 0i64 })
                .bind(now.to_rfc3339())
                .bind(now.to_rfc3339())
                .execute(p)
                .await?;
                Ok(res.last_insert_rowid())
            }
            Self::Postgres(p) => {
                let row = sqlx::query(
                    "INSERT INTO admins (username, password_hash, totp_secret_enc, totp_enabled, created_at, updated_at) VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
                )
                .bind(username)
                .bind(password_hash)
                .bind(totp_secret_enc)
                .bind(totp_enabled)
                .bind(now)
                .bind(now)
                .fetch_one(p)
                .await?;
                Ok(row.try_get("id")?)
            }
            Self::Mysql(p) => {
                let res = sqlx::query(
                    "INSERT INTO admins (username, password_hash, totp_secret_enc, totp_enabled, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?)",
                )
                .bind(username)
                .bind(password_hash)
                .bind(totp_secret_enc)
                .bind(totp_enabled)
                .bind(now.naive_utc())
                .bind(now.naive_utc())
                .execute(p)
                .await?;
                Ok(res.last_insert_id() as i64)
            }
        }
    }

    pub async fn get_admin_by_username(&self, username: &str) -> Result<Option<AdminRow>> {
        match self {
            Self::Sqlite(p) => {
                let row = sqlx::query(
                    "SELECT id, username, password_hash, totp_secret_enc, totp_enabled FROM admins WHERE username = ?",
                )
                .bind(username)
                .fetch_optional(p)
                .await?;
                Ok(match row {
                    Some(r) => Some(AdminRow {
                        id: r.try_get("id")?,
                        username: r.try_get("username")?,
                        password_hash: r.try_get("password_hash")?,
                        totp_secret_enc: r.try_get("totp_secret_enc")?,
                        totp_enabled: r.try_get::<i64, _>("totp_enabled")? != 0,
                    }),
                    None => None,
                })
            }
            Self::Postgres(p) => {
                let row = sqlx::query(
                    "SELECT id, username, password_hash, totp_secret_enc, totp_enabled FROM admins WHERE username = $1",
                )
                .bind(username)
                .fetch_optional(p)
                .await?;
                Ok(match row {
                    Some(r) => Some(AdminRow {
                        id: r.try_get("id")?,
                        username: r.try_get("username")?,
                        password_hash: r.try_get("password_hash")?,
                        totp_secret_enc: r.try_get("totp_secret_enc")?,
                        totp_enabled: r.try_get("totp_enabled")?,
                    }),
                    None => None,
                })
            }
            Self::Mysql(p) => {
                let row = sqlx::query(
                    "SELECT id, username, password_hash, totp_secret_enc, totp_enabled FROM admins WHERE username = ?",
                )
                .bind(username)
                .fetch_optional(p)
                .await?;
                Ok(match row {
                    Some(r) => Some(AdminRow {
                        id: r.try_get("id")?,
                        username: r.try_get("username")?,
                        password_hash: r.try_get("password_hash")?,
                        totp_secret_enc: r.try_get("totp_secret_enc")?,
                        totp_enabled: r.try_get("totp_enabled")?,
                    }),
                    None => None,
                })
            }
        }
    }

    pub async fn update_admin_password(&self, username: &str, new_hash: &str) -> Result<bool> {
        let now = Utc::now();
        let affected = match self {
            Self::Sqlite(p) => {
                sqlx::query("UPDATE admins SET password_hash = ?, updated_at = ? WHERE username = ?")
                    .bind(new_hash)
                    .bind(now.to_rfc3339())
                    .bind(username)
                    .execute(p)
                    .await?
                    .rows_affected()
            }
            Self::Postgres(p) => {
                sqlx::query("UPDATE admins SET password_hash = $1, updated_at = $2 WHERE username = $3")
                    .bind(new_hash)
                    .bind(now)
                    .bind(username)
                    .execute(p)
                    .await?
                    .rows_affected()
            }
            Self::Mysql(p) => {
                sqlx::query("UPDATE admins SET password_hash = ?, updated_at = ? WHERE username = ?")
                    .bind(new_hash)
                    .bind(now.naive_utc())
                    .bind(username)
                    .execute(p)
                    .await?
                    .rows_affected()
            }
        };
        Ok(affected > 0)
    }

    pub async fn create_session(
        &self,
        admin_id: i64,
        token_hash: &str,
        csrf_token: &str,
        expires_at: DateTime<Utc>,
    ) -> Result<()> {
        let now = Utc::now();
        match self {
            Self::Sqlite(p) => {
                sqlx::query(
                    "INSERT INTO sessions (admin_id, token_hash, csrf_token, expires_at, created_at) VALUES (?, ?, ?, ?, ?)",
                )
                .bind(admin_id)
                .bind(token_hash)
                .bind(csrf_token)
                .bind(expires_at.to_rfc3339())
                .bind(now.to_rfc3339())
                .execute(p)
                .await?;
            }
            Self::Postgres(p) => {
                sqlx::query(
                    "INSERT INTO sessions (admin_id, token_hash, csrf_token, expires_at, created_at) VALUES ($1, $2, $3, $4, $5)",
                )
                .bind(admin_id)
                .bind(token_hash)
                .bind(csrf_token)
                .bind(expires_at)
                .bind(now)
                .execute(p)
                .await?;
            }
            Self::Mysql(p) => {
                sqlx::query(
                    "INSERT INTO sessions (admin_id, token_hash, csrf_token, expires_at, created_at) VALUES (?, ?, ?, ?, ?)",
                )
                .bind(admin_id)
                .bind(token_hash)
                .bind(csrf_token)
                .bind(expires_at.naive_utc())
                .bind(now.naive_utc())
                .execute(p)
                .await?;
            }
        }
        Ok(())
    }

    pub async fn get_session_by_token_hash(&self, token_hash: &str) -> Result<Option<SessionRow>> {
        match self {
            Self::Sqlite(p) => {
                let row = sqlx::query(
                    "SELECT id, admin_id, csrf_token, expires_at FROM sessions WHERE token_hash = ?",
                )
                .bind(token_hash)
                .fetch_optional(p)
                .await?;
                Ok(match row {
                    Some(r) => {
                        let exp_str: String = r.try_get("expires_at")?;
                        let expires_at = DateTime::parse_from_rfc3339(&exp_str)?.with_timezone(&Utc);
                        Some(SessionRow {
                            id: r.try_get("id")?,
                            admin_id: r.try_get("admin_id")?,
                            csrf_token: r.try_get("csrf_token")?,
                            expires_at,
                        })
                    }
                    None => None,
                })
            }
            Self::Postgres(p) => {
                let row = sqlx::query(
                    "SELECT id, admin_id, csrf_token, expires_at FROM sessions WHERE token_hash = $1",
                )
                .bind(token_hash)
                .fetch_optional(p)
                .await?;
                Ok(match row {
                    Some(r) => Some(SessionRow {
                        id: r.try_get("id")?,
                        admin_id: r.try_get("admin_id")?,
                        csrf_token: r.try_get("csrf_token")?,
                        expires_at: r.try_get("expires_at")?,
                    }),
                    None => None,
                })
            }
            Self::Mysql(p) => {
                let row = sqlx::query(
                    "SELECT id, admin_id, csrf_token, expires_at FROM sessions WHERE token_hash = ?",
                )
                .bind(token_hash)
                .fetch_optional(p)
                .await?;
                Ok(match row {
                    Some(r) => {
                        let naive: chrono::NaiveDateTime = r.try_get("expires_at")?;
                        Some(SessionRow {
                            id: r.try_get("id")?,
                            admin_id: r.try_get("admin_id")?,
                            csrf_token: r.try_get("csrf_token")?,
                            expires_at: DateTime::from_naive_utc_and_offset(naive, Utc),
                        })
                    }
                    None => None,
                })
            }
        }
    }

    pub async fn delete_session(&self, token_hash: &str) -> Result<()> {
        match self {
            Self::Sqlite(p) => {
                sqlx::query("DELETE FROM sessions WHERE token_hash = ?")
                    .bind(token_hash)
                    .execute(p)
                    .await?;
            }
            Self::Postgres(p) => {
                sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
                    .bind(token_hash)
                    .execute(p)
                    .await?;
            }
            Self::Mysql(p) => {
                sqlx::query("DELETE FROM sessions WHERE token_hash = ?")
                    .bind(token_hash)
                    .execute(p)
                    .await?;
            }
        }
        Ok(())
    }

    pub async fn set_setting(&self, key: &str, value_json: &str) -> Result<()> {
        let now = Utc::now();
        match self {
            Self::Sqlite(p) => {
                sqlx::query(
                    "INSERT INTO settings (key, value_json, updated_at) VALUES (?, ?, ?) ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
                )
                .bind(key)
                .bind(value_json)
                .bind(now.to_rfc3339())
                .execute(p)
                .await?;
            }
            Self::Postgres(p) => {
                sqlx::query(
                    "INSERT INTO settings (key, value_json, updated_at) VALUES ($1, $2, $3) ON CONFLICT (key) DO UPDATE SET value_json = EXCLUDED.value_json, updated_at = EXCLUDED.updated_at",
                )
                .bind(key)
                .bind(value_json)
                .bind(now)
                .execute(p)
                .await?;
            }
            Self::Mysql(p) => {
                sqlx::query(
                    "INSERT INTO settings (`key`, value_json, updated_at) VALUES (?, ?, ?) ON DUPLICATE KEY UPDATE value_json = VALUES(value_json), updated_at = VALUES(updated_at)",
                )
                .bind(key)
                .bind(value_json)
                .bind(now.naive_utc())
                .execute(p)
                .await?;
            }
        }
        Ok(())
    }

    pub async fn get_setting(&self, key: &str) -> Result<Option<String>> {
        match self {
            Self::Sqlite(p) => {
                let r = sqlx::query("SELECT value_json FROM settings WHERE key = ?")
                    .bind(key)
                    .fetch_optional(p)
                    .await?;
                Ok(r.map(|row| row.get::<String, _>("value_json")))
            }
            Self::Postgres(p) => {
                let r = sqlx::query("SELECT value_json FROM settings WHERE key = $1")
                    .bind(key)
                    .fetch_optional(p)
                    .await?;
                Ok(r.map(|row| row.get::<String, _>("value_json")))
            }
            Self::Mysql(p) => {
                let r = sqlx::query("SELECT value_json FROM settings WHERE `key` = ?")
                    .bind(key)
                    .fetch_optional(p)
                    .await?;
                Ok(r.map(|row| row.get::<String, _>("value_json")))
            }
        }
    }

    pub async fn record_audit_log(
        &self,
        actor_type: &str,
        actor_id: Option<i64>,
        action: &str,
        details_json: &str,
        ip: &str,
    ) -> Result<()> {
        let now = Utc::now();
        match self {
            Self::Sqlite(p) => {
                sqlx::query(
                    "INSERT INTO audit_logs (actor_type, actor_id, action, details_json, ip, created_at) VALUES (?, ?, ?, ?, ?, ?)",
                )
                .bind(actor_type)
                .bind(actor_id)
                .bind(action)
                .bind(details_json)
                .bind(ip)
                .bind(now.to_rfc3339())
                .execute(p)
                .await?;
            }
            Self::Postgres(p) => {
                sqlx::query(
                    "INSERT INTO audit_logs (actor_type, actor_id, action, details_json, ip, created_at) VALUES ($1, $2, $3, $4, $5, $6)",
                )
                .bind(actor_type)
                .bind(actor_id)
                .bind(action)
                .bind(details_json)
                .bind(ip)
                .bind(now)
                .execute(p)
                .await?;
            }
            Self::Mysql(p) => {
                sqlx::query(
                    "INSERT INTO audit_logs (actor_type, actor_id, action, details_json, ip, created_at) VALUES (?, ?, ?, ?, ?, ?)",
                )
                .bind(actor_type)
                .bind(actor_id)
                .bind(action)
                .bind(details_json)
                .bind(ip)
                .bind(now.naive_utc())
                .execute(p)
                .await?;
            }
        }
        Ok(())
    }
}
