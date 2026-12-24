//! UPnP device facts over SSDP. A unicast M-SEARCH to the device's port 1900
//! returns a description URL; that XML carries the friendly name, manufacturer
//! and model. Read-only: the device publishes all of this for any client.

use std::{net::Ipv4Addr, time::Duration};

use tokio::{net::UdpSocket, time::timeout};

use super::web;
use crate::models::SsdpInfo;

const SEARCH: &[u8] = b"M-SEARCH * HTTP/1.1\r\n\
HOST: 239.255.255.250:1900\r\n\
MAN: \"ssdp:discover\"\r\n\
MX: 1\r\n\
ST: ssdp:all\r\n\r\n";

/// Asks one device for its UPnP description. `None` when it does not speak SSDP.
pub async fn probe(ip: Ipv4Addr) -> Option<SsdpInfo> {
    let (server, location) = search(ip).await?;
    let mut info = SsdpInfo { server, ..Default::default() };
    if let Some(url) = location {
        if let Some(xml) = fetch(ip, &url).await {
            apply_description(&mut info, &xml);
        }
    }
    // Nothing useful: do not record an empty row.
    (info.server.is_some() || info.friendly_name.is_some() || info.model_name.is_some()).then_some(info)
}

async fn search(ip: Ipv4Addr) -> Option<(Option<String>, Option<String>)> {
    let sock = UdpSocket::bind("0.0.0.0:0").await.ok()?;
    sock.send_to(SEARCH, (ip, 1900)).await.ok()?;
    let mut buf = vec![0u8; 2048];
    let n = timeout(Duration::from_millis(900), sock.recv_from(&mut buf)).await.ok()?.ok()?.0;
    let text = String::from_utf8_lossy(&buf[..n]);
    Some((header(&text, "server"), header(&text, "location")))
}

fn header(resp: &str, name: &str) -> Option<String> {
    resp.lines()
        .find_map(|l| l.split_once(':').filter(|(k, _)| k.trim().eq_ignore_ascii_case(name)).map(|(_, v)| v.trim()))
        .filter(|v| !v.is_empty())
        .map(str::to_string)
}

async fn fetch(ip: Ipv4Addr, url: &str) -> Option<String> {
    let url = own_url(ip, url)?;
    let resp = web::client()?.get(url).send().await.ok()?;
    Some(web::read_capped(resp, 64 * 1024).await)
}

/// The device picks this URL, so only follow it back to the device itself;
/// otherwise it could aim our request at any other host.
fn own_url(ip: Ipv4Addr, url: &str) -> Option<reqwest::Url> {
    let url = reqwest::Url::parse(url).ok()?;
    (url.scheme() == "http" && url.host_str() == Some(ip.to_string().as_str())).then_some(url)
}

fn apply_description(info: &mut SsdpInfo, xml: &str) {
    info.device_type = tag(xml, "deviceType");
    info.friendly_name = tag(xml, "friendlyName");
    info.manufacturer = tag(xml, "manufacturer");
    info.model_name = tag(xml, "modelName");
    info.model_number = tag(xml, "modelNumber");
}

/// First `<name>…</name>` value, trimmed. Enough for well-formed UPnP XML.
fn tag(xml: &str, name: &str) -> Option<String> {
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)? + start;
    let v: String = xml[start..end].trim().chars().filter(|c| !c.is_control()).take(120).collect();
    (!v.is_empty()).then_some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_headers_case_insensitively() {
        let resp = "HTTP/1.1 200 OK\r\nLOCATION: http://10.0.0.5:80/desc.xml\r\nSERVER: Linux/3 UPnP/1.0 Sonos/1\r\n\r\n";
        assert_eq!(header(resp, "location").as_deref(), Some("http://10.0.0.5:80/desc.xml"));
        assert_eq!(header(resp, "server").as_deref(), Some("Linux/3 UPnP/1.0 Sonos/1"));
        assert_eq!(header(resp, "missing"), None);
    }

    #[test]
    fn only_follows_urls_on_the_device() {
        let ip = Ipv4Addr::new(10, 0, 0, 5);
        assert!(own_url(ip, "http://10.0.0.5:49152/desc.xml").is_some());
        for bad in [
            "http://10.0.0.6/desc.xml",
            "http://169.254.169.254/latest",
            "http://10.0.0.5@10.0.0.6/",
            "http://10.0.0.5.example.com/",
            "https://10.0.0.5/desc.xml",
            "file:///etc/passwd",
            "not a url",
        ] {
            assert!(own_url(ip, bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn extracts_model_from_description() {
        let xml = "<root><device><deviceType>urn:schemas:device:MediaRenderer:1</deviceType>\
            <friendlyName>Living Room</friendlyName><manufacturer>Sonos, Inc.</manufacturer>\
            <modelName>One</modelName><modelNumber>S13</modelNumber></device></root>";
        let mut info = SsdpInfo::default();
        apply_description(&mut info, xml);
        assert_eq!(info.friendly_name.as_deref(), Some("Living Room"));
        assert_eq!(info.manufacturer.as_deref(), Some("Sonos, Inc."));
        assert_eq!(info.model_name.as_deref(), Some("One"));
        assert_eq!(info.model_number.as_deref(), Some("S13"));
    }
}
