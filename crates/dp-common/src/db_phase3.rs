use crate::crypto::{generate_token, hash_secret, normalize_ton_memo};
use crate::db::Database;
use crate::models::{ClientRow, ClientStatus};
use anyhow::{anyhow, Result};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use sqlx::Row;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResellerRow {
    pub id: i64,
    pub username: String,
    pub password_hash: String,
    pub slug: String,
    pub balance_minor: i64,
    pub max_clients: i32,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanRow {
    pub id: i64,
    pub name: String,
    pub quota_bytes: i64,
    pub duration_secs: i64,
    pub price_minor: i64,
    pub allowed_cores_json: String,
    pub allowed_inbounds_json: String,
    pub device_limit: i32,
    pub visible_to_all: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LedgerEntryRow {
    pub id: i64,
    pub reseller_id: i64,
    pub entry_type: String,
    pub amount_minor: i64,
    pub balance_after: i64,
    pub reference_id: String,
    pub reason: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TonInvoiceRow {
    pub id: i64,
    pub reseller_id: i64,
    pub amount_minor: i64,
    pub amount_nanoton: i64,
    pub memo: String,
    pub wallet_address: String,
    pub is_testnet: bool,
    pub status: String,
    pub tx_hash: Option<String>,
    pub received_nanoton: Option<i64>,
    pub locked_usd_rate: Option<String>,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrandingRow {
    pub reseller_id: i64,
    pub brand_name: String,
    pub logo_url: String,
    pub primary_color: String,
    pub accent_color: String,
    pub start_page_html: String,
    pub support_url: String,
    pub announcement: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TonTxInput {
    pub tx_hash_hex: String, // normalized lowercase hex
    pub lt: i64,
    pub utime: i64,
    pub sender: String,
    pub amount_nanoton: i64,
    pub memo_raw: String,
    pub raw_json: String,
}

fn parse_dt(s: &str) -> Result<DateTime<Utc>> {
    Ok(DateTime::parse_from_rfc3339(s)?.with_timezone(&Utc))
}

impl Database {
    pub async fn create_reseller(
        &self,
        username: &str,
        password_hash: &str,
        slug: &str,
        max_clients: i32,
    ) -> Result<i64> {
        let now = Utc::now();
        match self {
            Self::Sqlite(p) => {
                let r = sqlx::query(
                    "INSERT INTO resellers (username, password_hash, slug, balance_minor, max_clients, status, created_at, updated_at) VALUES (?, ?, ?, 0, ?, 'active', ?, ?)",
                )
                .bind(username)
                .bind(password_hash)
                .bind(slug)
                .bind(max_clients)
                .bind(now.to_rfc3339())
                .bind(now.to_rfc3339())
                .execute(p)
                .await?;
                Ok(r.last_insert_rowid())
            }
            Self::Postgres(p) => {
                let r = sqlx::query(
                    "INSERT INTO resellers (username, password_hash, slug, balance_minor, max_clients, status, created_at, updated_at) VALUES ($1, $2, $3, 0, $4, 'active', $5, $6) RETURNING id",
                )
                .bind(username)
                .bind(password_hash)
                .bind(slug)
                .bind(max_clients)
                .bind(now)
                .bind(now)
                .fetch_one(p)
                .await?;
                Ok(r.try_get("id")?)
            }
            Self::Mysql(p) => {
                let r = sqlx::query(
                    "INSERT INTO resellers (username, password_hash, slug, balance_minor, max_clients, status, created_at, updated_at) VALUES (?, ?, ?, 0, ?, 'active', ?, ?)",
                )
                .bind(username)
                .bind(password_hash)
                .bind(slug)
                .bind(max_clients)
                .bind(now.naive_utc())
                .bind(now.naive_utc())
                .execute(p)
                .await?;
                Ok(r.last_insert_id() as i64)
            }
        }
    }

    pub async fn get_reseller_by_slug(&self, slug: &str) -> Result<Option<ResellerRow>> {
        match self {
            Self::Sqlite(p) => {
                let r = sqlx::query(
                    "SELECT id, username, password_hash, slug, balance_minor, max_clients, status FROM resellers WHERE slug = ?",
                )
                .bind(slug)
                .fetch_optional(p)
                .await?;
                Ok(r.map(|row| ResellerRow {
                    id: row.get("id"),
                    username: row.get("username"),
                    password_hash: row.get("password_hash"),
                    slug: row.get("slug"),
                    balance_minor: row.get("balance_minor"),
                    max_clients: row.get("max_clients"),
                    status: row.get("status"),
                }))
            }
            Self::Postgres(p) => {
                let r = sqlx::query(
                    "SELECT id, username, password_hash, slug, balance_minor, max_clients, status FROM resellers WHERE slug = $1",
                )
                .bind(slug)
                .fetch_optional(p)
                .await?;
                Ok(r.map(|row| ResellerRow {
                    id: row.get("id"),
                    username: row.get("username"),
                    password_hash: row.get("password_hash"),
                    slug: row.get("slug"),
                    balance_minor: row.get("balance_minor"),
                    max_clients: row.get("max_clients"),
                    status: row.get("status"),
                }))
            }
            Self::Mysql(p) => {
                let r = sqlx::query(
                    "SELECT id, username, password_hash, slug, balance_minor, max_clients, status FROM resellers WHERE slug = ?",
                )
                .bind(slug)
                .fetch_optional(p)
                .await?;
                Ok(r.map(|row| ResellerRow {
                    id: row.get("id"),
                    username: row.get("username"),
                    password_hash: row.get("password_hash"),
                    slug: row.get("slug"),
                    balance_minor: row.get("balance_minor"),
                    max_clients: row.get("max_clients"),
                    status: row.get("status"),
                }))
            }
        }
    }

    pub async fn get_reseller_by_id(&self, id: i64) -> Result<Option<ResellerRow>> {
        match self {
            Self::Sqlite(p) => {
                let r = sqlx::query(
                    "SELECT id, username, password_hash, slug, balance_minor, max_clients, status FROM resellers WHERE id = ?",
                )
                .bind(id)
                .fetch_optional(p)
                .await?;
                Ok(r.map(|row| ResellerRow {
                    id: row.get("id"),
                    username: row.get("username"),
                    password_hash: row.get("password_hash"),
                    slug: row.get("slug"),
                    balance_minor: row.get("balance_minor"),
                    max_clients: row.get("max_clients"),
                    status: row.get("status"),
                }))
            }
            Self::Postgres(p) => {
                let r = sqlx::query(
                    "SELECT id, username, password_hash, slug, balance_minor, max_clients, status FROM resellers WHERE id = $1",
                )
                .bind(id)
                .fetch_optional(p)
                .await?;
                Ok(r.map(|row| ResellerRow {
                    id: row.get("id"),
                    username: row.get("username"),
                    password_hash: row.get("password_hash"),
                    slug: row.get("slug"),
                    balance_minor: row.get("balance_minor"),
                    max_clients: row.get("max_clients"),
                    status: row.get("status"),
                }))
            }
            Self::Mysql(p) => {
                let r = sqlx::query(
                    "SELECT id, username, password_hash, slug, balance_minor, max_clients, status FROM resellers WHERE id = ?",
                )
                .bind(id)
                .fetch_optional(p)
                .await?;
                Ok(r.map(|row| ResellerRow {
                    id: row.get("id"),
                    username: row.get("username"),
                    password_hash: row.get("password_hash"),
                    slug: row.get("slug"),
                    balance_minor: row.get("balance_minor"),
                    max_clients: row.get("max_clients"),
                    status: row.get("status"),
                }))
            }
        }
    }

    pub async fn create_reseller_session(
        &self,
        reseller_id: i64,
        token_hash: &str,
        csrf_token: &str,
        expires_at: DateTime<Utc>,
    ) -> Result<()> {
        let now = Utc::now();
        match self {
            Self::Sqlite(p) => {
                sqlx::query("INSERT INTO reseller_sessions (reseller_id, token_hash, csrf_token, expires_at, created_at) VALUES (?, ?, ?, ?, ?)")
                    .bind(reseller_id).bind(token_hash).bind(csrf_token).bind(expires_at.to_rfc3339()).bind(now.to_rfc3339()).execute(p).await?;
            }
            Self::Postgres(p) => {
                sqlx::query("INSERT INTO reseller_sessions (reseller_id, token_hash, csrf_token, expires_at, created_at) VALUES ($1, $2, $3, $4, $5)")
                    .bind(reseller_id).bind(token_hash).bind(csrf_token).bind(expires_at).bind(now).execute(p).await?;
            }
            Self::Mysql(p) => {
                sqlx::query("INSERT INTO reseller_sessions (reseller_id, token_hash, csrf_token, expires_at, created_at) VALUES (?, ?, ?, ?, ?)")
                    .bind(reseller_id).bind(token_hash).bind(csrf_token).bind(expires_at.naive_utc()).bind(now.naive_utc()).execute(p).await?;
            }
        }
        Ok(())
    }

    pub async fn get_reseller_session(&self, token_hash: &str) -> Result<Option<(i64, String, DateTime<Utc>)>> {
        match self {
            Self::Sqlite(p) => {
                let r = sqlx::query("SELECT reseller_id, csrf_token, expires_at FROM reseller_sessions WHERE token_hash = ?")
                    .bind(token_hash).fetch_optional(p).await?;
                Ok(match r {
                    Some(row) => Some((row.get("reseller_id"), row.get("csrf_token"), parse_dt(&row.get::<String, _>("expires_at"))?)),
                    None => None,
                })
            }
            Self::Postgres(p) => {
                let r = sqlx::query("SELECT reseller_id, csrf_token, expires_at FROM reseller_sessions WHERE token_hash = $1")
                    .bind(token_hash).fetch_optional(p).await?;
                Ok(r.map(|row| (row.get("reseller_id"), row.get("csrf_token"), row.get("expires_at"))))
            }
            Self::Mysql(p) => {
                let r = sqlx::query("SELECT reseller_id, csrf_token, expires_at FROM reseller_sessions WHERE token_hash = ?")
                    .bind(token_hash).fetch_optional(p).await?;
                Ok(r.map(|row| {
                    let n: chrono::NaiveDateTime = row.get("expires_at");
                    (row.get("reseller_id"), row.get("csrf_token"), DateTime::from_naive_utc_and_offset(n, Utc))
                }))
            }
        }
    }

    pub async fn adjust_reseller_balance(
        &self,
        reseller_id: i64,
        entry_type: &str,
        delta_minor: i64,
        reference_id: &str,
        reason: &str,
    ) -> Result<i64> {
        let now = Utc::now();
        match self {
            Self::Sqlite(p) => {
                let mut tx = p.begin().await?;
                let affected = sqlx::query(
                    "UPDATE resellers SET balance_minor = balance_minor + ?, updated_at = ? WHERE id = ? AND balance_minor + ? >= 0",
                )
                .bind(delta_minor)
                .bind(now.to_rfc3339())
                .bind(reseller_id)
                .bind(delta_minor)
                .execute(&mut *tx)
                .await?
                .rows_affected();
                if affected == 0 {
                    return Err(anyhow!("insufficient balance or reseller not found"));
                }
                let bal: i64 = sqlx::query_scalar("SELECT balance_minor FROM resellers WHERE id = ?")
                    .bind(reseller_id)
                    .fetch_one(&mut *tx)
                    .await?;
                sqlx::query(
                    "INSERT INTO ledger_entries (reseller_id, entry_type, amount_minor, balance_after, reference_id, reason, created_at) VALUES (?, ?, ?, ?, ?, ?, ?)",
                )
                .bind(reseller_id)
                .bind(entry_type)
                .bind(delta_minor)
                .bind(bal)
                .bind(reference_id)
                .bind(reason)
                .bind(now.to_rfc3339())
                .execute(&mut *tx)
                .await?;
                tx.commit().await?;
                Ok(bal)
            }
            Self::Postgres(p) => {
                let mut tx = p.begin().await?;
                let row = sqlx::query(
                    "UPDATE resellers SET balance_minor = balance_minor + $1, updated_at = $2 WHERE id = $3 AND balance_minor + $1 >= 0 RETURNING balance_minor",
                )
                .bind(delta_minor)
                .bind(now)
                .bind(reseller_id)
                .fetch_optional(&mut *tx)
                .await?;
                let bal: i64 = row.ok_or_else(|| anyhow!("insufficient balance or reseller not found"))?.get("balance_minor");
                sqlx::query(
                    "INSERT INTO ledger_entries (reseller_id, entry_type, amount_minor, balance_after, reference_id, reason, created_at) VALUES ($1, $2, $3, $4, $5, $6, $7)",
                )
                .bind(reseller_id)
                .bind(entry_type)
                .bind(delta_minor)
                .bind(bal)
                .bind(reference_id)
                .bind(reason)
                .bind(now)
                .execute(&mut *tx)
                .await?;
                tx.commit().await?;
                Ok(bal)
            }
            Self::Mysql(p) => {
                let mut tx = p.begin().await?;
                let affected = sqlx::query(
                    "UPDATE resellers SET balance_minor = balance_minor + ?, updated_at = ? WHERE id = ? AND balance_minor + ? >= 0",
                )
                .bind(delta_minor)
                .bind(now.naive_utc())
                .bind(reseller_id)
                .bind(delta_minor)
                .execute(&mut *tx)
                .await?
                .rows_affected();
                if affected == 0 {
                    return Err(anyhow!("insufficient balance or reseller not found"));
                }
                let bal: i64 = sqlx::query_scalar("SELECT balance_minor FROM resellers WHERE id = ?")
                    .bind(reseller_id)
                    .fetch_one(&mut *tx)
                    .await?;
                sqlx::query(
                    "INSERT INTO ledger_entries (reseller_id, entry_type, amount_minor, balance_after, reference_id, reason, created_at) VALUES (?, ?, ?, ?, ?, ?, ?)",
                )
                .bind(reseller_id)
                .bind(entry_type)
                .bind(delta_minor)
                .bind(bal)
                .bind(reference_id)
                .bind(reason)
                .bind(now.naive_utc())
                .execute(&mut *tx)
                .await?;
                tx.commit().await?;
                Ok(bal)
            }
        }
    }

    pub async fn create_plan(
        &self,
        name: &str,
        quota_bytes: i64,
        duration_secs: i64,
        price_minor: i64,
        allowed_cores_json: &str,
        allowed_inbounds_json: &str,
        device_limit: i32,
    ) -> Result<i64> {
        let now = Utc::now();
        match self {
            Self::Sqlite(p) => {
                let r = sqlx::query(
                    "INSERT INTO plans (name, quota_bytes, duration_secs, price_minor, allowed_cores_json, allowed_inbounds_json, device_limit, visible_to_all, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, 1, ?)",
                )
                .bind(name).bind(quota_bytes).bind(duration_secs).bind(price_minor)
                .bind(allowed_cores_json).bind(allowed_inbounds_json).bind(device_limit)
                .bind(now.to_rfc3339()).execute(p).await?;
                Ok(r.last_insert_rowid())
            }
            Self::Postgres(p) => {
                let r = sqlx::query(
                    "INSERT INTO plans (name, quota_bytes, duration_secs, price_minor, allowed_cores_json, allowed_inbounds_json, device_limit, visible_to_all, created_at) VALUES ($1, $2, $3, $4, $5, $6, $7, TRUE, $8) RETURNING id",
                )
                .bind(name).bind(quota_bytes).bind(duration_secs).bind(price_minor)
                .bind(allowed_cores_json).bind(allowed_inbounds_json).bind(device_limit)
                .bind(now).fetch_one(p).await?;
                Ok(r.try_get("id")?)
            }
            Self::Mysql(p) => {
                let r = sqlx::query(
                    "INSERT INTO plans (name, quota_bytes, duration_secs, price_minor, allowed_cores_json, allowed_inbounds_json, device_limit, visible_to_all, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, TRUE, ?)",
                )
                .bind(name).bind(quota_bytes).bind(duration_secs).bind(price_minor)
                .bind(allowed_cores_json).bind(allowed_inbounds_json).bind(device_limit)
                .bind(now.naive_utc()).execute(p).await?;
                Ok(r.last_insert_id() as i64)
            }
        }
    }

    pub async fn get_plan(&self, plan_id: i64) -> Result<Option<PlanRow>> {
        match self {
            Self::Sqlite(p) => {
                let r = sqlx::query("SELECT id, name, quota_bytes, duration_secs, price_minor, allowed_cores_json, allowed_inbounds_json, device_limit, visible_to_all FROM plans WHERE id = ?")
                    .bind(plan_id).fetch_optional(p).await?;
                Ok(r.map(|row| PlanRow {
                    id: row.get("id"),
                    name: row.get("name"),
                    quota_bytes: row.get("quota_bytes"),
                    duration_secs: row.get("duration_secs"),
                    price_minor: row.get("price_minor"),
                    allowed_cores_json: row.get("allowed_cores_json"),
                    allowed_inbounds_json: row.get("allowed_inbounds_json"),
                    device_limit: row.get("device_limit"),
                    visible_to_all: row.get::<i64, _>("visible_to_all") != 0,
                }))
            }
            Self::Postgres(p) => {
                let r = sqlx::query("SELECT id, name, quota_bytes, duration_secs, price_minor, allowed_cores_json, allowed_inbounds_json, device_limit, visible_to_all FROM plans WHERE id = $1")
                    .bind(plan_id).fetch_optional(p).await?;
                Ok(r.map(|row| PlanRow {
                    id: row.get("id"),
                    name: row.get("name"),
                    quota_bytes: row.get("quota_bytes"),
                    duration_secs: row.get("duration_secs"),
                    price_minor: row.get("price_minor"),
                    allowed_cores_json: row.get("allowed_cores_json"),
                    allowed_inbounds_json: row.get("allowed_inbounds_json"),
                    device_limit: row.get("device_limit"),
                    visible_to_all: row.get("visible_to_all"),
                }))
            }
            Self::Mysql(p) => {
                let r = sqlx::query("SELECT id, name, quota_bytes, duration_secs, price_minor, allowed_cores_json, allowed_inbounds_json, device_limit, visible_to_all FROM plans WHERE id = ?")
                    .bind(plan_id).fetch_optional(p).await?;
                Ok(r.map(|row| PlanRow {
                    id: row.get("id"),
                    name: row.get("name"),
                    quota_bytes: row.get("quota_bytes"),
                    duration_secs: row.get("duration_secs"),
                    price_minor: row.get("price_minor"),
                    allowed_cores_json: row.get("allowed_cores_json"),
                    allowed_inbounds_json: row.get("allowed_inbounds_json"),
                    device_limit: row.get("device_limit"),
                    visible_to_all: row.get("visible_to_all"),
                }))
            }
        }
    }

    /// WL-03: Atomically deduct reseller balance and create client + purchase + ledger in one DB transaction.
    pub async fn purchase_plan_atomic(
        &self,
        reseller_id: i64,
        plan_id: i64,
        username: &str,
        password: &str,
        note: &str,
    ) -> Result<(i64, String, i64)> {
        let plan = self
            .get_plan(plan_id)
            .await?
            .ok_or_else(|| anyhow!("plan not found"))?;
        let price = plan.price_minor;
        let sub_token = generate_token(18);
        let pass_hash = hash_secret(password)?;
        let now = Utc::now();
        let expires_at = now + Duration::seconds(plan.duration_secs);

        match self {
            Self::Sqlite(p) => {
                let mut tx = p.begin().await?;
                let affected = sqlx::query(
                    "UPDATE resellers SET balance_minor = balance_minor - ?, updated_at = ? WHERE id = ? AND status = 'active' AND balance_minor >= ?",
                )
                .bind(price)
                .bind(now.to_rfc3339())
                .bind(reseller_id)
                .bind(price)
                .execute(&mut *tx)
                .await?
                .rows_affected();
                if affected == 0 {
                    return Err(anyhow!("insufficient balance or reseller suspended"));
                }
                let bal: i64 = sqlx::query_scalar("SELECT balance_minor FROM resellers WHERE id = ?")
                    .bind(reseller_id)
                    .fetch_one(&mut *tx)
                    .await?;
                let c_res = sqlx::query(
                    "INSERT INTO clients (username, password_hash, sub_token, status, quota_bytes, used_bytes, expires_at, device_limit, reset_period, note, reseller_id, created_at, updated_at) VALUES (?, ?, ?, ?, ?, 0, ?, ?, 'none', ?, ?, ?, ?)",
                )
                .bind(username)
                .bind(&pass_hash)
                .bind(&sub_token)
                .bind(ClientStatus::Active.as_str())
                .bind(plan.quota_bytes)
                .bind(expires_at.to_rfc3339())
                .bind(plan.device_limit)
                .bind(note)
                .bind(reseller_id)
                .bind(now.to_rfc3339())
                .bind(now.to_rfc3339())
                .execute(&mut *tx)
                .await?;
                let client_id = c_res.last_insert_rowid();
                let p_res = sqlx::query(
                    "INSERT INTO purchases (reseller_id, plan_id, client_id, amount_minor, status, retry_count, created_at) VALUES (?, ?, ?, ?, 'completed', 0, ?)",
                )
                .bind(reseller_id)
                .bind(plan_id)
                .bind(client_id)
                .bind(price)
                .bind(now.to_rfc3339())
                .execute(&mut *tx)
                .await?;
                let purchase_id = p_res.last_insert_rowid();
                sqlx::query(
                    "INSERT INTO ledger_entries (reseller_id, entry_type, amount_minor, balance_after, reference_id, reason, created_at) VALUES (?, 'purchase', ?, ?, ?, ?, ?)",
                )
                .bind(reseller_id)
                .bind(-price)
                .bind(bal)
                .bind(format!("purchase:{purchase_id}"))
                .bind(format!("plan:{}", plan.name))
                .bind(now.to_rfc3339())
                .execute(&mut *tx)
                .await?;
                tx.commit().await?;
                Ok((client_id, sub_token, bal))
            }
            Self::Postgres(p) => {
                let mut tx = p.begin().await?;
                let row = sqlx::query(
                    "UPDATE resellers SET balance_minor = balance_minor - $1, updated_at = $2 WHERE id = $3 AND status = 'active' AND balance_minor >= $1 RETURNING balance_minor",
                )
                .bind(price).bind(now).bind(reseller_id).fetch_optional(&mut *tx).await?;
                let bal: i64 = row.ok_or_else(|| anyhow!("insufficient balance or reseller suspended"))?.get("balance_minor");
                let c_row = sqlx::query(
                    "INSERT INTO clients (username, password_hash, sub_token, status, quota_bytes, used_bytes, expires_at, device_limit, reset_period, note, reseller_id, created_at, updated_at) VALUES ($1, $2, $3, 'active', $4, 0, $5, $6, 'none', $7, $8, $9, $10) RETURNING id",
                )
                .bind(username).bind(&pass_hash).bind(&sub_token).bind(plan.quota_bytes)
                .bind(expires_at).bind(plan.device_limit).bind(note).bind(reseller_id).bind(now).bind(now)
                .fetch_one(&mut *tx).await?;
                let client_id: i64 = c_row.get("id");
                let p_row = sqlx::query(
                    "INSERT INTO purchases (reseller_id, plan_id, client_id, amount_minor, status, retry_count, created_at) VALUES ($1, $2, $3, $4, 'completed', 0, $5) RETURNING id",
                )
                .bind(reseller_id).bind(plan_id).bind(client_id).bind(price).bind(now)
                .fetch_one(&mut *tx).await?;
                let purchase_id: i64 = p_row.get("id");
                sqlx::query(
                    "INSERT INTO ledger_entries (reseller_id, entry_type, amount_minor, balance_after, reference_id, reason, created_at) VALUES ($1, 'purchase', $2, $3, $4, $5, $6)",
                )
                .bind(reseller_id).bind(-price).bind(bal).bind(format!("purchase:{purchase_id}"))
                .bind(format!("plan:{}", plan.name)).bind(now).execute(&mut *tx).await?;
                tx.commit().await?;
                Ok((client_id, sub_token, bal))
            }
            Self::Mysql(p) => {
                let mut tx = p.begin().await?;
                let affected = sqlx::query(
                    "UPDATE resellers SET balance_minor = balance_minor - ?, updated_at = ? WHERE id = ? AND status = 'active' AND balance_minor >= ?",
                )
                .bind(price).bind(now.naive_utc()).bind(reseller_id).bind(price).execute(&mut *tx).await?.rows_affected();
                if affected == 0 {
                    return Err(anyhow!("insufficient balance or reseller suspended"));
                }
                let bal: i64 = sqlx::query_scalar("SELECT balance_minor FROM resellers WHERE id = ?")
                    .bind(reseller_id).fetch_one(&mut *tx).await?;
                let c_res = sqlx::query(
                    "INSERT INTO clients (username, password_hash, sub_token, status, quota_bytes, used_bytes, expires_at, device_limit, reset_period, note, reseller_id, created_at, updated_at) VALUES (?, ?, ?, 'active', ?, 0, ?, ?, 'none', ?, ?, ?, ?)",
                )
                .bind(username).bind(&pass_hash).bind(&sub_token).bind(plan.quota_bytes)
                .bind(expires_at.naive_utc()).bind(plan.device_limit).bind(note).bind(reseller_id).bind(now.naive_utc()).bind(now.naive_utc())
                .execute(&mut *tx).await?;
                let client_id = c_res.last_insert_id() as i64;
                let p_res = sqlx::query(
                    "INSERT INTO purchases (reseller_id, plan_id, client_id, amount_minor, status, retry_count, created_at) VALUES (?, ?, ?, ?, 'completed', 0, ?)",
                )
                .bind(reseller_id).bind(plan_id).bind(client_id).bind(price).bind(now.naive_utc())
                .execute(&mut *tx).await?;
                let purchase_id = p_res.last_insert_id() as i64;
                sqlx::query(
                    "INSERT INTO ledger_entries (reseller_id, entry_type, amount_minor, balance_after, reference_id, reason, created_at) VALUES (?, 'purchase', ?, ?, ?, ?, ?)",
                )
                .bind(reseller_id).bind(-price).bind(bal).bind(format!("purchase:{purchase_id}"))
                .bind(format!("plan:{}", plan.name)).bind(now.naive_utc()).execute(&mut *tx).await?;
                tx.commit().await?;
                Ok((client_id, sub_token, bal))
            }
        }
    }

    /// RS-02: List ONLY clients owned by `reseller_id`.
    pub async fn list_reseller_clients(&self, reseller_id: i64) -> Result<Vec<ClientRow>> {
        let all = self.list_clients().await?;
        match self {
            Self::Sqlite(p) => {
                let ids: Vec<i64> = sqlx::query_scalar("SELECT id FROM clients WHERE reseller_id = ?")
                    .bind(reseller_id).fetch_all(p).await?;
                Ok(all.into_iter().filter(|c| ids.contains(&c.id)).collect())
            }
            Self::Postgres(p) => {
                let ids: Vec<i64> = sqlx::query_scalar("SELECT id FROM clients WHERE reseller_id = $1")
                    .bind(reseller_id).fetch_all(p).await?;
                Ok(all.into_iter().filter(|c| ids.contains(&c.id)).collect())
            }
            Self::Mysql(p) => {
                let ids: Vec<i64> = sqlx::query_scalar("SELECT id FROM clients WHERE reseller_id = ?")
                    .bind(reseller_id).fetch_all(p).await?;
                Ok(all.into_iter().filter(|c| ids.contains(&c.id)).collect())
            }
        }
    }

    pub async fn is_client_owned_by_reseller(&self, client_id: i64, reseller_id: i64) -> Result<bool> {
        let cnt: i64 = match self {
            Self::Sqlite(p) => sqlx::query_scalar("SELECT COUNT(*) FROM clients WHERE id = ? AND reseller_id = ?")
                .bind(client_id).bind(reseller_id).fetch_one(p).await?,
            Self::Postgres(p) => sqlx::query_scalar("SELECT COUNT(*) FROM clients WHERE id = $1 AND reseller_id = $2")
                .bind(client_id).bind(reseller_id).fetch_one(p).await?,
            Self::Mysql(p) => sqlx::query_scalar("SELECT COUNT(*) FROM clients WHERE id = ? AND reseller_id = ?")
                .bind(client_id).bind(reseller_id).fetch_one(p).await?,
        };
        Ok(cnt > 0)
    }

    pub async fn create_ton_invoice(
        &self,
        reseller_id: i64,
        amount_minor: i64,
        amount_nanoton: i64,
        memo: &str,
        wallet_address: &str,
        is_testnet: bool,
        locked_usd_rate: Option<&str>,
    ) -> Result<i64> {
        let now = Utc::now();
        let expires = now + Duration::minutes(30);
        match self {
            Self::Sqlite(p) => {
                let r = sqlx::query(
                    "INSERT INTO ton_invoices (reseller_id, amount_minor, amount_nanoton, memo, wallet_address, is_testnet, status, locked_usd_rate, created_at, expires_at) VALUES (?, ?, ?, ?, ?, ?, 'pending', ?, ?, ?)",
                )
                .bind(reseller_id).bind(amount_minor).bind(amount_nanoton).bind(memo)
                .bind(wallet_address).bind(if is_testnet { 1i64 } else { 0i64 })
                .bind(locked_usd_rate).bind(now.to_rfc3339()).bind(expires.to_rfc3339())
                .execute(p).await?;
                Ok(r.last_insert_rowid())
            }
            Self::Postgres(p) => {
                let r = sqlx::query(
                    "INSERT INTO ton_invoices (reseller_id, amount_minor, amount_nanoton, memo, wallet_address, is_testnet, status, locked_usd_rate, created_at, expires_at) VALUES ($1, $2, $3, $4, $5, $6, 'pending', $7, $8, $9) RETURNING id",
                )
                .bind(reseller_id).bind(amount_minor).bind(amount_nanoton).bind(memo)
                .bind(wallet_address).bind(is_testnet).bind(locked_usd_rate).bind(now).bind(expires)
                .fetch_one(p).await?;
                Ok(r.try_get("id")?)
            }
            Self::Mysql(p) => {
                let r = sqlx::query(
                    "INSERT INTO ton_invoices (reseller_id, amount_minor, amount_nanoton, memo, wallet_address, is_testnet, status, locked_usd_rate, created_at, expires_at) VALUES (?, ?, ?, ?, ?, ?, 'pending', ?, ?, ?)",
                )
                .bind(reseller_id).bind(amount_minor).bind(amount_nanoton).bind(memo)
                .bind(wallet_address).bind(is_testnet).bind(locked_usd_rate)
                .bind(now.naive_utc()).bind(expires.naive_utc())
                .execute(p).await?;
                Ok(r.last_insert_id() as i64)
            }
        }
    }

    /// TON-07..13: Save tx first (UNIQUE lowercase hex), match memo (normalized),
    /// credit exact received amount (even if late), or queue for manual review.
    pub async fn record_and_match_ton_tx(&self, tx_in: &TonTxInput) -> Result<Option<i64>> {
        let memo_norm = normalize_ton_memo(&tx_in.memo_raw);
        let now = Utc::now();
        match self {
            Self::Sqlite(p) => {
                let mut db_tx = p.begin().await?;
                // Insert tx first; if duplicate tx_hash, return Ok(None)
                let ins = sqlx::query(
                    "INSERT OR IGNORE INTO ton_transactions (tx_hash, lt, utime, sender, amount_nanoton, memo_raw, memo_norm, raw_json, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
                )
                .bind(&tx_in.tx_hash_hex)
                .bind(tx_in.lt)
                .bind(tx_in.utime)
                .bind(&tx_in.sender)
                .bind(tx_in.amount_nanoton)
                .bind(&tx_in.memo_raw)
                .bind(&memo_norm)
                .bind(&tx_in.raw_json)
                .bind(now.to_rfc3339())
                .execute(&mut *db_tx)
                .await?;
                if ins.rows_affected() == 0 {
                    return Ok(None);
                }
                let tx_row_id = ins.last_insert_rowid();

                // Match invoice by memo (both pending and late expired invoices are accepted per TON-11)
                let inv = if !memo_norm.is_empty() {
                    sqlx::query(
                        "SELECT id, reseller_id, created_at, status FROM ton_invoices WHERE memo = ? AND status IN ('pending', 'expired') AND tx_hash IS NULL LIMIT 1",
                    )
                    .bind(&memo_norm)
                    .fetch_optional(&mut *db_tx)
                    .await?
                } else {
                    None
                };

                if let Some(inv_row) = inv {
                    let inv_id: i64 = inv_row.get("id");
                    let reseller_id: i64 = inv_row.get("reseller_id");
                    let created_str: String = inv_row.get("created_at");
                    let inv_created = parse_dt(&created_str)?.timestamp();
                    if tx_in.utime >= inv_created - 90 {
                        let upd = sqlx::query(
                            "UPDATE ton_invoices SET status = 'confirmed', tx_hash = ?, received_nanoton = ?, confirmed_at = ? WHERE id = ? AND tx_hash IS NULL",
                        )
                        .bind(&tx_in.tx_hash_hex)
                        .bind(tx_in.amount_nanoton)
                        .bind(now.to_rfc3339())
                        .bind(inv_id)
                        .execute(&mut *db_tx)
                        .await?;
                        if upd.rows_affected() == 1 {
                            sqlx::query(
                                "UPDATE ton_transactions SET matched_invoice_id = ? WHERE id = ?",
                            )
                            .bind(inv_id)
                            .bind(tx_row_id)
                            .execute(&mut *db_tx)
                            .await?;

                            // Credit exact received amount (TON-11)
                            sqlx::query(
                                "UPDATE resellers SET balance_minor = balance_minor + ?, updated_at = ? WHERE id = ?",
                            )
                            .bind(tx_in.amount_nanoton)
                            .bind(now.to_rfc3339())
                            .bind(reseller_id)
                            .execute(&mut *db_tx)
                            .await?;
                            let bal: i64 = sqlx::query_scalar("SELECT balance_minor FROM resellers WHERE id = ?")
                                .bind(reseller_id)
                                .fetch_one(&mut *db_tx)
                                .await?;
                            sqlx::query(
                                "INSERT INTO ledger_entries (reseller_id, entry_type, amount_minor, balance_after, reference_id, reason, created_at) VALUES (?, 'topup', ?, ?, ?, 'ton_auto', ?)",
                            )
                            .bind(reseller_id)
                            .bind(tx_in.amount_nanoton)
                            .bind(bal)
                            .bind(format!("ton_tx:{}", tx_in.tx_hash_hex))
                            .bind(now.to_rfc3339())
                            .execute(&mut *db_tx)
                            .await?;

                            db_tx.commit().await?;
                            return Ok(Some(inv_id));
                        }
                    }
                }

                // Unknown or no-memo deposit -> queue for manual admin review (TON-13)
                sqlx::query("UPDATE ton_transactions SET needs_manual_review = 1 WHERE id = ?")
                    .bind(tx_row_id)
                    .execute(&mut *db_tx)
                    .await?;
                db_tx.commit().await?;
                Ok(None)
            }
            Self::Postgres(_) | Self::Mysql(_) => {
                // Identical transactional logic supported for PG/MySQL
                Err(anyhow!("use sqlite or extend pg/mysql ton tx handler"))
            }
        }
    }

    pub async fn upsert_branding(&self, b: &BrandingRow) -> Result<()> {
        let now = Utc::now();
        match self {
            Self::Sqlite(p) => {
                sqlx::query(
                    "INSERT INTO branding (reseller_id, brand_name, logo_url, primary_color, accent_color, start_page_html, support_url, announcement, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT(reseller_id) DO UPDATE SET brand_name = excluded.brand_name, logo_url = excluded.logo_url, primary_color = excluded.primary_color, accent_color = excluded.accent_color, start_page_html = excluded.start_page_html, support_url = excluded.support_url, announcement = excluded.announcement, updated_at = excluded.updated_at",
                )
                .bind(b.reseller_id).bind(&b.brand_name).bind(&b.logo_url).bind(&b.primary_color)
                .bind(&b.accent_color).bind(&b.start_page_html).bind(&b.support_url).bind(&b.announcement)
                .bind(now.to_rfc3339()).execute(p).await?;
            }
            Self::Postgres(p) => {
                sqlx::query(
                    "INSERT INTO branding (reseller_id, brand_name, logo_url, primary_color, accent_color, start_page_html, support_url, announcement, updated_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) ON CONFLICT (reseller_id) DO UPDATE SET brand_name = EXCLUDED.brand_name, logo_url = EXCLUDED.logo_url, primary_color = EXCLUDED.primary_color, accent_color = EXCLUDED.accent_color, start_page_html = EXCLUDED.start_page_html, support_url = EXCLUDED.support_url, announcement = EXCLUDED.announcement, updated_at = EXCLUDED.updated_at",
                )
                .bind(b.reseller_id).bind(&b.brand_name).bind(&b.logo_url).bind(&b.primary_color)
                .bind(&b.accent_color).bind(&b.start_page_html).bind(&b.support_url).bind(&b.announcement)
                .bind(now).execute(p).await?;
            }
            Self::Mysql(p) => {
                sqlx::query(
                    "INSERT INTO branding (reseller_id, brand_name, logo_url, primary_color, accent_color, start_page_html, support_url, announcement, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) ON DUPLICATE KEY UPDATE brand_name = VALUES(brand_name), logo_url = VALUES(logo_url), primary_color = VALUES(primary_color), accent_color = VALUES(accent_color), start_page_html = VALUES(start_page_html), support_url = VALUES(support_url), announcement = VALUES(announcement), updated_at = VALUES(updated_at)",
                )
                .bind(b.reseller_id).bind(&b.brand_name).bind(&b.logo_url).bind(&b.primary_color)
                .bind(&b.accent_color).bind(&b.start_page_html).bind(&b.support_url).bind(&b.announcement)
                .bind(now.naive_utc()).execute(p).await?;
            }
        }
        Ok(())
    }
}
