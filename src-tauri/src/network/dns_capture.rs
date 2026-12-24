use crate::utils::mac::MacAddr;
use std::{
    ffi::{c_char, c_int, c_void, CStr, CString, OsStr},
    net::Ipv4Addr,
    os::windows::ffi::OsStrExt,
    path::PathBuf,
    sync::OnceLock,
};

use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

type PcapHandle = *mut c_void;

#[repr(C)]
struct PcapPkthdr {
    tv_sec: i64,
    tv_usec: i64,
    caplen: u32,
    len: u32,
}

#[repr(C)]
struct BpfProgram {
    bf_len: u32,
    bf_insns: *mut c_void,
}

type OpenLive = unsafe extern "system" fn(*const c_char, c_int, c_int, c_int, *mut c_char) -> PcapHandle;
type Close = unsafe extern "system" fn(PcapHandle);
type NextEx = unsafe extern "system" fn(PcapHandle, *mut *mut PcapPkthdr, *mut *const u8) -> c_int;
type Compile = unsafe extern "system" fn(PcapHandle, *mut BpfProgram, *const c_char, c_int, u32) -> c_int;
type SetFilter = unsafe extern "system" fn(PcapHandle, *mut BpfProgram) -> c_int;
type FreeCode = unsafe extern "system" fn(*mut BpfProgram);
type Breakloop = unsafe extern "system" fn(PcapHandle);

struct CaptureApi {
    open: OpenLive,
    close: Close,
    next_ex: NextEx,
    compile: Compile,
    setfilter: SetFilter,
    freecode: FreeCode,
    breakloop: Breakloop,
}

unsafe impl Send for CaptureApi {}
unsafe impl Sync for CaptureApi {}

fn capture_api() -> Option<&'static CaptureApi> {
    static API: OnceLock<Option<CaptureApi>> = OnceLock::new();
    API.get_or_init(|| unsafe { load_capture_api() }).as_ref()
}

unsafe fn load_capture_api() -> Option<CaptureApi> {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| OsStr::new("C:\\Windows").to_os_string());
    let module = ["System32\\Npcap\\wpcap.dll", "System32\\wpcap.dll"].into_iter().find_map(|rel| {
        let path: PathBuf = PathBuf::from(&root).join(rel);
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let h = LoadLibraryW(wide.as_ptr());
        (!h.is_null()).then_some(h)
    })?;
    let sym = |name: &'static [u8]| GetProcAddress(module, name.as_ptr().cast());
    macro_rules! get {
        ($name:literal, $t:ty) => {
            std::mem::transmute::<unsafe extern "system" fn() -> isize, $t>(sym(concat!($name, "\0").as_bytes())?)
        };
    }
    Some(CaptureApi {
        open: get!("pcap_open_live", OpenLive),
        close: get!("pcap_close", Close),
        next_ex: get!("pcap_next_ex", NextEx),
        compile: get!("pcap_compile", Compile),
        setfilter: get!("pcap_setfilter", SetFilter),
        freecode: get!("pcap_freecode", FreeCode),
        breakloop: get!("pcap_breakloop", Breakloop),
    })
}

pub struct DnsCaptureHandle {
    api: &'static CaptureApi,
    handle: PcapHandle,
}

unsafe impl Send for DnsCaptureHandle {}
unsafe impl Sync for DnsCaptureHandle {}

impl DnsCaptureHandle {
    pub fn stop(&self) {
        unsafe { (self.api.breakloop)(self.handle) };
    }
}

impl Drop for DnsCaptureHandle {
    fn drop(&mut self) {
        unsafe { (self.api.close)(self.handle) };
    }
}

#[derive(Debug, Clone)]
pub struct DnsEvent {
    pub src_mac: Option<MacAddr>,
    pub src_ip: Ipv4Addr,
    pub domain: String,
    pub query_type: String,
}

pub fn open_dns_capture(pcap_device: &str) -> Result<DnsCaptureHandle, String> {
    let api = capture_api().ok_or("Npcap not installed")?;
    let cname = CString::new(pcap_device).map_err(|e| e.to_string())?;
    let mut errbuf = [0 as c_char; 256];
    let handle = unsafe { (api.open)(cname.as_ptr(), 512, 1, 500, errbuf.as_mut_ptr()) };
    if handle.is_null() {
        let text = unsafe { CStr::from_ptr(errbuf.as_ptr()) }.to_string_lossy().into_owned();
        return Err(text);
    }

    // Set BPF filter for DNS (UDP port 53)
    let filter_str = CString::new("udp port 53").unwrap();
    let mut bpf = BpfProgram { bf_len: 0, bf_insns: std::ptr::null_mut() };
    unsafe {
        if (api.compile)(handle, &mut bpf, filter_str.as_ptr(), 1, 0xFFFFFFFF) != 0 {
            (api.close)(handle);
            return Err("failed to compile BPF filter".into());
        }
        if (api.setfilter)(handle, &mut bpf) != 0 {
            (api.freecode)(&mut bpf);
            (api.close)(handle);
            return Err("failed to set BPF filter".into());
        }
        (api.freecode)(&mut bpf);
    }

    Ok(DnsCaptureHandle { api, handle })
}

/// Read next DNS query packet. Returns None on timeout, Err on error/breakloop.
pub fn next_dns_event(cap: &DnsCaptureHandle) -> Result<Option<DnsEvent>, String> {
    let mut hdr: *mut PcapPkthdr = std::ptr::null_mut();
    let mut data: *const u8 = std::ptr::null();
    let rc = unsafe { (cap.api.next_ex)(cap.handle, &mut hdr, &mut data) };
    match rc {
        1 => {
            let hdr = unsafe { &*hdr };
            let len = hdr.caplen as usize;
            if len < 14 + 20 + 8 + 12 {
                return Ok(None); // too short
            }
            let pkt = unsafe { std::slice::from_raw_parts(data, len) };
            parse_dns_from_ethernet(pkt)
        }
        0 => Ok(None),  // timeout
        -2 => Err("breakloop".into()),
        _ => Err("capture error".into()),
    }
}

fn parse_dns_from_ethernet(pkt: &[u8]) -> Result<Option<DnsEvent>, String> {
    // Ethernet header: 14 bytes
    let ethertype = u16::from_be_bytes([pkt[12], pkt[13]]);
    if ethertype != 0x0800 {
        return Ok(None); // not IPv4
    }

    let src_mac = MacAddr::from_slice(&pkt[6..12]);

    // IPv4 header
    let ip_start = 14;
    let ihl = ((pkt[ip_start] & 0x0F) as usize) * 4;
    if ip_start + ihl + 8 > pkt.len() {
        return Ok(None);
    }
    let protocol = pkt[ip_start + 9];
    if protocol != 17 {
        return Ok(None); // not UDP
    }
    let src_ip = Ipv4Addr::new(
        pkt[ip_start + 12], pkt[ip_start + 13],
        pkt[ip_start + 14], pkt[ip_start + 15],
    );

    // UDP header
    let udp_start = ip_start + ihl;
    let dst_port = u16::from_be_bytes([pkt[udp_start + 2], pkt[udp_start + 3]]);
    if dst_port != 53 {
        return Ok(None); // only outgoing DNS queries (dst port 53)
    }

    // DNS payload
    let dns_start = udp_start + 8;
    if dns_start + 12 > pkt.len() {
        return Ok(None);
    }
    let flags = u16::from_be_bytes([pkt[dns_start + 2], pkt[dns_start + 3]]);
    let is_query = (flags >> 15) == 0;
    if !is_query {
        return Ok(None); // skip responses
    }
    let qdcount = u16::from_be_bytes([pkt[dns_start + 4], pkt[dns_start + 5]]);
    if qdcount == 0 {
        return Ok(None);
    }

    // Parse first question
    let mut pos = dns_start + 12;
    let mut domain_parts: Vec<String> = Vec::new();
    loop {
        if pos >= pkt.len() {
            return Ok(None);
        }
        let label_len = pkt[pos] as usize;
        if label_len == 0 {
            pos += 1;
            break;
        }
        if label_len >= 0xC0 {
            return Ok(None); // compressed label, skip
        }
        pos += 1;
        if pos + label_len > pkt.len() {
            return Ok(None);
        }
        let label = String::from_utf8_lossy(&pkt[pos..pos + label_len]).to_string();
        domain_parts.push(label);
        pos += label_len;
    }
    if domain_parts.is_empty() || pos + 4 > pkt.len() {
        return Ok(None);
    }
    let qtype = u16::from_be_bytes([pkt[pos], pkt[pos + 1]]);
    let query_type = match qtype {
        1 => "A",
        28 => "AAAA",
        5 => "CNAME",
        15 => "MX",
        2 => "NS",
        12 => "PTR",
        16 => "TXT",
        33 => "SRV",
        65 => "HTTPS",
        _ => "OTHER",
    };

    let domain = domain_parts.join(".").to_lowercase();
    if domain.is_empty() || domain.len() > 253 {
        return Ok(None);
    }

    Ok(Some(DnsEvent { src_mac, src_ip, domain, query_type: query_type.into() }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_dns_query_packet() {
        // Minimal synthetic Ethernet + IPv4 + UDP + DNS query for "example.com" type A
        let mut pkt = vec![0u8; 14 + 20 + 8 + 12 + 13 + 4];
        // Ethernet
        pkt[6..12].copy_from_slice(&[0x02, 0x11, 0x22, 0x33, 0x44, 0x01]); // src MAC
        pkt[12] = 0x08; pkt[13] = 0x00; // IPv4
        // IPv4
        pkt[14] = 0x45; // version + IHL
        pkt[14 + 9] = 17; // UDP
        pkt[14 + 12] = 192; pkt[14 + 13] = 168; pkt[14 + 14] = 1; pkt[14 + 15] = 100; // src IP
        // UDP
        let udp = 34;
        pkt[udp + 2] = 0; pkt[udp + 3] = 53; // dst port 53
        // DNS header
        let dns = 42;
        pkt[dns + 2] = 0x00; pkt[dns + 3] = 0x00; // flags: query
        pkt[dns + 4] = 0; pkt[dns + 5] = 1; // qdcount = 1
        // Question: example.com
        let q = dns + 12;
        pkt[q] = 7; // "example"
        pkt[q+1..q+8].copy_from_slice(b"example");
        pkt[q+8] = 3; // "com"
        pkt[q+9..q+12].copy_from_slice(b"com");
        pkt[q+12] = 0; // root
        // Type A (1), class IN
        pkt[q+13] = 0; pkt[q+14] = 1;
        pkt[q+15] = 0; pkt[q+16] = 1;

        let result = parse_dns_from_ethernet(&pkt).unwrap();
        assert!(result.is_some());
        let ev = result.unwrap();
        assert_eq!(ev.src_mac.unwrap().to_string(), "02:11:22:33:44:01");
        assert_eq!(ev.src_ip, Ipv4Addr::new(192, 168, 1, 100));
        assert_eq!(ev.domain, "example.com");
        assert_eq!(ev.query_type, "A");
    }
}
