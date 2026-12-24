//! Web-management banners. Many devices (routers, cameras, NAS, printers) expose
//! a web UI; its `Server` header and page title often name the product. Read-only
//! HTTP GET of the device's own management page.

use std::net::Ipv4Addr;

use super::web;
use crate::models::HttpBanner;

const PORTS: &[u16] = &[80, 443, 8080, 8443];

/// Grabs banners from whichever of the device's web ports respond. Prefers the
/// ports Nmap already found open, falling back to the common set.
pub async fn probe(ip: Ipv4Addr, open_ports: &[u16]) -> Vec<HttpBanner> {
    let Some(client) = web::client() else { return vec![] };
    let mut tasks = tokio::task::JoinSet::new();
    for &port in PORTS.iter().filter(|p| open_ports.is_empty() || open_ports.contains(p)) {
        tasks.spawn(one(client.clone(), ip, port));
    }
    let mut out: Vec<HttpBanner> = tasks.join_all().await.into_iter().flatten().collect();
    out.sort_by_key(|b| b.port);
    out
}

async fn one(client: reqwest::Client, ip: Ipv4Addr, port: u16) -> Option<HttpBanner> {
    let scheme = if port == 443 || port == 8443 { "https" } else { "http" };
    let url = format!("{scheme}://{ip}:{port}/");
    let resp = client.get(&url).send().await.ok()?;
    let server = resp.headers().get("server").and_then(|v| v.to_str().ok()).map(clip);
    let body = web::read_capped(resp, 64 * 1024).await;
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
