use axum::{
    body::Body,
    extract::ConnectInfo,
    http::{header, Request, StatusCode},
};
use dp_common::config::BootstrapConfig;
use dp_common::crypto::{generate_token, hash_secret, MasterKey};
use dp_common::db::Database;
use dp_common::db_phase3::BrandingRow;
use dp_common::models::ClientStatus;
use dp_panel::{agent_client::AgentClient, routes::build_router, state::AppState};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use tokio::sync::{Notify, RwLock};
use tower::ServiceExt;

async fn send(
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
async fn phase5_app_login_sudoku_configs_branding_and_device_limit() {
    let dir = std::env::temp_dir().join(format!("dp-phase5-test-{}", generate_token(6)));
    std::fs::create_dir_all(&dir).unwrap();
    let cfg_path = dir.join("panel.json");
    let mk = MasterKey::load_or_create(&dir.join("master.key")).unwrap();

    let mut cfg = BootstrapConfig::default_for_data_dir(&dir, "127.0.0.1".into(), 8443);
    cfg.setup_completed = true;
    cfg.secret_path = Some("sec".into());
    cfg.tls.subject = Some("app.example.com".into());
    cfg.tls.fingerprint_sha256 = Some("deadbeef".repeat(8));
    cfg.save(&cfg_path).unwrap();

    let db = Database::connect_and_migrate(cfg.db_kind, &cfg.db_url)
        .await
        .unwrap();
    db.ensure_local_node("127.0.0.1").await.unwrap();
    let node_id = db.get_local_node_id().await.unwrap();
    db.create_admin("admin", &hash_secret("AdminPass123!").unwrap(), None, false)
        .await
        .unwrap();

    let slug = generate_token(8);
    let rid = db
        .create_reseller("brand_rs", &hash_secret("RsPass1!").unwrap(), &slug, 0)
        .await
        .unwrap();
    db.upsert_branding(&BrandingRow {
        reseller_id: rid,
        brand_name: "MyBrandVPN".into(),
        logo_url: "https://example.com/logo.png".into(),
        primary_color: "#ff5500".into(),
        accent_color: "#111111".into(),
        start_page_html: "".into(),
        support_url: "https://t.me/support".into(),
        announcement: "Welcome!".into(),
    })
    .await
    .unwrap();

    db.create_inbound(
        node_id,
        "sudoku-v2-main",
        "sudoku_v2",
        "sudoku",
        "0.0.0.0",
        8444,
        true,
        r#"{"server_pub":"PUB"}"#,
        None,
    )
    .await
    .unwrap();

    // Create client with device_limit = 1 owned by reseller
    let client_id = db
        .create_client(
            "appuser",
            &hash_secret("ClientPass1!").unwrap(),
            &generate_token(18),
            ClientStatus::Active,
            10_000_000,
            None,
            None,
            1,
            "none",
            "",
        )
        .await
        .unwrap();
    // Attach reseller_id
    if let Database::Sqlite(p) = &db {
        sqlx::query("UPDATE clients SET reseller_id = ? WHERE id = ?")
            .bind(rid)
            .bind(client_id)
            .execute(p)
            .await
            .unwrap();
    }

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

    // 1. Device 1 logs in -> gets Sudoku config + reseller branding + TLS pin
    let (st, _, body) = send(
        &app,
        Request::post("/api/v1/app/login")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                serde_json::json!({
                    "username": "appuser",
                    "password": "ClientPass1!",
                    "device_id": "dev-android-1",
                    "device_name": "Pixel 9",
                    "platform": "android"
                })
                .to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let v: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["branding"]["brand_name"], "MyBrandVPN");
    assert_eq!(v["tls_fingerprint_sha256"], "deadbeef".repeat(8));
    assert_eq!(v["configs"][0]["core"], "sudoku_v2");
    let app_tok = v["app_token"].as_str().unwrap().to_string();

    // 2. Device 2 blocked by device_limit = 1
    let (st, _, _) = send(
        &app,
        Request::post("/api/v1/app/login")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                serde_json::json!({
                    "username": "appuser",
                    "password": "ClientPass1!",
                    "device_id": "dev-windows-2",
                    "device_name": "Windows PC",
                    "platform": "windows"
                })
                .to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // 3. Admin removes Device 1 -> Device 1's app_token is invalidated, Device 2 can now login!
    let (_, hdrs, _) = send(
        &app,
        Request::post("/api/v1/auth/login")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(r#"{"username":"admin","password":"AdminPass123!"}"#))
            .unwrap(),
    )
    .await;
    let admin_cookie = hdrs
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();

    let (st, _, _) = send(
        &app,
        Request::delete(format!("/api/v1/clients/{client_id}/devices/dev-android-1"))
            .header(header::COOKIE, &admin_cookie)
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, _, _) = send(
        &app,
        Request::get("/api/v1/app/configs")
            .header(header::AUTHORIZATION, format!("Bearer {app_tok}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    let (st, _, _) = send(
        &app,
        Request::post("/api/v1/app/login")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                serde_json::json!({
                    "username": "appuser",
                    "password": "ClientPass1!",
                    "device_id": "dev-windows-2",
                    "device_name": "Windows PC",
                    "platform": "windows"
                })
                .to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let _ = std::fs::remove_dir_all(dir);
}
