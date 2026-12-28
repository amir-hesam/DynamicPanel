use axum::{
    body::Body,
    extract::ConnectInfo,
    http::{header, HeaderMap, Request, StatusCode},
    routing::post,
    Router,
};
use chrono::Utc;
use dp_common::config::BootstrapConfig;
use dp_common::crypto::{generate_token, hash_secret, hmac_sha256_hex, MasterKey};
use dp_common::db::Database;
use dp_common::db_phase3::TonTxInput;
use dp_panel::{agent_client::AgentClient, routes::build_router, state::AppState};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use tokio::sync::{Notify, RwLock};
use tower::ServiceExt;

async fn send(
    app: &Router,
    req: Request<Body>,
    remote_ip: [u8; 4],
) -> (StatusCode, HeaderMap, String) {
    let mut req = req;
    req.extensions_mut()
        .insert(ConnectInfo(SocketAddr::from((remote_ip, 45678))));
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let headers = resp.headers().clone();
    let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .unwrap();
    (status, headers, String::from_utf8_lossy(&bytes).to_string())
}

#[tokio::test]
async fn phase4_sales_bot_lifecycle_idempotency_and_hmac_webhook() {
    let dir = std::env::temp_dir().join(format!("dp-phase4-test-{}", generate_token(6)));
    std::fs::create_dir_all(&dir).unwrap();
    let cfg_path = dir.join("panel.json");
    let mk = MasterKey::load_or_create(&dir.join("master.key")).unwrap();

    let mut cfg = BootstrapConfig::default_for_data_dir(&dir, "127.0.0.1".into(), 8443);
    cfg.setup_completed = true;
    cfg.secret_path = Some("sec".into());
    cfg.tls.subject = Some("bot.example.com".into());
    cfg.save(&cfg_path).unwrap();

    let db = Database::connect_and_migrate(cfg.db_kind, &cfg.db_url)
        .await
        .unwrap();
    db.ensure_local_node("127.0.0.1").await.unwrap();
    db.create_admin("admin", &hash_secret("AdminPass123!").unwrap(), None, false)
        .await
        .unwrap();

    let plan_id = db
        .create_plan("bot-pro", 10_000_000_000, 2592000, 500_000_000, r#"["xray"]"#, r#"["vless"]"#, 2)
        .await
        .unwrap();
    let slug = generate_token(8);
    let reseller_id = db
        .create_reseller("bot_reseller", &hash_secret("RsPass123!").unwrap(), &slug, 0)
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

    // 1. Start local HMAC-SHA256 webhook receiver
    let received_hooks: Arc<Mutex<Vec<(String, String)>>> = Arc::new(Mutex::new(Vec::new()));
    let hooks_clone = received_hooks.clone();
    let wh_secret = "whsec_super_secret_123";
    let wh_app = Router::new().route(
        "/hook",
        post(move |headers: HeaderMap, body: String| {
            let hc = hooks_clone.clone();
            async move {
                let sig = headers
                    .get("X-DP-Signature")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("")
                    .to_string();
                let ev = headers
                    .get("X-DP-Event")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("")
                    .to_string();
                let expected = format!("sha256={}", hmac_sha256_hex(wh_secret.as_bytes(), body.as_bytes()).unwrap());
                assert_eq!(sig, expected, "webhook HMAC signature mismatch");
                hc.lock().unwrap().push((ev, body));
                StatusCode::OK
            }
        }),
    );
    let wh_ln = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let wh_addr = wh_ln.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(wh_ln, wh_app).await.unwrap();
    });

    // 2. Reseller logs in, creates scoped Bearer token (with IP allowlist) + registers webhook
    let (_, hdrs, _) = send(
        &app,
        Request::post("/api/v1/reseller/login")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                serde_json::json!({ "slug": slug, "username": "bot_reseller", "password": "RsPass123!" }).to_string(),
            ))
            .unwrap(),
        [127, 0, 0, 1],
    )
    .await;
    let rs_cookie = hdrs
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();

    let (st, _, body) = send(
        &app,
        Request::post("/api/v1/tokens")
            .header(header::COOKIE, &rs_cookie)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                serde_json::json!({
                    "name": "telegram-sales-bot",
                    "scopes": ["clients:read", "clients:write", "wallet:read", "wallet:write"],
                    "ip_allowlist": ["127.0.0.1"]
                })
                .to_string(),
            ))
            .unwrap(),
        [127, 0, 0, 1],
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let tok_v: serde_json::Value = serde_json::from_str(&body).unwrap();
    let token_id = tok_v["id"].as_i64().unwrap();
    let bearer = format!("Bearer {}", tok_v["token"].as_str().unwrap());

    let (st, _, _) = send(
        &app,
        Request::post("/api/v1/webhooks")
            .header(header::COOKIE, &rs_cookie)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                serde_json::json!({
                    "url": format!("http://{wh_addr}/hook"),
                    "secret": wh_secret,
                    "events": ["client.created", "purchase.completed"]
                })
                .to_string(),
            ))
            .unwrap(),
        [127, 0, 0, 1],
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // 3. IP allowlist check: non-allowlisted IP gets 403
    let (st, _, _) = send(
        &app,
        Request::get("/api/v1/me")
            .header(header::AUTHORIZATION, &bearer)
            .body(Body::empty())
            .unwrap(),
        [10, 0, 0, 5],
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // 4. Bot creates TON invoice (requires Idempotency-Key)
    let (st, _, _) = send(
        &app,
        Request::post("/api/v1/bot/wallet/invoices")
            .header(header::AUTHORIZATION, &bearer)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                serde_json::json!({
                    "amount_nanoton": 1_000_000_000i64,
                    "wallet_address": "EQAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAM9c"
                })
                .to_string(),
            ))
            .unwrap(),
        [127, 0, 0, 1],
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "missing Idempotency-Key must fail");

    let (st, _, body) = send(
        &app,
        Request::post("/api/v1/bot/wallet/invoices")
            .header(header::AUTHORIZATION, &bearer)
            .header("Idempotency-Key", "inv-1")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                serde_json::json!({
                    "amount_nanoton": 1_000_000_000i64,
                    "wallet_address": "EQAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAM9c"
                })
                .to_string(),
            ))
            .unwrap(),
        [127, 0, 0, 1],
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let memo = serde_json::from_str::<serde_json::Value>(&body).unwrap()["memo"]
        .as_str()
        .unwrap()
        .to_string();

    // Topup wallet via confirmed TON tx
    db.record_and_match_ton_tx(&TonTxInput {
        tx_hash_hex: "cc".repeat(32),
        lt: 999,
        utime: Utc::now().timestamp(),
        sender: "EQBotBuyer".into(),
        amount_nanoton: 1_000_000_000,
        memo_raw: memo,
        raw_json: "{}".into(),
    })
    .await
    .unwrap();

    // 5. Bot purchases client with Idempotency-Key + replays same key (must NOT double charge)
    let purchase_req = serde_json::json!({
        "plan_id": plan_id,
        "username": "bot_customer_1",
        "password": "CustPass123!"
    })
    .to_string();

    let (st1, _, b1) = send(
        &app,
        Request::post("/api/v1/bot/clients")
            .header(header::AUTHORIZATION, &bearer)
            .header("Idempotency-Key", "buy-1")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(purchase_req.clone()))
            .unwrap(),
        [127, 0, 0, 1],
    )
    .await;
    assert_eq!(st1, StatusCode::OK);
    let cid = serde_json::from_str::<serde_json::Value>(&b1).unwrap()["client_id"]
        .as_i64()
        .unwrap();

    // Replay with same Idempotency-Key
    let (st2, _, b2) = send(
        &app,
        Request::post("/api/v1/bot/clients")
            .header(header::AUTHORIZATION, &bearer)
            .header("Idempotency-Key", "buy-1")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(purchase_req))
            .unwrap(),
        [127, 0, 0, 1],
    )
    .await;
    assert_eq!(st2, StatusCode::OK);
    assert_eq!(b1, b2);
    let rs = db.get_reseller_by_id(reseller_id).await.unwrap().unwrap();
    assert_eq!(rs.balance_minor, 500_000_000, "must charge only once");

    // 6. Bot renews client & fetches subscription
    let (st, _, _) = send(
        &app,
        Request::post(format!("/api/v1/bot/clients/{cid}/renew"))
            .header(header::AUTHORIZATION, &bearer)
            .header("Idempotency-Key", "renew-1")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(serde_json::json!({ "plan_id": plan_id }).to_string()))
            .unwrap(),
        [127, 0, 0, 1],
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let rs2 = db.get_reseller_by_id(reseller_id).await.unwrap().unwrap();
    assert_eq!(rs2.balance_minor, 0);

    let (st, _, sub_body) = send(
        &app,
        Request::get(format!("/api/v1/bot/clients/{cid}/subscription"))
            .header(header::AUTHORIZATION, &bearer)
            .body(Body::empty())
            .unwrap(),
        [127, 0, 0, 1],
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(sub_body.contains("https://bot.example.com:8443/s/"));

    // 7. OpenAPI & Swagger UI
    let (st, _, oa) = send(&app, Request::get("/api/v1/openapi.json").body(Body::empty()).unwrap(), [127, 0, 0, 1]).await;
    assert_eq!(st, StatusCode::OK);
    assert!(oa.contains("DynamicPanel API"));
    let (st, _, docs) = send(&app, Request::get("/api/v1/docs").body(Body::empty()).unwrap(), [127, 0, 0, 1]).await;
    assert_eq!(st, StatusCode::OK);
    assert!(docs.contains("SwaggerUIBundle"));

    // 8. Verify HMAC-SHA256 webhooks arrived
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert!(received_hooks.lock().unwrap().len() >= 2);

    // 9. Revoke token -> subsequent calls fail
    let (st, _, _) = send(
        &app,
        Request::delete(format!("/api/v1/tokens/{token_id}"))
            .header(header::COOKIE, &rs_cookie)
            .body(Body::empty())
            .unwrap(),
        [127, 0, 0, 1],
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (st, _, _) = send(
        &app,
        Request::get("/api/v1/me")
            .header(header::AUTHORIZATION, &bearer)
            .body(Body::empty())
            .unwrap(),
        [127, 0, 0, 1],
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    let _ = std::fs::remove_dir_all(dir);
}
