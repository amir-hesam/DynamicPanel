use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DbKind {
    Sqlite,
    Postgres,
    Mysql,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TlsMode {
    None,
    SelfSigned,
    AcmeDomain,
    AcmeIpShortlived,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TlsConfig {
    pub mode: TlsMode,
    pub subject: Option<String>,
    pub cert_path: Option<PathBuf>,
    pub key_path: Option<PathBuf>,
    pub fingerprint_sha256: Option<String>,
    pub expires_at: Option<DateTime<Utc>>,
}

impl Default for TlsConfig {
    fn default() -> Self {
        Self {
            mode: TlsMode::None,
            subject: None,
            cert_path: None,
            key_path: None,
            fingerprint_sha256: None,
            expires_at: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootstrapConfig {
    pub listen_ip: String,
    pub port: u16,
    pub secret_path: Option<String>,
    pub db_kind: DbKind,
    pub db_url: String,
    pub tls: TlsConfig,
    pub setup_completed: bool,
    pub setup_token_hash: Option<String>,
    pub setup_pin_hash: Option<String>,
    pub setup_expires_at: Option<DateTime<Utc>>,
}

impl BootstrapConfig {
    pub fn default_for_data_dir(data_dir: &Path, listen_ip: String, port: u16) -> Self {
        let sqlite_path = data_dir.join("panel.db");
        Self {
            listen_ip,
            port,
            secret_path: None,
            db_kind: DbKind::Sqlite,
            db_url: format!("sqlite://{}?mode=rwc", sqlite_path.display()),
            tls: TlsConfig::default(),
            setup_completed: false,
            setup_token_hash: None,
            setup_pin_hash: None,
            setup_expires_at: None,
        }
    }

    pub fn load(path: &Path) -> Result<Self> {
        let raw = fs::read_to_string(path).context("read bootstrap config")?;
        serde_json::from_str(&raw).context("parse bootstrap config")
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).context("create config dir")?;
        }
        let json = serde_json::to_string_pretty(self).context("serialize bootstrap config")?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, json).context("write temp config")?;
        fs::rename(&tmp, path).context("atomic replace config")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(path, fs::Permissions::from_mode(0o600))
                .context("chmod 0600 config")?;
        }
        Ok(())
    }
}
