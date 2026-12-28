use anyhow::{anyhow, Result};
use base64::{engine::general_purpose::{STANDARD, URL_SAFE, URL_SAFE_NO_PAD}, Engine as _};
use clap::Parser;
use dp_common::config::BootstrapConfig;
use dp_common::db::Database;
use dp_common::db_phase3::TonTxInput;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::path::PathBuf;
use tokio_tungstenite::{connect_async, tungstenite::Message};
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(name = "ton-watcher", about = "DynamicPanel TON auto-verification daemon")]
struct Cli {
    #[arg(long, default_value = "/var/lib/dynamicpanel")]
    data_dir: PathBuf,
}

/// TON-09: Normalize any transaction hash (base64 std/url or hex) to lowercase hex.
pub fn normalize_tx_hash_to_hex(raw: &str) -> Result<String> {
    let s = raw.trim();
    if s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()) {
        return Ok(s.to_ascii_lowercase());
    }
    for engine in [&STANDARD, &URL_SAFE, &URL_SAFE_NO_PAD] {
        if let Ok(bytes) = engine.decode(s) {
            if !bytes.is_empty() {
                return Ok(hex::encode(bytes));
            }
        }
    }
    Err(anyhow!("unrecognized tx hash format: {s}"))
}

/// TON-08: Parse a TonCenter v2 transaction JSON object, rejecting bounced, aborted, or non-TON messages.
pub fn parse_toncenter_tx(tx: &Value) -> Option<TonTxInput> {
    let in_msg = tx.get("in_msg")?;
    if in_msg.get("bounced").and_then(|v| v.as_bool()).unwrap_or(false) {
        return None;
    }
    let aborted = tx
        .pointer("/description/aborted")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if aborted {
        return None;
    }
    let val_str = in_msg.get("value").and_then(|v| v.as_str()).unwrap_or("0");
    let amount_nanoton: i64 = val_str.parse().unwrap_or(0);
    if amount_nanoton <= 0 {
        return None;
    }
    // Reject Jetton transfers (op != 0 when decoded_body or msg_data has non-text op)
    if let Some(msg_type) = in_msg.pointer("/msg_data/@type").and_then(|v| v.as_str()) {
        if msg_type != "msg.dataText" && msg_type != "msg.dataRaw" {
            return None;
        }
    }

    let raw_hash = tx.pointer("/transaction_id/hash").and_then(|v| v.as_str())?;
    let tx_hash_hex = normalize_tx_hash_to_hex(raw_hash).ok()?;
    let lt: i64 = tx
        .pointer("/transaction_id/lt")
        .and_then(|v| v.as_str())
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let utime = tx.get("utime").and_then(|v| v.as_i64()).unwrap_or(0);
    let sender = in_msg
        .get("source")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let mut memo_raw = in_msg
        .get("message")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if memo_raw.is_empty() {
        if let Some(b64) = in_msg.pointer("/msg_data/text").and_then(|v| v.as_str()) {
            if let Ok(decoded) = STANDARD.decode(b64) {
                memo_raw = String::from_utf8_lossy(&decoded).to_string();
            }
        }
    }

    Some(TonTxInput {
        tx_hash_hex,
        lt,
        utime,
        sender,
        amount_nanoton,
        memo_raw,
        raw_json: tx.to_string(),
    })
}

/// TON-14: Fetch TON/USD rate from TonAPI with CoinGecko fallback.
pub async fn fetch_ton_usd_rate(http: &reqwest::Client) -> Option<f64> {
    if let Ok(r) = http
        .get("https://tonapi.io/v2/rates?tokens=ton&currencies=usd")
        .send()
        .await
    {
        if let Ok(v) = r.json::<Value>().await {
            if let Some(p) = v.pointer("/rates/TON/prices/USD").and_then(|x| x.as_f64()) {
                if p > 0.0 {
                    return Some(p);
                }
            }
        }
    }
    if let Ok(r) = http
        .get("https://api.coingecko.com/api/v3/simple/price?ids=the-open-network&vs_currencies=usd")
        .send()
        .await
    {
        if let Ok(v) = r.json::<Value>().await {
            if let Some(p) = v.pointer("/the-open-network/usd").and_then(|x| x.as_f64()) {
                if p > 0.0 {
                    return Some(p);
                }
            }
        }
    }
    None
}

async fn poll_toncenter_paginated(
    http: &reqwest::Client,
    db: &Database,
    wallet: &str,
    testnet: bool,
    api_key: Option<&str>,
) -> Result<()> {
    let base = if testnet {
        "https://testnet.toncenter.com/api/v2/getTransactions"
    } else {
        "https://toncenter.com/api/v2/getTransactions"
    };
    let last_lt: i64 = db
        .get_setting("ton_cursor_lt")
        .await?
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);

    let mut lt_param: Option<String> = None;
    let mut hash_param: Option<String> = None;
    let mut newest_lt = last_lt;

    for _page in 0..10 {
        let mut req = http
            .get(base)
            .query(&[("address", wallet), ("limit", "50")]);
        if let Some(k) = api_key {
            if !k.is_empty() {
                req = req.header("X-API-Key", k);
            }
        }
        if let (Some(lt), Some(h)) = (&lt_param, &hash_param) {
            req = req.query(&[("lt", lt.as_str()), ("hash", h.as_str())]);
        }

        let json: Value = req.send().await?.json().await?;
        let Some(arr) = json.get("result").and_then(|v| v.as_array()) else {
            break;
        };
        if arr.is_empty() {
            break;
        }
        let mut reached_cursor = false;
        for tx in arr {
            if let Some(parsed) = parse_toncenter_tx(tx) {
                if parsed.lt <= last_lt && last_lt > 0 {
                    reached_cursor = true;
                    break;
                }
                if parsed.lt > newest_lt {
                    newest_lt = parsed.lt;
                }
                let _ = db.record_and_match_ton_tx(&parsed).await;
            }
        }
        if reached_cursor || arr.len() < 50 {
            break;
        }
        if let Some(last) = arr.last() {
            lt_param = last.pointer("/transaction_id/lt").and_then(|v| v.as_str()).map(String::from);
            hash_param = last.pointer("/transaction_id/hash").and_then(|v| v.as_str()).map(String::from);
        } else {
            break;
        }
    }

    if newest_lt > last_lt {
        let _ = db.set_setting("ton_cursor_lt", &newest_lt.to_string()).await;
    }
    Ok(())
}

async fn run_streaming_ws(
    db: Database,
    wallet: String,
    testnet: bool,
    api_key: Option<String>,
) {
    let base = if testnet {
        "wss://testnet.toncenter.com/api/streaming/v2/ws"
    } else {
        "wss://toncenter.com/api/streaming/v2/ws"
    };
    let ws_url = match api_key {
        Some(ref k) if !k.is_empty() => format!("{base}?api_key={k}"),
        _ => base.to_string(),
    };
    loop {
        if let Ok((mut ws, _)) = connect_async(&ws_url).await {
            let sub = json!({
                "id": "dp_sub",
                "operation": "subscribe",
                "types": ["transactions"],
                "addresses": [wallet],
                "min_finality": "finalized",
            });
            if ws.send(Message::Text(sub.to_string().into())).await.is_ok() {
                while let Some(Ok(Message::Text(txt))) = ws.next().await {
                    if let Ok(v) = serde_json::from_str::<Value>(&txt) {
                        if v.get("finality").and_then(|f| f.as_str()) == Some("finalized") {
                            if let Some(txs) = v.get("transactions").and_then(|t| t.as_array()) {
                                for tx in txs {
                                    if let Some(parsed) = parse_toncenter_tx(tx) {
                                        let _ = db.record_and_match_ton_tx(&parsed).await;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive("info".parse()?))
        .init();

    let cli = Cli::parse();
    let cfg_path = cli.data_dir.join("panel.json");
    if !cfg_path.exists() {
        tracing::info!("panel.json not found yet; waiting");
        return Ok(());
    }
    let cfg = BootstrapConfig::load(&cfg_path)?;
    if !cfg.setup_completed {
        return Ok(());
    }
    let db = Database::connect_and_migrate(cfg.db_kind, &cfg.db_url).await?;
    let init_json: Value = db
        .get_setting("panel_init")
        .await?
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(json!({}));
    let wallet = init_json
        .get("ton_wallet")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if wallet.is_empty() {
        tracing::info!("TON wallet not configured; ton-watcher idle");
        return Ok(());
    }
    let testnet = init_json
        .get("ton_testnet")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let api_key = std::env::var("TONCENTER_API_KEY").ok();

    let ws_db = db.clone();
    let ws_wallet = wallet.clone();
    let ws_key = api_key.clone();
    tokio::spawn(async move {
        run_streaming_ws(ws_db, ws_wallet, testnet, ws_key).await;
    });

    let http = reqwest::Client::new();
    loop {
        if let Err(e) = poll_toncenter_paginated(&http, &db, &wallet, testnet, api_key.as_deref()).await {
            tracing::warn!("toncenter poll error: {e}");
        }
        tokio::time::sleep(std::time::Duration::from_secs(15)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_normalization_base64_and_hex() {
        let b64 = STANDARD.encode([0xABu8; 32]);
        let hex_out = normalize_tx_hash_to_hex(&b64).unwrap();
        assert_eq!(hex_out, "ab".repeat(32));
        let hex_upper = "AB".repeat(32);
        assert_eq!(normalize_tx_hash_to_hex(&hex_upper).unwrap(), "ab".repeat(32));
    }

    #[test]
    fn reject_bounced_and_zero_value_tx() {
        let bounced = json!({
            "utime": 1700000000,
            "transaction_id": { "lt": "100", "hash": "ab".repeat(32) },
            "in_msg": { "bounced": true, "value": "1000000000", "message": "12345678" }
        });
        assert!(parse_toncenter_tx(&bounced).is_none());

        let valid = json!({
            "utime": 1700000000,
            "transaction_id": { "lt": "101", "hash": STANDARD.encode([0xCDu8; 32]) },
            "in_msg": { "bounced": false, "value": "1500000000", "source": "EQ...", "message": "۱۲۳۴۵۶۷۸" }
        });
        let parsed = parse_toncenter_tx(&valid).unwrap();
        assert_eq!(parsed.tx_hash_hex, "cd".repeat(32));
        assert_eq!(parsed.amount_nanoton, 1_500_000_000);
        assert_eq!(parsed.memo_raw, "۱۲۳۴۵۶۷۸");
    }
}
