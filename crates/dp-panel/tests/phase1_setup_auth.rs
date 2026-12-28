use axum::{
    body::Body,
    extract::ConnectInfo,
    http::{header, Request, StatusCode},
};
use chrono::{Duration, Utc};
use dp_common::config::BootstrapConfig;
use dp_common::crypto::{generate_8_digit_pin, generate_token, hash_secret, sha256_hex, MasterKey};
use dp_panel::{agent_client::AgentClient, routes::build_router, state::AppState};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use tokio::sync::{Notify, RwLock};
use totp_rs::{Algorithm, Secret, TOTP};
use tower::ServiceExt;

async fn send_req(
    app: &axum::Router,
    req: Request<Body>,
) -> (StatusCode, axum::http::HeaderMap, serde_json::Value) {
    let mut req = req;
    req.extensions_mut()
        .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 45678))));
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let headers = resp.headers().clone();
    let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .unwrap();
    let json = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
    (status, headers, json)
}

#[tokio::test]
async fn phase1_setup_wizard_https_pin_totp_csrf_ratelimit() {
    let dir = std::env::temp_dir().join(format!("dp-phase1-test-{}", generate_token(6)));
    std::fs::create_dir_all(&dir).unwrap();
    let cfg_path = dir.join("panel.json");
    let mk = MasterKey::load_or_create(&dir.join("master.key")).unwrap();

    let token = generate_token(24);
    let pin = generate_8_digit_pin();

    let mut cfg = BootstrapConfig::default_for_data_dir(&dir, "127.0.0.1".into(), 8443);
    cfg.setup_token_hash = Some(sha256_hex(token.as_bytes()));
    cfg.setup_pin_hash = Some(hash_secret(&pin).unwrap());
    cfg.setup_expires_at = Some(Utc::now() + Duration::minutes(30));
    cfg.save(&cfg_path).unwrap();

    let state = AppState {
        data_dir: dir.clone(),
        config_path: cfg_path,
        config: Arc::new(RwLock::new(cfg.clone())),
        master_key: mk,
        db: Arc::new(RwLock::new(None)),
        login_limiter: Arc::new(Mutex::new(HashMap::new())),
        https_notify: Arc::new(Notify::new()),
        agent: AgentClient::new(dir.join("none.sock"), None),
    };

    let http_app = build_router(state.clone(), false);
    let https_app = build_router(state.clone(), true);

    // 1. Step 1 status over HTTP succeeds
    let (st, _, body) = send_req(
        &http_app,
        Request::get(format!("/api/v1/setup/status?token={token}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(body["setup_completed"], false);
    assert_eq!(body["is_https"], false);

    // 2. INS-08: Sending PIN over HTTP must be rejected (403 Forbidden)
    let (st, _, _) = send_req(
        &http_app,
        Request::post("/api/v1/setup/test-db")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                serde_json::json!({
                    "token": token,
                    "pin": pin,
                    "db_kind": "sqlite",
                    "db_url": cfg.db_url,
                })
                .to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // 3. Step 1: Issue self-signed TLS cert
    let (st, _, body) = send_req(
        &http_app,
        Request::post("/api/v1/setup/tls")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                serde_json::json!({
                    "token": token,
                    "mode": "self_signed",
                    "subject": "127.0.0.1",
                })
                .to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(body["https_url"].as_str().unwrap().starts_with("https://127.0.0.1:8443/setup/"));
    assert_eq!(body["fingerprint_sha256"].as_str().unwrap().len(), 64);

    // 4. Step 2 over HTTPS: Test DB with PIN succeeds
    let (st, _, body) = send_req(
        &https_app,
        Request::post("/api/v1/setup/test-db")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                serde_json::json!({
                    "token": token,
                    "pin": pin,
                    "db_kind": "sqlite",
                    "db_url": cfg.db_url,
                })
                .to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(body["ok"], true);

    // 5. Step 2 over HTTPS: Complete setup with TOTP enabled
    let (st, _, body) = send_req(
        &https_app,
        Request::post("/api/v1/setup/complete")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                serde_json::json!({
                    "token": token,
                    "pin": pin,
                    "db_kind": "sqlite",
                    "db_url": cfg.db_url,
                    "admin_username": "rootadmin",
                    "admin_password": "StrongPassword!123",
                    "enable_totp": true,
                    "language": "fa",
                    "timezone": "Asia/Tehran",
                    "wallet_currency": "TON",
                    "irr_rate": 0,
                    "ton_wallet": null,
                    "ton_testnet": true,
                    "enabled_cores": ["xray", "wireguard", "sudoku_v1", "sudoku_v2"],
                })
                .to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let panel_url = body["panel_url"].as_str().unwrap();
    assert!(panel_url.contains("/p/"));
    let totp_secret = body["totp_secret"].as_str().unwrap().to_string();

    // 6. INS-10: Setup endpoint is permanently closed after completion
    let (st, _, _) = send_req(
        &https_app,
        Request::get(format!("/api/v1/setup/status?token={token}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // 7. Login with valid password + valid TOTP
    let secret_bytes = Secret::Encoded(totp_secret).to_bytes().unwrap();
    let totp = TOTP::new(Algorithm::SHA1, 6, 1, 30, secret_bytes, None, String::new()).unwrap();
    let code = totp.generate_current().unwrap();

    let (st, headers, body) = send_req(
        &https_app,
        Request::post("/api/v1/auth/login")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                serde_json::json!({
                    "username": "rootadmin",
                    "password": "StrongPassword!123",
                    "totp_code": code,
                })
                .to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let csrf = body["csrf_token"].as_str().unwrap().to_string();
    let cookie = headers
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();

    // 8. Logout without CSRF fails (403); with CSRF succeeds (200)
    let (st, _, _) = send_req(
        &https_app,
        Request::post("/api/v1/auth/logout")
            .header(header::COOKIE, &cookie)
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let (st, _, _) = send_req(
        &https_app,
        Request::post("/api/v1/auth/logout")
            .header(header::COOKIE, &cookie)
            .header("X-CSRF-Token", &csrf)
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // 9. NFR-01: Rate limiting after 5 failed logins
    for _ in 0..5 {
        let (st, _, _) = send_req(
            &https_app,
            Request::post("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "username": "rootadmin",
                        "password": "wrong-password",
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await;
        assert_eq!(st, StatusCode::UNAUTHORIZED);
    }
    let (st, _, _) = send_req(
        &https_app,
        Request::post("/api/v1/auth/login")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                serde_json::json!({
                    "username": "rootadmin",
                    "password": "StrongPassword!123",
                    "totp_code": code,
                })
                .to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::TOO_MANY_REQUESTS);

    let _ = std::fs::remove_dir_all(dir);
}
