use std::net::Ipv4Addr;

use ipnet::Ipv4Net;

use super::error::{AppError, AppResult};

/// Largest range a single scan may cover (a /20).
pub const MAX_HOSTS: u64 = 4096;

/// Ranges that can only be local: RFC 1918, link-local and RFC 6598 (used by
/// carrier NAT and by VPNs such as Tailscale).
fn private_ranges() -> [Ipv4Net; 5] {
    let n = |a, b, c, d, p| Ipv4Net::new_assert(Ipv4Addr::new(a, b, c, d), p);
    [n(10, 0, 0, 0, 8), n(172, 16, 0, 0, 12), n(192, 168, 0, 0, 16), n(169, 254, 0, 0, 16), n(100, 64, 0, 0, 10)]
}

/// Parses user input. A bare address means that single host.
pub fn parse_cidr(input: &str) -> AppResult<Ipv4Net> {
    let s = input.trim();
    let net = if s.contains('/') { s.parse::<Ipv4Net>().ok() } else { s.parse::<Ipv4Addr>().ok().map(Ipv4Net::from) }
        .ok_or_else(|| AppError::InvalidCidr(s.chars().take(64).collect()))?
        .trunc();
    if !private_ranges().iter().any(|r| r.contains(&net)) {
        return Err(AppError::PublicRange(net.to_string()));
    }
    let hosts = host_count(&net);
    if hosts > MAX_HOSTS {
        return Err(AppError::RangeTooLarge { hosts, limit: MAX_HOSTS });
    }
    Ok(net)
}

pub fn host_count(net: &Ipv4Net) -> u64 {
    let size = 1u64 << (32 - net.prefix_len());
    if net.prefix_len() >= 31 {
        size
    } else {
        size - 2
    }
}

/// Usable addresses: excludes network and broadcast except on /31 and /32.
pub fn hosts(net: &Ipv4Net) -> Vec<Ipv4Addr> {
    net.hosts().collect()
}

/// Subnet to scan for an interface address. Very large subnets are narrowed to
/// the /24 around this computer instead of flooding tens of thousands of hosts.
pub fn scan_net(ip: Ipv4Addr, prefix: u8) -> Option<Ipv4Net> {
    let net = Ipv4Net::new(ip, prefix).ok()?.trunc();
    if host_count(&net) > MAX_HOSTS {
        return Some(Ipv4Net::new_assert(ip, 24).trunc());
    }
    Some(net)
}

pub fn netmask(prefix: u8) -> String {
    Ipv4Net::new(Ipv4Addr::UNSPECIFIED, prefix).map(|n| n.netmask().to_string()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_to_network_address() {
        assert_eq!(parse_cidr(" 192.168.1.77/24 ").unwrap().to_string(), "192.168.1.0/24");
        assert_eq!(parse_cidr("10.0.0.5").unwrap().to_string(), "10.0.0.5/32");
    }

    #[test]
    fn rejects_bad_input() {
        for bad in ["", "abc", "192.168.1.0/33", "192.168.1/24", "1.2.3.4/24; calc", "fe80::1/64"] {
            assert_eq!(parse_cidr(bad).unwrap_err().code(), "invalid_cidr", "{bad}");
        }
    }

    #[test]
    fn rejects_public_and_oversized() {
        assert_eq!(parse_cidr("8.8.8.0/24").unwrap_err().code(), "public_range");
        assert_eq!(parse_cidr("0.0.0.0/0").unwrap_err().code(), "public_range");
        // Starts private but extends beyond 172.16/12.
        assert_eq!(parse_cidr("172.16.0.0/11").unwrap_err().code(), "public_range");
        assert_eq!(parse_cidr("10.0.0.0/16").unwrap_err().code(), "range_too_large");
        assert!(parse_cidr("10.0.0.0/20").is_ok());
    }

    #[test]
    fn host_lists() {
        let h = |s: &str| hosts(&s.parse().unwrap());
        assert_eq!(h("192.168.1.0/24").len(), 254);
        assert_eq!(h("192.168.1.0/30"), ["192.168.1.1", "192.168.1.2"].map(|s| s.parse::<Ipv4Addr>().unwrap()));
        assert_eq!(h("192.168.1.0/31").len(), 2);
        assert_eq!(h("192.168.1.9/32").len(), 1);
        for p in 20..=32 {
            let n = Ipv4Net::new_assert(Ipv4Addr::new(10, 0, 0, 0), p);
            assert_eq!(hosts(&n).len() as u64, host_count(&n), "/{p}");
        }
    }

    #[test]
    fn narrows_huge_interface_subnets() {
        let ip = Ipv4Addr::new(169, 254, 68, 157);
        assert_eq!(scan_net(ip, 16).unwrap().to_string(), "169.254.68.0/24");
        assert_eq!(scan_net(Ipv4Addr::new(192, 168, 1, 8), 24).unwrap().to_string(), "192.168.1.0/24");
        assert_eq!(netmask(20), "255.255.240.0");
    }
}
