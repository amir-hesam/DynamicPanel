use axum::{
    body::Body,
    extract::ConnectInfo,
    http::{header, Request, StatusCode},
};
use chrono::Utc;
use dp_common::config::BootstrapConfig;
use dp_common::crypto::{generate_token, hash_secret, MasterKey};
use dp_common::db::Database;
use dp_common::db_phase3::TonTxInput;
use dp_panel::{agent_client::AgentClient, routes::build_router, state::AppState};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use tokio::sync::{Notify, RwLock};
use tokio::task::JoinSet;
use tower::ServiceExt;

async fn send(app: &axum::Router, req: Request<Body>) -> (StatusCode, axum::http::HeaderMap, String) {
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

fn cookie_from(hdrs: &axum::http::HeaderMap) -> String {
    hdrs.get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string()
}

fn to_persian_digits(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '0'..='9' => char::from_u32('۰' as u32 + (c as u32 - '0' as u32)).unwrap(),
            other => other,
        })
        .collect()
}

#[tokio::test]
async fn phase3_reseller_isolation_concurrency_and_ton() {
    let dir = std::env::temp_dir().join(format!("dp-phase3-test-{}", generate_token(6)));
    std::fs::create_dir_all(&dir).unwrap();
    let cfg_path = dir.join("panel.json");
    let mk = MasterKey::load_or_create(&dir.join("master.key")).unwrap();

    let mut cfg = BootstrapConfig::default_for_data_dir(&dir, "127.0.0.1".into(), 8443);
    cfg.setup_completed = true;
    cfg.secret_path = Some("sec".into());
    cfg.save(&cfg_path).unwrap();

    let db = Database::connect_and_migrate(cfg.db_kind, &cfg.db_url)
        .await
        .unwrap();
    db.ensure_local_node("127.0.0.1").await.unwrap();
    db.create_admin("admin", &hash_secret("AdminPass123!").unwrap(), None, false)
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

    // 1. Admin login & create Plan + Reseller A + Reseller B
    let (st, hdrs, body) = send(
        &app,
        Request::post("/api/v1/auth/login")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(r#"{"username":"admin","password":"AdminPass123!"}"#))
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let admin_csrf = serde_json::from_str::<serde_json::Value>(&body).unwrap()["csrf_token"]
        .as_str()
        .unwrap()
        .to_string();
    let admin_cookie = cookie_from(&hdrs);

    let (st, _, body) = send(
        &app,
        Request::post("/api/v1/admin/plans")
            .header(header::COOKIE, &admin_cookie)
            .header("X-CSRF-Token", &admin_csrf)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": "starter",
                    "quota_bytes": 10_000_000,
                    "duration_secs": 2592000,
                    "price_minor": 1000,
                    "allowed_cores": ["xray"],
                    "allowed_inbounds": ["vless-1"]
                })
                .to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let plan_id = serde_json::from_str::<serde_json::Value>(&body).unwrap()["id"]
        .as_i64()
        .unwrap();

    let mut slugs = Vec::new();
    let mut r_ids = Vec::new();
    for uname in ["reseller_a", "reseller_b"] {
        let (st, _, body) = send(
            &app,
            Request::post("/api/v1/admin/resellers")
                .header(header::COOKIE, &admin_cookie)
                .header("X-CSRF-Token", &admin_csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({ "username": uname, "password": "ResellerPass1!" }).to_string(),
                ))
                .unwrap(),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let v: serde_json::Value = serde_json::from_str(&body).unwrap();
        r_ids.push(v["id"].as_i64().unwrap());
        slugs.push(v["slug"].as_str().unwrap().to_string());
    }

    // Fund reseller_a with 1000 (enough for exactly 1 purchase)
    let (st, _, _) = send(
        &app,
        Request::post(format!("/api/v1/admin/resellers/{}/balance", r_ids[0]))
            .header(header::COOKIE, &admin_cookie)
            .header("X-CSRF-Token", &admin_csrf)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(r#"{"delta_minor":1000,"reason":"initial"}"#))
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Login both resellers
    let (_, hdrs_a, body_a) = send(
        &app,
        Request::post("/api/v1/reseller/login")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                serde_json::json!({ "slug": slugs[0], "username": "reseller_a", "password": "ResellerPass1!" }).to_string(),
            ))
            .unwrap(),
    )
    .await;
    let cookie_a = cookie_from(&hdrs_a);
    let csrf_a = serde_json::from_str::<serde_json::Value>(&body_a).unwrap()["csrf_token"]
        .as_str()
        .unwrap()
        .to_string();

    let (_, hdrs_b, body_b) = send(
        &app,
        Request::post("/api/v1/reseller/login")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                serde_json::json!({ "slug": slugs[1], "username": "reseller_b", "password": "ResellerPass1!" }).to_string(),
            ))
            .unwrap(),
    )
    .await;
    let cookie_b = cookie_from(&hdrs_b);
    let csrf_b = serde_json::from_str::<serde_json::Value>(&body_b).unwrap()["csrf_token"]
        .as_str()
        .unwrap()
        .to_string();

    // 2. NFR-04 Concurrency test: 10 parallel purchases against balance=1000, price=1000
    let mut set = JoinSet::new();
    for i in 0..10 {
        let app_c = app.clone();
        let ck = cookie_a.clone();
        let cs = csrf_a.clone();
        set.spawn(async move {
            send(
                &app_c,
                Request::post("/api/v1/reseller/clients/purchase")
                    .header(header::COOKIE, ck)
                    .header("X-CSRF-Token", cs)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::json!({
                            "plan_id": plan_id,
                            "username": format!("user_{i}"),
                            "password": "UserPass123!"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
        });
    }
    let mut ok_count = 0;
    let mut purchased_client_id = 0i64;
    while let Some(res) = set.join_next().await {
        let (st, _, body) = res.unwrap();
        if st == StatusCode::OK {
            ok_count += 1;
            purchased_client_id = serde_json::from_str::<serde_json::Value>(&body).unwrap()["client_id"]
                .as_i64()
                .unwrap();
        }
    }
    assert_eq!(ok_count, 1, "exactly 1 concurrent purchase must succeed");
    let rs_a = db.get_reseller_by_id(r_ids[0]).await.unwrap().unwrap();
    assert_eq!(rs_a.balance_minor, 0, "balance must never go negative");

    // 3. NFR-04 / RS-02 Isolation test: Reseller B cannot access admin endpoints or Reseller A's client
    let (st, _, _) = send(
        &app,
        Request::get("/api/v1/inbounds")
            .header(header::COOKIE, &cookie_b)
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    let (st, _, body) = send(
        &app,
        Request::get("/api/v1/reseller/clients")
            .header(header::COOKIE, &cookie_b)
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let b_clients = serde_json::from_str::<serde_json::Value>(&body).unwrap()["clients"]
        .as_array()
        .unwrap()
        .len();
    assert_eq!(b_clients, 0);

    let (st, _, _) = send(
        &app,
        Request::delete(format!("/api/v1/reseller/clients/{purchased_client_id}"))
            .header(header::COOKIE, &cookie_b)
            .header("X-CSRF-Token", &csrf_b)
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // 4. TON Invoice & Replay/Exact-Amount/Manual-Review tests
    let (st, _, body) = send(
        &app,
        Request::post("/api/v1/reseller/wallet/invoices")
            .header(header::COOKIE, &cookie_a)
            .header("X-CSRF-Token", &csrf_a)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                serde_json::json!({
                    "amount_nanoton": 1_000_000_000i64,
                    "wallet_address": "EQAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAM9c",
                    "is_testnet": true
                })
                .to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let inv_v: serde_json::Value = serde_json::from_str(&body).unwrap();
    let inv_id = inv_v["invoice_id"].as_i64().unwrap();
    let memo = inv_v["memo"].as_str().unwrap();
    assert!(memo.len() >= 8 && memo.len() <= 10);

    // Persian digits memo + different actual received amount (TON-10, TON-11)
    let tx_in = TonTxInput {
        tx_hash_hex: "aa".repeat(32),
        lt: 500,
        utime: Utc::now().timestamp(),
        sender: "EQSender".into(),
        amount_nanoton: 1_234_567_890,
        memo_raw: format!("  {}  ", to_persian_digits(memo)),
        raw_json: "{}".into(),
    };
    let matched = db.record_and_match_ton_tx(&tx_in).await.unwrap();
    assert_eq!(matched, Some(inv_id));

    // Replay same tx_hash must NOT double-credit
    let replay = db.record_and_match_ton_tx(&tx_in).await.unwrap();
    assert_eq!(replay, None);
    let rs_a_after = db.get_reseller_by_id(r_ids[0]).await.unwrap().unwrap();
    assert_eq!(rs_a_after.balance_minor, 1_234_567_890);

    // Unknown memo goes to manual review (TON-13)
    let unknown_tx = TonTxInput {
        tx_hash_hex: "bb".repeat(32),
        lt: 501,
        utime: Utc::now().timestamp(),
        sender: "EQUnknown".into(),
        amount_nanoton: 500_000_000,
        memo_raw: "".into(),
        raw_json: "{}".into(),
    };
    let m2 = db.record_and_match_ton_tx(&unknown_tx).await.unwrap();
    assert_eq!(m2, None);

    let _ = std::fs::remove_dir_all(dir);
}
