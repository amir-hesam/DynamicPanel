use crate::agent_client::AgentClient;
use chrono::{DateTime, Utc};
use dp_common::config::BootstrapConfig;
use dp_common::crypto::MasterKey;
use dp_common::db::Database;
use std::collections::HashMap;
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::sync::{Notify, RwLock};

#[derive(Debug, Default, Clone)]
pub struct LoginAttempt {
    pub failures: u32,
    pub locked_until: Option<DateTime<Utc>>,
}

#[derive(Clone)]
pub struct AppState {
    pub data_dir: PathBuf,
    pub config_path: PathBuf,
    pub config: Arc<RwLock<BootstrapConfig>>,
    pub master_key: MasterKey,
    pub db: Arc<RwLock<Option<Database>>>,
    pub login_limiter: Arc<Mutex<HashMap<IpAddr, LoginAttempt>>>,
    pub https_notify: Arc<Notify>,
    pub agent: AgentClient,
}
