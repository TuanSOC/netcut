//! Nmap integration for on-demand port, service version and OS detail scans.
//!
//! Invokes `nmap.exe` directly (never through a shell) with `-oX -` XML output
//! and parses open ports, service banners/versions, OS guesses and hostnames.

use std::{
    net::Ipv4Addr,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use tokio::{process::Command, time::timeout};

use crate::{
    network::npcap,
    utils::{
        error::{AppError, AppResult},
        now_ms,
    },
};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum NmapProfile {
    #[default]
    Quick,
    Deep,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NmapStatus {
    pub installed: bool,
    pub version: Option<String>,
    pub path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NmapPort {
    pub port: u16,
    pub protocol: String,
    pub state: String,
    pub service: Option<String>,
    pub product: Option<String>,
    pub version: Option<String>,
    pub extra_info: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NmapOsMatch {
    pub name: String,
    pub accuracy: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NmapResult {
    pub device_id: i64,
    pub ip: String,
    pub profile: String,
    pub hostname: Option<String>,
    pub ports: Vec<NmapPort>,
    pub os_matches: Vec<NmapOsMatch>,
    pub elapsed_ms: u64,
    pub scanned_at: i64,
}

/// Finds `nmap.exe` in standard Windows install locations or on `PATH`.
pub fn find_nmap() -> Option<PathBuf> {
    let candidates = [
        Path::new(r"C:\Program Files (x86)\Nmap\nmap.exe"),
        Path::new(r"C:\Program Files\Nmap\nmap.exe"),
    ];
    for p in candidates {
        if p.is_file() {
            return Some(p.to_path_buf());
        }
    }
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let p = dir.join("nmap.exe");
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

fn std_cmd(path: &Path) -> std::process::Command {
    let mut cmd = std::process::Command::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

fn tokio_cmd(path: &Path) -> Command {
    let mut cmd = Command::new(path);
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

pub fn status() -> NmapStatus {
    let Some(path) = find_nmap() else {
        return NmapStatus { installed: false, version: None, path: None };
    };
    let version = std_cmd(&path)
        .arg("--version")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|s| s.lines().next().map(str::trim).map(str::to_string))
        .filter(|s| !s.is_empty());
    NmapStatus {
        installed: true,
        version,
        path: Some(path.display().to_string()),
    }
}

/// Runs an Nmap scan against one IPv4 target and returns structured results.
pub async fn scan_host(device_id: i64, ip: Ipv4Addr, profile: NmapProfile) -> AppResult<NmapResult> {
    let path = find_nmap().ok_or(AppError::NmapMissing)?;
    let mut args: Vec<&str> = vec!["-sV", "-T4", "-Pn", "--open", "-oX", "-"];
    match profile {
        NmapProfile::Quick => {
            args.extend(["-F", "--version-light"]);
        }
        NmapProfile::Deep => {
            args.extend(["--top-ports", "1000"]);
            if npcap::is_elevated() {
                args.extend(["-O", "--osscan-guess"]);
            }
        }
    }
    let ip_str = ip.to_string();
    args.push(&ip_str);

    let limit = match profile {
        NmapProfile::Quick => Duration::from_secs(60),
        NmapProfile::Deep => Duration::from_secs(180),
    };
    let started = Instant::now();
    let output = timeout(limit, tokio_cmd(&path).args(&args).output())
        .await
        .map_err(|_| AppError::Nmap("scan timed out".into()))?
        .map_err(|e| AppError::Nmap(e.to_string()))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(AppError::Nmap(if stderr.is_empty() {
            format!("exit code {:?}", output.status.code())
        } else {
            stderr
        }));
    }

    let xml = String::from_utf8_lossy(&output.stdout);
    let mut parsed = parse_xml(&xml, device_id, ip_str, profile);
    parsed.elapsed_ms = started.elapsed().as_millis() as u64;
    parsed.scanned_at = now_ms();
    Ok(parsed)
}

/// Maps an Nmap OS description string to the coarse `os_hint` category used by devices.
pub fn os_hint_from_name(name: &str) -> Option<&'static str> {
    let l = name.to_ascii_lowercase();
    if l.contains("windows") || l.contains("microsoft") {
        Some("windows")
    } else if l.contains("router") || l.contains("mikrotik") || l.contains("cisco") || l.contains("openwrt") || l.contains("ubiquiti") {
        Some("network")
    } else if l.contains("linux") || l.contains("mac os") || l.contains("macos") || l.contains("ios") || l.contains("android") || l.contains("unix") || l.contains("bsd") {
        Some("unix")
    } else {
        None
    }
}

fn unescape_xml(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

fn attr<'a>(tag: &'a str, key: &str) -> Option<String> {
    let needle = format!("{key}=\"");
    let start = tag.find(&needle)? + needle.len();
    let rest = &tag[start..];
    let end = rest.find('"')?;
    let val = unescape_xml(&rest[..end]);
    (!val.is_empty()).then_some(val)
}

/// Parses Nmap `-oX -` XML output into a `NmapResult`.
pub fn parse_xml(xml: &str, device_id: i64, ip: String, profile: NmapProfile) -> NmapResult {
    let mut hostname: Option<String> = None;
    let mut ports: Vec<NmapPort> = Vec::new();
    let mut os_matches: Vec<NmapOsMatch> = Vec::new();

    // Extract first hostname from <hostname name="..." .../>
    if let Some(pos) = xml.find("<hostname ") {
        if let Some(end) = xml[pos..].find('>') {
            hostname = attr(&xml[pos..pos + end], "name");
        }
    }

    // Extract each <port ...>...</port> block
    let mut rest = xml;
    while let Some(start) = rest.find("<port ") {
        rest = &rest[start..];
        let Some(end) = rest.find("</port>") else {
            break;
        };
        let block = &rest[..end];
        rest = &rest[end + 7..];

        let head_end = block.find('>').unwrap_or(block.len());
        let head = &block[..head_end];
        let Some(port) = attr(head, "portid").and_then(|s| s.parse::<u16>().ok()) else {
            continue;
        };
        let protocol = attr(head, "protocol").unwrap_or_else(|| "tcp".into());

        let state = block
            .find("<state ")
            .and_then(|i| block[i..].find('>').map(|e| &block[i..i + e]))
            .and_then(|t| attr(t, "state"))
            .unwrap_or_else(|| "open".into());

        let svc_tag = block
            .find("<service ")
            .and_then(|i| block[i..].find('>').map(|e| &block[i..i + e]));
        let service = svc_tag.and_then(|t| attr(t, "name"));
        let product = svc_tag.and_then(|t| attr(t, "product"));
        let version = svc_tag.and_then(|t| attr(t, "version"));
        let extra_info = svc_tag.and_then(|t| attr(t, "extrainfo"));

        ports.push(NmapPort { port, protocol, state, service, product, version, extra_info });
    }
    ports.sort_by_key(|p| p.port);

    // Extract <osmatch name="..." accuracy="..."/>
    let mut os_rest = xml;
    while let Some(start) = os_rest.find("<osmatch ") {
        os_rest = &os_rest[start..];
        let Some(end) = os_rest.find('>') else {
            break;
        };
        let tag = &os_rest[..end];
        os_rest = &os_rest[end + 1..];
        if let Some(name) = attr(tag, "name") {
            let accuracy = attr(tag, "accuracy").and_then(|s| s.parse::<u8>().ok()).unwrap_or(0);
            os_matches.push(NmapOsMatch { name, accuracy });
        }
    }
    os_matches.sort_by(|a, b| b.accuracy.cmp(&a.accuracy));
    os_matches.truncate(5);

    NmapResult {
        device_id,
        ip,
        profile: match profile {
            NmapProfile::Quick => "quick".into(),
            NmapProfile::Deep => "deep".into(),
        },
        hostname,
        ports,
        os_matches,
        elapsed_ms: 0,
        scanned_at: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nmap_xml_ports_services_and_os() {
        let xml = r#"<?xml version="1.0"?>
<nmaprun>
  <host>
    <hostnames><hostname name="office-pc.lan" type="PTR"/></hostnames>
    <ports>
      <port protocol="tcp" portid="445"><state state="open"/><service name="microsoft-ds" product="Windows 10/11 SMB" version="3.1.1" extrainfo="workgroup: WORKGROUP"/></port>
      <port protocol="tcp" portid="22"><state state="open"/><service name="ssh" product="OpenSSH" version="9.6"/></port>
    </ports>
    <os>
      <osmatch name="Microsoft Windows 11 23H2" accuracy="98"/>
      <osmatch name="Microsoft Windows 10" accuracy="92"/>
    </os>
  </host>
</nmaprun>"#;
        let r = parse_xml(xml, 7, "192.168.1.10".into(), NmapProfile::Deep);
        assert_eq!(r.hostname.as_deref(), Some("office-pc.lan"));
        assert_eq!(r.ports.len(), 2);
        assert_eq!(r.ports[0].port, 22);
        assert_eq!(r.ports[0].product.as_deref(), Some("OpenSSH"));
        assert_eq!(r.ports[0].version.as_deref(), Some("9.6"));
        assert_eq!(r.ports[1].port, 445);
        assert_eq!(r.ports[1].service.as_deref(), Some("microsoft-ds"));
        assert_eq!(r.os_matches.len(), 2);
        assert_eq!(r.os_matches[0].accuracy, 98);
        assert_eq!(os_hint_from_name(&r.os_matches[0].name), Some("windows"));
    }

    #[test]
    fn detects_local_nmap_installation() {
        let s = status();
        assert_eq!(s.installed, s.path.is_some());
    }
}
