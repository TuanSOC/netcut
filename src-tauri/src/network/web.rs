//! The HTTP client used to read pages off LAN devices. The device on the other
//! end is untrusted, so redirects are off and bodies are read up to a limit.

use std::{sync::Once, time::Duration};

/// `reqwest` is built without a default TLS provider and panics when a client is
/// created before one is installed.
pub fn install_crypto() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let _ = provider.install_default();
    });
}

pub(super) fn client() -> Option<reqwest::Client> {
    install_crypto();
    reqwest::Client::builder()
        .danger_accept_invalid_certs(true) // device certs are self-signed
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .timeout(Duration::from_secs(3))
        .build()
        .ok()
}

/// Reads at most `max` bytes of the body and drops the connection after that.
/// Keeps whatever arrived if the device stalls part-way.
pub(super) async fn read_capped(mut resp: reqwest::Response, max: usize) -> String {
    let mut body = Vec::new();
    while body.len() < max {
        let Ok(Some(chunk)) = resp.chunk().await else { break };
        body.extend_from_slice(&chunk[..chunk.len().min(max - body.len())]);
    }
    String::from_utf8_lossy(&body).into_owned()
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    /// Serves `head` and then `body` over and over until the client hangs up.
    pub async fn endless_server(head: &'static str, body: &'static [u8]) -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut s, _) = listener.accept().await.unwrap();
            let _ = s.read(&mut [0u8; 1024]).await;
            let _ = s.write_all(head.as_bytes()).await;
            while s.write_all(body).await.is_ok() {}
        });
        port
    }

    #[tokio::test]
    async fn an_endless_body_is_cut_at_the_limit() {
        let port = endless_server("HTTP/1.1 200 OK\r\n\r\n", &[b'a'; 4096]).await;
        let resp = client().unwrap().get(format!("http://127.0.0.1:{port}/")).send().await.unwrap();
        assert_eq!(read_capped(resp, 10_000).await.len(), 10_000);
    }
}
