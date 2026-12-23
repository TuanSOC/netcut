//! Conversions between Windows socket structures and std types.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6, SOCKADDR, SOCKADDR_IN, SOCKADDR_IN6, SOCKADDR_INET};

/// # Safety
/// `sa` must be null or point to a socket address valid for its family.
pub unsafe fn sockaddr_ip(sa: *const SOCKADDR) -> Option<IpAddr> {
    if sa.is_null() {
        return None;
    }
    match (*sa).sa_family {
        AF_INET => {
            let v4 = &*sa.cast::<SOCKADDR_IN>();
            Some(Ipv4Addr::from(v4.sin_addr.S_un.S_addr.to_ne_bytes()).into())
        }
        AF_INET6 => {
            let v6 = &*sa.cast::<SOCKADDR_IN6>();
            Some(Ipv6Addr::from(v6.sin6_addr.u.Byte).into())
        }
        _ => None,
    }
}

pub fn sockaddr_in(ip: Ipv4Addr) -> SOCKADDR_IN {
    let mut a = SOCKADDR_IN { sin_family: AF_INET, ..Default::default() };
    a.sin_addr.S_un.S_addr = u32::from_ne_bytes(ip.octets());
    a
}

pub fn sockaddr_inet(ip: Ipv4Addr) -> SOCKADDR_INET {
    SOCKADDR_INET { Ipv4: sockaddr_in(ip) }
}

/// # Safety
/// `p` must be null or a NUL-terminated UTF-16 string.
pub unsafe fn wide(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    let len = (0..).take_while(|&i| *p.add(i) != 0).count();
    String::from_utf16_lossy(std::slice::from_raw_parts(p, len))
}
