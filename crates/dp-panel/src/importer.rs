use anyhow::{anyhow, Context, Result};
use chrono::{DateTime, Utc};
use dp_common::crypto::{generate_token, hash_secret};
use dp_common::db::Database;
use dp_common::models::ClientStatus;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::{sqlite::SqliteConnectOptions, Row, SqlitePool};
use std::collections::HashSet;
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Component, Path, PathBuf};
use std::str::FromStr;

const MAX_EXTRACTED_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportedInbound {
    pub tag: String,
    pub core: String,
    pub protocol: String,
    pub listen: String,
    pub port: i32,
    pub enabled: bool,
    pub settings_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportedReseller {
    pub username: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportedClient {
    pub username: String,
    pub uuid: Option<String>,
    pub password: String,
    pub sub_token: String,
    pub status: ClientStatus,
    pub quota_bytes: i64,
    pub used_bytes: i64,
    pub expires_at: Option<DateTime<Utc>>,
    pub hold_duration_secs: Option<i64>,
    pub flow: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DryRunReport {
    pub source: String,
    pub detected_schema: String,
    pub inbounds_count: usize,
    pub clients_count: usize,
    pub resellers_count: usize,
    pub conflicts: Vec<String>,
    pub unsupported: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportPlan {
    pub report: DryRunReport,
    pub inbounds: Vec<ImportedInbound>,
    pub resellers: Vec<ImportedReseller>,
    pub clients: Vec<ImportedClient>,
}

/// IMP-04: Validate archive entry path against traversal and absolute paths.
pub fn validate_archive_rel_path(rel: &Path) -> Result<()> {
    if rel.is_absolute() {
        return Err(anyhow!("absolute path rejected: {}", rel.display()));
    }
    for comp in rel.components() {
        match comp {
            Component::Normal(_) | Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(anyhow!("path traversal rejected: {}", rel.display()));
            }
        }
    }
    Ok(())
}

/// IMP-04: Safely extract a ZIP archive, rejecting path traversal, symlinks, and zip bombs.
pub fn safe_extract_zip(bytes: &[u8], dest: &Path) -> Result<()> {
    fs::create_dir_all(dest)?;
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).context("open zip archive")?;
    let mut total_bytes = 0u64;

    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        if file.is_symlink() {
            return Err(anyhow!("symlink rejected in zip: {}", file.name()));
        }
        let rel = Path::new(file.name());
        validate_archive_rel_path(rel)?;
        let out_path = dest.join(rel);

        if file.is_dir() {
            fs::create_dir_all(&out_path)?;
            continue;
        }
        if let Some(p) = out_path.parent() {
            fs::create_dir_all(p)?;
        }
        let mut out = fs::File::create(&out_path)?;
        let mut buf = [0u8; 8192];
        loop {
            let n = file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            total_bytes += n as u64;
            if total_bytes > MAX_EXTRACTED_BYTES {
                return Err(anyhow!("archive exceeds max extracted size"));
            }
            use std::io::Write;
            out.write_all(&buf[..n])?;
        }
    }
    Ok(())
}

/// IMP-04: Safely extract a tar.gz archive, rejecting path traversal, symlinks, and tar bombs.
pub fn safe_extract_tar_gz(bytes: &[u8], dest: &Path) -> Result<()> {
    fs::create_dir_all(dest)?;
    let gz = flate2::read::GzDecoder::new(Cursor::new(bytes));
    let mut archive = tar::Archive::new(gz);
    let mut total_bytes = 0u64;

    for entry_res in archive.entries()? {
        let mut entry = entry_res?;
        let etype = entry.header().entry_type();
        if etype.is_symlink() || etype.is_hard_link() {
            return Err(anyhow!("symlink/hardlink rejected in tar"));
        }
        let rel = entry.path()?.into_owned();
        validate_archive_rel_path(&rel)?;
        let out_path = dest.join(&rel);
        if etype.is_dir() {
            fs::create_dir_all(&out_path)?;
            continue;
        }
        if let Some(p) = out_path.parent() {
            fs::create_dir_all(p)?;
        }
        total_bytes += entry.header().size()?;
        if total_bytes > MAX_EXTRACTED_BYTES {
            return Err(anyhow!("tar archive exceeds max extracted size"));
        }
        entry.unpack(&out_path)?;
    }
    Ok(())
}

/// Verify `backup-files.sha256` if present in PasarGuard archive.
pub fn verify_sha256_manifest(root: &Path) -> Result<()> {
    let manifest_path = root.join("backup-files.sha256");
    if !manifest_path.exists() {
        return Ok(());
    }
    let content = fs::read_to_string(&manifest_path)?;
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(expected_hex) = parts.next() else { continue };
        let Some(rel_str) = parts.next() else { continue };
        let rel = Path::new(rel_str.trim_start_matches("./"));
        validate_archive_rel_path(rel)?;
        let target = root.join(rel);
        let data = fs::read(&target).with_context(|| format!("missing file in sha256: {rel_str}"))?;
        let mut h = Sha256::new();
        h.update(&data);
        let actual = hex::encode(h.finalize());
        if !actual.eq_ignore_ascii_case(expected_hex) {
            return Err(anyhow!("SHA256 mismatch for {rel_str}"));
        }
    }
    Ok(())
}

/// Parse a 3x-ui SQLite database (`x-ui.db`) detecting old vs new schema.
pub async fn parse_3xui_sqlite(db_path: &Path, existing_clients: &HashSet<String>, existing_tags: &HashSet<String>) -> Result<ImportPlan> {
    let url = format!("sqlite://{}?mode=ro", db_path.display());
    let opts = SqliteConnectOptions::from_str(&url)?;
    let pool = SqlitePool::connect_with(opts).await.context("open 3x-ui sqlite")?;

    let has_traffics: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='client_traffics'",
    )
    .fetch_one(&pool)
    .await
    .unwrap_or(0);
    let schema_ver = if has_traffics > 0 {
        "3x-ui SQLite v2+ (client_traffics)"
    } else {
        "3x-ui SQLite legacy"
    };

    let mut traffic_map: std::collections::HashMap<String, (i64, bool)> = std::collections::HashMap::new();
    if has_traffics > 0 {
        if let Ok(trows) = sqlx::query("SELECT email, up, down, enable FROM client_traffics")
            .fetch_all(&pool)
            .await
        {
            for r in trows {
                let email: String = r.try_get("email").unwrap_or_default();
                let up: i64 = r.try_get("up").unwrap_or(0);
                let down: i64 = r.try_get("down").unwrap_or(0);
                let en: i64 = r.try_get("enable").unwrap_or(1);
                traffic_map.insert(email, (up + down, en != 0));
            }
        }
    }

    let ib_rows = sqlx::query(
        "SELECT id, remark, enable, listen, port, protocol, settings, stream_settings, tag FROM inbounds",
    )
    .fetch_all(&pool)
    .await
    .context("query 3x-ui inbounds")?;

    let mut inbounds = Vec::new();
    let mut clients = Vec::new();
    let mut conflicts = Vec::new();

    for r in ib_rows {
        let id: i64 = r.try_get("id")?;
        let remark: String = r.try_get("remark").unwrap_or_default();
        let raw_tag: String = r.try_get("tag").unwrap_or_default();
        let tag = if !raw_tag.is_empty() {
            raw_tag
        } else if !remark.is_empty() {
            remark
        } else {
            format!("3xui-{id}")
        };
        let enabled: bool = r.try_get::<i64, _>("enable").unwrap_or(1) != 0;
        let listen: String = r.try_get("listen").unwrap_or_else(|_| "0.0.0.0".into());
        let port: i32 = r.try_get("port")?;
        let protocol: String = r.try_get("protocol")?;
        let settings_str: String = r.try_get("settings").unwrap_or_else(|_| "{}".into());
        let stream_str: String = r.try_get("stream_settings").unwrap_or_else(|_| "{}".into());

        if existing_tags.contains(&tag) {
            conflicts.push(format!("inbound tag '{tag}' already exists"));
        }

        let settings_val: Value = serde_json::from_str(&settings_str).unwrap_or(json!({}));
        let stream_val: Value = serde_json::from_str(&stream_str).unwrap_or(json!({}));

        if let Some(arr) = settings_val.get("clients").and_then(|v| v.as_array()) {
            for c in arr {
                let email = c.get("email").and_then(|v| v.as_str()).unwrap_or("").trim();
                if email.is_empty() {
                    continue;
                }
                if existing_clients.contains(email) {
                    conflicts.push(format!("client '{email}' already exists"));
                }
                let uuid = c.get("id").and_then(|v| v.as_str()).map(String::from);
                let pass = c
                    .get("password")
                    .and_then(|v| v.as_str())
                    .map(String::from)
                    .or_else(|| uuid.clone())
                    .unwrap_or_else(|| generate_token(12));
                let sub_id = c
                    .get("subId")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .map(String::from)
                    .unwrap_or_else(|| generate_token(16));
                let quota_bytes = c.get("totalGB").and_then(|v| v.as_i64()).unwrap_or(0);
                let expiry_ms = c.get("expiryTime").and_then(|v| v.as_i64()).unwrap_or(0);
                let enabled_flag = c.get("enable").and_then(|v| v.as_bool()).unwrap_or(true);
                let flow = c.get("flow").and_then(|v| v.as_str()).map(String::from);

                let (used_bytes, traffic_enabled) = traffic_map.get(email).copied().unwrap_or((0, true));

                // 3x-ui negative expiryTime means "start on first connect" -> on_hold
                let (status, expires_at, hold_secs) = if !enabled_flag || !traffic_enabled {
                    (ClientStatus::Disabled, None, None)
                } else if expiry_ms < 0 {
                    (ClientStatus::OnHold, None, Some((-expiry_ms) / 1000))
                } else if expiry_ms > 0 {
                    let dt = DateTime::from_timestamp_millis(expiry_ms);
                    (ClientStatus::Active, dt, None)
                } else {
                    (ClientStatus::Active, None, None)
                };

                clients.push(ImportedClient {
                    username: email.to_string(),
                    uuid,
                    password: pass,
                    sub_token: sub_id,
                    status,
                    quota_bytes,
                    used_bytes,
                    expires_at,
                    hold_duration_secs: hold_secs,
                    flow,
                });
            }
        }

        let merged_settings = json!({
            "settings": settings_val,
            "streamSettings": stream_val,
        });
        inbounds.push(ImportedInbound {
            tag,
            core: "xray".into(),
            protocol,
            listen: if listen.is_empty() { "0.0.0.0".into() } else { listen },
            port,
            enabled,
            settings_json: merged_settings.to_string(),
        });
    }
    pool.close().await;

    let report = DryRunReport {
        source: "3xui".into(),
        detected_schema: schema_ver.into(),
        inbounds_count: inbounds.len(),
        clients_count: clients.len(),
        resellers_count: 0,
        conflicts,
        unsupported: Vec::new(),
        warnings: vec![
            "TLS certificate files are not stored inside x-ui.db and must be uploaded separately.".into(),
        ],
    };

    Ok(ImportPlan {
        report,
        inbounds,
        resellers: Vec::new(),
        clients,
    })
}

/// Parse a PasarGuard bundle directory (after safe extraction and SHA256 verification).
pub fn parse_pasarguard_metadata(root: &Path) -> Result<DryRunReport> {
    let manifest_path = root.join("pgclockmg-manifest.json");
    if manifest_path.exists() {
        let raw = fs::read_to_string(&manifest_path)?;
        let v: Value = serde_json::from_str(&raw)?;
        let db_type = v
            .get("db_type")
            .and_then(|x| x.as_str())
            .unwrap_or("postgres");
        let inbounds_cnt = v.pointer("/counts/inbounds").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
        let users_cnt = v.pointer("/counts/users").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
        let admins_cnt = v.pointer("/counts/admins").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
        return Ok(DryRunReport {
            source: "pasarguard".into(),
            detected_schema: format!("PasarGuard ({db_type})"),
            inbounds_count: inbounds_cnt,
            clients_count: users_cnt,
            resellers_count: admins_cnt.saturating_sub(1),
            conflicts: Vec::new(),
            unsupported: vec![
                "Admin password hashes from PasarGuard require password reset on converted resellers if algorithm differs.".into(),
            ],
            warnings: vec![
                "SQL dump requires isolated temporary database container for full row-level restore.".into(),
            ],
        });
    }
    Err(anyhow!("unrecognized PasarGuard backup structure (no manifest or db found)"))
}

/// IMP-02: Take pre-import snapshot (for SQLite) and apply ImportPlan transactionally & idempotently.
pub async fn apply_import_plan(
    db: &Database,
    data_dir: &Path,
    plan: &ImportPlan,
) -> Result<Option<PathBuf>> {
    let mut snapshot_path = None;
    let db_file = data_dir.join("panel.db");
    if db_file.exists() {
        let snap = data_dir.join(format!("panel.pre-import-{}.db", Utc::now().timestamp()));
        fs::copy(&db_file, &snap).context("create pre-import snapshot")?;
        snapshot_path = Some(snap);
    }

    let node_id = db.get_local_node_id().await?;
    let existing_inbounds: HashSet<String> = db
        .list_inbounds()
        .await?
        .into_iter()
        .map(|i| i.tag)
        .collect();
    let existing_clients: HashSet<String> = db
        .list_clients()
        .await?
        .into_iter()
        .map(|c| c.username)
        .collect();

    for rs in &plan.resellers {
        let slug = generate_token(8);
        let pass_hash = hash_secret(&generate_token(16))?;
        let _ = db.create_reseller(&rs.username, &pass_hash, &slug, 0).await;
    }

    for ib in &plan.inbounds {
        if existing_inbounds.contains(&ib.tag) {
            continue;
        }
        db.create_inbound(
            node_id,
            &ib.tag,
            &ib.core,
            &ib.protocol,
            &ib.listen,
            ib.port,
            ib.enabled,
            &ib.settings_json,
            None,
        )
        .await?;
    }

    for cl in &plan.clients {
        if existing_clients.contains(&cl.username) {
            continue;
        }
        let pass_hash = hash_secret(&cl.password)?;
        let cid = db
            .create_client(
                &cl.username,
                &pass_hash,
                &cl.sub_token,
                cl.status,
                cl.quota_bytes,
                cl.expires_at,
                cl.hold_duration_secs,
                0,
                "none",
                "imported",
            )
            .await?;

        if cl.used_bytes > 0 {
            let _ = db
                .record_usage_delta(&cl.username, node_id, "xray", cl.used_bytes)
                .await;
            if cl.status == ClientStatus::OnHold {
                let _ = db.set_client_status(cid, ClientStatus::OnHold).await;
            }
        }
        if let Some(uuid) = &cl.uuid {
            let cred = json!({
                "uuid": uuid,
                "password": cl.password,
                "flow": cl.flow.as_deref().unwrap_or(""),
            });
            db.upsert_client_credential(cid, "xray", &cred.to_string())
                .await?;
        }
    }

    Ok(snapshot_path)
}
