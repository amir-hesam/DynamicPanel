use crate::state::AppState;
use dp_common::crypto::hmac_sha256_hex;
use serde_json::{json, Value};

/// API-05: Dispatch HMAC-SHA256 signed webhook events with retry.
pub fn emit_webhook_event(state: AppState, event: &'static str, data: Value) {
    tokio::spawn(async move {
        let db_opt = state.db.read().await.clone();
        let Some(db) = db_opt else { return };
        let Ok(hooks) = db.list_active_webhooks_for_event(event).await else {
            return;
        };
        if hooks.is_empty() {
            return;
        }
        let body = json!({
            "event": event,
            "timestamp": chrono::Utc::now().to_rfc3339(),
            "data": data,
        })
        .to_string();

        let http = reqwest::Client::new();
        for h in hooks {
            let Ok(secret) = state.master_key.decrypt(&h.secret_enc) else {
                continue;
            };
            let Ok(sig) = hmac_sha256_hex(&secret, body.as_bytes()) else {
                continue;
            };
            let sig_hdr = format!("sha256={sig}");
            for delay_ms in [0u64, 100, 500] {
                if delay_ms > 0 {
                    tokio::time::sleep(std::time::Duration::from_millis(delay_ms)).await;
                }
                let res = http
                    .post(&h.url)
                    .header("Content-Type", "application/json")
                    .header("X-DP-Event", event)
                    .header("X-DP-Signature", &sig_hdr)
                    .body(body.clone())
                    .send()
                    .await;
                if let Ok(r) = res {
                    if r.status().is_success() {
                        break;
                    }
                }
            }
        }
    });
}
