use anyhow::{anyhow, Result};
use dp_common::models::{AgentUserSync, InboundRow, UserTrafficSample};
use serde_json::{json, Value};
use std::collections::HashMap;

pub struct SudokuClient {
    base_url: String,
    http: reqwest::Client,
}

impl SudokuClient {
    pub fn new(control_addr: &str) -> Self {
        Self {
            base_url: format!("http://{control_addr}"),
            http: reqwest::Client::new(),
        }
    }

    pub async fn apply_inbounds(
        &self,
        inbounds: &[InboundRow],
        users: &[AgentUserSync],
    ) -> Result<()> {
        for ib in inbounds {
            if !ib.enabled || (ib.core != "sudoku_v1" && ib.core != "sudoku_v2") {
                continue;
            }
            let version = if ib.core == "sudoku_v2" { 2 } else { 1 };
            let mut settings: Value = serde_json::from_str(&ib.settings_json).unwrap_or(json!({}));
            if let Some(m) = settings.as_object_mut() {
                m.insert("tag".into(), json!(ib.tag));
                m.insert("version".into(), json!(version));
                m.insert("listen".into(), json!(format!("{}:{}", ib.listen, ib.port)));
            }
            let resp = self
                .http
                .post(format!("{}/inbounds", self.base_url))
                .json(&settings)
                .send()
                .await?;
            if !resp.status().is_success() {
                let txt = resp.text().await.unwrap_or_default();
                return Err(anyhow!("sudoku-node /inbounds failed: {txt}"));
            }
        }

        for u in users {
            if u.core == "sudoku_v1" || u.core == "sudoku_v2" {
                self.add_user(u).await?;
            }
        }
        Ok(())
    }

    pub async fn add_user(&self, u: &AgentUserSync) -> Result<()> {
        let version = if u.core == "sudoku_v2" { 2 } else { 1 };
        let key = if version == 2 {
            u.cred
                .get("credential")
                .and_then(|v| v.as_str())
                .unwrap_or("")
        } else {
            u.cred
                .get("split_key")
                .and_then(|v| v.as_str())
                .unwrap_or("")
        };
        let resp = self
            .http
            .post(format!("{}/users/add", self.base_url))
            .json(&json!({
                "username": u.username,
                "version": version,
                "key": key,
            }))
            .send()
            .await?;
        if !resp.status().is_success() {
            let txt = resp.text().await.unwrap_or_default();
            return Err(anyhow!("sudoku-node /users/add failed: {txt}"));
        }
        Ok(())
    }

    pub async fn remove_user(&self, username: &str) -> Result<()> {
        let resp = self
            .http
            .post(format!("{}/users/remove", self.base_url))
            .json(&json!({ "username": username }))
            .send()
            .await?;
        if !resp.status().is_success() {
            let txt = resp.text().await.unwrap_or_default();
            return Err(anyhow!("sudoku-node /users/remove failed: {txt}"));
        }
        Ok(())
    }

    pub async fn collect_stats(&self) -> Result<Vec<UserTrafficSample>> {
        let Ok(resp) = self
            .http
            .get(format!("{}/stats", self.base_url))
            .send()
            .await
        else {
            return Ok(Vec::new());
        };
        if !resp.status().is_success() {
            return Ok(Vec::new());
        }
        let map: HashMap<String, i64> = resp.json().await.unwrap_or_default();
        Ok(map
            .into_iter()
            .map(|(username, raw_total_bytes)| UserTrafficSample {
                username,
                core: "sudoku".into(),
                raw_total_bytes,
                online: raw_total_bytes > 0,
            })
            .collect())
    }

    pub async fn keygen(&self, version: u8) -> Result<Value> {
        let resp = self
            .http
            .get(format!("{}/keygen?version={version}", self.base_url))
            .send()
            .await?;
        Ok(resp.json().await?)
    }
}
