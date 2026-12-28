use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CoreKind {
    Xray,
    Wireguard,
    SudokuV1,
    SudokuV2,
}

impl CoreKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Xray => "xray",
            Self::Wireguard => "wireguard",
            Self::SudokuV1 => "sudoku_v1",
            Self::SudokuV2 => "sudoku_v2",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "xray" => Some(Self::Xray),
            "wireguard" => Some(Self::Wireguard),
            "sudoku_v1" => Some(Self::SudokuV1),
            "sudoku_v2" => Some(Self::SudokuV2),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ClientStatus {
    Active,
    Disabled,
    Limited,
    Expired,
    OnHold,
}

impl ClientStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Disabled => "disabled",
            Self::Limited => "limited",
            Self::Expired => "expired",
            Self::OnHold => "on_hold",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "disabled" => Self::Disabled,
            "limited" => Self::Limited,
            "expired" => Self::Expired,
            "on_hold" => Self::OnHold,
            _ => Self::Active,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InboundRow {
    pub id: i64,
    pub node_id: i64,
    pub tag: String,
    pub core: String,
    pub protocol: String,
    pub listen: String,
    pub port: i32,
    pub enabled: bool,
    pub settings_json: String,
    pub raw_config: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientRow {
    pub id: i64,
    pub username: String,
    pub sub_token: String,
    pub status: String,
    pub quota_bytes: i64,
    pub used_bytes: i64,
    pub expires_at: Option<DateTime<Utc>>,
    pub hold_duration_secs: Option<i64>,
    pub device_limit: i32,
    pub reset_period: String,
    pub last_reset_at: Option<DateTime<Utc>>,
    pub note: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientCredentialRow {
    pub id: i64,
    pub client_id: i64,
    pub core: String,
    pub cred_json: String,
}

/// IPC protocol between `panel` and `node-agent` over Unix socket.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum AgentRequest {
    Status,
    ValidateConfig {
        core: CoreKind,
        config_json: serde_json::Value,
    },
    ApplyInbounds {
        core: CoreKind,
        inbounds: Vec<InboundRow>,
        active_users: Vec<AgentUserSync>,
    },
    AddUser {
        core: CoreKind,
        user: AgentUserSync,
    },
    RemoveUser {
        core: CoreKind,
        username: String,
    },
    CollectStats,
    GenerateKeys {
        kind: String, // "reality" | "wireguard" | "sudoku_v1" | "sudoku_v2"
    },
    InstallCoreVersion {
        core: CoreKind,
        version: String,
        url: String,
        sha256: String,
    },
    RollbackCoreVersion {
        core: CoreKind,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentUserSync {
    pub username: String,
    pub core: String,
    pub cred: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserTrafficSample {
    pub username: String,
    pub core: String,
    pub raw_total_bytes: i64,
    pub online: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoreHealth {
    pub core: String,
    pub running: bool,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentResponse {
    pub ok: bool,
    pub error: Option<String>,
    pub cores: Option<Vec<CoreHealth>>,
    pub stats: Option<Vec<UserTrafficSample>>,
    pub keys: Option<serde_json::Value>,
}
