use anyhow::{anyhow, Result};
use dp_common::models::{AgentRequest, AgentResponse};
use std::path::PathBuf;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

#[derive(Clone)]
pub struct AgentClient {
    pub socket_path: PathBuf,
    pub tcp_addr: Option<String>,
}

impl AgentClient {
    pub fn new(socket_path: PathBuf, tcp_addr: Option<String>) -> Self {
        Self {
            socket_path,
            tcp_addr,
        }
    }

    pub async fn call(&self, req: &AgentRequest) -> Result<AgentResponse> {
        let mut payload = serde_json::to_string(req)?;
        payload.push('\n');

        if let Some(addr) = &self.tcp_addr {
            let stream = tokio::net::TcpStream::connect(addr).await?;
            let (r, mut w) = stream.into_split();
            w.write_all(payload.as_bytes()).await?;
            let mut line = String::new();
            BufReader::new(r).read_line(&mut line).await?;
            return Ok(serde_json::from_str(&line)?);
        }

        #[cfg(unix)]
        {
            let stream = tokio::net::UnixStream::connect(&self.socket_path).await?;
            let (r, mut w) = stream.into_split();
            w.write_all(payload.as_bytes()).await?;
            let mut line = String::new();
            BufReader::new(r).read_line(&mut line).await?;
            Ok(serde_json::from_str(&line)?)
        }

        #[cfg(not(unix))]
        {
            Err(anyhow!(
                "node-agent unix socket unavailable on non-Unix without --agent-tcp"
            ))
        }
    }
}
