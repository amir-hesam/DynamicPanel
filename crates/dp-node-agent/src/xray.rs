use anyhow::{anyhow, Context, Result};
use dp_common::models::{AgentUserSync, InboundRow, UserTrafficSample};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::process::Command;

/// Build Xray configuration JSON from inbounds + active users while preserving
/// every unknown JSON field (CORE-01).
pub fn build_xray_config(inbounds: &[InboundRow], users: &[AgentUserSync], api_port: u16) -> Result<Value> {
    let mut xray_inbounds = Vec::new();
    for ib in inbounds {
        if !ib.enabled || ib.core != "xray" {
            continue;
        }
        // If raw_config is provided, parse it verbatim and only inject tag/listen/port/clients if needed
        let mut obj: Value = if let Some(raw) = &ib.raw_config {
            serde_json::from_str(raw).context("parse inbound raw_config")?
        } else {
            serde_json::from_str(&ib.settings_json).context("parse inbound settings_json")?
        };
        if let Some(map) = obj.as_object_mut() {
            map.insert("tag".into(), json!(ib.tag));
            map.insert("listen".into(), json!(ib.listen));
            map.insert("port".into(), json!(ib.port));
            map.entry("protocol".to_string()).or_insert_with(|| json!(ib.protocol));

            // Inject active users for user-based protocols
            if matches!(ib.protocol.as_str(), "vless" | "vmess" | "trojan" | "shadowsocks") {
                let clients: Vec<Value> = users
                    .iter()
                    .filter(|u| u.core == "xray")
                    .map(|u| {
                        let uuid = u.cred.get("uuid").and_then(|v| v.as_str()).unwrap_or("");
                        let pass = u.cred.get("password").and_then(|v| v.as_str()).unwrap_or(uuid);
                        let flow = u.cred.get("flow").and_then(|v| v.as_str()).unwrap_or("");
                        match ib.protocol.as_str() {
                            "vless" => {
                                let mut c = json!({ "id": uuid, "email": u.username });
                                if !flow.is_empty() {
                                    c["flow"] = json!(flow);
                                }
                                c
                            }
                            "vmess" => json!({ "id": uuid, "email": u.username }),
                            "trojan" | "shadowsocks" => json!({ "password": pass, "email": u.username }),
                            _ => json!({ "email": u.username }),
                        }
                    })
                    .collect();
                let settings = map.entry("settings").or_insert_with(|| json!({}));
                if let Some(smap) = settings.as_object_mut() {
                    smap.insert("clients".into(), json!(clients));
                }
            }
        }
        xray_inbounds.push(obj);
    }

    // Localhost API inbound (XR-04)
    xray_inbounds.push(json!({
        "tag": "api",
        "listen": "127.0.0.1",
        "port": api_port,
        "protocol": "dokodemo-door",
        "settings": { "address": "127.0.0.1" }
    }));

    Ok(json!({
        "log": { "loglevel": "warning" },
        "api": {
            "tag": "api",
            "services": ["HandlerService", "StatsService"]
        },
        "stats": {},
        "policy": {
            "levels": { "0": { "statsUserUplink": true, "statsUserDownlink": true } },
            "system": { "statsInboundUplink": true, "statsInboundDownlink": true }
        },
        "inbounds": xray_inbounds,
        "outbounds": [
            { "tag": "direct", "protocol": "freedom" },
            { "tag": "blocked", "protocol": "blackhole" }
        ],
        "routing": {
            "domainStrategy": "AsIs",
            "rules": [
                { "type": "field", "inboundTag": ["api"], "outboundTag": "api" }
            ]
        }
    }))
}

/// CORE-02: Validate config with `xray run -test` before applying.
pub fn validate_xray_config(xray_bin: &Path, config: &Value, tmp_dir: &Path) -> Result<()> {
    fs::create_dir_all(tmp_dir)?;
    let tmp = tmp_dir.join("xray.test.json");
    fs::write(&tmp, serde_json::to_string_pretty(config)?)?;
    let out = Command::new(xray_bin)
        .args(["run", "-test", "-config"])
        .arg(&tmp)
        .output()
        .with_context(|| format!("execute {}", xray_bin.display()))?;
    let _ = fs::remove_file(&tmp);
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let stdout = String::from_utf8_lossy(&out.stdout);
        return Err(anyhow!("xray config test failed: {stdout} {stderr}"));
    }
    Ok(())
}

/// XR-05: Generate REALITY X25519 keypair, UUID v4, and shortId.
pub fn generate_reality_keys(xray_bin: &Path) -> Result<Value> {
    let uuid = uuid::Uuid::new_v4().to_string();
    let mut sid = [0u8; 8];
    rand::RngCore::fill_bytes(&mut rand::rngs::OsRng, &mut sid);
    let short_id = hex::encode(sid);

    if xray_bin.exists() {
        if let Ok(out) = Command::new(xray_bin).arg("x25519").output() {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                let mut priv_key = String::new();
                let mut pub_key = String::new();
                for line in text.lines() {
                    if let Some(v) = line.strip_prefix("Private key:") {
                        priv_key = v.trim().to_string();
                    } else if let Some(v) = line.strip_prefix("Public key:") {
                        pub_key = v.trim().to_string();
                    }
                }
                if !priv_key.is_empty() && !pub_key.is_empty() {
                    return Ok(json!({
                        "uuid": uuid,
                        "short_id": short_id,
                        "private_key": priv_key,
                        "public_key": pub_key,
                    }));
                }
            }
        }
    }
    Ok(json!({
        "uuid": uuid,
        "short_id": short_id,
    }))
}

/// XR-04: Query StatsService via `xray api statsquery --server=127.0.0.1:<port>`.
pub fn query_xray_stats(xray_bin: &Path, api_port: u16) -> Result<Vec<UserTrafficSample>> {
    if !xray_bin.exists() {
        return Ok(Vec::new());
    }
    let out = Command::new(xray_bin)
        .args(["api", "statsquery", &format!("--server=127.0.0.1:{api_port}")])
        .output();
    let Ok(out) = out else {
        return Ok(Vec::new());
    };
    if !out.status.success() {
        return Ok(Vec::new());
    }
    let parsed: Value = serde_json::from_slice(&out.stdout).unwrap_or(json!({}));
    let mut totals: std::collections::HashMap<String, i64> = std::collections::HashMap::new();
    if let Some(arr) = parsed.get("stat").and_then(|v| v.as_array()) {
        for item in arr {
            let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let val = item
                .get("value")
                .and_then(|v| v.as_i64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
                .unwrap_or(0);
            // Xray stat names: "user>>><email>>>>traffic>>>uplink" / "downlink"
            let parts: Vec<&str> = name.split(">>>").collect();
            if parts.len() == 4 && parts[0] == "user" && parts[2] == "traffic" {
                *totals.entry(parts[1].to_string()).or_default() += val;
            }
        }
    }
    Ok(totals
        .into_iter()
        .map(|(username, raw_total_bytes)| UserTrafficSample {
            username,
            core: "xray".into(),
            raw_total_bytes,
            online: raw_total_bytes > 0,
        })
        .collect())
}
