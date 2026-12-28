mod core_mgr;
mod sudoku;
mod wireguard;
mod xray;

use anyhow::Result;
use clap::Parser;
use dp_common::models::{AgentRequest, AgentResponse, CoreHealth, CoreKind};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use sudoku::SudokuClient;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::Mutex;
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(name = "node-agent", about = "DynamicPanel privileged node agent")]
struct Cli {
    #[arg(long, default_value = "/run/dynamicpanel/node-agent.sock")]
    socket: PathBuf,

    #[arg(long)]
    tcp_listen: Option<String>,

    #[arg(long, default_value = "/var/lib/dynamicpanel/cores")]
    cores_dir: PathBuf,

    #[arg(long, default_value = "127.0.0.1:19090")]
    sudoku_control: String,

    #[arg(long, default_value = "10085")]
    xray_api_port: u16,

    #[arg(long, default_value = "wg0")]
    wg_iface: String,
}

struct AgentState {
    cores_dir: PathBuf,
    sudoku: SudokuClient,
    xray_api_port: u16,
    wg_iface: String,
    wg_pubkeys: Mutex<HashMap<String, String>>,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive("info".parse()?))
        .init();

    let cli = Cli::parse();
    let state = Arc::new(AgentState {
        cores_dir: cli.cores_dir,
        sudoku: SudokuClient::new(&cli.sudoku_control),
        xray_api_port: cli.xray_api_port,
        wg_iface: cli.wg_iface,
        wg_pubkeys: Mutex::new(HashMap::new()),
    });

    if let Some(tcp_addr) = cli.tcp_listen {
        let listener = tokio::net::TcpListener::bind(&tcp_addr).await?;
        tracing::info!("node-agent listening on tcp://{tcp_addr}");
        loop {
            let (stream, _) = listener.accept().await?;
            let st = state.clone();
            tokio::spawn(async move {
                let (r, w) = stream.into_split();
                let _ = handle_conn(r, w, st).await;
            });
        }
    }

    #[cfg(unix)]
    {
        if let Some(p) = cli.socket.parent() {
            std::fs::create_dir_all(p)?;
        }
        let _ = std::fs::remove_file(&cli.socket);
        let listener = tokio::net::UnixListener::bind(&cli.socket)?;
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&cli.socket, std::fs::Permissions::from_mode(0o660))?;
        tracing::info!("node-agent listening on unix://{}", cli.socket.display());
        loop {
            let (stream, _) = listener.accept().await?;
            let st = state.clone();
            tokio::spawn(async move {
                let (r, w) = stream.into_split();
                let _ = handle_conn(r, w, st).await;
            });
        }
    }

    #[cfg(not(unix))]
    {
        anyhow::bail!("Unix sockets are only supported on Unix; pass --tcp-listen on Windows");
    }
}

async fn handle_conn<R, W>(reader: R, mut writer: W, state: Arc<AgentState>) -> Result<()>
where
    R: tokio::io::AsyncRead + Unpin,
    W: tokio::io::AsyncWrite + Unpin,
{
    let mut lines = BufReader::new(reader).lines();
    while let Some(line) = lines.next_line().await? {
        if line.trim().is_empty() {
            continue;
        }
        let resp = match serde_json::from_str::<AgentRequest>(&line) {
            Ok(req) => dispatch(req, &state).await,
            Err(e) => AgentResponse {
                ok: false,
                error: Some(format!("invalid request: {e}")),
                cores: None,
                stats: None,
                keys: None,
            },
        };
        let mut out = serde_json::to_string(&resp)?;
        out.push('\n');
        writer.write_all(out.as_bytes()).await?;
    }
    Ok(())
}

async fn dispatch(req: AgentRequest, state: &AgentState) -> AgentResponse {
    match handle_req(req, state).await {
        Ok(r) => r,
        Err(e) => AgentResponse {
            ok: false,
            error: Some(e.to_string()),
            cores: None,
            stats: None,
            keys: None,
        },
    }
}

async fn handle_req(req: AgentRequest, state: &AgentState) -> Result<AgentResponse> {
    let xray_bin = state.cores_dir.join("xray");
    match req {
        AgentRequest::Status => {
            let cores = vec![
                CoreHealth {
                    core: "xray".into(),
                    running: xray_bin.exists(),
                    version: None,
                },
                CoreHealth {
                    core: "wireguard".into(),
                    running: cfg!(target_os = "linux"),
                    version: None,
                },
                CoreHealth {
                    core: "sudoku".into(),
                    running: state.sudoku.collect_stats().await.is_ok(),
                    version: None,
                },
            ];
            Ok(AgentResponse {
                ok: true,
                error: None,
                cores: Some(cores),
                stats: None,
                keys: None,
            })
        }
        AgentRequest::ValidateConfig { core, config_json } => {
            if core == CoreKind::Xray {
                xray::validate_xray_config(&xray_bin, &config_json, &state.cores_dir.join("tmp"))?;
            }
            Ok(AgentResponse {
                ok: true,
                error: None,
                cores: None,
                stats: None,
                keys: None,
            })
        }
        AgentRequest::ApplyInbounds {
            core,
            inbounds,
            active_users,
        } => {
            match core {
                CoreKind::Xray => {
                    let cfg = xray::build_xray_config(&inbounds, &active_users, state.xray_api_port)?;
                    if xray_bin.exists() {
                        xray::validate_xray_config(&xray_bin, &cfg, &state.cores_dir.join("tmp"))?;
                    }
                    let cfg_path = state.cores_dir.join("xray.json");
                    std::fs::create_dir_all(&state.cores_dir)?;
                    std::fs::write(&cfg_path, serde_json::to_string_pretty(&cfg)?)?;
                }
                CoreKind::Wireguard => {
                    wireguard::ensure_wg_nat(&state.wg_iface, "10.66.0.0/16")?;
                    wireguard::sync_wg_peers(&state.wg_iface, &active_users)?;
                    let mut map = state.wg_pubkeys.lock().await;
                    map.clear();
                    for u in &active_users {
                        if u.core == "wireguard" {
                            if let Some(pk) = u.cred.get("public_key").and_then(|v| v.as_str()) {
                                map.insert(pk.to_string(), u.username.clone());
                            }
                        }
                    }
                }
                CoreKind::SudokuV1 | CoreKind::SudokuV2 => {
                    state.sudoku.apply_inbounds(&inbounds, &active_users).await?;
                }
            }
            Ok(AgentResponse {
                ok: true,
                error: None,
                cores: None,
                stats: None,
                keys: None,
            })
        }
        AgentRequest::AddUser { core, user } => {
            match core {
                CoreKind::SudokuV1 | CoreKind::SudokuV2 => state.sudoku.add_user(&user).await?,
                CoreKind::Wireguard => wireguard::sync_wg_peers(&state.wg_iface, &[user])?,
                CoreKind::Xray => {}
            }
            Ok(AgentResponse {
                ok: true,
                error: None,
                cores: None,
                stats: None,
                keys: None,
            })
        }
        AgentRequest::RemoveUser { core, username } => {
            match core {
                CoreKind::SudokuV1 | CoreKind::SudokuV2 => state.sudoku.remove_user(&username).await?,
                CoreKind::Wireguard => {
                    let mut map = state.wg_pubkeys.lock().await;
                    let pk = map
                        .iter()
                        .find(|(_, u)| *u == &username)
                        .map(|(k, _)| k.clone());
                    if let Some(k) = pk {
                        map.remove(&k);
                        wireguard::remove_wg_peer(&state.wg_iface, &k)?;
                    }
                }
                CoreKind::Xray => {}
            }
            Ok(AgentResponse {
                ok: true,
                error: None,
                cores: None,
                stats: None,
                keys: None,
            })
        }
        AgentRequest::CollectStats => {
            let mut all = xray::query_xray_stats(&xray_bin, state.xray_api_port)?;
            let map = state.wg_pubkeys.lock().await.clone();
            all.extend(wireguard::query_wg_stats(&state.wg_iface, &map));
            all.extend(state.sudoku.collect_stats().await.unwrap_or_default());
            Ok(AgentResponse {
                ok: true,
                error: None,
                cores: None,
                stats: Some(all),
                keys: None,
            })
        }
        AgentRequest::GenerateKeys { kind } => {
            let keys = match kind.as_str() {
                "reality" => xray::generate_reality_keys(&xray_bin)?,
                "wireguard" => wireguard::generate_wg_keys()?,
                "sudoku_v1" => state.sudoku.keygen(1).await?,
                "sudoku_v2" => state.sudoku.keygen(2).await?,
                _ => anyhow::bail!("unknown keygen kind: {kind}"),
            };
            Ok(AgentResponse {
                ok: true,
                error: None,
                cores: None,
                stats: None,
                keys: Some(keys),
            })
        }
        AgentRequest::InstallCoreVersion {
            core,
            version: _,
            url,
            sha256,
        } => {
            core_mgr::install_verified_binary(&state.cores_dir, core, &url, &sha256).await?;
            Ok(AgentResponse {
                ok: true,
                error: None,
                cores: None,
                stats: None,
                keys: None,
            })
        }
        AgentRequest::RollbackCoreVersion { core } => {
            core_mgr::rollback_binary(&state.cores_dir, core)?;
            Ok(AgentResponse {
                ok: true,
                error: None,
                cores: None,
                stats: None,
                keys: None,
            })
        }
    }
}
