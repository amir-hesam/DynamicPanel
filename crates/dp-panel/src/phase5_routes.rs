use crate::routes::{extract_session_cookie, ApiError};
use crate::state::AppState;
use axum::{
    extract::{Path as AxumPath, State},
    http::{header, HeaderMap},
    routing::{delete, get, post},
    Json, Router,
};
use chrono::Utc;
use dp_common::crypto::{generate_token, sha256_hex};
use dp_common::error::AppError;
use serde::Deserialize;
use serde_json::{json, Value};

pub fn phase5_router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/app/login", post(app_login))
        .route("/api/v1/app/configs", get(app_configs))
        .route("/api/v1/clients/{id}/devices", get(list_client_devices))
        .route(
            "/api/v1/clients/{id}/devices/{device_id}",
            delete(remove_client_device),
        )
}

#[derive(Deserialize)]
struct AppLoginReq {
    username: String,
    password: String,
    device_id: String,
    device_name: Option<String>,
    platform: Option<String>,
}

async fn build_app_payload(
    state: &AppState,
    client_id: i64,
    reseller_id: Option<i64>,
) -> Result<Value, ApiError> {
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    let client = db
        .get_client_by_id(client_id)
        .await?
        .ok_or_else(|| AppError::NotFound("client not found".into()))?;
    let inbounds = db.list_inbounds().await?;
    let creds = db.list_client_credentials(client_id).await?;
    let branding = if let Some(rid) = reseller_id {
        db.get_branding_for_reseller(rid).await?
    } else {
        None
    };

    let (server_host, tls_fp) = {
        let cfg = state.config.read().await;
        (
            cfg.tls
                .subject
                .clone()
                .unwrap_or_else(|| cfg.listen_ip.clone()),
            cfg.tls.fingerprint_sha256.clone(),
        )
    };

    // App receives ALL allowed configs, INCLUDING Sudoku v1 & v2 (APP-01)!
    let configs: Vec<Value> = inbounds
        .into_iter()
        .filter(|ib| ib.enabled)
        .map(|ib| {
            let core_key = if ib.core.starts_with("sudoku") {
                ib.core.clone()
            } else {
                ib.core.clone()
            };
            let cred_json = creds
                .iter()
                .find(|c| c.core == core_key)
                .and_then(|c| serde_json::from_str::<Value>(&c.cred_json).ok())
                .unwrap_or_else(|| json!({}));
            json!({
                "tag": ib.tag,
                "core": ib.core,
                "protocol": ib.protocol,
                "server": server_host,
                "port": ib.port,
                "settings": serde_json::from_str::<Value>(&ib.settings_json).unwrap_or_else(|_| json!({})),
                "credential": cred_json,
            })
        })
        .collect();

    Ok(json!({
        "client": {
            "username": client.username,
            "status": client.status,
            "quota_bytes": client.quota_bytes,
            "used_bytes": client.used_bytes,
            "expires_at": client.expires_at,
        },
        "branding": branding,
        "tls_fingerprint_sha256": tls_fp,
        "configs": configs,
    }))
}

async fn app_login(
    State(state): State<AppState>,
    Json(req): Json<AppLoginReq>,
) -> Result<Json<Value>, ApiError> {
    if req.device_id.trim().is_empty() {
        return Err(AppError::BadRequest("device_id is required".into()).into());
    }
    let db_guard = state.db.read().await;
    let db = db_guard
        .as_ref()
        .ok_or_else(|| AppError::Unauthorized("panel not initialized".into()))?;
    let Some((client_id, device_limit, reseller_id, status)) = db
        .verify_client_login(req.username.trim(), &req.password)
        .await?
    else {
        return Err(AppError::Unauthorized("invalid username or password".into()).into());
    };
    if status != "active" && status != "on_hold" {
        return Err(AppError::Forbidden(format!("client is {status}")).into());
    }

    if let Err(e) = db
        .register_device_if_allowed(
            client_id,
            device_limit,
            req.device_id.trim(),
            req.device_name.as_deref().unwrap_or(""),
            req.platform.as_deref().unwrap_or(""),
        )
        .await
    {
        if e.to_string().contains("DEVICE_LIMIT_REACHED") {
            return Err(AppError::Forbidden("device limit reached".into()).into());
        }
        return Err(e.into());
    }

    let raw_tok = format!("dpapp_{}", generate_token(24));
    db.create_app_session(client_id, req.device_id.trim(), &sha256_hex(raw_tok.as_bytes()))
        .await?;
    drop(db_guard);

    let mut payload = build_app_payload(&state, client_id, reseller_id).await?;
    if let Some(m) = payload.as_object_mut() {
        m.insert("app_token".into(), json!(raw_tok));
    }
    Ok(Json(payload))
}

async fn app_configs(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let auth = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let raw = auth
        .strip_prefix("Bearer ")
        .ok_or_else(|| AppError::Unauthorized("missing app token".into()))?
        .trim();

    let db_guard = state.db.read().await;
    let db = db_guard
        .as_ref()
        .ok_or_else(|| AppError::Unauthorized("panel not initialized".into()))?;
    let (client_id, _dev_id, exp) = db
        .get_app_session(&sha256_hex(raw.as_bytes()))
        .await?
        .ok_or_else(|| AppError::Unauthorized("invalid or revoked app session".into()))?;
    if Utc::now() > exp {
        return Err(AppError::Unauthorized("app session expired".into()).into());
    }
    drop(db_guard);

    let payload = build_app_payload(&state, client_id, None).await?;
    Ok(Json(payload))
}

async fn require_admin_or_reseller(
    state: &AppState,
    headers: &HeaderMap,
    client_id: i64,
) -> Result<(), ApiError> {
    let db_guard = state.db.read().await;
    let db = db_guard
        .as_ref()
        .ok_or_else(|| AppError::Unauthorized("panel not initialized".into()))?;
    if let Some(raw) = extract_session_cookie(headers) {
        if let Some(sess) = db.get_session_by_token_hash(&sha256_hex(raw.as_bytes())).await? {
            if Utc::now() <= sess.expires_at {
                return Ok(());
            }
        }
    }
    if let Some(cookie_hdr) = headers.get(header::COOKIE).and_then(|v| v.to_str().ok()) {
        for part in cookie_hdr.split(';') {
            if let Some(val) = part.trim().strip_prefix("dp_reseller_session=") {
                if let Some((rid, _, exp)) = db.get_reseller_session(&sha256_hex(val.as_bytes())).await? {
                    if Utc::now() <= exp {
                        if !db.is_client_owned_by_reseller(client_id, rid).await? {
                            return Err(AppError::Forbidden("not your client".into()).into());
                        }
                        return Ok(());
                    }
                }
            }
        }
    }
    Err(AppError::Unauthorized("authentication required".into()).into())
}

async fn list_client_devices(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(client_id): AxumPath<i64>,
) -> Result<Json<Value>, ApiError> {
    require_admin_or_reseller(&state, &headers, client_id).await?;
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    let list = db.list_client_devices(client_id).await?;
    Ok(Json(json!({ "devices": list })))
}

async fn remove_client_device(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath((client_id, device_id)): AxumPath<(i64, String)>,
) -> Result<Json<Value>, ApiError> {
    require_admin_or_reseller(&state, &headers, client_id).await?;
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    let ok = db.remove_client_device(client_id, &device_id).await?;
    Ok(Json(json!({ "removed": ok })))
}
