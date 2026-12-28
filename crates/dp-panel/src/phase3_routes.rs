use crate::phase2_routes::remove_user_everywhere;
use crate::routes::{extract_session_cookie, ApiError, TransportSecurity};
use crate::state::AppState;
use axum::{
    extract::{Extension, Path as AxumPath, State},
    http::{header, HeaderMap},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use chrono::{Duration, Utc};
use dp_common::crypto::{
    generate_token, generate_ton_memo, hash_secret, sha256_hex, validate_ton_wallet, verify_secret,
};
use dp_common::db_phase3::BrandingRow;
use dp_common::error::AppError;
use serde::Deserialize;
use serde_json::{json, Value};

pub fn phase3_router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/admin/resellers", post(admin_create_reseller))
        .route("/api/v1/admin/resellers/{id}/balance", post(admin_adjust_balance))
        .route("/api/v1/admin/plans", post(admin_create_plan))
        .route("/api/v1/reseller/login", post(reseller_login))
        .route("/api/v1/reseller/me", get(reseller_me))
        .route("/api/v1/reseller/clients", get(reseller_list_clients))
        .route("/api/v1/reseller/clients/purchase", post(reseller_purchase_client))
        .route("/api/v1/reseller/clients/{id}", delete(reseller_delete_client))
        .route("/api/v1/reseller/branding", post(reseller_update_branding))
        .route("/api/v1/reseller/wallet/invoices", post(reseller_create_ton_invoice))
}

async fn require_admin(state: &AppState, headers: &HeaderMap) -> Result<i64, ApiError> {
    let raw = extract_session_cookie(headers)
        .ok_or_else(|| AppError::Unauthorized("missing admin session".into()))?;
    let db_guard = state.db.read().await;
    let db = db_guard
        .as_ref()
        .ok_or_else(|| AppError::Unauthorized("panel not initialized".into()))?;
    let sess = db
        .get_session_by_token_hash(&sha256_hex(raw.as_bytes()))
        .await?
        .ok_or_else(|| AppError::Unauthorized("invalid admin session".into()))?;
    if Utc::now() > sess.expires_at {
        return Err(AppError::Unauthorized("session expired".into()).into());
    }
    let csrf = headers
        .get("X-CSRF-Token")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if csrf != sess.csrf_token {
        return Err(AppError::Forbidden("invalid CSRF token".into()).into());
    }
    Ok(sess.admin_id)
}

fn extract_reseller_cookie(headers: &HeaderMap) -> Option<String> {
    let cookie_hdr = headers.get(header::COOKIE)?.to_str().ok()?;
    for part in cookie_hdr.split(';') {
        let kv = part.trim();
        if let Some(val) = kv.strip_prefix("dp_reseller_session=") {
            return Some(val.to_string());
        }
    }
    None
}

async fn require_reseller(
    state: &AppState,
    headers: &HeaderMap,
    require_csrf: bool,
) -> Result<i64, ApiError> {
    let raw = extract_reseller_cookie(headers)
        .ok_or_else(|| AppError::Unauthorized("missing reseller session".into()))?;
    let db_guard = state.db.read().await;
    let db = db_guard
        .as_ref()
        .ok_or_else(|| AppError::Unauthorized("panel not initialized".into()))?;
    let (reseller_id, csrf_token, exp) = db
        .get_reseller_session(&sha256_hex(raw.as_bytes()))
        .await?
        .ok_or_else(|| AppError::Unauthorized("invalid reseller session".into()))?;
    if Utc::now() > exp {
        return Err(AppError::Unauthorized("session expired".into()).into());
    }
    if require_csrf {
        let csrf = headers
            .get("X-CSRF-Token")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if csrf != csrf_token {
            return Err(AppError::Forbidden("invalid CSRF token".into()).into());
        }
    }
    Ok(reseller_id)
}

#[derive(Deserialize)]
struct CreateResellerReq {
    username: String,
    password: String,
    max_clients: Option<i32>,
}

async fn admin_create_reseller(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateResellerReq>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers).await?;
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    let slug = generate_token(8);
    let pass_hash = hash_secret(&req.password)?;
    let id = db
        .create_reseller(req.username.trim(), &pass_hash, &slug, req.max_clients.unwrap_or(0))
        .await?;
    Ok(Json(json!({ "id": id, "slug": slug, "login_path": format!("/r/{slug}") })))
}

#[derive(Deserialize)]
struct AdjustBalReq {
    delta_minor: i64,
    reason: String,
}

async fn admin_adjust_balance(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<i64>,
    Json(req): Json<AdjustBalReq>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers).await?;
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    let new_bal = db
        .adjust_reseller_balance(id, "adjust", req.delta_minor, "admin", &req.reason)
        .await
        .map_err(|e| AppError::BadRequest(e.to_string()))?;
    Ok(Json(json!({ "balance_minor": new_bal })))
}

#[derive(Deserialize)]
struct CreatePlanReq {
    name: String,
    quota_bytes: i64,
    duration_secs: i64,
    price_minor: i64,
    allowed_cores: Vec<String>,
    allowed_inbounds: Vec<String>,
    device_limit: Option<i32>,
}

async fn admin_create_plan(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreatePlanReq>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers).await?;
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    let id = db
        .create_plan(
            req.name.trim(),
            req.quota_bytes,
            req.duration_secs,
            req.price_minor,
            &serde_json::to_string(&req.allowed_cores)?,
            &serde_json::to_string(&req.allowed_inbounds)?,
            req.device_limit.unwrap_or(0),
        )
        .await?;
    Ok(Json(json!({ "id": id })))
}

#[derive(Deserialize)]
struct ResellerLoginReq {
    slug: String,
    username: String,
    password: String,
}

async fn reseller_login(
    State(state): State<AppState>,
    Extension(sec): Extension<TransportSecurity>,
    Json(req): Json<ResellerLoginReq>,
) -> Result<Response, ApiError> {
    let db_guard = state.db.read().await;
    let db = db_guard
        .as_ref()
        .ok_or_else(|| AppError::Unauthorized("panel not initialized".into()))?;
    let rs = db
        .get_reseller_by_slug(req.slug.trim())
        .await?
        .ok_or_else(|| AppError::Unauthorized("invalid credentials".into()))?;
    if rs.username != req.username.trim() || rs.status != "active" {
        return Err(AppError::Unauthorized("invalid credentials or suspended".into()).into());
    }
    if !verify_secret(&req.password, &rs.password_hash)? {
        return Err(AppError::Unauthorized("invalid credentials".into()).into());
    }
    let raw_tok = generate_token(32);
    let csrf = generate_token(24);
    db.create_reseller_session(
        rs.id,
        &sha256_hex(raw_tok.as_bytes()),
        &csrf,
        Utc::now() + Duration::hours(12),
    )
    .await?;

    let sec_attr = if sec.is_https { "; Secure" } else { "" };
    let cookie = format!(
        "dp_reseller_session={raw_tok}; HttpOnly; SameSite=Strict; Path=/; Max-Age=43200{sec_attr}"
    );
    let mut resp = Json(json!({
        "reseller_id": rs.id,
        "username": rs.username,
        "balance_minor": rs.balance_minor,
        "csrf_token": csrf,
    }))
    .into_response();
    resp.headers_mut()
        .insert(header::SET_COOKIE, cookie.parse().unwrap());
    Ok(resp)
}

async fn reseller_me(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let rid = require_reseller(&state, &headers, false).await?;
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    let rs = db
        .get_reseller_by_id(rid)
        .await?
        .ok_or_else(|| AppError::NotFound("reseller not found".into()))?;
    Ok(Json(json!({
        "id": rs.id,
        "username": rs.username,
        "balance_minor": rs.balance_minor,
        "status": rs.status,
    })))
}

async fn reseller_list_clients(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let rid = require_reseller(&state, &headers, false).await?;
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    let list = db.list_reseller_clients(rid).await?;
    Ok(Json(json!({ "clients": list })))
}

#[derive(Deserialize)]
struct PurchaseClientReq {
    plan_id: i64,
    username: String,
    password: String,
    note: Option<String>,
}

async fn reseller_purchase_client(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<PurchaseClientReq>,
) -> Result<Json<Value>, ApiError> {
    let rid = require_reseller(&state, &headers, true).await?;
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    let (client_id, sub_token, balance_after) = db
        .purchase_plan_atomic(
            rid,
            req.plan_id,
            req.username.trim(),
            &req.password,
            req.note.as_deref().unwrap_or(""),
        )
        .await
        .map_err(|e| AppError::BadRequest(e.to_string()))?;
    Ok(Json(json!({
        "client_id": client_id,
        "sub_token": sub_token,
        "balance_minor": balance_after,
    })))
}

async fn reseller_delete_client(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(client_id): AxumPath<i64>,
) -> Result<Json<Value>, ApiError> {
    let rid = require_reseller(&state, &headers, true).await?;
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    if !db.is_client_owned_by_reseller(client_id, rid).await? {
        return Err(AppError::Forbidden("client does not belong to this reseller".into()).into());
    }
    if let Some(c) = db.get_client_by_id(client_id).await? {
        db.delete_client(client_id).await?;
        remove_user_everywhere(&state, &c.username).await;
    }
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
struct BrandingReq {
    brand_name: String,
    logo_url: Option<String>,
    primary_color: Option<String>,
    accent_color: Option<String>,
    start_page_html: Option<String>,
    support_url: Option<String>,
    announcement: Option<String>,
}

async fn reseller_update_branding(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<BrandingReq>,
) -> Result<Json<Value>, ApiError> {
    let rid = require_reseller(&state, &headers, true).await?;
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    db.upsert_branding(&BrandingRow {
        reseller_id: rid,
        brand_name: req.brand_name,
        logo_url: req.logo_url.unwrap_or_default(),
        primary_color: req.primary_color.unwrap_or_else(|| "#2563eb".into()),
        accent_color: req.accent_color.unwrap_or_else(|| "#1e293b".into()),
        start_page_html: req.start_page_html.unwrap_or_default(),
        support_url: req.support_url.unwrap_or_default(),
        announcement: req.announcement.unwrap_or_default(),
    })
    .await?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
struct CreateTonInvoiceReq {
    amount_nanoton: i64,
    wallet_address: String,
    is_testnet: Option<bool>,
}

async fn reseller_create_ton_invoice(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateTonInvoiceReq>,
) -> Result<Json<Value>, ApiError> {
    let rid = require_reseller(&state, &headers, true).await?;
    if req.amount_nanoton <= 0 {
        return Err(AppError::BadRequest("amount_nanoton must be > 0".into()).into());
    }
    if !validate_ton_wallet(&req.wallet_address) {
        return Err(AppError::BadRequest("invalid TON wallet address".into()).into());
    }
    let db_guard = state.db.read().await;
    let db = db_guard.as_ref().unwrap();
    let memo = generate_ton_memo();
    let inv_id = db
        .create_ton_invoice(
            rid,
            req.amount_nanoton,
            req.amount_nanoton,
            &memo,
            req.wallet_address.trim(),
            req.is_testnet.unwrap_or(false),
            None,
        )
        .await?;

    let ton_link = format!(
        "ton://transfer/{}?amount={}&text={}",
        req.wallet_address.trim(),
        req.amount_nanoton,
        memo
    );
    let tonkeeper_link = format!(
        "https://app.tonkeeper.com/transfer/{}?amount={}&text={}",
        req.wallet_address.trim(),
        req.amount_nanoton,
        memo
    );
    Ok(Json(json!({
        "invoice_id": inv_id,
        "memo": memo,
        "amount_nanoton": req.amount_nanoton,
        "ton_link": ton_link,
        "tonkeeper_link": tonkeeper_link,
    })))
}
