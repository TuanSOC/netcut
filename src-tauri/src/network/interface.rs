use std::net::IpAddr;

use windows_sys::Win32::{
    Foundation::{ERROR_BUFFER_OVERFLOW, ERROR_NO_DATA, ERROR_SUCCESS},
    NetworkManagement::IpHelper::{
        GetAdaptersAddresses, GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_MULTICAST,
        IP_ADAPTER_ADDRESSES_LH,
    },
    Networking::WinSock::{IpDadStateDuplicate, AF_UNSPEC},
};

use super::win;
use crate::{
    models::{InterfaceKind, IpAssignment, NetworkInterface},
    utils::{
        error::{AppError, AppResult},
        mac::MacAddr,
        subnet,
    },
};

/// All adapters except loopback, connected or not. Default-route adapter first.
pub fn list() -> AppResult<Vec<NetworkInterface>> {
    let flags = GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST;
    let mut size: u32 = 32 * 1024;
    // The table can grow between calls, so retry with the size Windows asks for.
    for _ in 0..5 {
        let mut buf = vec![0u64; (size as usize).div_ceil(8)];
        let head = buf.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        // SAFETY: `buf` is 8-byte aligned and `size` bytes long.
        let rc = unsafe { GetAdaptersAddresses(AF_UNSPEC as u32, flags, std::ptr::null(), head, &mut size) };
        match rc {
            // SAFETY: on success Windows wrote a linked list that lives in `buf`.
            ERROR_SUCCESS => return Ok(unsafe { collect(head) }),
            ERROR_NO_DATA => return Ok(vec![]),
            ERROR_BUFFER_OVERFLOW => continue,
            code => return Err(AppError::Windows { api: "GetAdaptersAddresses", code }),
        }
    }
    Err(AppError::Windows { api: "GetAdaptersAddresses", code: ERROR_BUFFER_OVERFLOW })
}

unsafe fn collect(mut p: *const IP_ADAPTER_ADDRESSES_LH) -> Vec<NetworkInterface> {
    let mut out = vec![];
    while let Some(a) = p.as_ref() {
        p = a.Next;
        let name = win::wide(a.FriendlyName);
        let description = win::wide(a.Description);
        let kind = classify(a.IfType, &format!("{name} {description}"));
        if kind == InterfaceKind::Loopback {
            continue;
        }

        let (mut ipv4, mut ipv6) = (vec![], vec![]);
        let mut u = a.FirstUnicastAddress;
        while let Some(x) = u.as_ref() {
            u = x.Next;
            let Some(ip) = win::sockaddr_ip(x.Address.lpSockaddr) else { continue };
            let prefix = x.OnLinkPrefixLength;
            let Ok(net) = ipnet::IpNet::new(ip, prefix) else { continue };
            let entry = IpAssignment {
                address: ip.to_string(),
                prefix,
                netmask: ip.is_ipv4().then(|| subnet::netmask(prefix)),
                cidr: net.trunc().to_string(),
                duplicate: x.DadState == IpDadStateDuplicate,
            };
            if ip.is_ipv4() {
                ipv4.push(entry)
            } else {
                ipv6.push(entry)
            }
        }

        let mut gateways = vec![];
        let mut g = a.FirstGatewayAddress;
        while let Some(x) = g.as_ref() {
            g = x.Next;
            gateways.extend(win::sockaddr_ip(x.Address.lpSockaddr).map(|i| i.to_string()));
        }
        let mut dns_servers = vec![];
        let mut d = a.FirstDnsServerAddress;
        while let Some(x) = d.as_ref() {
            d = x.Next;
            match win::sockaddr_ip(x.Address.lpSockaddr) {
                // fec0::/10 are placeholders Windows reports when no IPv6 DNS is set.
                Some(IpAddr::V6(v)) if v.segments()[0] & 0xffc0 == 0xfec0 => {}
                Some(i) => dns_servers.push(i.to_string()),
                None => {}
            }
        }

        let mac_len = (a.PhysicalAddressLength as usize).min(a.PhysicalAddress.len());
        let speed = a.TransmitLinkSpeed;
        let mut iface = NetworkInterface {
            id: std::ffi::CStr::from_ptr(a.AdapterName.cast()).to_string_lossy().into_owned(),
            index: a.Anonymous1.Anonymous.IfIndex,
            name,
            description,
            kind,
            up: a.OperStatus == 1,
            mac: MacAddr::from_slice(&a.PhysicalAddress[..mac_len]).map(|m| m.to_string()),
            ipv4,
            ipv6,
            gateways,
            dns_servers,
            link_speed_bps: (speed != 0 && speed != u64::MAX).then_some(speed),
            metric: a.Ipv4Metric,
            scan_cidr: None,
        };
        iface.scan_cidr = iface.primary_ipv4().map(|(_, n)| n.to_string());
        out.push(iface);
    }
    out.sort_by_key(|i| (!i.up, i.gateway_v4().is_none(), i.metric, i.index));
    out
}

fn classify(if_type: u32, text: &str) -> InterfaceKind {
    let t = text.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| t.contains(w));
    if if_type == 24 {
        InterfaceKind::Loopback
    } else if matches!(if_type, 23 | 131)
        || has(&["vpn", "tailscale", "wireguard", "wintun", "tap-windows", "zerotier", "openvpn"])
    {
        InterfaceKind::Vpn
    } else if has(&["vmware", "virtualbox", "hyper-v", "vethernet", "wi-fi direct", "virtual adapter"]) {
        InterfaceKind::Virtual
    } else {
        match if_type {
            6 => InterfaceKind::Ethernet,
            71 => InterfaceKind::Wifi,
            _ => InterfaceKind::Other,
        }
    }
}

/// The adapter to work with: the user's choice if it is connected, otherwise
/// the one carrying the default route, physical adapters before VPNs.
pub fn select<'a>(all: &'a [NetworkInterface], preferred: Option<&str>) -> Option<&'a NetworkInterface> {
    let usable = |i: &&NetworkInterface| i.up && i.primary_ipv4().is_some();
    if let Some(id) = preferred {
        return all.iter().filter(usable).find(|i| i.id == id);
    }
    all.iter().filter(usable).min_by_key(|i| {
        let link_local = i.primary_ipv4().is_some_and(|(ip, _)| ip.is_link_local());
        let rank = match i.kind {
            InterfaceKind::Ethernet | InterfaceKind::Wifi => 0,
            InterfaceKind::Other => 1,
            InterfaceKind::Virtual => 2,
            _ => 3,
        };
        (i.gateway_v4().is_none(), link_local, rank, i.metric)
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn iface(id: &str, kind: InterfaceKind, ip: &str, prefix: u8, gw: Option<&str>) -> NetworkInterface {
        let net: ipnet::Ipv4Net = format!("{ip}/{prefix}").parse().unwrap();
        NetworkInterface {
            id: id.into(),
            index: 1,
            name: id.into(),
            description: String::new(),
            kind,
            up: true,
            mac: Some("DC:F8:B9:00:00:01".into()),
            ipv4: vec![IpAssignment {
                address: ip.into(),
                prefix,
                netmask: None,
                cidr: net.trunc().to_string(),
                duplicate: false,
            }],
            ipv6: vec![],
            gateways: gw.map(String::from).into_iter().collect(),
            dns_servers: vec![],
            link_speed_bps: None,
            metric: 10,
            scan_cidr: None,
        }
    }

    #[test]
    fn no_network_selects_nothing() {
        assert!(select(&[], None).is_none());
        let down = NetworkInterface { up: false, ..iface("a", InterfaceKind::Wifi, "192.168.1.2", 24, None) };
        assert!(select(&[down], None).is_none());
    }

    #[test]
    fn prefers_physical_default_route_over_vpn_and_virtual() {
        let all = [
            NetworkInterface { metric: 1, ..iface("vpn", InterfaceKind::Vpn, "100.114.67.5", 32, Some("100.64.0.1")) },
            iface("vmnet", InterfaceKind::Virtual, "192.168.84.1", 24, None),
            iface("eth", InterfaceKind::Ethernet, "169.254.68.157", 16, None),
            iface("wifi", InterfaceKind::Wifi, "192.168.1.8", 24, Some("192.168.1.1")),
        ];
        assert_eq!(select(&all, None).unwrap().id, "wifi");
        assert_eq!(select(&all, Some("vmnet")).unwrap().id, "vmnet");
        assert!(select(&all, Some("gone")).is_none(), "a missing choice must not silently switch networks");
        assert_eq!(select(&all[..1], None).unwrap().id, "vpn", "a VPN is still usable when alone");
    }

    #[test]
    fn classifies_adapters() {
        assert_eq!(classify(6, "VMware Network Adapter VMnet8"), InterfaceKind::Virtual);
        assert_eq!(classify(53, "Tailscale Tunnel"), InterfaceKind::Vpn);
        assert_eq!(classify(71, "Wi-Fi Intel AX201"), InterfaceKind::Wifi);
        assert_eq!(classify(6, "Realtek PCIe GbE"), InterfaceKind::Ethernet);
    }

    #[test]
    fn reads_real_adapters() {
        for i in list().unwrap() {
            assert!(!i.id.is_empty());
            assert_ne!(i.kind, InterfaceKind::Loopback);
        }
    }
}
