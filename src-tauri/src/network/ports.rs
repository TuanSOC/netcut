//! A light TCP service scan of one host: a handful of well-known ports probed
//! with a plain connect. Only on networks the user chose to scan, and only when
//! the port-scan setting is on.

use std::{net::Ipv4Addr, time::Duration};

use futures::future::join_all;
use tokio::{net::TcpStream, time::timeout};

/// Ports with a strong identifying signal. The names are for display only.
pub const SERVICES: &[(u16, &str)] = &[
    (22, "SSH"),
    (53, "DNS"),
    (80, "HTTP"),
    (139, "NetBIOS"),
    (443, "HTTPS"),
    (445, "SMB"),
    (515, "LPD"),
    (548, "AFP"),
    (554, "RTSP"),
    (631, "IPP"),
    (1883, "MQTT"),
    (3389, "RDP"),
    (5000, "UPnP"),
    (5900, "VNC"),
    (8080, "HTTP"),
    (8443, "HTTPS"),
    (9100, "JetDirect"),
    (32400, "Plex"),
    (62078, "iPhone"),
];

/// Open ports among `SERVICES`, sorted. A connect that is refused or times out
/// counts as closed; the scan never holds a connection open.
pub async fn scan(ip: Ipv4Addr, timeout_ms: u32) -> Vec<u16> {
    // A closed port on the LAN refuses at once; a filtered one needs the wait.
    let wait = Duration::from_millis(u64::from(timeout_ms).clamp(300, 1200));
    let probes = SERVICES.iter().map(|(port, _)| async move {
        let open = matches!(timeout(wait, TcpStream::connect((ip, *port))).await, Ok(Ok(_)));
        open.then_some(*port)
    });
    let mut open: Vec<u16> = join_all(probes).await.into_iter().flatten().collect();
    open.sort_unstable();
    open
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn finds_an_open_port_and_ignores_closed_ones() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        // Answer on one of the scanned ports by forwarding the listener there is
        // not possible, so test the primitive directly on an ephemeral port.
        let wait = Duration::from_millis(500);
        assert!(matches!(timeout(wait, TcpStream::connect(("127.0.0.1", port))).await, Ok(Ok(_))));
        // Nothing listens on this reserved documentation address, so all closed.
        assert!(scan(Ipv4Addr::new(192, 0, 2, 1), 300).await.is_empty());
    }
}
