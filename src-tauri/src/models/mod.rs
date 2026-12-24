//! Types shared by services and the IPC layer. `src/frontend/types/index.ts` mirrors them.

use std::net::Ipv4Addr;

use ipnet::Ipv4Net;
use serde::{Deserialize, Serialize};

use crate::utils::{
    error::{AppError, AppResult},
    mac::MacAddr,
    subnet,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum InterfaceKind {
    Ethernet,
    Wifi,
    Vpn,
    Virtual,
    Loopback,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IpAssignment {
    pub address: String,
    pub prefix: u8,
    /// IPv4 only.
    pub netmask: Option<String>,
    pub cidr: String,
    /// Windows itself found another host using this address.
    pub duplicate: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkInterface {
    /// Adapter GUID, stable across reboots.
    pub id: String,
    pub index: u32,
    pub name: String,
    pub description: String,
    pub kind: InterfaceKind,
    pub up: bool,
    pub mac: Option<String>,
    pub ipv4: Vec<IpAssignment>,
    pub ipv6: Vec<IpAssignment>,
    pub gateways: Vec<String>,
    pub dns_servers: Vec<String>,
    pub link_speed_bps: Option<u64>,
    pub metric: u32,
    /// Subnet a scan of this interface covers.
    pub scan_cidr: Option<String>,
}

impl NetworkInterface {
    pub fn primary_ipv4(&self) -> Option<(Ipv4Addr, Ipv4Net)> {
        self.ipv4.iter().find_map(|a| {
            let ip: Ipv4Addr = a.address.parse().ok()?;
            Some((ip, subnet::scan_net(ip, a.prefix)?))
        })
    }

    /// Real subnets, where neighbours are reachable without a router.
    pub fn on_link(&self) -> Vec<Ipv4Net> {
        self.ipv4.iter().filter_map(|a| a.cidr.parse().ok()).collect()
    }

    pub fn gateway_v4(&self) -> Option<Ipv4Addr> {
        self.gateways.iter().find_map(|g| g.parse().ok())
    }
}

/// One host that answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observation {
    pub ip: Ipv4Addr,
    pub mac: Option<MacAddr>,
    pub rtt_ms: Option<u32>,
    /// Reply TTL, when the host answered a ping.
    pub ttl: Option<u8>,
    pub hostname: Option<String>,
    /// Open ports found, when the host was port-scanned this round; `None` means
    /// not scanned, so the stored list is kept.
    pub ports: Option<Vec<u16>>,
    /// `arp`, `icmp`, `arp+icmp` or `local`.
    pub method: &'static str,
}

/// The network a batch of observations belongs to.
#[derive(Debug, Clone)]
pub struct NetworkContext {
    pub cidr: Ipv4Net,
    pub gateway: Option<Ipv4Addr>,
    /// The interface stayed connected since the previous batch, so a changed
    /// gateway MAC cannot be explained by having joined another network.
    pub continuous: bool,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: i64,
    pub ip: String,
    #[sqlx(json)]
    pub other_ips: Vec<String>,
    #[sqlx(json)]
    pub ipv6: Vec<String>,
    pub mac: Option<String>,
    pub mac_randomized: bool,
    pub hostname: Option<String>,
    pub vendor: Option<String>,
    pub name: Option<String>,
    pub description: String,
    pub category: String,
    pub trust: String,
    pub group_name: Option<String>,
    pub owner: Option<String>,
    pub network_cidr: String,
    pub method: String,
    pub confidence: String,
    #[sqlx(json)]
    pub open_ports: Vec<u16>,
    pub os_hint: Option<String>,
    pub online: bool,
    pub is_gateway: bool,
    pub is_local: bool,
    pub rtt_ms: Option<i64>,
    pub first_seen: i64,
    pub last_seen: i64,
    /// When the device last came online (for the current online stretch).
    pub online_since: i64,
    /// Human model label from deep enrichment (SSDP/SNMP/mDNS), if any.
    pub model: Option<String>,
    #[sqlx(json)]
    pub enrichment: Enrichment,
    #[sqlx(skip)]
    pub tags: Vec<String>,
}

/// Richer device facts gathered on demand from the device itself. Every field is
/// best-effort and absent when the device does not advertise it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Enrichment {
    pub ssdp: Option<SsdpInfo>,
    pub snmp: Option<SnmpInfo>,
    pub http: Vec<HttpBanner>,
    pub mdns_services: Vec<String>,
    /// When these facts were last gathered (ms since epoch); 0 means never.
    pub scanned_at: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SsdpInfo {
    pub server: Option<String>,
    pub device_type: Option<String>,
    pub friendly_name: Option<String>,
    pub manufacturer: Option<String>,
    pub model_name: Option<String>,
    pub model_number: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnmpInfo {
    pub sys_name: Option<String>,
    pub sys_descr: Option<String>,
    pub uptime: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HttpBanner {
    pub port: u16,
    pub server: Option<String>,
    pub title: Option<String>,
}

pub const CATEGORIES: [&str; 8] = ["computer", "laptop", "smartphone", "router", "printer", "iot", "server", "unknown"];
pub const TRUST_LEVELS: [&str; 3] = ["unknown", "trusted", "flagged"];

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeviceUpdate {
    pub name: Option<String>,
    pub description: String,
    pub category: String,
    pub trust: String,
    pub group_name: Option<String>,
    pub owner: Option<String>,
    pub tags: Vec<String>,
}

impl DeviceUpdate {
    /// Trims, drops empties and enforces limits.
    pub fn validated(mut self) -> AppResult<Self> {
        let bad = |m: &str| Err(AppError::InvalidInput(m.into()));
        let clean = |s: Option<String>| s.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        self.name = clean(self.name);
        self.group_name = clean(self.group_name);
        self.owner = clean(self.owner);
        self.description = self.description.trim().to_string();
        let long = |s: &Option<String>, n| s.as_ref().is_some_and(|s| s.chars().count() > n);
        if long(&self.name, 80) || long(&self.group_name, 40) || long(&self.owner, 80) {
            return bad("name, group or owner is too long");
        }
        if self.description.chars().count() > 1000 {
            return bad("description is too long");
        }
        if !CATEGORIES.contains(&self.category.as_str()) {
            return bad("unknown category");
        }
        if !TRUST_LEVELS.contains(&self.trust.as_str()) {
            return bad("unknown trust level");
        }
        let mut tags: Vec<String> =
            self.tags.iter().map(|t| t.trim().to_lowercase()).filter(|t| !t.is_empty()).collect();
        tags.sort();
        tags.dedup();
        if tags.len() > 20 || tags.iter().any(|t| t.chars().count() > 30) {
            return bad("too many tags or a tag is too long");
        }
        self.tags = tags;
        Ok(self)
    }
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct DeviceEvent {
    pub id: i64,
    pub at: i64,
    pub kind: String,
    pub ip: Option<String>,
    pub mac: Option<String>,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Severity {
    Info,
    Low,
    Medium,
    High,
    Critical,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Info => "INFO",
            Self::Low => "LOW",
            Self::Medium => "MEDIUM",
            Self::High => "HIGH",
            Self::Critical => "CRITICAL",
        }
    }
}

/// An alert before it is stored. The UI renders text from `kind` + `evidence`,
/// which is what makes alerts translatable after the fact.
#[derive(Debug, Clone, PartialEq)]
pub struct AlertDraft {
    pub kind: &'static str,
    pub severity: Severity,
    pub evidence: serde_json::Value,
    pub device_id: Option<i64>,
    /// Repeats with the same key inside the cooldown are dropped.
    pub dedupe_key: String,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Alert {
    pub id: i64,
    pub at: i64,
    pub kind: String,
    pub severity: String,
    #[sqlx(json)]
    pub evidence: serde_json::Value,
    pub device_id: Option<i64>,
    pub acknowledged: bool,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ScanSession {
    pub id: String,
    pub cidr: String,
    pub interface_name: String,
    /// `manual` or `monitor`.
    pub origin: String,
    /// `running`, `completed`, `cancelled`, `failed` or `interrupted`.
    pub status: String,
    pub started_at: i64,
    pub finished_at: Option<i64>,
    pub hosts_total: i64,
    pub hosts_scanned: i64,
    pub hosts_found: i64,
    pub new_devices: i64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanProgress {
    pub id: String,
    pub cidr: String,
    pub total: usize,
    pub scanned: usize,
    pub found: usize,
    pub latest: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScanRequest {
    pub interface_id: Option<String>,
    pub cidr: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub language: String,
    pub theme: String,
    /// `None` follows the default route.
    pub interface_id: Option<String>,
    pub monitoring_enabled: bool,
    pub poll_interval_secs: u32,
    /// Consecutive misses before a device is reported offline.
    pub offline_after_misses: u32,
    /// 0 disables periodic full scans.
    pub full_scan_interval_mins: u32,
    pub scan_concurrency: u32,
    pub scan_rate_per_sec: u32,
    pub scan_timeout_ms: u32,
    pub scan_retries: u32,
    pub retention_days: u32,
    /// Block devices that appear after the baseline until someone approves them.
    pub quarantine_new_devices: bool,
    /// Probe a few well-known TCP ports during a full scan to identify devices.
    pub port_scan_enabled: bool,
    pub desktop_notifications: bool,
    #[serde(default)]
    pub webhook_url: Option<String>,
    #[serde(default = "default_true")]
    pub minimize_to_tray: bool,
    #[serde(default = "default_true")]
    pub first_run: bool,
}

fn default_true() -> bool { true }

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "vi".into(),
            theme: "dark".into(),
            interface_id: None,
            monitoring_enabled: true,
            poll_interval_secs: 30,
            offline_after_misses: 3,
            full_scan_interval_mins: 15,
            scan_concurrency: 128,
            scan_rate_per_sec: 200,
            scan_timeout_ms: 1000,
            scan_retries: 1,
            retention_days: 90,
            quarantine_new_devices: false,
            port_scan_enabled: true,
            desktop_notifications: true,
            webhook_url: None,
            minimize_to_tray: true,
            first_run: true,
        }
    }
}

impl Settings {
    pub fn validate(&self) -> AppResult<()> {
        let checks = [
            (matches!(self.language.as_str(), "vi" | "en"), "language"),
            (matches!(self.theme.as_str(), "dark" | "light"), "theme"),
            ((10..=3600).contains(&self.poll_interval_secs), "pollIntervalSecs"),
            ((1..=20).contains(&self.offline_after_misses), "offlineAfterMisses"),
            (self.full_scan_interval_mins <= 1440, "fullScanIntervalMins"),
            ((1..=200).contains(&self.scan_concurrency), "scanConcurrency"),
            ((10..=500).contains(&self.scan_rate_per_sec), "scanRatePerSec"),
            ((200..=5000).contains(&self.scan_timeout_ms), "scanTimeoutMs"),
            (self.scan_retries <= 3, "scanRetries"),
            ((1..=3650).contains(&self.retention_days), "retentionDays"),
            (self.interface_id.as_ref().is_none_or(|s| s.len() <= 64), "interfaceId"),
        ];
        match checks.iter().find(|(ok, _)| !ok) {
            Some((_, field)) => Err(AppError::InvalidInput((*field).into())),
            None => Ok(()),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrafficSample {
    pub interface_id: String,
    pub at: i64,
    pub rx_bps: f64,
    pub tx_bps: f64,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub rx_packets: u64,
    pub tx_packets: u64,
    pub link_bps: u64,
    /// Busier direction as a share of link speed, 0-100. `None` if speed is unknown.
    pub utilization: Option<f64>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct TrafficPoint {
    pub at: i64,
    pub rx_bps: f64,
    pub tx_bps: f64,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct LatencyPoint {
    pub at: i64,
    pub rtt_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Schedule {
    pub id: i64,
    pub device_id: i64,
    pub action: String,
    pub cron_days: i64,
    pub start_min: i64,
    pub end_min: i64,
    pub enabled: bool,
    pub created_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewSchedule {
    pub device_id: i64,
    pub action: String,
    pub cron_days: i64,
    pub start_min: i64,
    pub end_min: i64,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct TimelinePoint {
    pub at: i64,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct DeviceTraffic {
    pub id: i64,
    pub device_id: i64,
    pub at: i64,
    pub rx_delta: i64,
    pub tx_delta: i64,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct TopTalker {
    pub device_id: i64,
    pub name: Option<String>,
    pub ip: String,
    pub total_rx: i64,
    pub total_tx: i64,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct DnsQuery {
    pub id: i64,
    pub device_id: i64,
    pub domain: String,
    pub query_type: String,
    pub count: i64,
    pub first_seen: i64,
    pub last_seen: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn update() -> DeviceUpdate {
        DeviceUpdate {
            name: Some("  TV  ".into()),
            description: String::new(),
            category: "iot".into(),
            trust: "trusted".into(),
            group_name: Some("   ".into()),
            owner: None,
            tags: vec!["Nhà".into(), "nhà".into(), " ".into()],
        }
    }

    #[test]
    fn device_update_is_cleaned() {
        let u = update().validated().unwrap();
        assert_eq!(u.name.as_deref(), Some("TV"));
        assert_eq!(u.group_name, None);
        assert_eq!(u.tags, ["nhà"]);
    }

    #[test]
    fn device_update_rejects_bad_values() {
        assert!(DeviceUpdate { category: "x".into(), ..update() }.validated().is_err());
        assert!(DeviceUpdate { trust: "x".into(), ..update() }.validated().is_err());
        assert!(DeviceUpdate { name: Some("a".repeat(81)), ..update() }.validated().is_err());
    }

    #[test]
    fn settings_ranges() {
        assert!(Settings::default().validate().is_ok());
        assert!(Settings { poll_interval_secs: 1, ..Default::default() }.validate().is_err());
        assert!(Settings { scan_concurrency: 5000, ..Default::default() }.validate().is_err());
    }
}
