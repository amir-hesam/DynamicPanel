use base64::{engine::general_purpose::STANDARD, Engine as _};
use dp_common::models::{ClientCredentialRow, ClientRow, InboundRow};
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubFormat {
    Base64,
    XrayJson,
    MihomoYaml,
    SingBoxJson,
    WireGuardConf,
    HtmlStatus,
}

pub fn detect_format(query_format: Option<&str>, user_agent: &str, accept: &str) -> SubFormat {
    if let Some(f) = query_format {
        return match f.to_ascii_lowercase().as_str() {
            "xray" | "json" => SubFormat::XrayJson,
            "mihomo" | "clash" | "yaml" => SubFormat::MihomoYaml,
            "singbox" | "sing-box" => SubFormat::SingBoxJson,
            "wireguard" | "wg" | "conf" => SubFormat::WireGuardConf,
            "html" => SubFormat::HtmlStatus,
            _ => SubFormat::Base64,
        };
    }
    let ua = user_agent.to_ascii_lowercase();
    if ua.contains("clash") || ua.contains("mihomo") || ua.contains("stash") {
        return SubFormat::MihomoYaml;
    }
    if ua.contains("sing-box") || ua.contains("singbox") || ua.contains("sfa") || ua.contains("sfi") {
        return SubFormat::SingBoxJson;
    }
    if accept.contains("text/html") && !ua.contains("v2ray") && !ua.contains("hiddify") {
        return SubFormat::HtmlStatus;
    }
    SubFormat::Base64
}

/// SUB-05: Sudoku configs MUST NEVER appear in any public subscription output.
fn is_public_sub_core(core: &str) -> bool {
    !matches!(core, "sudoku" | "sudoku_v1" | "sudoku_v2")
}

pub fn render_subscription(
    client: &ClientRow,
    inbounds: &[InboundRow],
    creds: &[ClientCredentialRow],
    server_host: &str,
    format: SubFormat,
) -> (String, &'static str) {
    let public_inbounds: Vec<&InboundRow> = inbounds
        .iter()
        .filter(|ib| ib.enabled && is_public_sub_core(&ib.core))
        .collect();

    let xray_cred: Value = creds
        .iter()
        .find(|c| c.core == "xray")
        .and_then(|c| serde_json::from_str(&c.cred_json).ok())
        .unwrap_or(json!({}));
    let wg_cred: Value = creds
        .iter()
        .find(|c| c.core == "wireguard")
        .and_then(|c| serde_json::from_str(&c.cred_json).ok())
        .unwrap_or(json!({}));

    let uuid = xray_cred.get("uuid").and_then(|v| v.as_str()).unwrap_or("");
    let pass = xray_cred.get("password").and_then(|v| v.as_str()).unwrap_or(uuid);

    match format {
        SubFormat::Base64 => {
            let mut links = Vec::new();
            for ib in &public_inbounds {
                if ib.core != "xray" {
                    continue;
                }
                let settings: Value = serde_json::from_str(&ib.settings_json).unwrap_or(json!({}));
                let net_type = settings
                    .pointer("/streamSettings/network")
                    .and_then(|v| v.as_str())
                    .unwrap_or("tcp");
                let security = settings
                    .pointer("/streamSettings/security")
                    .and_then(|v| v.as_str())
                    .unwrap_or("none");
                match ib.protocol.as_str() {
                    "vless" if !uuid.is_empty() => {
                        let sni = settings
                            .pointer("/streamSettings/realitySettings/serverNames/0")
                            .or_else(|| settings.pointer("/streamSettings/tlsSettings/serverName"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        let pbk = settings
                            .pointer("/streamSettings/realitySettings/publicKey")
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        let sid = settings
                            .pointer("/streamSettings/realitySettings/shortIds/0")
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        let mut link = format!(
                            "vless://{uuid}@{server_host}:{}?type={net_type}&security={security}",
                            ib.port
                        );
                        if !sni.is_empty() {
                            link.push_str(&format!("&sni={sni}"));
                        }
                        if !pbk.is_empty() {
                            link.push_str(&format!("&pbk={pbk}"));
                        }
                        if !sid.is_empty() {
                            link.push_str(&format!("&sid={sid}"));
                        }
                        link.push_str(&format!("#{}", ib.tag));
                        links.push(link);
                    }
                    "trojan" if !pass.is_empty() => {
                        links.push(format!(
                            "trojan://{pass}@{server_host}:{}?type={net_type}&security={security}#{}",
                            ib.port, ib.tag
                        ));
                    }
                    "vmess" if !uuid.is_empty() => {
                        let vmess_obj = json!({
                            "v": "2",
                            "ps": ib.tag,
                            "add": server_host,
                            "port": ib.port,
                            "id": uuid,
                            "aid": 0,
                            "net": net_type,
                            "tls": if security == "tls" { "tls" } else { "" }
                        });
                        links.push(format!("vmess://{}", STANDARD.encode(vmess_obj.to_string())));
                    }
                    _ => {}
                }
            }
            (
                STANDARD.encode(links.join("\n")),
                "text/plain; charset=utf-8",
            )
        }
        SubFormat::XrayJson => {
            let outbounds: Vec<Value> = public_inbounds
                .iter()
                .filter(|ib| ib.core == "xray")
                .map(|ib| {
                    json!({
                        "tag": ib.tag,
                        "protocol": ib.protocol,
                        "settings": {
                            "vnext": [{
                                "address": server_host,
                                "port": ib.port,
                                "users": [{ "id": uuid, "encryption": "none" }]
                            }]
                        }
                    })
                })
                .collect();
            (
                serde_json::to_string_pretty(&json!({ "outbounds": outbounds })).unwrap_or_default(),
                "application/json; charset=utf-8",
            )
        }
        SubFormat::MihomoYaml => {
            let mut yaml = String::from("proxies:\n");
            for ib in &public_inbounds {
                if ib.core != "xray" {
                    continue;
                }
                match ib.protocol.as_str() {
                    "vless" => yaml.push_str(&format!(
                        "  - name: \"{}\"\n    type: vless\n    server: {server_host}\n    port: {}\n    uuid: {uuid}\n",
                        ib.tag, ib.port
                    )),
                    "trojan" => yaml.push_str(&format!(
                        "  - name: \"{}\"\n    type: trojan\n    server: {server_host}\n    port: {}\n    password: {pass}\n",
                        ib.tag, ib.port
                    )),
                    _ => {}
                }
            }
            (yaml, "text/yaml; charset=utf-8")
        }
        SubFormat::SingBoxJson => {
            let outbounds: Vec<Value> = public_inbounds
                .iter()
                .filter(|ib| ib.core == "xray" && matches!(ib.protocol.as_str(), "vless" | "trojan"))
                .map(|ib| {
                    json!({
                        "type": ib.protocol,
                        "tag": ib.tag,
                        "server": server_host,
                        "server_port": ib.port,
                        "uuid": uuid,
                    })
                })
                .collect();
            (
                serde_json::to_string_pretty(&json!({ "outbounds": outbounds })).unwrap_or_default(),
                "application/json; charset=utf-8",
            )
        }
        SubFormat::WireGuardConf => {
            let priv_key = wg_cred.get("private_key").and_then(|v| v.as_str()).unwrap_or("");
            let addr = wg_cred.get("allowed_ips").and_then(|v| v.as_str()).unwrap_or("10.66.0.2/32");
            let wg_ib = public_inbounds.iter().find(|ib| ib.core == "wireguard");
            let port = wg_ib.map(|i| i.port).unwrap_or(51820);
            let server_pub = wg_ib
                .and_then(|i| serde_json::from_str::<Value>(&i.settings_json).ok())
                .and_then(|v| v.get("public_key").and_then(|p| p.as_str()).map(String::from))
                .unwrap_or_default();
            let conf = format!(
                "[Interface]\nPrivateKey = {priv_key}\nAddress = {addr}\nDNS = 1.1.1.1\n\n[Peer]\nPublicKey = {server_pub}\nEndpoint = {server_host}:{port}\nAllowedIPs = 0.0.0.0/0, ::/0\nPersistentKeepalive = 25\n"
            );
            (conf, "text/plain; charset=utf-8")
        }
        SubFormat::HtmlStatus => {
            let exp = client
                .expires_at
                .map(|d| d.to_rfc3339())
                .unwrap_or_else(|| "Unlimited".into());
            let html = format!(
                "<!doctype html><html dir=\"rtl\" lang=\"fa\"><head><meta charset=\"utf-8\"><title>{}</title></head><body style=\"font-family:sans-serif;background:#0f172a;color:#e2e8f0;padding:2rem\"><h1>{}</h1><p>وضعیت: {}</p><p>مصرف: {} / {} بایت</p><p>انقضا: {}</p></body></html>",
                client.username, client.username, client.status, client.used_bytes, client.quota_bytes, exp
            );
            (html, "text/html; charset=utf-8")
        }
    }
}
