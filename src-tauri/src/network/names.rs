//! Host names from mDNS (Bonjour) and NetBIOS, for devices that do not answer a
//! reverse DNS lookup. Both are ordinary queries to the device itself; they
//! read nothing but the name the device already advertises.

use std::{net::Ipv4Addr, time::Duration};

use tokio::{net::UdpSocket, time::timeout};

const MAX: usize = 253;

/// mDNS name of a host, asked by a unicast reverse-pointer query to UDP 5353.
pub async fn mdns_name(ip: Ipv4Addr) -> Option<String> {
    parse_ptr(&query(ip, 5353, &mdns_query(ip)).await?)
}

/// NetBIOS name, from a node-status (NBSTAT) query to UDP 137.
pub async fn netbios_name(ip: Ipv4Addr) -> Option<String> {
    parse_nbstat(&query(ip, 137, &nbstat_query()).await?)
}

/// Bonjour service types the device advertises (e.g. `_googlecast._tcp`), from a
/// unicast `_services._dns-sd._udp.local` PTR query. Hints at what the device is.
pub async fn mdns_services(ip: Ipv4Addr) -> Vec<String> {
    match query(ip, 5353, &service_enum_query()).await {
        Some(resp) => parse_service_ptrs(&resp),
        None => vec![],
    }
}

fn service_enum_query() -> Vec<u8> {
    let mut q = vec![0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for label in ["_services", "_dns-sd", "_udp", "local"] {
        q.push(label.len() as u8);
        q.extend_from_slice(label.as_bytes());
    }
    q.push(0);
    q.extend_from_slice(&[0x00, 0x0C]); // PTR
    q.extend_from_slice(&[0x80, 0x01]); // unicast reply, class IN
    q
}

fn parse_service_ptrs(buf: &[u8]) -> Vec<String> {
    let (Some(questions), Some(answers)) = (be16(buf, 4), be16(buf, 6)) else {
        return vec![];
    };
    let mut pos = 12;
    for _ in 0..questions {
        match read_name(buf, pos) {
            Some(r) => pos = r.1 + 4,
            None => return vec![],
        }
    }
    let mut out = Vec::new();
    for _ in 0..answers.min(64) {
        let Some(after) = read_name(buf, pos).map(|r| r.1) else { break };
        let (Some(rtype), Some(rdlen)) = (be16(buf, after), be16(buf, after + 8)) else { break };
        let rdata = after + 10;
        if rtype == 12 {
            if let Some((name, _)) = read_name(buf, rdata) {
                let svc = name.trim_end_matches(".local");
                if !svc.is_empty() && svc.starts_with('_') && !out.iter().any(|e| e == svc) && out.len() < 24 {
                    out.push(svc.to_string());
                }
            }
        }
        pos = rdata + rdlen;
    }
    out
}

async fn query(ip: Ipv4Addr, port: u16, payload: &[u8]) -> Option<Vec<u8>> {
    let sock = UdpSocket::bind("0.0.0.0:0").await.ok()?;
    sock.send_to(payload, (ip, port)).await.ok()?;
    let mut buf = vec![0u8; 2048];
    let n = timeout(Duration::from_millis(700), sock.recv_from(&mut buf)).await.ok()?.ok()?.0;
    buf.truncate(n);
    Some(buf)
}

fn be16(b: &[u8], at: usize) -> Option<usize> {
    Some(usize::from(u16::from_be_bytes([*b.get(at)?, *b.get(at + 1)?])))
}

/// Reads a DNS name, following at most a few compression pointers. Returns the
/// name and the offset just past the name in the record (not the pointer target).
fn read_name(buf: &[u8], start: usize) -> Option<(String, usize)> {
    let (mut pos, mut after, mut jumped, mut labels) = (start, start, false, vec![]);
    for _ in 0..128 {
        let len = *buf.get(pos)? as usize;
        if len & 0xC0 == 0xC0 {
            let target = ((len & 0x3F) << 8) | *buf.get(pos + 1)? as usize;
            if !jumped {
                after = pos + 2;
            }
            jumped = true;
            pos = target;
        } else if len == 0 {
            if !jumped {
                after = pos + 1;
            }
            return Some((labels.join("."), after));
        } else {
            pos += 1;
            labels.push(String::from_utf8_lossy(buf.get(pos..pos + len)?).into_owned());
            pos += len;
        }
    }
    None
}

fn mdns_query(ip: Ipv4Addr) -> Vec<u8> {
    let o = ip.octets();
    let name = format!("{}.{}.{}.{}.in-addr.arpa", o[3], o[2], o[1], o[0]);
    let mut q = vec![0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for label in name.split('.') {
        q.push(label.len() as u8);
        q.extend_from_slice(label.as_bytes());
    }
    q.push(0);
    q.extend_from_slice(&[0x00, 0x0C]); // PTR
    q.extend_from_slice(&[0x80, 0x01]); // unicast reply, class IN
    q
}

fn parse_ptr(buf: &[u8]) -> Option<String> {
    let (questions, answers) = (be16(buf, 4)?, be16(buf, 6)?);
    let mut pos = 12;
    for _ in 0..questions {
        pos = read_name(buf, pos)?.1 + 4;
    }
    for _ in 0..answers.min(32) {
        let rtype = be16(buf, read_name(buf, pos)?.1)?;
        pos = read_name(buf, pos)?.1;
        let rdlen = be16(buf, pos + 8)?;
        let rdata = pos + 10;
        if rtype == 12 {
            return clean(&read_name(buf, rdata)?.0, None);
        }
        pos = rdata + rdlen;
    }
    None
}

fn nbstat_query() -> Vec<u8> {
    let mut q = vec![0x9a, 0x9a, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    q.push(0x20);
    let mut name = [0u8; 16];
    name[0] = b'*';
    for b in name {
        q.push((b >> 4) + 0x41);
        q.push((b & 0x0F) + 0x41);
    }
    q.push(0);
    q.extend_from_slice(&[0x00, 0x21, 0x00, 0x01]); // NBSTAT, IN
    q
}

fn parse_nbstat(buf: &[u8]) -> Option<String> {
    let mut pos = read_name(buf, 12)?.1 + 4; // header, question name, qtype, qclass
    pos = read_name(buf, pos)?.1 + 8; // answer name, type, class, ttl
    pos += 2; // rdlength
    let count = (*buf.get(pos)? as usize).min(64);
    pos += 1;
    let mut fallback = None;
    for _ in 0..count {
        let entry = buf.get(pos..pos + 18)?;
        pos += 18;
        let (name, suffix, group) = (&entry[..15], entry[15], entry[16] & 0x80 != 0);
        if group {
            continue;
        }
        // 0x20 is the file-server name, 0x00 the workstation name.
        if let Some(clean) = clean(&String::from_utf8_lossy(name), Some(ip_hint())) {
            if suffix == 0x20 {
                return Some(clean);
            }
            if suffix == 0x00 {
                fallback.get_or_insert(clean);
            }
        }
    }
    fallback
}

// NetBIOS names are padded with spaces; keep them but trim.
fn ip_hint() -> Ipv4Addr {
    Ipv4Addr::UNSPECIFIED
}

/// Names come from the device itself, so strip control characters and refuse an
/// empty or address-shaped answer.
fn clean(raw: &str, _ip: Option<Ipv4Addr>) -> Option<String> {
    let s: String = raw
        .trim_end_matches(".local")
        .trim_end_matches('.')
        .chars()
        .filter(|c| !c.is_control() && *c != '\0')
        .take(MAX)
        .collect();
    let s = s.trim();
    (!s.is_empty() && s.parse::<Ipv4Addr>().is_err()).then(|| s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_compressed_names() {
        // "a.bc" at 12, then a pointer to it.
        let mut buf = vec![0u8; 12];
        buf.extend_from_slice(&[1, b'a', 2, b'b', b'c', 0]);
        buf.extend_from_slice(&[0xC0, 12]);
        assert_eq!(read_name(&buf, 12).unwrap(), ("a.bc".into(), 18));
        assert_eq!(read_name(&buf, 18).unwrap(), ("a.bc".into(), 20));
    }

    #[test]
    fn parses_an_mdns_ptr_answer() {
        let mut b = vec![0, 0, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 0]; // 0 questions, 1 answer
        b.extend_from_slice(&[1, b'x', 0]); // owner name "x."
        b.extend_from_slice(&[0x00, 0x0C, 0x00, 0x01, 0, 0, 0, 10]); // PTR, IN, ttl
        let rdata = [6, b'K', b'i', b't', b'c', b'h', b'n', 5, b'l', b'o', b'c', b'a', b'l', 0];
        b.extend_from_slice(&(rdata.len() as u16).to_be_bytes());
        b.extend_from_slice(&rdata);
        assert_eq!(parse_ptr(&b).as_deref(), Some("Kitchn"));
    }

    #[test]
    fn service_types_keep_their_transport() {
        let mut b = vec![0, 0, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 0]; // 0 questions, 1 answer
        b.extend_from_slice(&[1, b'x', 0]); // owner name
        b.extend_from_slice(&[0x00, 0x0C, 0x00, 0x01, 0, 0, 0, 10]); // PTR, IN, ttl
        let rdata = b"\x04_ipp\x04_tcp\x05local\x00";
        b.extend_from_slice(&(rdata.len() as u16).to_be_bytes());
        b.extend_from_slice(rdata);
        assert_eq!(parse_service_ptrs(&b), ["_ipp._tcp"]);
    }

    #[test]
    fn parses_a_netbios_node_status() {
        let mut b = vec![0x9a, 0x9a, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 0];
        b.push(0x20); // question name
        b.extend(std::iter::repeat_n(0x41u8, 32));
        b.push(0);
        b.extend_from_slice(&[0x00, 0x21, 0x00, 0x01]); // qtype, qclass
        b.extend_from_slice(&[0xC0, 0x0C]); // answer name, pointer to the question
        b.extend_from_slice(&[0x00, 0x21, 0x00, 0x01, 0, 0, 0, 0]); // type, class, ttl
        let mut names = vec![];
        let mut add = |s: &str, suffix: u8, flags: u8| {
            let mut n = [0x20u8; 15];
            n[..s.len()].copy_from_slice(s.as_bytes());
            names.extend_from_slice(&n);
            names.push(suffix);
            names.extend_from_slice(&[flags, 0]);
        };
        add("WORKGROUP", 0x00, 0x80); // group, ignored
        add("LAPTOP", 0x00, 0x00); // workstation
        add("LAPTOP", 0x20, 0x00); // file server, preferred
        let mut rdata = vec![3u8];
        rdata.extend_from_slice(&names);
        b.extend_from_slice(&(rdata.len() as u16).to_be_bytes());
        b.extend_from_slice(&rdata);
        assert_eq!(parse_nbstat(&b).as_deref(), Some("LAPTOP"));
    }

    #[test]
    fn rejects_junk_names() {
        assert_eq!(clean("router.local", None).as_deref(), Some("router"));
        assert_eq!(clean("  \u{1b}x  ", None).as_deref(), Some("x"));
        assert_eq!(clean("192.168.1.5", None), None);
        assert_eq!(clean("", None), None);
    }

    #[tokio::test]
    async fn query_times_out_without_a_reply() {
        assert!(query(Ipv4Addr::new(192, 0, 2, 1), 5353, b"x").await.is_none());
    }

    #[tokio::test]
    async fn query_reads_a_reply() {
        let server = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let port = server.local_addr().unwrap().port();
        tokio::spawn(async move {
            let mut b = [0u8; 64];
            let (_, from) = server.recv_from(&mut b).await.unwrap();
            server.send_to(b"pong", from).await.unwrap();
        });
        let sock = UdpSocket::bind("0.0.0.0:0").await.unwrap();
        sock.send_to(b"ping", (Ipv4Addr::LOCALHOST, port)).await.unwrap();
        let mut buf = [0u8; 64];
        let n = timeout(Duration::from_secs(1), sock.recv_from(&mut buf)).await.unwrap().unwrap().0;
        assert_eq!(&buf[..n], b"pong");
    }
}
