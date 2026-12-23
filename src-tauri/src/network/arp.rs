use std::net::{IpAddr, Ipv4Addr};

use windows_sys::Win32::{
    NetworkManagement::IpHelper::{FreeMibTable, GetIpNetTable2, ResolveIpNetEntry2, MIB_IPNET_ROW2, MIB_IPNET_TABLE2},
    Networking::WinSock::{NlnsIncomplete, NlnsUnreachable, AF_UNSPEC},
};

use super::win;
use crate::utils::{
    error::{AppError, AppResult},
    mac::MacAddr,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Neighbor {
    pub ip: IpAddr,
    pub mac: MacAddr,
    pub if_index: u32,
}

/// The Windows neighbour cache (ARP for IPv4, NDP for IPv6). Read-only: sends
/// nothing. Entries may be stale, so presence here does not prove a host is up.
pub fn neighbors() -> AppResult<Vec<Neighbor>> {
    let mut table: *mut MIB_IPNET_TABLE2 = std::ptr::null_mut();
    // SAFETY: Windows allocates the table; it is freed below exactly once.
    unsafe {
        let rc = GetIpNetTable2(AF_UNSPEC, &mut table);
        if rc == 1168 {
            return Ok(vec![]); // ERROR_NOT_FOUND: empty cache
        }
        if rc != 0 || table.is_null() {
            return Err(AppError::Windows { api: "GetIpNetTable2", code: rc });
        }
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
        let out = rows.iter().filter_map(|r| parse(r)).collect();
        FreeMibTable(table.cast());
        Ok(out)
    }
}

unsafe fn parse(r: &MIB_IPNET_ROW2) -> Option<Neighbor> {
    if r.State == NlnsUnreachable || r.State == NlnsIncomplete {
        return None;
    }
    let len = (r.PhysicalAddressLength as usize).min(r.PhysicalAddress.len());
    Some(Neighbor {
        ip: win::sockaddr_ip((&raw const r.Address).cast())?,
        mac: MacAddr::from_slice(&r.PhysicalAddress[..len])?,
        if_index: r.InterfaceIndex,
    })
}

/// Asks the network who owns `ip` with an ordinary ARP request, bypassing the
/// cache. Blocks for up to about three seconds when nobody answers.
pub fn resolve(ip: Ipv4Addr, if_index: u32) -> Option<MacAddr> {
    let mut row = MIB_IPNET_ROW2 { Address: win::sockaddr_inet(ip), InterfaceIndex: if_index, ..Default::default() };
    // SAFETY: `row` is a valid in/out structure; a null source is allowed.
    let rc = unsafe { ResolveIpNetEntry2(&mut row, std::ptr::null()) };
    if rc != 0 {
        return None;
    }
    let len = (row.PhysicalAddressLength as usize).min(row.PhysicalAddress.len());
    MacAddr::from_slice(&row.PhysicalAddress[..len])
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_real_cache() {
        let n = super::neighbors().unwrap();
        assert!(n.iter().all(|n| n.mac.0 != [0xff; 6]));
    }
}
