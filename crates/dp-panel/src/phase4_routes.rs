use crate::routes::{extract_session_cookie, ApiError};
use crate::state::AppState;
use crate::webhook::emit_webhook_event;
use axum::{
    extract::{ConnectInfo, Path as AxumPath, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use chrono::{DateTime, Utc};
use dp_common::crypto::{generate_token, generate_ton_memo, sha256_hex, validate_ton_wallet};
use dp_common::db_phase4::ApiTokenRow;
use dp_common::error::AppError;
use serde::Deserialize;
use serde_json::{json, Value};
use std::net::SocketAddr;

pub fn phase4_router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/openapi.json", get(openapi_spec))
        .route("/api/v1/docs", get(swagger_ui))
        .route("/api/v1/tokens", post(create_token))
        .route("/api/v1/tokens/{id}", delete(revoke_token))
        .route("/api/v1/webhooks", post(create_webhook))
        .route("/api/v1/me", get(bot_me))
        .route("/api/v1/plans", get(bot_plans))
        .route("/api/v1/bot/clients", get(bot_list_clients).post(bot_purchase_client))
        .route("/api/v1/bot/clients/{id}", get(bot_get_client))
        .route("/api/v1/bot/clients/{id}/renew", post(bot_renew_client))
        .route("/api/v1/bot/clients/{id}/subscription", get(bot_client_sub))
        .route("/api/v1/bot/wallet/invoices", post(bot_create_invoice))
        .route("/api/v1/bot/wallet/ledger", get(bot_wallet_ledger))
}

async fn authenticate_bearer(
    state: &AppState,
    headers: &HeaderMap,
    remote_ip: std::net::IpAddr,
    required_scope: &str,
) -> Result<ApiTokenRow, ApiError> {
    let auth = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let raw = auth
        .strip_prefix("Bearer ")
        .ok_or_else(|| AppError::Unauthorized("missing Bearer token".into()))?
        .trim();

    let db_guard = state.db.read().await;
    let db = db_guard
        .as_ref()
        .ok_or_else(|| AppError::Unauthorized("panel not initialized".into()))?;
    let tok = db
        .get_api_token_by_hash(&sha256_hex(raw.as_bytes()))
        .await?
        .ok_or_else(|| AppError::Unauthorized("invalid API token".into()))?;

    if tok.revoked {
        return Err(AppError::Unauthorized("token revoked".into()).into());
    }
    if let Some(exp) = tok.expires_at {
        if Utc::now() > exp {
            return Err(AppError::Unauthorized("token expired".into()).into());
        }
    }
    if !tok.ip_allowlist.is_empty() {
        let ip_s = remote_ip.to_string();
        if !tok.ip_allowlist.iter().any(|x| x == &ip_s) {
            return Err(AppError::Forbidden("IP not in token allowlist".into()).into());
        }
    }
    if !tok.scopes.iter().any(|s| s == required_scope || s == "*") {
        return Err(AppError::Forbidden(format!("missing scope {required_scope}")).into());
    }
    Ok(tok)
}

async fn authenticate_session_owner(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<(&'static str, i64), ApiError> {
    let db_guard = state.db.read().await;
    let db = db_guard
        .as_ref()
        .ok_or_else(|| AppError::Unauthorized("panel not initialized".into()))?;
    if let Some(raw) = extract_session_cookie(headers) {
        if let Some(sess) = db.get_session_by_token_hash(&sha256_hex(raw.as_bytes())).await? {
            if Utc::now() <= sess.expires_at {
                return Ok(("admin", sess.admin_id));
            }
        }
    }
    if let Some(cookie_hdr) = headers.get(header::COOKIE).and_then(|v| v.to_str().ok()) {
        for part in cookie_hdr.split(';') {
            if let Some(val) = part.trim().strip_prefix("dp_reseller_session=") {
                if let Some((rid, _, exp)) = db.get_reseller_session(&sha256_hex(val.as_bytes())).await? {
                    if Utc::now() <= exp {
                        return Ok(("reseller", rid));
                    }
                }
            }
        }
    }
    Err(AppError::Unauthorized("authentication required".into()).into())
}

#[derive(Deserialize)]
struct CreateTokenReq {
    name: String,
    scopes: Vec<String>,
    ip_allowlist: Option<Vec<String>>,
    expires_at: Option<DateTime<Utc>>,
}

async fn create_token(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateTokenReq>,
) -> Result<Json<Value>, ApiError> {
    let (owner_type, owner_id) = authenticate_session_owner(&state, &headers).await?;
    let raw_token = format!("dp_{}", generate_token(24));
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    let id = db
        .create_api_token(
            owner_type,
            owner_id,
            req.name.trim(),
            &sha256_hex(raw_token.as_bytes()),
            &req.scopes,
            &req.ip_allowlist.unwrap_or_default(),
            req.expires_at,
        )
        .await?;
    Ok(Json(json!({ "id": id, "token": raw_token })))
}

async fn revoke_token(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<i64>,
) -> Result<Json<Value>, ApiError> {
    authenticate_session_owner(&state, &headers).await?;
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    let ok = db.revoke_api_token(id).await?;
    Ok(Json(json!({ "revoked": ok })))
}

#[derive(Deserialize)]
struct CreateWebhookReq {
    url: String,
    secret: String,
    events: Vec<String>,
}

async fn create_webhook(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateWebhookReq>,
) -> Result<Json<Value>, ApiError> {
    let (owner_type, owner_id) = authenticate_session_owner(&state, &headers).await?;
    let enc = state.master_key.encrypt(req.secret.as_bytes())?;
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    let id = db
        .create_webhook(owner_type, owner_id, req.url.trim(), &enc, &req.events)
        .await?;
    Ok(Json(json!({ "id": id })))
}

async fn bot_me(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let tok = authenticate_bearer(&state, &headers, addr.ip(), "clients:read").await?;
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    let balance = if tok.owner_type == "reseller" {
        db.get_reseller_by_id(tok.owner_id)
            .await?
            .map(|r| r.balance_minor)
            .unwrap_or(0)
    } else {
        0
    };
    Ok(Json(json!({
        "owner_type": tok.owner_type,
        "owner_id": tok.owner_id,
        "scopes": tok.scopes,
        "balance_minor": balance,
    })))
}

async fn bot_plans(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let _tok = authenticate_bearer(&state, &headers, addr.ip(), "clients:read").await?;
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    // Return plan#1.. if present
    let mut plans = Vec::new();
    for id in 1..=50 {
        if let Ok(Some(p)) = db.get_plan(id).await {
            plans.push(p);
        }
    }
    Ok(Json(json!({ "plans": plans })))
}

#[derive(Deserialize)]
struct PageQuery {
    limit: Option<usize>,
    offset: Option<usize>,
}

async fn bot_list_clients(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(q): Query<PageQuery>,
) -> Result<Json<Value>, ApiError> {
    let tok = authenticate_bearer(&state, &headers, addr.ip(), "clients:read").await?;
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    let all = if tok.owner_type == "reseller" {
        db.list_reseller_clients(tok.owner_id).await?
    } else {
        db.list_clients().await?
    };
    let offset = q.offset.unwrap_or(0);
    let limit = q.limit.unwrap_or(50).min(200);
    let page: Vec<_> = all.into_iter().skip(offset).take(limit).collect();
    Ok(Json(json!({ "clients": page })))
}

async fn bot_get_client(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<i64>,
) -> Result<Json<Value>, ApiError> {
    let tok = authenticate_bearer(&state, &headers, addr.ip(), "clients:read").await?;
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    if tok.owner_type == "reseller" && !db.is_client_owned_by_reseller(id, tok.owner_id).await? {
        return Err(AppError::Forbidden("not your client".into()).into());
    }
    let c = db
        .get_client_by_id(id)
        .await?
        .ok_or_else(|| AppError::NotFound("client not found".into()))?;
    Ok(Json(json!({ "client": c })))
}

#[derive(Deserialize)]
struct BotPurchaseReq {
    plan_id: i64,
    username: String,
    password: String,
    note: Option<String>,
}

async fn bot_purchase_client(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<BotPurchaseReq>,
) -> Result<Response, ApiError> {
    let tok = authenticate_bearer(&state, &headers, addr.ip(), "clients:write").await?;
    let idem_key = headers
        .get("Idempotency-Key")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::BadRequest("Idempotency-Key header is required".into()))?
        .to_string();

    let actor_key = format!("tok:{}:purchase", tok.id);
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();

    if let Some((code, cached)) = db.get_idempotency(&actor_key, &idem_key).await? {
        let status = StatusCode::from_u16(code as u16).unwrap_or(StatusCode::OK);
        return Ok((status, [(header::CONTENT_TYPE, "application/json")], cached).into_response());
    }

    if tok.owner_type != "reseller" {
        return Err(AppError::BadRequest("bot purchase requires a reseller token".into()).into());
    }

    let (client_id, sub_token, balance_after) = db
        .purchase_plan_atomic(
            tok.owner_id,
            req.plan_id,
            req.username.trim(),
            &req.password,
            req.note.as_deref().unwrap_or(""),
        )
        .await
        .map_err(|e| AppError::BadRequest(e.to_string()))?;

    let resp_json = json!({
        "client_id": client_id,
        "sub_token": sub_token,
        "balance_minor": balance_after,
    })
    .to_string();
    db.save_idempotency(&actor_key, &idem_key, 200, &resp_json)
        .await?;

    emit_webhook_event(
        state.clone(),
        "client.created",
        json!({ "client_id": client_id, "username": req.username.trim() }),
    );
    emit_webhook_event(
        state.clone(),
        "purchase.completed",
        json!({ "client_id": client_id, "plan_id": req.plan_id }),
    );

    Ok((
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/json")],
        resp_json,
    )
        .into_response())
}

#[derive(Deserialize)]
struct RenewReq {
    plan_id: i64,
}

async fn bot_renew_client(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<i64>,
    Json(req): Json<RenewReq>,
) -> Result<Response, ApiError> {
    let tok = authenticate_bearer(&state, &headers, addr.ip(), "clients:write").await?;
    let idem_key = headers
        .get("Idempotency-Key")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::BadRequest("Idempotency-Key header is required".into()))?
        .to_string();

    let actor_key = format!("tok:{}:renew:{id}", tok.id);
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    if let Some((code, cached)) = db.get_idempotency(&actor_key, &idem_key).await? {
        let status = StatusCode::from_u16(code as u16).unwrap_or(StatusCode::OK);
        return Ok((status, [(header::CONTENT_TYPE, "application/json")], cached).into_response());
    }

    if tok.owner_type == "reseller" && !db.is_client_owned_by_reseller(id, tok.owner_id).await? {
        return Err(AppError::Forbidden("not your client".into()).into());
    }
    let plan = db
        .get_plan(req.plan_id)
        .await?
        .ok_or_else(|| AppError::NotFound("plan not found".into()))?;
    let rid = if tok.owner_type == "reseller" {
        Some(tok.owner_id)
    } else {
        None
    };
    db.renew_client_with_plan(rid, id, plan.quota_bytes, plan.duration_secs, plan.price_minor)
        .await
        .map_err(|e| AppError::BadRequest(e.to_string()))?;

    let resp_json = json!({ "ok": true, "client_id": id }).to_string();
    db.save_idempotency(&actor_key, &idem_key, 200, &resp_json)
        .await?;
    Ok((
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/json")],
        resp_json,
    )
        .into_response())
}

async fn bot_client_sub(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<i64>,
) -> Result<Json<Value>, ApiError> {
    let tok = authenticate_bearer(&state, &headers, addr.ip(), "clients:read").await?;
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    if tok.owner_type == "reseller" && !db.is_client_owned_by_reseller(id, tok.owner_id).await? {
        return Err(AppError::Forbidden("not your client".into()).into());
    }
    let c = db
        .get_client_by_id(id)
        .await?
        .ok_or_else(|| AppError::NotFound("client not found".into()))?;
    let cfg = state.config.read().await;
    let host = cfg
        .tls
        .subject
        .clone()
        .unwrap_or_else(|| cfg.listen_ip.clone());
    Ok(Json(json!({
        "sub_token": c.sub_token,
        "subscription_url": format!("https://{host}:{}/s/{}", cfg.port, c.sub_token),
    })))
}

#[derive(Deserialize)]
struct BotInvoiceReq {
    amount_nanoton: i64,
    wallet_address: String,
    is_testnet: Option<bool>,
}

async fn bot_create_invoice(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<BotInvoiceReq>,
) -> Result<Response, ApiError> {
    let tok = authenticate_bearer(&state, &headers, addr.ip(), "wallet:write").await?;
    let idem_key = headers
        .get("Idempotency-Key")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::BadRequest("Idempotency-Key header is required".into()))?
        .to_string();

    let actor_key = format!("tok:{}:invoice", tok.id);
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    if let Some((code, cached)) = db.get_idempotency(&actor_key, &idem_key).await? {
        let status = StatusCode::from_u16(code as u16).unwrap_or(StatusCode::OK);
        return Ok((status, [(header::CONTENT_TYPE, "application/json")], cached).into_response());
    }
    if req.amount_nanoton <= 0 || !validate_ton_wallet(&req.wallet_address) {
        return Err(AppError::BadRequest("invalid amount or TON wallet".into()).into());
    }
    let memo = generate_ton_memo();
    let inv_id = db
        .create_ton_invoice(
            tok.owner_id,
            req.amount_nanoton,
            req.amount_nanoton,
            &memo,
            req.wallet_address.trim(),
            req.is_testnet.unwrap_or(false),
            None,
        )
        .await?;
    let resp_json = json!({
        "invoice_id": inv_id,
        "memo": memo,
        "amount_nanoton": req.amount_nanoton,
    })
    .to_string();
    db.save_idempotency(&actor_key, &idem_key, 200, &resp_json)
        .await?;
    Ok((
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/json")],
        resp_json,
    )
        .into_response())
}

async fn bot_wallet_ledger(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let tok = authenticate_bearer(&state, &headers, addr.ip(), "wallet:read").await?;
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    let bal = if tok.owner_type == "reseller" {
        db.get_reseller_by_id(tok.owner_id)
            .await?
            .map(|r| r.balance_minor)
            .unwrap_or(0)
    } else {
        0
    };
    Ok(Json(json!({ "balance_minor": bal })))
}

async fn openapi_spec() -> Json<Value> {
    Json(json!({
        "openapi": "3.0.3",
        "info": { "title": "DynamicPanel API", "version": "1.0.0" },
        "paths": {
            "/api/v1/me": { "get": { "summary": "Profile & balance" } },
            "/api/v1/plans": { "get": { "summary": "Available plans" } },
            "/api/v1/bot/clients": { "get": { "summary": "List clients" }, "post": { "summary": "Purchase plan & create client (requires Idempotency-Key)" } },
            "/api/v1/bot/clients/{id}/renew": { "post": { "summary": "Renew client (requires Idempotency-Key)" } },
            "/api/v1/bot/clients/{id}/subscription": { "get": { "summary": "Subscription URL & token" } },
            "/api/v1/bot/wallet/invoices": { "post": { "summary": "Create TON invoice (requires Idempotency-Key)" } },
            "/api/v1/bot/wallet/ledger": { "get": { "summary": "Wallet balance & ledger" } }
        }
    }))
}

async fn swagger_ui() -> Html<&'static str> {
    Html(
        r#"<!doctype html><html><head><title>DynamicPanel API Docs</title><link rel="stylesheet" href="https://unpkg.com/swagger-ui-dist@5/swagger-ui.css"></head><body><div id="swagger-ui"></div><script src="https://unpkg.com/swagger-ui-dist@5/swagger-ui-bundle.js"></script><script>SwaggerUIBundle({url:'/api/v1/openapi.json',dom_id:'#swagger-ui'});</script></body></html>"#,
    )
}
