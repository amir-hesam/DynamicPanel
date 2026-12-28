use dp_common::models::AgentRequest;
use dp_panel::{agent_client::AgentClient, phase2_routes, routes, state, tls};

use anyhow::Result;
use axum_server::tls_rustls::RustlsConfig;
use clap::Parser;
use dp_common::config::{BootstrapConfig, TlsMode};
use dp_common::crypto::MasterKey;
use dp_common::db::Database;
use state::AppState;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::sync::{Notify, RwLock};
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(name = "panel", about = "DynamicPanel web & API server")]
struct Cli {
    #[arg(long, default_value = "/var/lib/dynamicpanel")]
    data_dir: PathBuf,
    #[arg(long, default_value = "/run/dynamicpanel/node-agent.sock")]
    agent_socket: PathBuf,
    #[arg(long)]
    agent_tcp: Option<String>,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive("info".parse()?))
        .init();

    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();

    let cli = Cli::parse();
    let config_path = cli.data_dir.join("panel.json");
    let master_key = MasterKey::load_or_create(&cli.data_dir.join("master.key"))?;

    let cfg = if config_path.exists() {
        BootstrapConfig::load(&config_path)?
    } else {
        let c = BootstrapConfig::default_for_data_dir(&cli.data_dir, "127.0.0.1".into(), 8443);
        c.save(&config_path)?;
        c
    };

    let db = if cfg.setup_completed {
        Some(Database::connect_and_migrate(cfg.db_kind, &cfg.db_url).await?)
    } else {
        None
    };

    let state = AppState {
        data_dir: cli.data_dir.clone(),
        config_path,
        config: Arc::new(RwLock::new(cfg.clone())),
        master_key,
        db: Arc::new(RwLock::new(db)),
        login_limiter: Arc::new(Mutex::new(HashMap::new())),
        https_notify: Arc::new(Notify::new()),
        agent: AgentClient::new(cli.agent_socket, cli.agent_tcp),
    };

    // CL-03 & CORE-05: Poll node-agent every 10s (< 30s SLA), record delta usage,
    // activate on_hold clients, and enforce quota/expiry limits across all cores.
    let enforcer_state = state.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(10)).await;
            let db_opt = enforcer_state.db.read().await.clone();
            let Some(db) = db_opt else { continue };
            let Ok(node_id) = db.get_local_node_id().await else { continue };
            if let Ok(resp) = enforcer_state.agent.call(&AgentRequest::CollectStats).await {
                if let Some(samples) = resp.stats {
                    for s in samples {
                        let _ = db
                            .record_usage_delta(&s.username, node_id, &s.core, s.raw_total_bytes)
                            .await;
                    }
                }
            }
            if let Ok(deactivated) = db.enforce_limits().await {
                for (username, _reason) in deactivated {
                    phase2_routes::remove_user_everywhere(&enforcer_state, &username).await;
                }
            }
        }
    });

    // Background TLS renewal loop (mandatory for shortlived ~6d IP certs, INS-07)
    let renew_state = state.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(6 * 3600)).await;
            let cfg = renew_state.config.read().await.clone();
            if matches!(cfg.tls.mode, TlsMode::AcmeDomain | TlsMode::AcmeIpShortlived) {
                if let (Some(exp), Some(subj), Some(cp), Some(kp)) = (
                    cfg.tls.expires_at,
                    cfg.tls.subject.as_deref(),
                    cfg.tls.cert_path.as_deref(),
                    cfg.tls.key_path.as_deref(),
                ) {
                    if chrono::Utc::now() + chrono::Duration::days(2) >= exp {
                        let is_ip = cfg.tls.mode == TlsMode::AcmeIpShortlived;
                        if let Ok((fp, new_exp)) = tls::issue_acme_http01(subj, is_ip, cp, kp, None).await {
                            let mut w = renew_state.config.write().await;
                            w.tls.fingerprint_sha256 = Some(fp);
                            w.tls.expires_at = Some(new_exp);
                            let _ = w.save(&renew_state.config_path);
                        }
                    }
                }
            }
        }
    });

    let addr: SocketAddr = format!("0.0.0.0:{}", cfg.port).parse()?;

    // If TLS is not configured yet (Step 1 of Setup), serve HTTP until Step 1 completes,
    // then gracefully switch to HTTPS on the same port (INS-07, INS-08).
    if cfg.tls.mode == TlsMode::None || cfg.tls.cert_path.is_none() {
        let http_router = routes::build_router(state.clone(), false);
        let handle = axum_server::Handle::new();
        let notify = state.https_notify.clone();
        let h2 = handle.clone();
        tokio::spawn(async move {
            notify.notified().await;
            h2.graceful_shutdown(Some(std::time::Duration::from_secs(2)));
        });
        tracing::info!("Setup Step 1 listening on http://{addr}");
        axum_server::bind(addr)
            .handle(handle)
            .serve(http_router.into_make_service_with_connect_info::<SocketAddr>())
            .await?;
    }

    let cfg_now = state.config.read().await.clone();
    if let (Some(cert_path), Some(key_path)) = (cfg_now.tls.cert_path, cfg_now.tls.key_path) {
        let tls_cfg = RustlsConfig::from_pem_file(cert_path, key_path).await?;
        let https_router = routes::build_router(state, true);
        tracing::info!("Panel listening on https://{addr}");
        axum_server::bind_rustls(addr, tls_cfg)
            .serve(https_router.into_make_service_with_connect_info::<SocketAddr>())
            .await?;
    }

    Ok(())
}
