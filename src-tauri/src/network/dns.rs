use std::{net::Ipv4Addr, sync::Once};

use windows_sys::Win32::Networking::WinSock::{GetNameInfoW, WSAStartup, NI_NAMEREQD, SOCKADDR_IN, WSADATA};

use super::win;

/// Name of a host from whatever Windows resolves with (DNS, LLMNR, NetBIOS).
/// Blocking and possibly slow, so callers add their own timeout.
pub fn reverse_lookup(ip: Ipv4Addr) -> Option<String> {
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        let mut data = WSADATA::default();
        // SAFETY: valid out pointer. Winsock stays loaded for the process lifetime.
        unsafe { WSAStartup(0x0202, &mut data) };
    });
    let addr = win::sockaddr_in(ip);
    let mut host = [0u16; 256];
    // SAFETY: the address and buffer outlive the call and sizes match.
    let rc = unsafe {
        GetNameInfoW(
            (&raw const addr).cast(),
            std::mem::size_of::<SOCKADDR_IN>() as _,
            host.as_mut_ptr(),
            host.len() as u32,
            std::ptr::null_mut(),
            0,
            NI_NAMEREQD as i32,
        )
    };
    if rc != 0 {
        return None;
    }
    let len = host.iter().position(|&c| c == 0).unwrap_or(host.len());
    clean(&String::from_utf16_lossy(&host[..len]), ip)
}

/// Names come from other machines, so strip control characters and echoes of the address.
fn clean(raw: &str, ip: Ipv4Addr) -> Option<String> {
    let s: String = raw.trim_end_matches('.').chars().filter(|c| !c.is_control()).take(253).collect();
    let s = s.trim();
    (!s.is_empty() && s != ip.to_string()).then(|| s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_untrusted_names() {
        let ip = Ipv4Addr::new(192, 168, 1, 1);
        assert_eq!(clean("router.lan.", ip).as_deref(), Some("router.lan"));
        assert_eq!(clean("a\u{1b}[31mb", ip).as_deref(), Some("a[31mb"));
        assert_eq!(clean("192.168.1.1", ip), None);
        assert_eq!(clean("", ip), None);
    }
}
