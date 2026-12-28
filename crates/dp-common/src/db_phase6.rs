use crate::db::Database;
use anyhow::Result;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::Row;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportJobRow {
    pub id: i64,
    pub source: String,
    pub status: String,
    pub report_json: String,
    pub staging_dir: String,
    pub snapshot_path: Option<String>,
}

impl Database {
    pub async fn create_import_job(
        &self,
        source: &str,
        report_json: &str,
        staging_dir: &str,
    ) -> Result<i64> {
        let now = Utc::now();
        match self {
            Self::Sqlite(p) => {
                let r = sqlx::query(
                    "INSERT INTO import_jobs (source, status, report_json, staging_dir, created_at) VALUES (?, 'dry_run', ?, ?, ?)",
                )
                .bind(source).bind(report_json).bind(staging_dir).bind(now.to_rfc3339())
                .execute(p).await?;
                Ok(r.last_insert_rowid())
            }
            Self::Postgres(p) => {
                let r = sqlx::query(
                    "INSERT INTO import_jobs (source, status, report_json, staging_dir, created_at) VALUES ($1, 'dry_run', $2, $3, $4) RETURNING id",
                )
                .bind(source).bind(report_json).bind(staging_dir).bind(now)
                .fetch_one(p).await?;
                Ok(r.try_get("id")?)
            }
            Self::Mysql(p) => {
                let r = sqlx::query(
                    "INSERT INTO import_jobs (source, status, report_json, staging_dir, created_at) VALUES (?, 'dry_run', ?, ?, ?)",
                )
                .bind(source).bind(report_json).bind(staging_dir).bind(now.naive_utc())
                .execute(p).await?;
                Ok(r.last_insert_id() as i64)
            }
        }
    }

    pub async fn get_import_job(&self, id: i64) -> Result<Option<ImportJobRow>> {
        match self {
            Self::Sqlite(p) => {
                let r = sqlx::query(
                    "SELECT id, source, status, report_json, staging_dir, snapshot_path FROM import_jobs WHERE id = ?",
                )
                .bind(id).fetch_optional(p).await?;
                Ok(r.map(|row| ImportJobRow {
                    id: row.get("id"),
                    source: row.get("source"),
                    status: row.get("status"),
                    report_json: row.get("report_json"),
                    staging_dir: row.get("staging_dir"),
                    snapshot_path: row.get("snapshot_path"),
                }))
            }
            Self::Postgres(p) => {
                let r = sqlx::query(
                    "SELECT id, source, status, report_json, staging_dir, snapshot_path FROM import_jobs WHERE id = $1",
                )
                .bind(id).fetch_optional(p).await?;
                Ok(r.map(|row| ImportJobRow {
                    id: row.get("id"),
                    source: row.get("source"),
                    status: row.get("status"),
                    report_json: row.get("report_json"),
                    staging_dir: row.get("staging_dir"),
                    snapshot_path: row.get("snapshot_path"),
                }))
            }
            Self::Mysql(p) => {
                let r = sqlx::query(
                    "SELECT id, source, status, report_json, staging_dir, snapshot_path FROM import_jobs WHERE id = ?",
                )
                .bind(id).fetch_optional(p).await?;
                Ok(r.map(|row| ImportJobRow {
                    id: row.get("id"),
                    source: row.get("source"),
                    status: row.get("status"),
                    report_json: row.get("report_json"),
                    staging_dir: row.get("staging_dir"),
                    snapshot_path: row.get("snapshot_path"),
                }))
            }
        }
    }

    pub async fn update_import_job_status(
        &self,
        id: i64,
        status: &str,
        snapshot_path: Option<&str>,
    ) -> Result<()> {
        let now = Utc::now();
        match self {
            Self::Sqlite(p) => {
                sqlx::query("UPDATE import_jobs SET status = ?, snapshot_path = COALESCE(?, snapshot_path), completed_at = ? WHERE id = ?")
                    .bind(status).bind(snapshot_path).bind(now.to_rfc3339()).bind(id).execute(p).await?;
            }
            Self::Postgres(p) => {
                sqlx::query("UPDATE import_jobs SET status = $1, snapshot_path = COALESCE($2, snapshot_path), completed_at = $3 WHERE id = $4")
                    .bind(status).bind(snapshot_path).bind(now).bind(id).execute(p).await?;
            }
            Self::Mysql(p) => {
                sqlx::query("UPDATE import_jobs SET status = ?, snapshot_path = COALESCE(?, snapshot_path), completed_at = ? WHERE id = ?")
                    .bind(status).bind(snapshot_path).bind(now.naive_utc()).bind(id).execute(p).await?;
            }
        }
        Ok(())
    }
}
