use crate::state::AppState;
use crate::tls::{generate_self_signed, issue_acme_http01};
use axum::{
    extract::{ConnectInfo, Extension, Path as AxumPath, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use chrono::{Duration, Utc};
use dp_common::config::{DbKind, TlsMode};
use dp_common::crypto::{
    generate_token, generate_totp, hash_secret, sha256_hex, verify_secret, verify_totp,
};
use dp_common::db::Database;
use dp_common::error::AppError;
use rust_embed::Embed;
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;

#[derive(Embed)]
#[folder = "../../web/dist"]
struct WebAssets;

#[derive(Clone, Copy)]
pub struct TransportSecurity {
    pub is_https: bool,
}

#[derive(Debug)]
pub struct ApiError(pub AppError);

impl From<AppError> for ApiError {
    fn from(e: AppError) -> Self {
        Self(e)
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(e: anyhow::Error) -> Self {
        Self(AppError::Internal(e))
    }
}

impl From<serde_json::Error> for ApiError {
    fn from(e: serde_json::Error) -> Self {
        Self(AppError::BadRequest(e.to_string()))
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = match &self.0 {
            AppError::BadRequest(_) => StatusCode::BAD_REQUEST,
            AppError::Unauthorized(_) => StatusCode::UNAUTHORIZED,
            AppError::Forbidden(_) => StatusCode::FORBIDDEN,
            AppError::NotFound(_) => StatusCode::NOT_FOUND,
            AppError::RateLimited(_) => StatusCode::TOO_MANY_REQUESTS,
            AppError::Conflict(_) => StatusCode::CONFLICT,
            AppError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        (status, Json(self.0.to_envelope())).into_response()
    }
}

pub fn build_router(state: AppState, is_https: bool) -> Router {
    Router::new()
        .route("/api/v1/health", get(health))
        .route("/api/v1/setup/status", get(setup_status))
        .route("/api/v1/setup/tls", post(setup_tls))
        .route("/api/v1/setup/test-db", post(setup_test_db))
        .route("/api/v1/setup/complete", post(setup_complete))
        .route("/api/v1/auth/login", post(auth_login))
        .route("/api/v1/auth/logout", post(auth_logout))
        .route("/api/v1/auth/me", get(auth_me))
        .route("/setup/{token}", get(serve_setup_spa))
        .route("/p/{slug}", get(serve_panel_spa))
        .route("/p/{slug}/{*rest}", get(serve_panel_spa_nested))
        .route("/r/{slug}", get(serve_reseller_spa))
        .route("/assets/{*file}", get(serve_asset))
        .merge(crate::phase2_routes::phase2_router())
        .merge(crate::phase3_routes::phase3_router())
        .merge(crate::phase4_routes::phase4_router())
        .merge(crate::phase5_routes::phase5_router())
        .merge(crate::phase6_routes::phase6_router())
        .layer(Extension(TransportSecurity { is_https }))
        .with_state(state)
}

async fn health() -> &'static str {
    "ok"
}

#[derive(Deserialize)]
struct TokenQuery {
    token: String,
}

#[derive(Serialize)]
struct SetupStatusResp {
    setup_completed: bool,
    tls_ready: bool,
    is_https: bool,
    listen_ip: String,
    port: u16,
    default_db_url: String,
    fingerprint_sha256: Option<String>,
}

async fn validate_setup_token(state: &AppState, token: &str) -> Result<(), ApiError> {
    let cfg = state.config.read().await;
    if cfg.setup_completed {
        return Err(AppError::NotFound("setup is closed".into()).into());
    }
    let Some(expected_hash) = &cfg.setup_token_hash else {
        return Err(AppError::Forbidden("setup token not initialized".into()).into());
    };
    if let Some(exp) = cfg.setup_expires_at {
        if Utc::now() > exp {
            return Err(AppError::Forbidden("setup link expired".into()).into());
        }
    }
    if sha256_hex(token.as_bytes()) != *expected_hash {
        return Err(AppError::Forbidden("invalid setup token".into()).into());
    }
    Ok(())
}

async fn setup_status(
    State(state): State<AppState>,
    Extension(sec): Extension<TransportSecurity>,
    Query(q): Query<TokenQuery>,
) -> Result<Json<SetupStatusResp>, ApiError> {
    validate_setup_token(&state, &q.token).await?;
    let cfg = state.config.read().await;
    let tls_ready = cfg.tls.mode != TlsMode::None && cfg.tls.cert_path.is_some();
    Ok(Json(SetupStatusResp {
        setup_completed: cfg.setup_completed,
        tls_ready,
        is_https: sec.is_https,
        listen_ip: cfg.listen_ip.clone(),
        port: cfg.port,
        default_db_url: cfg.db_url.clone(),
        fingerprint_sha256: cfg.tls.fingerprint_sha256.clone(),
    }))
}

#[derive(Deserialize)]
struct SetupTlsReq {
    token: String,
    mode: TlsMode,
    subject: String,
}

#[derive(Serialize)]
struct SetupTlsResp {
    https_url: String,
    fingerprint_sha256: String,
}

async fn setup_tls(
    State(state): State<AppState>,
    Json(req): Json<SetupTlsReq>,
) -> Result<Json<SetupTlsResp>, ApiError> {
    validate_setup_token(&state, &req.token).await?;
    let subject = req.subject.trim();
    if subject.is_empty() {
        return Err(AppError::BadRequest("subject (domain or IP) is required".into()).into());
    }

    let tls_dir = state.data_dir.join("tls");
    let cert_path = tls_dir.join("cert.pem");
    let key_path = tls_dir.join("key.pem");

    let (fp, expires) = match req.mode {
        TlsMode::SelfSigned => generate_self_signed(subject, &cert_path, &key_path)
            .map_err(|e| AppError::BadRequest(format!("Self-signed generation failed: {e:#}")))?,
        TlsMode::AcmeDomain => issue_acme_http01(subject, false, &cert_path, &key_path, None)
            .await
            .map_err(|e| AppError::BadRequest(format!("ACME domain failed: {e:#}")))?,
        TlsMode::AcmeIpShortlived => {
            issue_acme_http01(subject, true, &cert_path, &key_path, None)
                .await
                .map_err(|e| AppError::BadRequest(format!("ACME IP shortlived failed: {e:#}")))?
        }
        TlsMode::None => return Err(AppError::BadRequest("invalid TLS mode".into()).into()),
    };

    let host_for_url = {
        let mut cfg = state.config.write().await;
        cfg.tls.mode = req.mode;
        cfg.tls.subject = Some(subject.to_string());
        cfg.tls.cert_path = Some(cert_path);
        cfg.tls.key_path = Some(key_path);
        cfg.tls.fingerprint_sha256 = Some(fp.clone());
        cfg.tls.expires_at = Some(expires);
        cfg.save(&state.config_path)?;
        format!("{}:{}", subject, cfg.port)
    };

    let notify = state.https_notify.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        notify.notify_one();
    });

    Ok(Json(SetupTlsResp {
        https_url: format!("https://{host_for_url}/setup/{}", req.token),
        fingerprint_sha256: fp,
    }))
}

#[derive(Deserialize)]
struct TestDbReq {
    token: String,
    pin: String,
    db_kind: DbKind,
    db_url: String,
}

async fn verify_setup_pin(state: &AppState, pin: &str) -> Result<(), ApiError> {
    let cfg = state.config.read().await;
    let Some(pin_hash) = &cfg.setup_pin_hash else {
        return Err(AppError::Forbidden("setup PIN not initialized".into()).into());
    };
    if !verify_secret(pin.trim(), pin_hash)? {
        return Err(AppError::Unauthorized("invalid 8-digit setup PIN".into()).into());
    }
    Ok(())
}

async fn setup_test_db(
    State(state): State<AppState>,
    Extension(sec): Extension<TransportSecurity>,
    Json(req): Json<TestDbReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if !sec.is_https {
        return Err(AppError::Forbidden("HTTPS is required before sending PIN".into()).into());
    }
    validate_setup_token(&state, &req.token).await?;
    verify_setup_pin(&state, &req.pin).await?;

    Database::test_connection(req.db_kind, &req.db_url)
        .await
        .map_err(|e| AppError::BadRequest(format!("DB connection failed: {e}")))?;

    Ok(Json(serde_json::json!({ "ok": true })))
}

#[derive(Deserialize)]
struct CompleteSetupReq {
    token: String,
    pin: String,
    db_kind: DbKind,
    db_url: String,
    admin_username: String,
    admin_password: String,
    enable_totp: bool,
    language: String,
    timezone: String,
    wallet_currency: String,
    irr_rate: Option<i64>,
    ton_wallet: Option<String>,
    ton_testnet: bool,
    enabled_cores: Vec<String>,
}

#[derive(Serialize)]
struct CompleteSetupResp {
    panel_url: String,
    totp_secret: Option<String>,
    totp_uri: Option<String>,
}

async fn setup_complete(
    State(state): State<AppState>,
    Extension(sec): Extension<TransportSecurity>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(req): Json<CompleteSetupReq>,
) -> Result<Json<CompleteSetupResp>, ApiError> {
    if !sec.is_https {
        return Err(AppError::Forbidden("HTTPS is required to complete setup".into()).into());
    }
    validate_setup_token(&state, &req.token).await?;
    verify_setup_pin(&state, &req.pin).await?;

    if req.admin_username.trim().len() < 3 || req.admin_password.len() < 8 {
        return Err(AppError::BadRequest(
            "username >= 3 chars and password >= 8 chars required".into(),
        )
        .into());
    }

    let db = Database::connect_and_migrate(req.db_kind, &req.db_url)
        .await
        .map_err(|e| AppError::BadRequest(format!("DB migration failed: {e}")))?;

    let pass_hash = hash_secret(&req.admin_password)?;
    let (totp_secret, totp_uri, totp_enc) = if req.enable_totp {
        let (sec_b32, uri) = generate_totp(req.admin_username.trim(), "DynamicPanel")?;
        let enc = state.master_key.encrypt(sec_b32.as_bytes())?;
        (Some(sec_b32), Some(uri), Some(enc))
    } else {
        (None, None, None)
    };

    let (listen_ip, port, subject) = {
        let cfg = state.config.read().await;
        (
            cfg.listen_ip.clone(),
            cfg.port,
            cfg.tls.subject.clone().unwrap_or_else(|| cfg.listen_ip.clone()),
        )
    };

    db.ensure_local_node(&listen_ip).await?;
    let admin_id = db
        .create_admin(
            req.admin_username.trim(),
            &pass_hash,
            totp_enc.as_deref(),
            req.enable_totp,
        )
        .await?;

    let settings_json = serde_json::json!({
        "language": req.language,
        "timezone": req.timezone,
        "wallet_currency": req.wallet_currency,
        "irr_rate": req.irr_rate.unwrap_or(0),
        "ton_wallet": req.ton_wallet,
        "ton_testnet": req.ton_testnet,
        "enabled_cores": req.enabled_cores,
    })
    .to_string();
    db.set_setting("panel_init", &settings_json).await?;
    db.record_audit_log(
        "admin",
        Some(admin_id),
        "setup.complete",
        "{}",
        &addr.ip().to_string(),
    )
    .await?;

    let secret_slug = generate_token(12);
    {
        let mut cfg = state.config.write().await;
        cfg.db_kind = req.db_kind;
        cfg.db_url = req.db_url;
        cfg.secret_path = Some(secret_slug.clone());
        cfg.setup_completed = true;
        cfg.setup_token_hash = None;
        cfg.setup_pin_hash = None;
        cfg.setup_expires_at = None;
        cfg.save(&state.config_path)?;
    }
    *state.db.write().await = Some(db);

    Ok(Json(CompleteSetupResp {
        panel_url: format!("https://{subject}:{port}/p/{secret_slug}"),
        totp_secret,
        totp_uri,
    }))
}

#[derive(Deserialize)]
struct LoginReq {
    username: String,
    password: String,
    totp_code: Option<String>,
}

#[derive(Serialize)]
struct AuthMeResp {
    username: String,
    csrf_token: String,
    server_time: String,
}

async fn auth_login(
    State(state): State<AppState>,
    Extension(sec): Extension<TransportSecurity>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(req): Json<LoginReq>,
) -> Result<Response, ApiError> {
    let ip = addr.ip();
    {
        let limiter = state.login_limiter.lock().unwrap();
        if let Some(st) = limiter.get(&ip) {
            if let Some(until) = st.locked_until {
                if Utc::now() < until {
                    return Err(AppError::RateLimited(
                        "too many failed login attempts, try again later".into(),
                    )
                    .into());
                }
            }
        }
    }

    let db_guard = state.db.read().await;
    let db = db_guard
        .as_ref()
        .ok_or_else(|| AppError::Forbidden("panel setup not completed".into()))?;

    let admin = db.get_admin_by_username(req.username.trim()).await?;
    let mut valid = false;
    if let Some(ref a) = admin {
        if verify_secret(&req.password, &a.password_hash)? {
            if a.totp_enabled {
                let enc = a
                    .totp_secret_enc
                    .as_ref()
                    .ok_or_else(|| AppError::Internal(anyhow::anyhow!("missing totp secret")))?;
                let dec = state.master_key.decrypt(enc)?;
                let b32 = String::from_utf8(dec).map_err(|e| anyhow::anyhow!(e))?;
                let code = req.totp_code.as_deref().unwrap_or("");
                valid = verify_totp(&b32, code)?;
            } else {
                valid = true;
            }
        }
    }

    if !valid {
        let mut limiter = state.login_limiter.lock().unwrap();
        let entry = limiter.entry(ip).or_default();
        entry.failures += 1;
        if entry.failures >= 5 {
            entry.locked_until = Some(Utc::now() + Duration::seconds(60));
            entry.failures = 0;
        }
        return Err(AppError::Unauthorized("invalid credentials".into()).into());
    }

    {
        let mut limiter = state.login_limiter.lock().unwrap();
        limiter.remove(&ip);
    }

    let admin = admin.unwrap();
    let raw_token = generate_token(32);
    let token_hash = sha256_hex(raw_token.as_bytes());
    let csrf_token = generate_token(24);
    let expires = Utc::now() + Duration::hours(12);
    db.create_session(admin.id, &token_hash, &csrf_token, expires)
        .await?;
    db.record_audit_log(
        "admin",
        Some(admin.id),
        "auth.login",
        "{}",
        &ip.to_string(),
    )
    .await?;

    let secure_attr = if sec.is_https { "; Secure" } else { "" };
    let cookie = format!(
        "dp_session={raw_token}; HttpOnly; SameSite=Strict; Path=/; Max-Age=43200{secure_attr}"
    );

    let body = Json(AuthMeResp {
        username: admin.username,
        csrf_token,
        server_time: Utc::now().to_rfc3339(),
    });
    let mut resp = body.into_response();
    resp.headers_mut()
        .insert(header::SET_COOKIE, cookie.parse().unwrap());
    Ok(resp)
}

pub fn extract_session_cookie(headers: &HeaderMap) -> Option<String> {
    let cookie_hdr = headers.get(header::COOKIE)?.to_str().ok()?;
    for part in cookie_hdr.split(';') {
        let kv = part.trim();
        if let Some(val) = kv.strip_prefix("dp_session=") {
            return Some(val.to_string());
        }
    }
    None
}

async fn auth_me(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<AuthMeResp>, ApiError> {
    let raw_token = extract_session_cookie(&headers)
        .ok_or_else(|| AppError::Unauthorized("missing session".into()))?;
    let db_guard = state.db.read().await;
    let db = db_guard
        .as_ref()
        .ok_or_else(|| AppError::Unauthorized("panel not initialized".into()))?;
    let sess = db
        .get_session_by_token_hash(&sha256_hex(raw_token.as_bytes()))
        .await?
        .ok_or_else(|| AppError::Unauthorized("invalid session".into()))?;
    if Utc::now() > sess.expires_at {
        return Err(AppError::Unauthorized("session expired".into()).into());
    }
    Ok(Json(AuthMeResp {
        username: format!("admin#{}", sess.admin_id),
        csrf_token: sess.csrf_token,
        server_time: Utc::now().to_rfc3339(),
    }))
}

async fn auth_logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let raw_token = extract_session_cookie(&headers)
        .ok_or_else(|| AppError::Unauthorized("missing session".into()))?;
    let csrf = headers
        .get("X-CSRF-Token")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let token_hash = sha256_hex(raw_token.as_bytes());
    let db_guard = state.db.read().await;
    let db = db_guard
        .as_ref()
        .ok_or_else(|| AppError::Unauthorized("panel not initialized".into()))?;
    let sess = db
        .get_session_by_token_hash(&token_hash)
        .await?
        .ok_or_else(|| AppError::Unauthorized("invalid session".into()))?;
    if csrf != sess.csrf_token {
        return Err(AppError::Forbidden("invalid CSRF token".into()).into());
    }
    db.delete_session(&token_hash).await?;
    let mut resp = Json(serde_json::json!({ "ok": true })).into_response();
    resp.headers_mut().insert(
        header::SET_COOKIE,
        "dp_session=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0"
            .parse()
            .unwrap(),
    );
    Ok(resp)
}

async fn serve_setup_spa(
    State(state): State<AppState>,
    AxumPath(token): AxumPath<String>,
) -> Result<Html<String>, ApiError> {
    validate_setup_token(&state, &token).await?;
    serve_index_html()
}

async fn serve_panel_spa(
    State(state): State<AppState>,
    AxumPath(slug): AxumPath<String>,
) -> Result<Html<String>, ApiError> {
    let cfg = state.config.read().await;
    if !cfg.setup_completed || cfg.secret_path.as_deref() != Some(&slug) {
        return Err(AppError::NotFound("not found".into()).into());
    }
    serve_index_html()
}

async fn serve_panel_spa_nested(
    State(state): State<AppState>,
    AxumPath((slug, _rest)): AxumPath<(String, String)>,
) -> Result<Html<String>, ApiError> {
    serve_panel_spa(State(state), AxumPath(slug)).await
}

async fn serve_reseller_spa(
    State(state): State<AppState>,
    AxumPath(slug): AxumPath<String>,
) -> Result<Html<String>, ApiError> {
    let db_guard = state.db.read().await;
    let db = db_guard
        .as_ref()
        .ok_or_else(|| AppError::NotFound("not found".into()))?;
    if db.get_reseller_by_slug(&slug).await?.is_none() {
        return Err(AppError::NotFound("not found".into()).into());
    }
    serve_index_html()
}

fn serve_index_html() -> Result<Html<String>, ApiError> {
    let file = WebAssets::get("index.html")
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("index.html not embedded")))?;
    let html = String::from_utf8(file.data.to_vec()).map_err(|e| anyhow::anyhow!(e))?;
    Ok(Html(html))
}

async fn serve_asset(AxumPath(file): AxumPath<String>) -> Response {
    let path = format!("assets/{file}");
    match WebAssets::get(&path) {
        Some(content) => {
            let mime = mime_guess::from_path(&path).first_or_octet_stream();
            ([(header::CONTENT_TYPE, mime.as_ref())], content.data.into_owned()).into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}
