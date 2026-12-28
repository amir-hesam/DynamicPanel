use crate::crypto::verify_secret;
use crate::db::Database;
use crate::db_phase3::BrandingRow;
use anyhow::{anyhow, Result};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use sqlx::Row;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceRow {
    pub id: i64,
    pub client_id: i64,
    pub device_id: String,
    pub device_name: String,
    pub platform: String,
    pub last_seen_at: DateTime<Utc>,
}

fn parse_dt(s: &str) -> Result<DateTime<Utc>> {
    Ok(DateTime::parse_from_rfc3339(s)?.with_timezone(&Utc))
}

impl Database {
    /// APP-01: Verify client username + password, returning `(client_id, device_limit, reseller_id, status)`.
    pub async fn verify_client_login(
        &self,
        username: &str,
        password: &str,
    ) -> Result<Option<(i64, i32, Option<i64>, String)>> {
        match self {
            Self::Sqlite(p) => {
                let r = sqlx::query(
                    "SELECT id, password_hash, device_limit, reseller_id, status FROM clients WHERE username = ?",
                )
                .bind(username)
                .fetch_optional(p)
                .await?;
                let Some(row) = r else { return Ok(None) };
                let hash: String = row.get("password_hash");
                if !verify_secret(password, &hash)? {
                    return Ok(None);
                }
                Ok(Some((
                    row.get("id"),
                    row.get("device_limit"),
                    row.get("reseller_id"),
                    row.get("status"),
                )))
            }
            Self::Postgres(p) => {
                let r = sqlx::query(
                    "SELECT id, password_hash, device_limit, reseller_id, status FROM clients WHERE username = $1",
                )
                .bind(username)
                .fetch_optional(p)
                .await?;
                let Some(row) = r else { return Ok(None) };
                let hash: String = row.get("password_hash");
                if !verify_secret(password, &hash)? {
                    return Ok(None);
                }
                Ok(Some((
                    row.get("id"),
                    row.get("device_limit"),
                    row.get("reseller_id"),
                    row.get("status"),
                )))
            }
            Self::Mysql(p) => {
                let r = sqlx::query(
                    "SELECT id, password_hash, device_limit, reseller_id, status FROM clients WHERE username = ?",
                )
                .bind(username)
                .fetch_optional(p)
                .await?;
                let Some(row) = r else { return Ok(None) };
                let hash: String = row.get("password_hash");
                if !verify_secret(password, &hash)? {
                    return Ok(None);
                }
                Ok(Some((
                    row.get("id"),
                    row.get("device_limit"),
                    row.get("reseller_id"),
                    row.get("status"),
                )))
            }
        }
    }

    /// APP-06: Register or update device, enforcing `device_limit` (0 = unlimited).
    pub async fn register_device_if_allowed(
        &self,
        client_id: i64,
        device_limit: i32,
        device_id: &str,
        device_name: &str,
        platform: &str,
    ) -> Result<()> {
        let now = Utc::now();
        match self {
            Self::Sqlite(p) => {
                let mut tx = p.begin().await?;
                let exists: i64 = sqlx::query_scalar(
                    "SELECT COUNT(*) FROM devices WHERE client_id = ? AND device_id = ?",
                )
                .bind(client_id)
                .bind(device_id)
                .fetch_one(&mut *tx)
                .await?;
                if exists == 0 && device_limit > 0 {
                    let cnt: i64 =
                        sqlx::query_scalar("SELECT COUNT(*) FROM devices WHERE client_id = ?")
                            .bind(client_id)
                            .fetch_one(&mut *tx)
                            .await?;
                    if cnt >= device_limit as i64 {
                        return Err(anyhow!("DEVICE_LIMIT_REACHED"));
                    }
                }
                sqlx::query(
                    "INSERT INTO devices (client_id, device_id, device_name, platform, last_seen_at, created_at) VALUES (?, ?, ?, ?, ?, ?) ON CONFLICT(client_id, device_id) DO UPDATE SET device_name = excluded.device_name, platform = excluded.platform, last_seen_at = excluded.last_seen_at",
                )
                .bind(client_id)
                .bind(device_id)
                .bind(device_name)
                .bind(platform)
                .bind(now.to_rfc3339())
                .bind(now.to_rfc3339())
                .execute(&mut *tx)
                .await?;
                tx.commit().await?;
                Ok(())
            }
            Self::Postgres(_) | Self::Mysql(_) => {
                Err(anyhow!("extend pg/mysql device registration"))
            }
        }
    }

    pub async fn list_client_devices(&self, client_id: i64) -> Result<Vec<DeviceRow>> {
        match self {
            Self::Sqlite(p) => {
                let rows = sqlx::query(
                    "SELECT id, client_id, device_id, device_name, platform, last_seen_at FROM devices WHERE client_id = ? ORDER BY last_seen_at DESC",
                )
                .bind(client_id)
                .fetch_all(p)
                .await?;
                rows.into_iter()
                    .map(|r| {
                        Ok(DeviceRow {
                            id: r.get("id"),
                            client_id: r.get("client_id"),
                            device_id: r.get("device_id"),
                            device_name: r.get("device_name"),
                            platform: r.get("platform"),
                            last_seen_at: parse_dt(&r.get::<String, _>("last_seen_at"))?,
                        })
                    })
                    .collect()
            }
            Self::Postgres(_) | Self::Mysql(_) => Ok(Vec::new()),
        }
    }

    pub async fn remove_client_device(&self, client_id: i64, device_id: &str) -> Result<bool> {
        let affected = match self {
            Self::Sqlite(p) => {
                sqlx::query("DELETE FROM app_sessions WHERE client_id = ? AND device_id = ?")
                    .bind(client_id)
                    .bind(device_id)
                    .execute(p)
                    .await?;
                sqlx::query("DELETE FROM devices WHERE client_id = ? AND device_id = ?")
                    .bind(client_id)
                    .bind(device_id)
                    .execute(p)
                    .await?
                    .rows_affected()
            }
            Self::Postgres(_) | Self::Mysql(_) => 0,
        };
        Ok(affected > 0)
    }

    pub async fn create_app_session(
        &self,
        client_id: i64,
        device_id: &str,
        token_hash: &str,
    ) -> Result<()> {
        let now = Utc::now();
        let exp = now + Duration::days(30);
        match self {
            Self::Sqlite(p) => {
                sqlx::query(
                    "INSERT INTO app_sessions (client_id, device_id, token_hash, expires_at, created_at) VALUES (?, ?, ?, ?, ?)",
                )
                .bind(client_id)
                .bind(device_id)
                .bind(token_hash)
                .bind(exp.to_rfc3339())
                .bind(now.to_rfc3339())
                .execute(p)
                .await?;
            }
            Self::Postgres(_) | Self::Mysql(_) => {}
        }
        Ok(())
    }

    pub async fn get_app_session(&self, token_hash: &str) -> Result<Option<(i64, String, DateTime<Utc>)>> {
        match self {
            Self::Sqlite(p) => {
                let r = sqlx::query(
                    "SELECT client_id, device_id, expires_at FROM app_sessions WHERE token_hash = ?",
                )
                .bind(token_hash)
                .fetch_optional(p)
                .await?;
                Ok(match r {
                    Some(row) => Some((
                        row.get("client_id"),
                        row.get("device_id"),
                        parse_dt(&row.get::<String, _>("expires_at"))?,
                    )),
                    None => None,
                })
            }
            Self::Postgres(_) | Self::Mysql(_) => Ok(None),
        }
    }

    pub async fn get_branding_for_reseller(&self, reseller_id: i64) -> Result<Option<BrandingRow>> {
        match self {
            Self::Sqlite(p) => {
                let r = sqlx::query(
                    "SELECT reseller_id, brand_name, logo_url, primary_color, accent_color, start_page_html, support_url, announcement FROM branding WHERE reseller_id = ?",
                )
                .bind(reseller_id)
                .fetch_optional(p)
                .await?;
                Ok(r.map(|row| BrandingRow {
                    reseller_id: row.get("reseller_id"),
                    brand_name: row.get("brand_name"),
                    logo_url: row.get("logo_url"),
                    primary_color: row.get("primary_color"),
                    accent_color: row.get("accent_color"),
                    start_page_html: row.get("start_page_html"),
                    support_url: row.get("support_url"),
                    announcement: row.get("announcement"),
                }))
            }
            Self::Postgres(_) | Self::Mysql(_) => Ok(None),
        }
    }
}
