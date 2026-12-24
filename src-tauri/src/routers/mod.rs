//! Management APIs of routers the administrator owns. Each adapter changes only
//! rules that carry this app's marker and reports what the router really holds.

mod http;
mod mikrotik;
mod openwrt;
mod unifi;

use std::{collections::HashSet, sync::Arc};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

pub use http::{fingerprint, parse_base_url};

use crate::utils::{error::AppResult, mac::MacAddr};

#[derive(Debug, Clone)]
pub struct ClientTraffic {
    pub mac: MacAddr,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RouterKind {
    Mikrotik,
    Openwrt,
    Unifi,
}

impl RouterKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mikrotik => "mikrotik",
            Self::Openwrt => "openwrt",
            Self::Unifi => "unifi",
        }
    }
}

#[derive(Clone)]
pub struct Connection {
    pub kind: RouterKind,
    pub base_url: String,
    pub username: String,
    pub password: String,
    /// UniFi only.
    pub site: String,
    /// SHA-256 of the approved certificate; `None` for plain HTTP.
    pub cert_sha256: Option<String>,
}

#[async_trait]
pub trait Router: Send + Sync {
    /// Signs in and returns a model and version to show the administrator.
    async fn identify(&self) -> AppResult<String>;
    /// MACs whose block is present and active on the router right now.
    async fn blocked(&self) -> AppResult<HashSet<MacAddr>>;
    /// Requests changes. Success is not proof: callers check with `blocked`.
    async fn apply(&self, changes: &[(MacAddr, bool)]) -> AppResult<()>;
    /// Per-client traffic counters. Returns empty if the router doesn't support it.
    async fn client_traffic(&self) -> AppResult<Vec<ClientTraffic>> {
        Ok(vec![])
    }
}

pub fn connect(c: Connection) -> AppResult<Arc<dyn Router>> {
    Ok(match c.kind {
        RouterKind::Mikrotik => Arc::new(mikrotik::Mikrotik::new(c)?),
        RouterKind::Openwrt => Arc::new(openwrt::OpenWrt::new(c)?),
        RouterKind::Unifi => Arc::new(unifi::Unifi::new(c)?),
    })
}

/// A scripted HTTP server, so adapters are tested against real requests.
#[cfg(test)]
pub(crate) mod fake {
    use std::sync::{Arc, Mutex};

    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    #[derive(Debug, Clone)]
    pub struct Request {
        pub method: String,
        pub path: String,
        pub head: String,
        pub body: String,
    }

    /// Status, extra header lines, body.
    pub type Reply = (u16, &'static str, String);

    pub async fn serve(handler: impl FnMut(&Request) -> Reply + Send + 'static) -> (String, Arc<Mutex<Vec<Request>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let log = Arc::new(Mutex::new(vec![]));
        let (seen, handler) = (log.clone(), Arc::new(Mutex::new(handler)));
        tokio::spawn(async move {
            while let Ok((mut s, _)) = listener.accept().await {
                let mut buf = vec![];
                let (head, mut body) = loop {
                    let mut chunk = [0u8; 4096];
                    let n = s.read(&mut chunk).await.unwrap_or(0);
                    buf.extend_from_slice(&chunk[..n]);
                    let text = String::from_utf8_lossy(&buf).into_owned();
                    if let Some((h, b)) = text.split_once("\r\n\r\n") {
                        break (h.to_string(), b.to_string());
                    }
                    if n == 0 {
                        break (text, String::new());
                    }
                };
                let want = head
                    .lines()
                    .find_map(|l| l.to_lowercase().strip_prefix("content-length:").and_then(|v| v.trim().parse().ok()))
                    .unwrap_or(0usize);
                while body.len() < want {
                    let mut chunk = [0u8; 4096];
                    let n = s.read(&mut chunk).await.unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    body.push_str(&String::from_utf8_lossy(&chunk[..n]));
                }
                let mut first = head.split_whitespace();
                let r = Request {
                    method: first.next().unwrap_or_default().into(),
                    path: first.next().unwrap_or_default().into(),
                    head: head.clone(),
                    body,
                };
                let (status, extra, reply) = (handler.lock().unwrap())(&r);
                seen.lock().unwrap().push(r);
                let out = format!(
                    "HTTP/1.1 {status} X\r\n{extra}content-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{reply}",
                    reply.len()
                );
                let _ = s.write_all(out.as_bytes()).await;
            }
        });
        (url, log)
    }
}
