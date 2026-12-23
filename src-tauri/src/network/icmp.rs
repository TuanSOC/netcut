use std::net::Ipv4Addr;

use windows_sys::Win32::{
    Foundation::INVALID_HANDLE_VALUE,
    NetworkManagement::IpHelper::{IcmpCloseHandle, IcmpCreateFile, IcmpSendEcho, ICMP_ECHO_REPLY},
};

/// A successful echo reply.
#[derive(Debug, Clone, Copy)]
pub struct Echo {
    pub rtt_ms: u32,
    /// The reply packet's TTL. On a LAN it is within a hop or two of the
    /// sender's initial TTL, so it hints at the operating system.
    pub ttl: u8,
}

/// One echo request; round-trip time and TTL if `ip` itself replied.
/// Blocks for at most `timeout_ms`. Works without administrator rights.
pub fn ping(ip: Ipv4Addr, timeout_ms: u32) -> Option<Echo> {
    let payload = [0u8; 32];
    // Room for the reply header, the echoed payload and an ICMP error.
    let mut buf = [0u64; 32];
    // SAFETY: all pointers refer to live buffers of the sizes passed, and the
    // handle is closed on the only path after a successful open.
    unsafe {
        let h = IcmpCreateFile();
        if h == INVALID_HANDLE_VALUE {
            return None;
        }
        let dest = u32::from_ne_bytes(ip.octets());
        let n = IcmpSendEcho(
            h,
            dest,
            payload.as_ptr().cast(),
            payload.len() as u16,
            std::ptr::null(),
            buf.as_mut_ptr().cast(),
            std::mem::size_of_val(&buf) as u32,
            timeout_ms,
        );
        IcmpCloseHandle(h);
        let reply = &*buf.as_ptr().cast::<ICMP_ECHO_REPLY>();
        // A router's "unreachable" also counts as a reply, hence both checks.
        (n > 0 && reply.Status == 0 && reply.Address == dest)
            .then_some(Echo { rtt_ms: reply.RoundTripTime, ttl: reply.Options.Ttl })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loopback_replies_and_reserved_does_not() {
        assert!(ping(Ipv4Addr::LOCALHOST, 1000).is_some());
        assert!(ping(Ipv4Addr::new(192, 0, 2, 1), 200).is_none());
    }
}
