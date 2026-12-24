//! Web-management banners. Many devices (routers, cameras, NAS, printers) expose
//! a web UI; its `Server` header and page title often name the product. Read-only
//! HTTP GET of the device's own management page.

use std::{net::Ipv4Addr, sync::Once, time::Duration};

use crate::models::HttpBanner;

const PORTS: &[u16] = &[80, 443, 8080, 8443];

/// Grabs banners from whichever of the device's web ports respond. Prefers the
/// ports Nmap already found open, falling back to the common set.
pub async fn probe(ip: Ipv4Addr, open_ports: &[u16]) -> Vec<HttpBanner> {
    let ports: Vec<u16> = PORTS.iter().copied().filter(|p| open_ports.is_empty() || open_ports.contains(p)).collect();
    let mut out = Vec::new();
    for port in ports {
        if let Some(b) = one(ip, port).await {
            out.push(b);
        }
    }
    out
}

async fn one(ip: Ipv4Addr, port: u16) -> Option<HttpBanner> {
    let scheme = if port == 443 || port == 8443 { "https" } else { "http" };
    let url = format!("{scheme}://{ip}:{port}/");
    install_crypto();
    let client = reqwest::Client::builder()
        .danger_accept_invalid_certs(true) // device certs are self-signed
        .timeout(Duration::from_secs(3))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .ok()?;
    let resp = client.get(&url).send().await.ok()?;
    let server = resp.headers().get("server").and_then(|v| v.to_str().ok()).map(clip);
    let body: String = resp.text().await.unwrap_or_default().chars().take(32_768).collect();
    let title = page_title(&body);
    (server.is_some() || title.is_some()).then_some(HttpBanner { port, server, title })
}

fn page_title(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let start = lower.find("<title")?;
    let gt = lower[start..].find('>')? + start + 1;
    let end = lower[gt..].find("</title>")? + gt;
    let text: String = html[gt..end].split_whitespace().collect::<Vec<_>>().join(" ");
    let text = clip(&text);
    (!text.is_empty()).then_some(text)
}

fn clip(s: &str) -> String {
    s.trim().chars().filter(|c| !c.is_control()).take(120).collect()
}

fn install_crypto() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let _ = provider.install_default();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pulls_the_title() {
        assert_eq!(page_title("<html><head><TITLE> RouterOS  </TITLE>").as_deref(), Some("RouterOS"));
        assert_eq!(page_title("<title>Multi\n  word  name</title>").as_deref(), Some("Multi word name"));
        assert_eq!(page_title("<p>no title here</p>"), None);
    }

    #[tokio::test]
    async fn no_server_means_no_banner() {
        // 192.0.2.0/24 is reserved for docs and never answers.
        assert!(probe(Ipv4Addr::new(192, 0, 2, 1), &[]).await.is_empty());
    }
}
