use axum::{
    body::Body,
    extract::ConnectInfo,
    http::{header, Request, StatusCode},
};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use dp_common::config::BootstrapConfig;
use dp_common::crypto::{generate_token, hash_secret, MasterKey};
use dp_common::db::Database;
use dp_common::models::ClientStatus;
use dp_panel::{agent_client::AgentClient, routes::build_router, state::AppState};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use tokio::sync::{Notify, RwLock};
use tower::ServiceExt;

async fn req_json(
    app: &axum::Router,
    req: Request<Body>,
) -> (StatusCode, axum::http::HeaderMap, String) {
    let mut req = req;
    req.extensions_mut()
        .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 45678))));
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let headers = resp.headers().clone();
    let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .unwrap();
    (status, headers, String::from_utf8_lossy(&bytes).to_string())
}

#[tokio::test]
async fn phase2_clients_delta_usage_limits_and_sub_no_sudoku() {
    let dir = std::env::temp_dir().join(format!("dp-phase2-test-{}", generate_token(6)));
    std::fs::create_dir_all(&dir).unwrap();
    let cfg_path = dir.join("panel.json");
    let mk = MasterKey::load_or_create(&dir.join("master.key")).unwrap();

    let mut cfg = BootstrapConfig::default_for_data_dir(&dir, "127.0.0.1".into(), 8443);
    cfg.setup_completed = true;
    cfg.secret_path = Some("sec".into());
    cfg.tls.subject = Some("vpn.example.com".into());
    cfg.save(&cfg_path).unwrap();

    let db = Database::connect_and_migrate(cfg.db_kind, &cfg.db_url)
        .await
        .unwrap();
    db.ensure_local_node("127.0.0.1").await.unwrap();
    let pass_hash = hash_secret("AdminPass123!").unwrap();
    db.create_admin("admin", &pass_hash, None, false)
        .await
        .unwrap();

    let state = AppState {
        data_dir: dir.clone(),
        config_path: cfg_path,
        config: Arc::new(RwLock::new(cfg)),
        master_key: mk,
        db: Arc::new(RwLock::new(Some(db.clone()))),
        login_limiter: Arc::new(Mutex::new(HashMap::new())),
        https_notify: Arc::new(Notify::new()),
        agent: AgentClient::new(dir.join("none.sock"), None),
    };
    let app = build_router(state, true);

    // 1. Login
    let (st, hdrs, body) = req_json(
        &app,
        Request::post("/api/v1/auth/login")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(r#"{"username":"admin","password":"AdminPass123!"}"#))
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let login_v: serde_json::Value = serde_json::from_str(&body).unwrap();
    let csrf = login_v["csrf_token"].as_str().unwrap();
    let cookie = hdrs
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap();

    // 2. Create Xray VLESS inbound AND Sudoku v2 inbound
    let (st, _, _) = req_json(
        &app,
        Request::post("/api/v1/inbounds")
            .header(header::COOKIE, cookie)
            .header("X-CSRF-Token", csrf)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                serde_json::json!({
                    "tag": "vless-reality",
                    "core": "xray",
                    "protocol": "vless",
                    "listen": "0.0.0.0",
                    "port": 443,
                    "settings_json": {
                        "streamSettings": {
                            "network": "tcp",
                            "security": "reality",
                            "realitySettings": {
                                "serverNames": ["example.com"],
                                "publicKey": "PUBKEY123",
                                "shortIds": ["abcd"]
                            }
                        }
                    }
                })
                .to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, _, _) = req_json(
        &app,
        Request::post("/api/v1/inbounds")
            .header(header::COOKIE, cookie)
            .header("X-CSRF-Token", csrf)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                serde_json::json!({
                    "tag": "sudoku-secret-inbound",
                    "core": "sudoku_v2",
                    "protocol": "sudoku",
                    "listen": "0.0.0.0",
                    "port": 8444,
                    "settings_json": { "key": "SECRET" }
                })
                .to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // 3. Create client (on_hold, 1000 bytes quota)
    let (st, _, body) = req_json(
        &app,
        Request::post("/api/v1/clients")
            .header(header::COOKIE, cookie)
            .header("X-CSRF-Token", csrf)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                serde_json::json!({
                    "username": "alice",
                    "password": "AlicePass!1",
                    "quota_bytes": 1000,
                    "hold_duration_secs": 86400,
                    "on_hold": true
                })
                .to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let cv: serde_json::Value = serde_json::from_str(&body).unwrap();
    let client_id = cv["id"].as_i64().unwrap();
    let sub_token = cv["sub_token"].as_str().unwrap();

    // 4. SUB-05: Check subscription formats never contain Sudoku!
    for fmt in ["base64", "xray", "mihomo", "singbox", "html"] {
        let (st, sub_hdrs, sub_body) = req_json(
            &app,
            Request::get(format!("/s/{sub_token}?format={fmt}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert!(sub_hdrs.contains_key("subscription-userinfo"));
        assert!(sub_hdrs.contains_key("profile-title"));
        let decoded = if fmt == "base64" {
            String::from_utf8(STANDARD.decode(sub_body.trim()).unwrap()).unwrap()
        } else {
            sub_body
        };
        assert!(!decoded.to_lowercase().contains("sudoku"), "Sudoku leaked in {fmt} sub!");
        if fmt != "html" {
            assert!(decoded.contains("vless-reality"), "VLESS missing in {fmt} sub!");
        }
    }

    // 5. CORE-05 & CL-03: Delta usage survives core restart & enforces quota
    let node_id = db.get_local_node_id().await.unwrap();
    // First report: 600 bytes -> activates on_hold -> active, used = 600
    let d1 = db.record_usage_delta("alice", node_id, "xray", 600).await.unwrap();
    assert_eq!(d1, 600);
    let c = db.get_client_by_id(client_id).await.unwrap().unwrap();
    assert_eq!(c.status, "active");
    assert!(c.expires_at.is_some());
    assert_eq!(c.used_bytes, 600);

    // Simulate Xray restart: raw counter resets to 500 -> delta = 500 -> total = 1100 >= 1000
    let d2 = db.record_usage_delta("alice", node_id, "xray", 500).await.unwrap();
    assert_eq!(d2, 500);
    let deactivated = db.enforce_limits().await.unwrap();
    assert_eq!(deactivated.len(), 1);
    assert_eq!(deactivated[0].0, "alice");
    assert_eq!(deactivated[0].1, ClientStatus::Limited);

    let _ = std::fs::remove_dir_all(dir);
}
