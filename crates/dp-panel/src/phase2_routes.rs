use crate::routes::{extract_session_cookie, ApiError};
use crate::state::AppState;
use crate::sub::{detect_format, render_subscription};
use axum::{
    extract::{Path as AxumPath, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
    Json, Router,
};
use chrono::{DateTime, Utc};
use dp_common::crypto::{generate_token, hash_secret, sha256_hex};
use dp_common::error::AppError;
use dp_common::models::{AgentRequest, AgentUserSync, ClientStatus, CoreKind};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub fn phase2_router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/dashboard", get(dashboard))
        .route("/api/v1/inbounds", get(list_inbounds).post(create_inbound))
        .route("/api/v1/inbounds/{id}", put(update_inbound).delete(delete_inbound))
        .route("/api/v1/inbounds/{id}/toggle", post(toggle_inbound))
        .route("/api/v1/inbounds/validate", post(validate_inbound))
        .route("/api/v1/cores/keygen", post(generate_core_keys))
        .route("/api/v1/clients", get(list_clients).post(create_client))
        .route("/api/v1/clients/bulk", post(bulk_clients))
        .route("/api/v1/clients/{id}", delete(delete_client))
        .route("/api/v1/clients/{id}/reset", post(reset_client))
        .route("/api/v1/clients/{id}/status", post(set_client_status))
        .route("/api/v1/clients/{id}/rotate-sub", post(rotate_sub))
        .route("/s/{sub_token}", get(serve_subscription))
}

async fn require_admin(
    state: &AppState,
    headers: &HeaderMap,
    require_csrf: bool,
) -> Result<i64, ApiError> {
    let raw = extract_session_cookie(headers)
        .ok_or_else(|| AppError::Unauthorized("missing session".into()))?;
    let db_guard = state.db.read().await;
    let db = db_guard
        .as_ref()
        .ok_or_else(|| AppError::Unauthorized("panel not initialized".into()))?;
    let sess = db
        .get_session_by_token_hash(&sha256_hex(raw.as_bytes()))
        .await?
        .ok_or_else(|| AppError::Unauthorized("invalid session".into()))?;
    if Utc::now() > sess.expires_at {
        return Err(AppError::Unauthorized("session expired".into()).into());
    }
    if require_csrf {
        let csrf = headers
            .get("X-CSRF-Token")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if csrf != sess.csrf_token {
            return Err(AppError::Forbidden("invalid CSRF token".into()).into());
        }
    }
    Ok(sess.admin_id)
}

#[derive(Serialize)]
struct DashboardResp {
    total_clients: usize,
    active_clients: usize,
    limited_clients: usize,
    expired_clients: usize,
    total_used_bytes: i64,
    cores: Vec<dp_common::models::CoreHealth>,
}

async fn dashboard(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<DashboardResp>, ApiError> {
    require_admin(&state, &headers, false).await?;
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    let clients = db.list_clients().await?;

    let mut active = 0;
    let mut limited = 0;
    let mut expired = 0;
    let mut used = 0i64;
    for c in &clients {
        used += c.used_bytes;
        match c.status.as_str() {
            "active" => active += 1,
            "limited" => limited += 1,
            "expired" => expired += 1,
            _ => {}
        }
    }

    let cores = match state.agent.call(&AgentRequest::Status).await {
        Ok(r) => r.cores.unwrap_or_default(),
        Err(_) => Vec::new(),
    };

    Ok(Json(DashboardResp {
        total_clients: clients.len(),
        active_clients: active,
        limited_clients: limited,
        expired_clients: expired,
        total_used_bytes: used,
        cores,
    }))
}

async fn list_inbounds(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers, false).await?;
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    let list = db.list_inbounds().await?;
    Ok(Json(json!({ "inbounds": list })))
}

#[derive(Deserialize)]
struct CreateInboundReq {
    tag: String,
    core: String,
    protocol: String,
    listen: String,
    port: i32,
    enabled: Option<bool>,
    settings_json: Option<Value>,
    raw_config: Option<String>,
}

async fn create_inbound(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateInboundReq>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers, true).await?;
    let core_kind = CoreKind::from_str(&req.core)
        .ok_or_else(|| AppError::BadRequest(format!("unknown core: {}", req.core)))?;

    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    let node_id = db.get_local_node_id().await?;
    let settings_str = req
        .settings_json
        .unwrap_or_else(|| json!({}))
        .to_string();
    let id = db
        .create_inbound(
            node_id,
            req.tag.trim(),
            &req.core,
            &req.protocol,
            req.listen.trim(),
            req.port,
            req.enabled.unwrap_or(true),
            &settings_str,
            req.raw_config.as_deref(),
        )
        .await?;

    let inbounds = db.list_inbounds().await?;
    let _ = state
        .agent
        .call(&AgentRequest::ApplyInbounds {
            core: core_kind,
            inbounds,
            active_users: Vec::new(),
        })
        .await;

    Ok(Json(json!({ "id": id })))
}

async fn update_inbound(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<i64>,
    Json(req): Json<CreateInboundReq>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers, true).await?;
    let core_kind = CoreKind::from_str(&req.core)
        .ok_or_else(|| AppError::BadRequest(format!("unknown core: {}", req.core)))?;
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    let settings_str = req.settings_json.unwrap_or_else(|| json!({})).to_string();
    let ok = db
        .update_inbound(
            id,
            req.tag.trim(),
            &req.core,
            &req.protocol,
            req.listen.trim(),
            req.port,
            req.enabled.unwrap_or(true),
            &settings_str,
            req.raw_config.as_deref(),
        )
        .await?;
    if !ok {
        return Err(AppError::NotFound("inbound not found".into()).into());
    }
    let inbounds = db.list_inbounds().await?;
    let _ = state
        .agent
        .call(&AgentRequest::ApplyInbounds {
            core: core_kind,
            inbounds,
            active_users: Vec::new(),
        })
        .await;
    Ok(Json(json!({ "updated": true })))
}

#[derive(Deserialize)]
struct ToggleInboundReq {
    enabled: bool,
    core: Option<String>,
}

async fn toggle_inbound(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<i64>,
    Json(req): Json<ToggleInboundReq>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers, true).await?;
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    let ok = db.set_inbound_enabled(id, req.enabled).await?;
    if !ok {
        return Err(AppError::NotFound("inbound not found".into()).into());
    }
    if let Some(core_str) = req.core.as_deref() {
        if let Some(core_kind) = CoreKind::from_str(core_str) {
            let inbounds = db.list_inbounds().await?;
            let _ = state
                .agent
                .call(&AgentRequest::ApplyInbounds {
                    core: core_kind,
                    inbounds,
                    active_users: Vec::new(),
                })
                .await;
        }
    }
    Ok(Json(json!({ "enabled": req.enabled })))
}

async fn delete_inbound(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<i64>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers, true).await?;
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    let ok = db.delete_inbound(id).await?;
    Ok(Json(json!({ "deleted": ok })))
}

#[derive(Deserialize)]
struct ValidateReq {
    core: CoreKind,
    config_json: Value,
}

async fn validate_inbound(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ValidateReq>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers, true).await?;
    let resp = state
        .agent
        .call(&AgentRequest::ValidateConfig {
            core: req.core,
            config_json: req.config_json,
        })
        .await
        .map_err(|e| AppError::BadRequest(format!("validation unavailable: {e}")))?;
    if !resp.ok {
        return Err(AppError::BadRequest(resp.error.unwrap_or_default()).into());
    }
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
struct KeygenReq {
    kind: String,
}

async fn generate_core_keys(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<KeygenReq>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers, true).await?;
    let resp = state
        .agent
        .call(&AgentRequest::GenerateKeys { kind: req.kind })
        .await?;
    if !resp.ok {
        return Err(AppError::BadRequest(resp.error.unwrap_or_default()).into());
    }
    Ok(Json(resp.keys.unwrap_or_else(|| json!({}))))
}

async fn list_clients(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers, false).await?;
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    let list = db.list_clients().await?;
    Ok(Json(json!({ "clients": list })))
}

#[derive(Deserialize)]
struct CreateClientReq {
    username: String,
    password: String,
    quota_bytes: Option<i64>,
    expires_at: Option<DateTime<Utc>>,
    hold_duration_secs: Option<i64>,
    device_limit: Option<i32>,
    reset_period: Option<String>,
    note: Option<String>,
    on_hold: Option<bool>,
    uuid: Option<String>,
    flow: Option<String>,
    sub_token: Option<String>,
    hysteria_auth: Option<String>,
}

async fn create_client(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateClientReq>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers, true).await?;
    if req.username.trim().is_empty() || req.password.is_empty() {
        return Err(AppError::BadRequest("username and password required".into()).into());
    }
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();

    let status = if req.on_hold.unwrap_or(false) {
        ClientStatus::OnHold
    } else {
        ClientStatus::Active
    };
    let sub_token = req
        .sub_token
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| generate_token(18));
    let pass_hash = hash_secret(&req.password)?;
    let id = db
        .create_client(
            req.username.trim(),
            &pass_hash,
            &sub_token,
            status,
            req.quota_bytes.unwrap_or(0),
            req.expires_at,
            req.hold_duration_secs,
            req.device_limit.unwrap_or(0),
            req.reset_period.as_deref().unwrap_or("none"),
            req.note.as_deref().unwrap_or(""),
        )
        .await?;

    let xray_uuid = req
        .uuid
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let xray_cred = json!({
        "uuid": xray_uuid,
        "password": req.password,
        "flow": req.flow.unwrap_or_else(|| "xtls-rprx-vision".into()),
        "hysteria_auth": req.hysteria_auth.unwrap_or_default(),
    });
    db.upsert_client_credential(id, "xray", &xray_cred.to_string())
        .await?;

    let _ = state
        .agent
        .call(&AgentRequest::AddUser {
            core: CoreKind::Xray,
            user: AgentUserSync {
                username: req.username.trim().to_string(),
                core: "xray".into(),
                cred: xray_cred,
            },
        })
        .await;

    Ok(Json(json!({ "id": id, "sub_token": sub_token })))
}

#[derive(Deserialize)]
struct BulkReq {
    action: String, // "disable" | "enable" | "reset" | "delete"
    ids: Vec<i64>,
}

async fn bulk_clients(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<BulkReq>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers, true).await?;
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    let mut count = 0usize;
    for id in req.ids {
        match req.action.as_str() {
            "disable" => {
                if let Some(c) = db.get_client_by_id(id).await? {
                    if db.set_client_status(id, ClientStatus::Disabled).await? {
                        count += 1;
                        remove_user_everywhere(&state, &c.username).await;
                    }
                }
            }
            "enable" => {
                if db.set_client_status(id, ClientStatus::Active).await? {
                    count += 1;
                }
            }
            "reset" => {
                if db.reset_client_usage(id).await? {
                    count += 1;
                }
            }
            "delete" => {
                if let Some(c) = db.get_client_by_id(id).await? {
                    if db.delete_client(id).await? {
                        count += 1;
                        remove_user_everywhere(&state, &c.username).await;
                    }
                }
            }
            _ => return Err(AppError::BadRequest("unknown bulk action".into()).into()),
        }
    }
    Ok(Json(json!({ "updated": count })))
}

pub async fn remove_user_everywhere(state: &AppState, username: &str) {
    for core in [
        CoreKind::Xray,
        CoreKind::Wireguard,
        CoreKind::SudokuV1,
        CoreKind::SudokuV2,
    ] {
        let _ = state
            .agent
            .call(&AgentRequest::RemoveUser {
                core,
                username: username.to_string(),
            })
            .await;
    }
}

async fn delete_client(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<i64>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers, true).await?;
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    if let Some(c) = db.get_client_by_id(id).await? {
        db.delete_client(id).await?;
        remove_user_everywhere(&state, &c.username).await;
    }
    Ok(Json(json!({ "ok": true })))
}

async fn reset_client(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<i64>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers, true).await?;
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    let ok = db.reset_client_usage(id).await?;
    Ok(Json(json!({ "ok": ok })))
}

#[derive(Deserialize)]
struct StatusReq {
    status: ClientStatus,
}

async fn set_client_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<i64>,
    Json(req): Json<StatusReq>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers, true).await?;
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    let ok = db.set_client_status(id, req.status).await?;
    if req.status != ClientStatus::Active {
        if let Some(c) = db.get_client_by_id(id).await? {
            remove_user_everywhere(&state, &c.username).await;
        }
    }
    Ok(Json(json!({ "ok": ok })))
}

async fn rotate_sub(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<i64>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers, true).await?;
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    let new_tok = generate_token(18);
    db.update_client_sub_token(id, &new_tok).await?;
    Ok(Json(json!({ "sub_token": new_tok })))
}

#[derive(Deserialize)]
struct SubQuery {
    format: Option<String>,
}

async fn serve_subscription(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(sub_token): AxumPath<String>,
    Query(q): Query<SubQuery>,
) -> Result<Response, ApiError> {
    let db_guard = state.db.read().await;
    let db = db_guard
        .as_ref()
        .ok_or_else(|| AppError::NotFound("not initialized".into()))?;
    let client = db
        .get_client_by_sub_token(&sub_token)
        .await?
        .ok_or_else(|| AppError::NotFound("subscription not found".into()))?;

    let inbounds = db.list_inbounds().await?;
    let creds = db.list_client_credentials(client.id).await?;
    let host = {
        let cfg = state.config.read().await;
        cfg.tls
            .subject
            .clone()
            .unwrap_or_else(|| cfg.listen_ip.clone())
    };

    let ua = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let accept = headers
        .get(header::ACCEPT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let fmt = detect_format(q.format.as_deref(), ua, accept);
    let (body, ctype) = render_subscription(&client, &inbounds, &creds, &host, fmt);

    let expire_ts = client.expires_at.map(|d| d.timestamp()).unwrap_or(0);
    let userinfo = format!(
        "upload=0; download={}; total={}; expire={expire_ts}",
        client.used_bytes, client.quota_bytes
    );

    let mut resp = (StatusCode::OK, body).into_response();
    let hdrs = resp.headers_mut();
    hdrs.insert(header::CONTENT_TYPE, ctype.parse().unwrap());
    hdrs.insert("subscription-userinfo", userinfo.parse().unwrap());
    hdrs.insert("profile-title", client.username.parse().unwrap());
    hdrs.insert("profile-update-interval", "12".parse().unwrap());
    Ok(resp)
}
