use axum::{
    body::Body,
    extract::ConnectInfo,
    http::{header, Request, StatusCode},
};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use dp_common::config::BootstrapConfig;
use dp_common::crypto::{generate_token, hash_secret, MasterKey};
use dp_common::db::Database;
use dp_panel::{
    agent_client::AgentClient,
    importer::{parse_pasarguard_metadata, safe_extract_zip, verify_sha256_manifest},
    routes::build_router,
    state::AppState,
};
use sqlx::{sqlite::SqliteConnectOptions, SqlitePool};
use std::collections::HashMap;
use std::io::Write;
use std::net::SocketAddr;
use std::str::FromStr;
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

#[test]
fn imp04_rejects_zip_path_traversal() {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zw = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default();
        zw.start_file("../evil.txt", opts).unwrap();
        zw.write_all(b"pwned").unwrap();
        zw.finish().unwrap();
    }
    let dir = std::env::temp_dir().join(format!("dp-imp04-{}", generate_token(6)));
    let res = safe_extract_zip(buf.get_ref(), &dir);
    assert!(res.is_err(), "path traversal in zip must be rejected");
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn phase6_3xui_dry_run_snapshot_import_and_pasarguard_manifest() {
    let dir = std::env::temp_dir().join(format!("dp-phase6-test-{}", generate_token(6)));
    std::fs::create_dir_all(&dir).unwrap();
    let cfg_path = dir.join("panel.json");
    let mk = MasterKey::load_or_create(&dir.join("master.key")).unwrap();

    let mut cfg = BootstrapConfig::default_for_data_dir(&dir, "127.0.0.1".into(), 8443);
    cfg.setup_completed = true;
    cfg.secret_path = Some("sec".into());
    cfg.tls.subject = Some("migrated.example.com".into());
    cfg.save(&cfg_path).unwrap();

    let db = Database::connect_and_migrate(cfg.db_kind, &cfg.db_url)
        .await
        .unwrap();
    db.ensure_local_node("127.0.0.1").await.unwrap();
    db.create_admin("admin", &hash_secret("AdminPass123!").unwrap(), None, false)
        .await
        .unwrap();

    // Build synthetic 3x-ui SQLite DB
    let xui_path = dir.join("x-ui.db");
    let xui_url = format!("sqlite://{}?mode=rwc", xui_path.display());
    let xui_pool = SqlitePool::connect_with(SqliteConnectOptions::from_str(&xui_url).unwrap())
        .await
        .unwrap();
    sqlx::raw_sql(
        r#"
        CREATE TABLE inbounds (
            id INTEGER PRIMARY KEY,
            remark TEXT,
            enable INTEGER,
            listen TEXT,
            port INTEGER,
            protocol TEXT,
            settings TEXT,
            stream_settings TEXT,
            tag TEXT
        );
        CREATE TABLE client_traffics (
            id INTEGER PRIMARY KEY,
            email TEXT,
            up INTEGER,
            down INTEGER,
            enable INTEGER
        );
        "#,
    )
    .execute(&xui_pool)
    .await
    .unwrap();

    let preserved_uuid = "11111111-2222-3333-4444-555555555555";
    let preserved_sub = "subid999preserved";
    let settings = serde_json::json!({
        "clients": [{
            "id": preserved_uuid,
            "email": "migrated_user",
            "subId": preserved_sub,
            "totalGB": 50_000_000_000i64,
            "expiryTime": -86_400_000i64, // negative = on_hold for 1 day
            "enable": true,
            "flow": "xtls-rprx-vision"
        }]
    })
    .to_string();
    sqlx::query(
        "INSERT INTO inbounds (id, remark, enable, listen, port, protocol, settings, stream_settings, tag) VALUES (1, 'vless-migrated', 1, '0.0.0.0', 443, 'vless', ?, '{}', 'inbound-443')",
    )
    .bind(settings)
    .execute(&xui_pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO client_traffics (id, email, up, down, enable) VALUES (1, 'migrated_user', 1000, 2500, 1)")
        .execute(&xui_pool)
        .await
        .unwrap();
    xui_pool.close().await;

    let xui_bytes = std::fs::read(&xui_path).unwrap();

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

    // Login as admin
    let (_, hdrs, body) = send(
        &app,
        Request::post("/api/v1/auth/login")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(r#"{"username":"admin","password":"AdminPass123!"}"#))
            .unwrap(),
    )
    .await;
    let csrf = serde_json::from_str::<serde_json::Value>(&body).unwrap()["csrf_token"]
        .as_str()
        .unwrap()
        .to_string();
    let cookie = hdrs
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();

    // 1. Dry-run 3x-ui import
    let (st, _, body) = send(
        &app,
        Request::post("/api/v1/admin/import/dry-run")
            .header(header::COOKIE, &cookie)
            .header("X-CSRF-Token", &csrf)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                serde_json::json!({
                    "source": "3xui",
                    "file_name": "x-ui.db",
                    "data_base64": STANDARD.encode(&xui_bytes),
                })
                .to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let dr: serde_json::Value = serde_json::from_str(&body).unwrap();
    let job_id = dr["job_id"].as_i64().unwrap();
    assert_eq!(dr["report"]["inbounds_count"], 1);
    assert_eq!(dr["report"]["clients_count"], 1);
    assert!(!dr["report"]["warnings"].as_array().unwrap().is_empty());

    // 2. Confirm import -> snapshot + preserved UUID, subId, used_bytes, on_hold
    let (st, _, body) = send(
        &app,
        Request::post(format!("/api/v1/admin/import/{job_id}/confirm"))
            .header(header::COOKIE, &cookie)
            .header("X-CSRF-Token", &csrf)
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let conf: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(conf["ok"], true);
    assert!(conf["snapshot"].as_str().is_some());

    let imported = db.get_client_by_sub_token(preserved_sub).await.unwrap().unwrap();
    assert_eq!(imported.username, "migrated_user");
    assert_eq!(imported.status, "on_hold");
    assert_eq!(imported.hold_duration_secs, Some(86400));
    assert_eq!(imported.used_bytes, 3500);

    // Preserved subId serves subscription directly (IMP-03)
    let (st, _, sub_body) = send(
        &app,
        Request::get(format!("/s/{preserved_sub}?format=base64"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let decoded = String::from_utf8(STANDARD.decode(sub_body.trim()).unwrap()).unwrap();
    assert!(decoded.contains(preserved_uuid));

    // 3. PasarGuard manifest & SHA256 verification test
    let pg_dir = dir.join("pg_bundle");
    std::fs::create_dir_all(&pg_dir).unwrap();
    std::fs::write(
        pg_dir.join("pgclockmg-manifest.json"),
        r#"{"db_type":"timescaledb","counts":{"inbounds":7,"users":148,"admins":4}}"#,
    )
    .unwrap();
    std::fs::write(pg_dir.join("backup-files.sha256"), "0000badhash pgclockmg-manifest.json\n")
        .unwrap();
    assert!(verify_sha256_manifest(&pg_dir).is_err());
    let rep = parse_pasarguard_metadata(&pg_dir).unwrap();
    assert_eq!(rep.inbounds_count, 7);
    assert_eq!(rep.clients_count, 148);
    assert_eq!(rep.resellers_count, 3);

    let _ = std::fs::remove_dir_all(dir);
}
