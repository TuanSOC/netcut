use std::net::{Ipv4Addr, UdpSocket};

use crate::utils::error::{AppError, AppResult};

/// Builds a 102-byte WoL magic packet: 6×0xFF followed by the target MAC
/// repeated 16 times.
pub fn magic_packet(mac: [u8; 6]) -> [u8; 102] {
    let mut pkt = [0xFFu8; 102];
    for i in 0..16 {
        pkt[6 + i * 6..12 + i * 6].copy_from_slice(&mac);
    }
    pkt
}

/// Sends a WoL magic packet as a UDP broadcast on port 9.
pub fn send(mac: [u8; 6]) -> AppResult<()> {
    let socket = UdpSocket::bind("0.0.0.0:0").map_err(|e| AppError::WolSend(e.to_string()))?;
    socket.set_broadcast(true).map_err(|e| AppError::WolSend(e.to_string()))?;
    let pkt = magic_packet(mac);
    socket.send_to(&pkt, ("255.255.255.255", 9)).map_err(|e| AppError::WolSend(e.to_string()))?;
    Ok(())
}

/// Sends the magic packet then pings the target every second for up to
/// `timeout_secs`, returning whether the device came online.
pub async fn wake_and_verify(
    mac: [u8; 6],
    ip: Ipv4Addr,
    timeout_secs: u64,
) -> AppResult<WolResult> {
    send(mac)?;
    let start = tokio::time::Instant::now();
    let deadline = std::time::Duration::from_secs(timeout_secs);
    loop {
        if start.elapsed() > deadline {
            return Ok(WolResult { sent: true, came_online: false, elapsed_ms: None });
        }
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        let alive = tokio::task::spawn_blocking(move || {
            super::icmp::ping(ip, 800).is_some()
        })
        .await
        .unwrap_or(false);
        if alive {
            let ms = start.elapsed().as_millis() as u64;
            return Ok(WolResult { sent: true, came_online: true, elapsed_ms: Some(ms) });
        }
    }
}

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WolResult {
    pub sent: bool,
    pub came_online: bool,
    pub elapsed_ms: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn magic_packet_header() {
        let mac = [0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF];
        let pkt = magic_packet(mac);
        assert_eq!(pkt.len(), 102);
        assert!(pkt[..6].iter().all(|&b| b == 0xFF));
    }

    #[test]
    fn magic_packet_mac_repeated_16_times() {
        let mac = [0x11, 0x22, 0x33, 0x44, 0x55, 0x66];
        let pkt = magic_packet(mac);
        for i in 0..16 {
            assert_eq!(&pkt[6 + i * 6..12 + i * 6], &mac);
        }
    }

    #[test]
    fn different_macs_different_packets() {
        let a = magic_packet([0x01, 0x02, 0x03, 0x04, 0x05, 0x06]);
        let b = magic_packet([0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF]);
        assert_ne!(a, b);
    }
}
