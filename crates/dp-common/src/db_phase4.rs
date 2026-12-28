use crate::db::Database;
use anyhow::Result;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use sqlx::Row;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiTokenRow {
    pub id: i64,
    pub owner_type: String,
    pub owner_id: i64,
    pub name: String,
    pub scopes: Vec<String>,
    pub ip_allowlist: Vec<String>,
    pub expires_at: Option<DateTime<Utc>>,
    pub revoked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebhookRow {
    pub id: i64,
    pub owner_type: String,
    pub owner_id: i64,
    pub url: String,
    pub secret_enc: Vec<u8>,
    pub events: Vec<String>,
    pub enabled: bool,
}

fn parse_dt(s: &str) -> Result<DateTime<Utc>> {
    Ok(DateTime::parse_from_rfc3339(s)?.with_timezone(&Utc))
}

impl Database {
    pub async fn create_api_token(
        &self,
        owner_type: &str,
        owner_id: i64,
        name: &str,
        token_hash: &str,
        scopes: &[String],
        ip_allowlist: &[String],
        expires_at: Option<DateTime<Utc>>,
    ) -> Result<i64> {
        let now = Utc::now();
        let scopes_json = serde_json::to_string(scopes)?;
        let ips_json = serde_json::to_string(ip_allowlist)?;
        match self {
            Self::Sqlite(p) => {
                let r = sqlx::query(
                    "INSERT INTO api_tokens (owner_type, owner_id, name, token_hash, scopes_json, ip_allowlist_json, expires_at, revoked, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, 0, ?)",
                )
                .bind(owner_type).bind(owner_id).bind(name).bind(token_hash)
                .bind(scopes_json).bind(ips_json).bind(expires_at.map(|d| d.to_rfc3339())).bind(now.to_rfc3339())
                .execute(p).await?;
                Ok(r.last_insert_rowid())
            }
            Self::Postgres(p) => {
                let r = sqlx::query(
                    "INSERT INTO api_tokens (owner_type, owner_id, name, token_hash, scopes_json, ip_allowlist_json, expires_at, revoked, created_at) VALUES ($1, $2, $3, $4, $5, $6, $7, FALSE, $8) RETURNING id",
                )
                .bind(owner_type).bind(owner_id).bind(name).bind(token_hash)
                .bind(scopes_json).bind(ips_json).bind(expires_at).bind(now)
                .fetch_one(p).await?;
                Ok(r.try_get("id")?)
            }
            Self::Mysql(p) => {
                let r = sqlx::query(
                    "INSERT INTO api_tokens (owner_type, owner_id, name, token_hash, scopes_json, ip_allowlist_json, expires_at, revoked, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, FALSE, ?)",
                )
                .bind(owner_type).bind(owner_id).bind(name).bind(token_hash)
                .bind(scopes_json).bind(ips_json).bind(expires_at.map(|d| d.naive_utc())).bind(now.naive_utc())
                .execute(p).await?;
                Ok(r.last_insert_id() as i64)
            }
        }
    }

    pub async fn get_api_token_by_hash(&self, token_hash: &str) -> Result<Option<ApiTokenRow>> {
        match self {
            Self::Sqlite(p) => {
                let r = sqlx::query(
                    "SELECT id, owner_type, owner_id, name, scopes_json, ip_allowlist_json, expires_at, revoked FROM api_tokens WHERE token_hash = ?",
                )
                .bind(token_hash).fetch_optional(p).await?;
                Ok(match r {
                    Some(row) => {
                        let exp: Option<String> = row.get("expires_at");
                        Some(ApiTokenRow {
                            id: row.get("id"),
                            owner_type: row.get("owner_type"),
                            owner_id: row.get("owner_id"),
                            name: row.get("name"),
                            scopes: serde_json::from_str(&row.get::<String, _>("scopes_json")).unwrap_or_default(),
                            ip_allowlist: serde_json::from_str(&row.get::<String, _>("ip_allowlist_json")).unwrap_or_default(),
                            expires_at: exp.as_deref().map(parse_dt).transpose()?,
                            revoked: row.get::<i64, _>("revoked") != 0,
                        })
                    }
                    None => None,
                })
            }
            Self::Postgres(p) => {
                let r = sqlx::query(
                    "SELECT id, owner_type, owner_id, name, scopes_json, ip_allowlist_json, expires_at, revoked FROM api_tokens WHERE token_hash = $1",
                )
                .bind(token_hash).fetch_optional(p).await?;
                Ok(r.map(|row| ApiTokenRow {
                    id: row.get("id"),
                    owner_type: row.get("owner_type"),
                    owner_id: row.get("owner_id"),
                    name: row.get("name"),
                    scopes: serde_json::from_str(&row.get::<String, _>("scopes_json")).unwrap_or_default(),
                    ip_allowlist: serde_json::from_str(&row.get::<String, _>("ip_allowlist_json")).unwrap_or_default(),
                    expires_at: row.get("expires_at"),
                    revoked: row.get("revoked"),
                }))
            }
            Self::Mysql(p) => {
                let r = sqlx::query(
                    "SELECT id, owner_type, owner_id, name, scopes_json, ip_allowlist_json, expires_at, revoked FROM api_tokens WHERE token_hash = ?",
                )
                .bind(token_hash).fetch_optional(p).await?;
                Ok(r.map(|row| {
                    let exp: Option<chrono::NaiveDateTime> = row.get("expires_at");
                    ApiTokenRow {
                        id: row.get("id"),
                        owner_type: row.get("owner_type"),
                        owner_id: row.get("owner_id"),
                        name: row.get("name"),
                        scopes: serde_json::from_str(&row.get::<String, _>("scopes_json")).unwrap_or_default(),
                        ip_allowlist: serde_json::from_str(&row.get::<String, _>("ip_allowlist_json")).unwrap_or_default(),
                        expires_at: exp.map(|d| DateTime::from_naive_utc_and_offset(d, Utc)),
                        revoked: row.get("revoked"),
                    }
                }))
            }
        }
    }

    pub async fn revoke_api_token(&self, id: i64) -> Result<bool> {
        let affected = match self {
            Self::Sqlite(p) => sqlx::query("UPDATE api_tokens SET revoked = 1 WHERE id = ?")
                .bind(id).execute(p).await?.rows_affected(),
            Self::Postgres(p) => sqlx::query("UPDATE api_tokens SET revoked = TRUE WHERE id = $1")
                .bind(id).execute(p).await?.rows_affected(),
            Self::Mysql(p) => sqlx::query("UPDATE api_tokens SET revoked = TRUE WHERE id = ?")
                .bind(id).execute(p).await?.rows_affected(),
        };
        Ok(affected > 0)
    }

    pub async fn get_idempotency(&self, actor_key: &str, idem_key: &str) -> Result<Option<(i32, String)>> {
        match self {
            Self::Sqlite(p) => {
                let r = sqlx::query("SELECT status_code, response_json FROM idempotency_keys WHERE actor_key = ? AND idem_key = ?")
                    .bind(actor_key).bind(idem_key).fetch_optional(p).await?;
                Ok(r.map(|row| (row.get("status_code"), row.get("response_json"))))
            }
            Self::Postgres(p) => {
                let r = sqlx::query("SELECT status_code, response_json FROM idempotency_keys WHERE actor_key = $1 AND idem_key = $2")
                    .bind(actor_key).bind(idem_key).fetch_optional(p).await?;
                Ok(r.map(|row| (row.get("status_code"), row.get("response_json"))))
            }
            Self::Mysql(p) => {
                let r = sqlx::query("SELECT status_code, response_json FROM idempotency_keys WHERE actor_key = ? AND idem_key = ?")
                    .bind(actor_key).bind(idem_key).fetch_optional(p).await?;
                Ok(r.map(|row| (row.get("status_code"), row.get("response_json"))))
            }
        }
    }

    pub async fn save_idempotency(&self, actor_key: &str, idem_key: &str, status_code: i32, response_json: &str) -> Result<()> {
        let now = Utc::now();
        match self {
            Self::Sqlite(p) => {
                sqlx::query("INSERT OR IGNORE INTO idempotency_keys (actor_key, idem_key, status_code, response_json, created_at) VALUES (?, ?, ?, ?, ?)")
                    .bind(actor_key).bind(idem_key).bind(status_code).bind(response_json).bind(now.to_rfc3339()).execute(p).await?;
            }
            Self::Postgres(p) => {
                sqlx::query("INSERT INTO idempotency_keys (actor_key, idem_key, status_code, response_json, created_at) VALUES ($1, $2, $3, $4, $5) ON CONFLICT (actor_key, idem_key) DO NOTHING")
                    .bind(actor_key).bind(idem_key).bind(status_code).bind(response_json).bind(now).execute(p).await?;
            }
            Self::Mysql(p) => {
                sqlx::query("INSERT IGNORE INTO idempotency_keys (actor_key, idem_key, status_code, response_json, created_at) VALUES (?, ?, ?, ?, ?)")
                    .bind(actor_key).bind(idem_key).bind(status_code).bind(response_json).bind(now.naive_utc()).execute(p).await?;
            }
        }
        Ok(())
    }

    pub async fn create_webhook(
        &self,
        owner_type: &str,
        owner_id: i64,
        url: &str,
        secret_enc: &[u8],
        events: &[String],
    ) -> Result<i64> {
        let now = Utc::now();
        let events_json = serde_json::to_string(events)?;
        match self {
            Self::Sqlite(p) => {
                let r = sqlx::query(
                    "INSERT INTO webhooks (owner_type, owner_id, url, secret_enc, events_json, enabled, created_at) VALUES (?, ?, ?, ?, ?, 1, ?)",
                )
                .bind(owner_type).bind(owner_id).bind(url).bind(secret_enc).bind(events_json).bind(now.to_rfc3339())
                .execute(p).await?;
                Ok(r.last_insert_rowid())
            }
            Self::Postgres(p) => {
                let r = sqlx::query(
                    "INSERT INTO webhooks (owner_type, owner_id, url, secret_enc, events_json, enabled, created_at) VALUES ($1, $2, $3, $4, $5, TRUE, $6) RETURNING id",
                )
                .bind(owner_type).bind(owner_id).bind(url).bind(secret_enc).bind(events_json).bind(now)
                .fetch_one(p).await?;
                Ok(r.try_get("id")?)
            }
            Self::Mysql(p) => {
                let r = sqlx::query(
                    "INSERT INTO webhooks (owner_type, owner_id, url, secret_enc, events_json, enabled, created_at) VALUES (?, ?, ?, ?, ?, TRUE, ?)",
                )
                .bind(owner_type).bind(owner_id).bind(url).bind(secret_enc).bind(events_json).bind(now.naive_utc())
                .execute(p).await?;
                Ok(r.last_insert_id() as i64)
            }
        }
    }

    pub async fn list_active_webhooks_for_event(&self, event: &str) -> Result<Vec<WebhookRow>> {
        let rows = match self {
            Self::Sqlite(p) => {
                let r = sqlx::query("SELECT id, owner_type, owner_id, url, secret_enc, events_json, enabled FROM webhooks WHERE enabled = 1")
                    .fetch_all(p).await?;
                r.into_iter().map(|row| WebhookRow {
                    id: row.get("id"),
                    owner_type: row.get("owner_type"),
                    owner_id: row.get("owner_id"),
                    url: row.get("url"),
                    secret_enc: row.get("secret_enc"),
                    events: serde_json::from_str(&row.get::<String, _>("events_json")).unwrap_or_default(),
                    enabled: row.get::<i64, _>("enabled") != 0,
                }).collect::<Vec<_>>()
            }
            Self::Postgres(p) => {
                let r = sqlx::query("SELECT id, owner_type, owner_id, url, secret_enc, events_json, enabled FROM webhooks WHERE enabled = TRUE")
                    .fetch_all(p).await?;
                r.into_iter().map(|row| WebhookRow {
                    id: row.get("id"),
                    owner_type: row.get("owner_type"),
                    owner_id: row.get("owner_id"),
                    url: row.get("url"),
                    secret_enc: row.get("secret_enc"),
                    events: serde_json::from_str(&row.get::<String, _>("events_json")).unwrap_or_default(),
                    enabled: row.get("enabled"),
                }).collect::<Vec<_>>()
            }
            Self::Mysql(p) => {
                let r = sqlx::query("SELECT id, owner_type, owner_id, url, secret_enc, events_json, enabled FROM webhooks WHERE enabled = TRUE")
                    .fetch_all(p).await?;
                r.into_iter().map(|row| WebhookRow {
                    id: row.get("id"),
                    owner_type: row.get("owner_type"),
                    owner_id: row.get("owner_id"),
                    url: row.get("url"),
                    secret_enc: row.get("secret_enc"),
                    events: serde_json::from_str(&row.get::<String, _>("events_json")).unwrap_or_default(),
                    enabled: row.get("enabled"),
                }).collect::<Vec<_>>()
            }
        };
        Ok(rows.into_iter().filter(|w| w.events.is_empty() || w.events.iter().any(|e| e == event)).collect())
    }

    /// Renew a client's quota & expiry atomically against reseller balance (API-01).
    pub async fn renew_client_with_plan(
        &self,
        reseller_id: Option<i64>,
        client_id: i64,
        add_quota_bytes: i64,
        add_duration_secs: i64,
        price_minor: i64,
    ) -> Result<()> {
        let now = Utc::now();
        match self {
            Self::Sqlite(p) => {
                let mut tx = p.begin().await?;
                if let Some(rid) = reseller_id {
                    let aff = sqlx::query(
                        "UPDATE resellers SET balance_minor = balance_minor - ?, updated_at = ? WHERE id = ? AND status = 'active' AND balance_minor >= ?",
                    )
                    .bind(price_minor).bind(now.to_rfc3339()).bind(rid).bind(price_minor)
                    .execute(&mut *tx).await?.rows_affected();
                    if aff == 0 {
                        return Err(anyhow::anyhow!("insufficient balance or suspended"));
                    }
                    let bal: i64 = sqlx::query_scalar("SELECT balance_minor FROM resellers WHERE id = ?")
                        .bind(rid).fetch_one(&mut *tx).await?;
                    sqlx::query(
                        "INSERT INTO ledger_entries (reseller_id, entry_type, amount_minor, balance_after, reference_id, reason, created_at) VALUES (?, 'purchase', ?, ?, ?, 'renew', ?)",
                    )
                    .bind(rid).bind(-price_minor).bind(bal).bind(format!("renew:{client_id}")).bind(now.to_rfc3339())
                    .execute(&mut *tx).await?;
                }
                let new_exp = (now + Duration::seconds(add_duration_secs)).to_rfc3339();
                sqlx::query(
                    "UPDATE clients SET quota_bytes = quota_bytes + ?, expires_at = COALESCE(expires_at, ?), status = 'active', updated_at = ? WHERE id = ?",
                )
                .bind(add_quota_bytes).bind(new_exp).bind(now.to_rfc3339()).bind(client_id)
                .execute(&mut *tx).await?;
                tx.commit().await?;
                Ok(())
            }
            Self::Postgres(_) | Self::Mysql(_) => Err(anyhow::anyhow!("extend pg/mysql renew")),
        }
    }
}
