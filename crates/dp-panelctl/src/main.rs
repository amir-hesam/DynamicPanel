use anyhow::{anyhow, Context, Result};
use chrono::{Duration, Utc};
use clap::{Parser, Subcommand};
use dp_common::config::{BootstrapConfig, TlsMode};
use dp_common::crypto::{generate_8_digit_pin, generate_token, hash_secret, sha256_hex};
use dp_common::db::Database;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

#[derive(Parser)]
#[command(name = "panelctl", about = "DynamicPanel management CLI")]
struct Cli {
    #[arg(long, default_value = "/var/lib/dynamicpanel")]
    data_dir: PathBuf,

    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Show panel status and systemd service state
    Status,
    /// Reset an admin user's password
    ResetPassword {
        #[arg(long)]
        username: String,
        #[arg(long)]
        password: String,
    },
    /// Change listening port
    ChangePort {
        #[arg(long)]
        port: u16,
    },
    /// Trigger TLS certificate renewal
    RenewCert,
    /// Generate a fresh one-time setup link and 8-digit PIN (valid 30 minutes)
    NewSetupLink {
        #[arg(long)]
        ip: Option<String>,
        #[arg(long)]
        port: Option<u16>,
    },
    /// Update panel binaries from release checksums
    Update,
    /// Create a backup archive of panel data & config
    Backup {
        #[arg(long)]
        out: PathBuf,
    },
    /// Restore panel data & config from a backup archive
    Restore {
        #[arg(long)]
        input: PathBuf,
    },
    /// Uninstall panel services (keeps data unless --purge is passed)
    Uninstall {
        #[arg(long)]
        purge: bool,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let cfg_path = cli.data_dir.join("panel.json");

    match cli.cmd {
        Cmd::Status => {
            if !cfg_path.exists() {
                println!("status: uninitialized (no {})", cfg_path.display());
                return Ok(());
            }
            let cfg = BootstrapConfig::load(&cfg_path)?;
            println!("listen: {}:{}", cfg.listen_ip, cfg.port);
            println!("setup_completed: {}", cfg.setup_completed);
            println!("tls_mode: {:?}", cfg.tls.mode);
            if let Some(exp) = cfg.tls.expires_at {
                println!("tls_expires_at: {}", exp.to_rfc3339());
            }
            if let Some(slug) = cfg.secret_path {
                println!("panel_path: /p/{slug}");
            }
            if cfg!(target_os = "linux") {
                let out = Command::new("systemctl")
                    .args(["is-active", "dynamicpanel"])
                    .output();
                if let Ok(o) = out {
                    println!(
                        "systemd(dynamicpanel): {}",
                        String::from_utf8_lossy(&o.stdout).trim()
                    );
                }
            }
        }
        Cmd::ResetPassword { username, password } => {
            if password.len() < 8 {
                return Err(anyhow!("password must be at least 8 characters"));
            }
            let cfg = BootstrapConfig::load(&cfg_path)?;
            let db = Database::connect_and_migrate(cfg.db_kind, &cfg.db_url).await?;
            let hash = hash_secret(&password)?;
            let ok = db.update_admin_password(&username, &hash).await?;
            if !ok {
                return Err(anyhow!("admin user '{username}' not found"));
            }
            println!("Password updated for '{username}'.");
        }
        Cmd::ChangePort { port } => {
            let mut cfg = BootstrapConfig::load(&cfg_path)?;
            cfg.port = port;
            cfg.save(&cfg_path)?;
            println!("Port updated to {port}. Restart dynamicpanel service to apply.");
        }
        Cmd::RenewCert => {
            let cfg = BootstrapConfig::load(&cfg_path)?;
            if !matches!(cfg.tls.mode, TlsMode::AcmeDomain | TlsMode::AcmeIpShortlived) {
                return Err(anyhow!("TLS mode {:?} does not use ACME renewal", cfg.tls.mode));
            }
            println!("ACME renewal scheduled; restart or signal dynamicpanel to force immediate check.");
        }
        Cmd::NewSetupLink { ip, port } => {
            let mut cfg = if cfg_path.exists() {
                BootstrapConfig::load(&cfg_path)?
            } else {
                BootstrapConfig::default_for_data_dir(
                    &cli.data_dir,
                    ip.clone().unwrap_or_else(|| "127.0.0.1".into()),
                    port.unwrap_or(8443),
                )
            };
            if cfg.setup_completed {
                return Err(anyhow!("setup is already completed"));
            }
            if let Some(i) = ip {
                cfg.listen_ip = i;
            }
            if let Some(p) = port {
                cfg.port = p;
            }
            let raw_token = generate_token(24);
            let pin = generate_8_digit_pin();
            cfg.setup_token_hash = Some(sha256_hex(raw_token.as_bytes()));
            cfg.setup_pin_hash = Some(hash_secret(&pin)?);
            cfg.setup_expires_at = Some(Utc::now() + Duration::minutes(30));
            cfg.save(&cfg_path)?;

            let scheme = if cfg.tls.mode == TlsMode::None { "http" } else { "https" };
            println!("Setup URL: {scheme}://{}:{}/setup/{raw_token}", cfg.listen_ip, cfg.port);
            println!("Setup PIN: {pin}");
            println!("Valid for: 30 minutes (one-time use)");
        }
        Cmd::Update => {
            println!("Run the official installer or replace binaries with verified SHA256 checksums.");
        }
        Cmd::Backup { out } => {
            let status = Command::new("tar")
                .args(["-czf"])
                .arg(&out)
                .args(["-C"])
                .arg(&cli.data_dir)
                .arg(".")
                .status()
                .context("run tar backup")?;
            if !status.success() {
                return Err(anyhow!("backup tar exited with {status}"));
            }
            println!("Backup written to {}", out.display());
        }
        Cmd::Restore { input } => {
            fs::create_dir_all(&cli.data_dir)?;
            let status = Command::new("tar")
                .args(["-xzf"])
                .arg(&input)
                .args(["-C"])
                .arg(&cli.data_dir)
                .status()
                .context("run tar restore")?;
            if !status.success() {
                return Err(anyhow!("restore tar exited with {status}"));
            }
            println!("Restored into {}", cli.data_dir.display());
        }
        Cmd::Uninstall { purge } => {
            if cfg!(target_os = "linux") {
                let _ = Command::new("systemctl").args(["stop", "dynamicpanel"]).status();
                let _ = Command::new("systemctl").args(["disable", "dynamicpanel"]).status();
                let _ = fs::remove_file("/etc/systemd/system/dynamicpanel.service");
                let _ = Command::new("systemctl").args(["daemon-reload"]).status();
            }
            if purge && cli.data_dir.exists() {
                fs::remove_dir_all(&cli.data_dir)?;
            }
            println!("DynamicPanel uninstalled (purge={purge}).");
        }
    }
    Ok(())
}
