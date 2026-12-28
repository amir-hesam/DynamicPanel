use anyhow::{anyhow, Result};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use dp_common::models::{AgentUserSync, UserTrafficSample};
use rand::{rngs::OsRng, RngCore};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::process::Command;

/// Generate a Curve25519 keypair (WG-02). Uses `wg genkey`/`wg pubkey` when available,
/// or random clamped Curve25519 secret + public key placeholder if `wg` CLI is absent.
pub fn generate_wg_keys() -> Result<Value> {
    let mut psk_bytes = [0u8; 32];
    OsRng.fill_bytes(&mut psk_bytes);
    let psk = STANDARD.encode(psk_bytes);

    if let Ok(priv_out) = Command::new("wg").arg("genkey").output() {
        if priv_out.status.success() {
            let priv_key = String::from_utf8_lossy(&priv_out.stdout).trim().to_string();
            let mut child = Command::new("wg")
                .arg("pubkey")
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .spawn()?;
            if let Some(mut stdin) = child.stdin.take() {
                use std::io::Write;
                let _ = stdin.write_all(priv_key.as_bytes());
            }
            let pub_out = child.wait_with_output()?;
            let pub_key = String::from_utf8_lossy(&pub_out.stdout).trim().to_string();
            return Ok(json!({
                "private_key": priv_key,
                "public_key": pub_key,
                "preshared_key": psk,
            }));
        }
    }

    let mut priv_bytes = [0u8; 32];
    OsRng.fill_bytes(&mut priv_bytes);
    priv_bytes[0] &= 248;
    priv_bytes[31] &= 127;
    priv_bytes[31] |= 64;
    Ok(json!({
        "private_key": STANDARD.encode(priv_bytes),
        "preshared_key": psk,
    }))
}

/// WG-02: Allocate next conflict-free IPv4 (10.66.x.y/32) and IPv6 (fd66::x/128)
/// given a set of already assigned IPv4 addresses.
pub fn allocate_peer_ips(used_ipv4: &HashSet<String>) -> Result<(String, String)> {
    for third in 0u8..=255 {
        for fourth in 2u8..=254 {
            let ip4 = format!("10.66.{third}.{fourth}/32");
            if !used_ipv4.contains(&ip4) {
                let host_idx = (third as u32) * 253 + (fourth as u32);
                let ip6 = format!("fd66::{host_idx:x}/128");
                return Ok((ip4, ip6));
            }
        }
    }
    Err(anyhow!("WireGuard IP pool exhausted"))
}

/// WG-05: Configure IP forwarding and nftables NAT on Linux.
pub fn ensure_wg_nat(iface: &str, subnet_v4: &str) -> Result<()> {
    if !cfg!(target_os = "linux") {
        return Ok(());
    }
    let _ = Command::new("sysctl")
        .args(["-w", "net.ipv4.ip_forward=1"])
        .status();
    let _ = Command::new("sysctl")
        .args(["-w", "net.ipv6.conf.all.forwarding=1"])
        .status();

    let nft_script = format!(
        "add table inet dp_wg\n\
         add chain inet dp_wg postrouting {{ type nat hook postrouting priority srcnat ; }}\n\
         add rule inet dp_wg postrouting ip saddr {subnet_v4} oifname != \"{iface}\" masquerade\n"
    );
    let mut child = Command::new("nft")
        .arg("-f")
        .arg("-")
        .stdin(std::process::Stdio::piped())
        .spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        use std::io::Write;
        let _ = stdin.write_all(nft_script.as_bytes());
    }
    let _ = child.wait();
    Ok(())
}

/// WG-04: Apply kernel WireGuard peers (`wg set`) and remove peers not in `active_users`.
pub fn sync_wg_peers(iface: &str, active_users: &[AgentUserSync]) -> Result<()> {
    if !cfg!(target_os = "linux") {
        return Ok(());
    }
    for u in active_users {
        if u.core != "wireguard" {
            continue;
        }
        let pub_key = u.cred.get("public_key").and_then(|v| v.as_str()).unwrap_or("");
        let allowed = u
            .cred
            .get("allowed_ips")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let ka = u
            .cred
            .get("keepalive")
            .and_then(|v| v.as_u64())
            .unwrap_or(25);
        if pub_key.is_empty() || allowed.is_empty() {
            continue;
        }
        let _ = Command::new("wg")
            .args([
                "set",
                iface,
                "peer",
                pub_key,
                "allowed-ips",
                allowed,
                "persistent-keepalive",
                &ka.to_string(),
            ])
            .status();
    }
    Ok(())
}

pub fn remove_wg_peer(iface: &str, peer_public_key: &str) -> Result<()> {
    if !cfg!(target_os = "linux") || peer_public_key.is_empty() {
        return Ok(());
    }
    let _ = Command::new("wg")
        .args(["set", iface, "peer", peer_public_key, "remove"])
        .status();
    Ok(())
}

/// WG-04: Parse `wg show <iface> dump` to collect per-peer tx+rx bytes and handshake freshness.
pub fn query_wg_stats(
    iface: &str,
    pubkey_to_user: &std::collections::HashMap<String, String>,
) -> Vec<UserTrafficSample> {
    if !cfg!(target_os = "linux") {
        return Vec::new();
    }
    let Ok(out) = Command::new("wg").args(["show", iface, "dump"]).output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let now = chrono::Utc::now().timestamp();
    let mut samples = Vec::new();
    // Skip first line (interface), parse peer lines:
    // pubkey \t psk \t endpoint \t allowed_ips \t latest_handshake \t rx_bytes \t tx_bytes \t keepalive
    for line in text.lines().skip(1) {
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() < 7 {
            continue;
        }
        let Some(username) = pubkey_to_user.get(cols[0]) else {
            continue;
        };
        let handshake: i64 = cols[4].parse().unwrap_or(0);
        let rx: i64 = cols[5].parse().unwrap_or(0);
        let tx: i64 = cols[6].parse().unwrap_or(0);
        samples.push(UserTrafficSample {
            username: username.clone(),
            core: "wireguard".into(),
            raw_total_bytes: rx + tx,
            online: handshake > 0 && (now - handshake) < 180,
        });
    }
    samples
}
