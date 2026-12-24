//! SNMPv2c read of a few standard system values (RFC 1213) with the community
//! "public". Managed printers, switches and access points answer; most consumer
//! devices do not. Read-only GET of sysDescr, sysName and sysUpTime.

use std::{net::Ipv4Addr, time::Duration};

use tokio::{net::UdpSocket, time::timeout};

use crate::models::SnmpInfo;

const SYS_DESCR: &[u32] = &[1, 3, 6, 1, 2, 1, 1, 1, 0];
const SYS_UPTIME: &[u32] = &[1, 3, 6, 1, 2, 1, 1, 3, 0];
const SYS_NAME: &[u32] = &[1, 3, 6, 1, 2, 1, 1, 5, 0];

/// Queries one device. `None` when it does not answer SNMP with "public".
pub async fn probe(ip: Ipv4Addr) -> Option<SnmpInfo> {
    let req = build_get(0x4C_41_4E, &[SYS_DESCR, SYS_UPTIME, SYS_NAME]);
    let sock = UdpSocket::bind("0.0.0.0:0").await.ok()?;
    sock.send_to(&req, (ip, 161)).await.ok()?;
    let mut buf = vec![0u8; 4096];
    let n = timeout(Duration::from_millis(800), sock.recv_from(&mut buf)).await.ok()?.ok()?.0;
    let vars = parse_response(&buf[..n])?;
    let find = |oid: &[u32]| vars.iter().find(|(o, _)| o == oid).map(|(_, v)| v.clone());
    let info = SnmpInfo {
        sys_descr: find(SYS_DESCR).and_then(|v| v.into_string()),
        sys_name: find(SYS_NAME).and_then(|v| v.into_string()),
        uptime: find(SYS_UPTIME).map(|v| v.into_uptime()),
    };
    (info.sys_descr.is_some() || info.sys_name.is_some() || info.uptime.is_some()).then_some(info)
}

// --- BER encoding (requests are small; lengths stay in one byte) ---

fn len_prefixed(tag: u8, body: Vec<u8>) -> Vec<u8> {
    let mut out = vec![tag];
    encode_len(&mut out, body.len());
    out.extend(body);
    out
}

fn encode_len(out: &mut Vec<u8>, len: usize) {
    if len < 0x80 {
        out.push(len as u8);
    } else {
        let bytes = len.to_be_bytes();
        let start = bytes.iter().position(|&b| b != 0).unwrap_or(bytes.len() - 1);
        out.push(0x80 | (bytes.len() - start) as u8);
        out.extend_from_slice(&bytes[start..]);
    }
}

fn encode_int(v: i64) -> Vec<u8> {
    let be = v.to_be_bytes();
    let mut body: Vec<u8> = be.iter().copied().skip_while(|&b| b == 0).collect();
    if body.is_empty() {
        body.push(0); // the value zero
    } else if body[0] & 0x80 != 0 {
        body.insert(0, 0); // keep it positive
    }
    len_prefixed(0x02, body)
}

fn encode_oid(arcs: &[u32]) -> Vec<u8> {
    let mut body = vec![(arcs[0] * 40 + arcs[1]) as u8];
    for &arc in &arcs[2..] {
        let mut stack = vec![(arc & 0x7F) as u8];
        let mut a = arc >> 7;
        while a > 0 {
            stack.push((a & 0x7F) as u8 | 0x80);
            a >>= 7;
        }
        stack.reverse();
        body.extend(stack);
    }
    len_prefixed(0x06, body)
}

fn build_get(request_id: i64, oids: &[&[u32]]) -> Vec<u8> {
    let mut varbinds = Vec::new();
    for oid in oids {
        let mut vb = encode_oid(oid);
        vb.extend(len_prefixed(0x05, vec![])); // NULL value
        varbinds.extend(len_prefixed(0x30, vb));
    }
    let mut pdu = encode_int(request_id);
    pdu.extend(encode_int(0)); // error-status
    pdu.extend(encode_int(0)); // error-index
    pdu.extend(len_prefixed(0x30, varbinds));
    let mut msg = encode_int(1); // version 2c
    msg.extend(len_prefixed(0x04, b"public".to_vec())); // community
    msg.extend(len_prefixed(0xA0, pdu)); // GetRequest PDU
    len_prefixed(0x30, msg)
}

// --- BER decoding of the response varbinds ---

#[derive(Debug, Clone, PartialEq)]
enum Value {
    Str(Vec<u8>),
    Uint(u64),
    Other,
}

impl Value {
    fn into_string(self) -> Option<String> {
        match self {
            Value::Str(b) => {
                let s: String = String::from_utf8_lossy(&b).chars().filter(|c| !c.is_control() || *c == ' ').collect();
                let s = s.trim().to_string();
                (!s.is_empty()).then_some(s)
            }
            _ => None,
        }
    }

    fn into_uptime(self) -> String {
        let ticks = match self {
            Value::Uint(t) => t,
            _ => 0,
        };
        let secs = ticks / 100;
        let (d, h, m) = (secs / 86400, (secs % 86400) / 3600, (secs % 3600) / 60);
        format!("{d}d {h}h {m}m")
    }
}

fn read_tlv(buf: &[u8], pos: &mut usize) -> Option<(u8, usize, usize)> {
    let tag = *buf.get(*pos)?;
    let mut len = *buf.get(*pos + 1)? as usize;
    let mut start = *pos + 2;
    if len & 0x80 != 0 {
        let count = len & 0x7F;
        // Four bytes already exceed any datagram; more would overflow `len`.
        if count > 4 {
            return None;
        }
        len = 0;
        for i in 0..count {
            len = (len << 8) | *buf.get(*pos + 2 + i)? as usize;
        }
        start = *pos + 2 + count;
    }
    let end = start.checked_add(len).filter(|&end| end <= buf.len())?;
    *pos = end;
    Some((tag, start, len))
}

fn parse_response(buf: &[u8]) -> Option<Vec<(Vec<u32>, Value)>> {
    let mut p = 0;
    let (_, s, _) = read_tlv(buf, &mut p)?; // outer SEQUENCE
    let mut p = s;
    read_tlv(buf, &mut p)?; // version
    read_tlv(buf, &mut p)?; // community
    let (_, ps, _) = read_tlv(buf, &mut p)?; // response PDU (0xA2)
    let mut p = ps;
    read_tlv(buf, &mut p)?; // request-id
    read_tlv(buf, &mut p)?; // error-status
    read_tlv(buf, &mut p)?; // error-index
    let (_, vs, vl) = read_tlv(buf, &mut p)?; // varbind list SEQUENCE
    let end = vs + vl;
    let mut p = vs;
    let mut out = Vec::new();
    while p < end {
        let (_, bs, _) = read_tlv(buf, &mut p)?; // varbind SEQUENCE
        let mut q = bs;
        let (_, os, ol) = read_tlv(buf, &mut q)?; // OID
        let oid = decode_oid(&buf[os..os + ol])?;
        let (tag, vstart, vlen) = read_tlv(buf, &mut q)?; // value
        let data = &buf[vstart..vstart + vlen];
        let value = match tag {
            0x04 => Value::Str(data.to_vec()),
            0x41 | 0x42 | 0x43 | 0x02 => Value::Uint(data.iter().fold(0u64, |a, &b| (a << 8) | b as u64)),
            _ => Value::Other,
        };
        out.push((oid, value));
    }
    Some(out)
}

fn decode_oid(body: &[u8]) -> Option<Vec<u32>> {
    let first = *body.first()? as u32;
    let mut oid = vec![first / 40, first % 40];
    let mut arc = 0u32;
    for &b in &body[1..] {
        arc = (arc << 7) | (b & 0x7F) as u32;
        if b & 0x80 == 0 {
            oid.push(arc);
            arc = 0;
        }
    }
    Some(oid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oid_round_trips() {
        for oid in [SYS_DESCR, SYS_UPTIME, SYS_NAME] {
            let enc = encode_oid(oid);
            let (_, s, l) = read_tlv(&enc, &mut 0).unwrap();
            assert_eq!(decode_oid(&enc[s..s + l]).unwrap(), oid.to_vec());
        }
        // A multi-byte arc (e.g. 1.3.6.1.4.1.2021).
        let big = [1u32, 3, 6, 1, 4, 1, 2021];
        let enc = encode_oid(&big);
        let (_, s, l) = read_tlv(&enc, &mut 0).unwrap();
        assert_eq!(decode_oid(&enc[s..s + l]).unwrap(), big.to_vec());
    }

    #[test]
    fn rejects_oversized_lengths() {
        // Eight 0xFF length bytes used to overflow the end offset.
        let mut huge = vec![0x30, 0x88];
        huge.extend([0xFF; 8]);
        assert!(parse_response(&huge).is_none());
        assert!(parse_response(&[0x30, 0x84, 0xFF, 0xFF, 0xFF, 0xFF]).is_none());
        assert!(parse_response(&[0x30, 0x05, 0x02]).is_none());
        assert_eq!(read_tlv(&[0x04, 0x81, 0x01, b'x'], &mut 0), Some((0x04, 3, 1)));
    }

    #[test]
    fn parses_a_get_response() {
        // Build a response: SEQ { int ver, str community, A2 { id, 0, 0, SEQ {
        //   vb(sysName, "sw1"), vb(sysUpTime TimeTicks 360000) } } }
        let vb1 = {
            let mut v = encode_oid(SYS_NAME);
            v.extend(len_prefixed(0x04, b"sw1".to_vec()));
            len_prefixed(0x30, v)
        };
        let vb2 = {
            let mut v = encode_oid(SYS_UPTIME);
            v.extend(len_prefixed(0x43, vec![0x00, 0x05, 0x7E, 0x40])); // 360000 ticks = 1h
            len_prefixed(0x30, v)
        };
        let mut vbs = vb1;
        vbs.extend(vb2);
        let mut pdu = encode_int(1);
        pdu.extend(encode_int(0));
        pdu.extend(encode_int(0));
        pdu.extend(len_prefixed(0x30, vbs));
        let mut msg = encode_int(1);
        msg.extend(len_prefixed(0x04, b"public".to_vec()));
        msg.extend(len_prefixed(0xA2, pdu));
        let resp = len_prefixed(0x30, msg);

        let vars = parse_response(&resp).unwrap();
        let name = vars.iter().find(|(o, _)| o == SYS_NAME).unwrap().1.clone();
        let up = vars.iter().find(|(o, _)| o == SYS_UPTIME).unwrap().1.clone();
        assert_eq!(name.into_string().as_deref(), Some("sw1"));
        assert_eq!(up.into_uptime(), "0d 1h 0m");
    }
}
