//! Merges observations into the device inventory and derives alerts from them.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    net::{IpAddr, Ipv4Addr},
};

use serde_json::json;
use sqlx::{SqliteConnection, SqlitePool};

use crate::{
    database,
    models::{Alert, AlertDraft, NetworkContext, NetworkInterface, Observation, Severity},
    network::{
        alerts::{classify_binding_change, BindingChange, FLAP_WINDOW_MS, MULTI_CLAIM_THRESHOLD},
        arp::Neighbor,
        identify,
        monitoring::after_miss,
    },
    utils::{error::AppResult, mac::MacAddr, oui},
};

#[derive(Debug, Default)]
pub struct IngestReport {
    /// Devices that appeared after the baseline.
    pub newcomers: Vec<i64>,
    pub new_devices: usize,
    pub alerts: Vec<Alert>,
    /// Something visible in the device list changed.
    pub changed: bool,
}

pub struct Batch<'a> {
    pub ctx: &'a NetworkContext,
    pub observations: &'a [Observation],
    /// Every address that was tried, including silent ones.
    pub probed: &'a [Ipv4Addr],
    pub offline_after: u32,
    pub now: i64,
}

#[derive(sqlx::FromRow)]
struct Existing {
    ip: String,
    mac: Option<String>,
    hostname: Option<String>,
    category: String,
    category_by_user: bool,
    network_cidr: String,
    online: bool,
    is_local: bool,
    other_ips: String,
    confidence: String,
}

/// This computer never answers its own ARP requests, so it is added explicitly.
pub fn local_observation(i: &NetworkInterface) -> Option<Observation> {
    let (ip, _) = i.primary_ipv4()?;
    Some(Observation {
        ip,
        mac: i.mac.as_ref().and_then(|m| m.parse().ok()),
        rtt_ms: None,
        ttl: None,
        hostname: std::env::var("COMPUTERNAME").ok(),
        ports: None,
        method: "local",
    })
}

pub async fn ingest(pool: &SqlitePool, b: Batch<'_>) -> AppResult<IngestReport> {
    let mut report = IngestReport::default();
    let mut drafts = vec![];
    let cidr = b.ctx.cidr.to_string();
    let mut tx = pool.begin().await?;

    let known: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM devices WHERE network_cidr = ? AND is_local = 0")
        .bind(&cidr)
        .fetch_one(&mut *tx)
        .await?;
    let baseline = known == 0;

    // One device may answer on several addresses.
    let mut groups: BTreeMap<String, Vec<&Observation>> = BTreeMap::new();
    for o in b.observations {
        let key = match o.mac {
            Some(m) => m.to_string(),
            None => match device_at(&mut tx, &cidr, o.ip).await? {
                Some(key) => key,
                None => format!("ip:{cidr}:{}", o.ip),
            },
        };
        groups.entry(key).or_default().push(o);
    }

    let mut seen_ids = HashSet::new();
    for (key, obs) in &groups {
        let (id, is_new) = upsert(&mut tx, key, obs, &b, &cidr, &mut report, &mut drafts, baseline).await?;
        seen_ids.insert(id);
        report.new_devices += usize::from(is_new);
        if is_new && !baseline {
            report.newcomers.push(id);
        }
        for o in obs {
            if let Some(mac) = o.mac {
                drafts.extend(check_binding(&mut tx, &b, &cidr, o.ip, mac, id).await?);
            }
        }
        if obs.len() >= MULTI_CLAIM_THRESHOLD {
            let ips: Vec<_> = obs.iter().map(|o| o.ip.to_string()).collect();
            drafts.push(AlertDraft {
                kind: "arp_multi_claim",
                severity: Severity::Medium,
                evidence: json!({ "mac": obs[0].mac.map(|m| m.to_string()), "ips": ips, "count": ips.len() }),
                device_id: Some(id),
                dedupe_key: format!("multi:{key}"),
            });
        }
    }

    // Silence counts only for addresses that were really probed.
    let probed: HashSet<String> = b.probed.iter().map(|ip| ip.to_string()).collect();
    let rows: Vec<(i64, String, bool, u32, Option<String>)> =
        sqlx::query_as("SELECT id, ip, online, misses, mac FROM devices WHERE network_cidr = ? AND is_local = 0")
            .bind(&cidr)
            .fetch_all(&mut *tx)
            .await?;
    for (id, ip, online, misses, mac) in rows {
        if seen_ids.contains(&id) || !probed.contains(&ip) {
            continue;
        }
        let (still_online, misses) = after_miss(online, misses, b.offline_after);
        sqlx::query("UPDATE devices SET online = ?, misses = ? WHERE id = ?")
            .bind(still_online)
            .bind(misses)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        if online && !still_online {
            record(&mut tx, id, b.now, "offline", &ip, mac.as_deref(), None).await?;
            report.changed = true;
        }
    }

    if baseline && report.new_devices > 0 {
        drafts.push(AlertDraft {
            kind: "baseline_created",
            severity: Severity::Info,
            evidence: json!({ "cidr": cidr, "count": report.new_devices }),
            device_id: None,
            dedupe_key: format!("baseline:{cidr}"),
        });
    }
    for d in &drafts {
        report.alerts.extend(database::alerts::insert(&mut tx, d, b.now).await?);
    }
    tx.commit().await?;
    report.changed |= report.new_devices > 0;
    Ok(report)
}

/// Identity of the device last seen at an address, for replies without a MAC.
async fn device_at(c: &mut SqliteConnection, cidr: &str, ip: Ipv4Addr) -> AppResult<Option<String>> {
    Ok(sqlx::query_scalar(
        "SELECT identity_key FROM devices WHERE network_cidr = ? AND ip = ? ORDER BY last_seen DESC LIMIT 1",
    )
    .bind(cidr)
    .bind(ip.to_string())
    .fetch_optional(c)
    .await?)
}

#[allow(clippy::too_many_arguments)]
async fn upsert(
    c: &mut SqliteConnection,
    key: &str,
    obs: &[&Observation],
    b: &Batch<'_>,
    cidr: &str,
    report: &mut IngestReport,
    drafts: &mut Vec<AlertDraft>,
    baseline: bool,
) -> AppResult<(i64, bool)> {
    let old: Option<Existing> = sqlx::query_as(
        "SELECT ip, mac, hostname, category, category_by_user, network_cidr, online, is_local,
         other_ips, confidence FROM devices WHERE identity_key = ?",
    )
    .bind(key)
    .fetch_optional(&mut *c)
    .await?;

    let is_gateway = b.ctx.gateway.is_some_and(|g| obs.iter().any(|o| o.ip == g));
    let is_local = obs.iter().any(|o| o.method == "local") || old.as_ref().is_some_and(|o| o.is_local);
    let same_net = old.as_ref().is_some_and(|o| o.network_cidr == cidr);
    // Keep the current address while it still answers or was not tried.
    let kept = old
        .as_ref()
        .filter(|_| same_net)
        .and_then(|o| o.ip.parse::<Ipv4Addr>().ok())
        .filter(|ip| obs.iter().any(|o| o.ip == *ip) || !b.probed.contains(ip));
    let ip = kept.or(b.ctx.gateway.filter(|_| is_gateway)).unwrap_or(obs[0].ip).to_string();
    let others: Vec<String> = obs.iter().map(|o| o.ip.to_string()).filter(|i| *i != ip).collect();
    let others = serde_json::to_string(&others)?;

    let main = obs.iter().find(|o| o.ip.to_string() == ip).unwrap_or(&obs[0]);
    let mac = main.mac.map(|m| m.to_string()).or_else(|| old.as_ref().and_then(|o| o.mac.clone()));
    let parsed: Option<MacAddr> = mac.as_ref().and_then(|m| m.parse().ok());
    let vendor = parsed.and_then(|m| oui::vendor(&m));
    let hostname =
        obs.iter().find_map(|o| o.hostname.clone()).or_else(|| old.as_ref().and_then(|o| o.hostname.clone()));
    // A MAC answering for many addresses may be a repeater speaking for others.
    let os = main.ttl.and_then(identify::os_from_ttl);
    let ports_json: Option<String> = main.ports.as_ref().map(serde_json::to_string).transpose()?;
    let confidence = if obs.len() >= MULTI_CLAIM_THRESHOLD {
        "low"
    } else if main.mac.is_some() || is_local {
        "high"
    } else {
        "medium"
    };
    let category = match &old {
        Some(o) if o.category_by_user => o.category.clone(),
        _ => identify::guess_category(
            hostname.as_deref(),
            vendor,
            main.ports.as_deref().unwrap_or(&[]),
            os,
            is_gateway,
            is_local,
        )
        .map(String::from)
        .or_else(|| vendor.and_then(crate::utils::oui::category_from_vendor).map(String::from))
        .or_else(|| old.as_ref().map(|o| o.category.clone()))
        .unwrap_or_else(|| "unknown".into()),
    };

    let id: i64 = sqlx::query_scalar(
        "INSERT INTO devices (identity_key, ip, other_ips, mac, mac_randomized, hostname, vendor, category,
           network_cidr, method, confidence, is_gateway, is_local, rtt_ms, first_seen, last_seen, open_ports, os_hint)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?15, COALESCE(?16, '[]'), ?17)
         ON CONFLICT (identity_key) DO UPDATE SET ip = ?2, other_ips = ?3, mac = ?4, mac_randomized = ?5,
           hostname = ?6, vendor = ?7, category = ?8, network_cidr = ?9, method = ?10, confidence = ?11,
           is_gateway = ?12, is_local = ?13, rtt_ms = ?14, last_seen = ?15, online = 1, misses = 0,
           open_ports = COALESCE(?16, open_ports), os_hint = COALESCE(?17, os_hint)
         RETURNING id",
    )
    .bind(key)
    .bind(&ip)
    .bind(&others)
    .bind(&mac)
    .bind(parsed.is_some_and(|m| m.is_randomized()))
    .bind(&hostname)
    .bind(vendor)
    .bind(&category)
    .bind(cidr)
    .bind(main.method)
    .bind(confidence)
    .bind(is_gateway)
    .bind(is_local)
    .bind(main.rtt_ms)
    .bind(b.now)
    .bind(&ports_json)
    .bind(os)
    .fetch_one(&mut *c)
    .await?;

    if let Some(rtt) = main.rtt_ms {
        sqlx::query("INSERT OR IGNORE INTO latency_history (device_id, at, rtt_ms) VALUES (?, ?, ?)")
            .bind(id)
            .bind(b.now)
            .bind(i64::from(rtt))
            .execute(&mut *c)
            .await?;
    }

    let Some(old) = old else {
        record(c, id, b.now, "first_seen", &ip, mac.as_deref(), None).await?;
        if !baseline && !is_local {
            drafts.push(AlertDraft {
                kind: "new_device",
                severity: Severity::Low,
                evidence: json!({ "ip": ip, "mac": mac, "vendor": vendor, "hostname": hostname,
                                  "randomized": parsed.is_some_and(|m| m.is_randomized()) }),
                device_id: Some(id),
                dedupe_key: format!("new:{key}"),
            });
        }
        return Ok((id, true));
    };
    if !old.online {
        record(c, id, b.now, "online", &ip, mac.as_deref(), None).await?;
        report.changed = true;
    }
    if old.ip != ip {
        record(c, id, b.now, "ip_changed", &ip, mac.as_deref(), Some(&old.ip)).await?;
        report.changed = true;
        if same_net {
            drafts.push(AlertDraft {
                kind: "ip_changed",
                severity: Severity::Info,
                evidence: json!({ "mac": mac, "hostname": hostname, "oldIp": old.ip, "newIp": ip }),
                device_id: Some(id),
                dedupe_key: format!("ip:{key}:{ip}"),
            });
        }
    }
    if hostname != old.hostname {
        let before = old.hostname.as_deref();
        record(c, id, b.now, "hostname_changed", &ip, mac.as_deref(), before).await?;
        report.changed = true;
    }
    report.changed |= others != old.other_ips || category != old.category || confidence != old.confidence || !same_net;
    Ok((id, false))
}

async fn record(
    c: &mut SqliteConnection,
    device_id: i64,
    at: i64,
    kind: &str,
    ip: &str,
    mac: Option<&str>,
    detail: Option<&str>,
) -> AppResult<()> {
    sqlx::query("INSERT INTO device_observations (device_id, at, kind, ip, mac, detail) VALUES (?, ?, ?, ?, ?, ?)")
        .bind(device_id)
        .bind(at)
        .bind(kind)
        .bind(ip)
        .bind(mac)
        .bind(detail)
        .execute(c)
        .await?;
    Ok(())
}

/// Updates the address-to-MAC table and judges a change.
async fn check_binding(
    c: &mut SqliteConnection,
    b: &Batch<'_>,
    cidr: &str,
    ip: Ipv4Addr,
    mac: MacAddr,
    device_id: i64,
) -> AppResult<Option<AlertDraft>> {
    let (ip_s, mac_s) = (ip.to_string(), mac.to_string());
    let old: Option<(String, Option<String>, i64)> =
        sqlx::query_as("SELECT mac, previous_mac, changed_at FROM ip_bindings WHERE network_cidr = ? AND ip = ?")
            .bind(cidr)
            .bind(&ip_s)
            .fetch_optional(&mut *c)
            .await?;

    let changed = old.as_ref().is_some_and(|o| o.0 != mac_s);
    sqlx::query(
        "INSERT INTO ip_bindings (network_cidr, ip, mac, previous_mac, changed_at, last_seen)
         VALUES (?1, ?2, ?3, NULL, ?4, ?4)
         ON CONFLICT (network_cidr, ip) DO UPDATE SET
           previous_mac = CASE WHEN mac <> ?3 THEN mac ELSE previous_mac END,
           changed_at = CASE WHEN mac <> ?3 THEN ?4 ELSE changed_at END,
           mac = ?3, last_seen = ?4",
    )
    .bind(cidr)
    .bind(&ip_s)
    .bind(&mac_s)
    .bind(b.now)
    .execute(&mut *c)
    .await?;

    let Some((old_mac, previous, changed_at)) = old.filter(|_| changed) else { return Ok(None) };
    let Ok(old_parsed) = old_mac.parse::<MacAddr>() else { return Ok(None) };
    let other_ip: Option<String> = sqlx::query_scalar(
        "SELECT ip FROM ip_bindings WHERE network_cidr = ? AND mac = ? AND ip <> ? AND last_seen >= ? LIMIT 1",
    )
    .bind(cidr)
    .bind(&mac_s)
    .bind(&ip_s)
    .bind(b.now - FLAP_WINDOW_MS)
    .fetch_optional(&mut *c)
    .await?;
    // The same batch may contain it further down, not yet in the table.
    let other_ip =
        other_ip.or_else(|| b.observations.iter().find(|o| o.mac == Some(mac) && o.ip != ip).map(|o| o.ip.to_string()));

    let (kind, severity) = classify_binding_change(&BindingChange {
        old_mac: old_parsed,
        new_mac: mac,
        previous: previous.and_then(|p| Some((p.parse().ok()?, changed_at))),
        now: b.now,
        is_gateway: b.ctx.gateway == Some(ip),
        continuous: b.ctx.continuous,
        new_mac_has_other_ip: other_ip.is_some(),
    });
    Ok(Some(AlertDraft {
        kind,
        severity,
        evidence: json!({
            "ip": ip_s, "oldMac": old_mac, "newMac": mac_s,
            "oldVendor": oui::vendor(&old_parsed), "newVendor": oui::vendor(&mac),
            "newMacAlsoAt": other_ip, "sameConnection": b.ctx.continuous,
        }),
        device_id: Some(device_id),
        dedupe_key: format!("{kind}:{cidr}:{ip_s}:{mac_s}"),
    }))
}

/// Attaches IPv6 addresses from the neighbour cache to devices with the same MAC.
pub async fn attach_ipv6(pool: &SqlitePool, neighbors: &[Neighbor], if_index: u32) -> AppResult<()> {
    let mut by_mac: HashMap<String, Vec<String>> = HashMap::new();
    for n in neighbors.iter().filter(|n| n.if_index == if_index) {
        if let IpAddr::V6(v6) = n.ip {
            by_mac.entry(n.mac.to_string()).or_default().push(v6.to_string());
        }
    }
    for (mac, mut ips) in by_mac {
        ips.sort();
        ips.truncate(16);
        sqlx::query("UPDATE devices SET ipv6 = ? WHERE mac = ? AND is_local = 0")
            .bind(serde_json::to_string(&ips)?)
            .bind(mac)
            .execute(pool)
            .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        database::{devices, memory},
        models::DeviceUpdate,
    };

    const GW: u8 = 1;
    const MIN: i64 = 60_000;

    fn ip(h: u8) -> Ipv4Addr {
        Ipv4Addr::new(192, 168, 1, h)
    }

    fn mac(n: u8) -> MacAddr {
        MacAddr([0xDC, 0xF8, 0xB9, 0, 0, n])
    }

    fn seen(h: u8, m: u8) -> Observation {
        Observation {
            ip: ip(h),
            mac: Some(mac(m)),
            rtt_ms: Some(2),
            ttl: Some(64),
            hostname: None,
            ports: None,
            method: "arp",
        }
    }

    struct Net {
        pool: SqlitePool,
        continuous: bool,
    }

    impl Net {
        async fn new() -> Self {
            Self { pool: memory().await, continuous: true }
        }

        /// Probes .1-.20; only `obs` answer.
        async fn at(&self, now: i64, obs: &[Observation]) -> IngestReport {
            let ctx = NetworkContext {
                cidr: "192.168.1.0/24".parse().unwrap(),
                gateway: Some(ip(GW)),
                continuous: self.continuous,
            };
            let probed: Vec<_> = (1..=20).map(ip).collect();
            ingest(&self.pool, Batch { ctx: &ctx, observations: obs, probed: &probed, offline_after: 3, now })
                .await
                .unwrap()
        }
    }

    fn kinds(r: &IngestReport) -> Vec<(&str, &str)> {
        r.alerts.iter().map(|a| (a.kind.as_str(), a.severity.as_str())).collect()
    }

    #[tokio::test]
    async fn first_batch_is_a_baseline_then_new_devices_alert() {
        let n = Net::new().await;
        let r = n.at(0, &[seen(GW, 1), seen(5, 5)]).await;
        assert_eq!((r.new_devices, kinds(&r)), (2, vec![("baseline_created", "INFO")]));
        let r = n.at(MIN, &[seen(GW, 1), seen(5, 5), seen(6, 6)]).await;
        assert_eq!(kinds(&r), [("new_device", "LOW")]);
        let d = devices::list(&n.pool).await.unwrap();
        assert!(d.iter().any(|d| d.is_gateway && d.category == "router" && d.ip == "192.168.1.1"));
    }

    #[tokio::test]
    async fn device_that_only_answers_arp_stays_online() {
        let n = Net::new().await;
        let silent = Observation { rtt_ms: None, ..seen(5, 5) };
        for t in 0..5 {
            n.at(t * MIN, std::slice::from_ref(&silent)).await;
        }
        let d = &devices::list(&n.pool).await.unwrap()[0];
        assert!(d.online && d.confidence == "high" && d.rtt_ms.is_none());
    }

    #[tokio::test]
    async fn offline_is_debounced_and_recorded_once() {
        let n = Net::new().await;
        n.at(0, &[seen(5, 5)]).await;
        let online = || async { devices::list(&n.pool).await.unwrap()[0].online };
        assert!(!n.at(MIN, &[]).await.changed);
        n.at(2 * MIN, &[]).await;
        assert!(online().await);
        assert!(n.at(3 * MIN, &[]).await.changed);
        assert!(!online().await);
        assert!(!n.at(4 * MIN, &[]).await.changed);
        n.at(5 * MIN, &[seen(5, 5)]).await;
        let h = devices::history(&n.pool, 1, 10).await.unwrap();
        assert_eq!(h.iter().map(|e| e.kind.as_str()).collect::<Vec<_>>(), ["online", "offline", "first_seen"]);
    }

    #[tokio::test]
    async fn ip_change_keeps_the_device() {
        let n = Net::new().await;
        n.at(0, &[seen(5, 5)]).await;
        let r = n.at(MIN, &[seen(9, 5)]).await;
        assert_eq!((r.new_devices, kinds(&r)), (0, vec![("ip_changed", "INFO")]));
        assert_eq!(devices::list(&n.pool).await.unwrap()[0].ip, "192.168.1.9");
    }

    #[tokio::test]
    async fn gateway_spoof_is_critical_only_with_continuity() {
        for (continuous, want) in [(true, "CRITICAL"), (false, "MEDIUM")] {
            let mut n = Net::new().await;
            n.at(0, &[seen(GW, 1), seen(5, 5)]).await;
            n.continuous = continuous;
            let r = n.at(MIN, &[seen(GW, 5), seen(5, 5)]).await;
            let a = r.alerts.iter().find(|a| a.kind == "gateway_mac_changed").unwrap();
            assert_eq!(a.severity, want);
            assert_eq!(a.evidence["newMacAlsoAt"], "192.168.1.5");
        }
    }

    #[tokio::test]
    async fn flapping_mac_is_a_duplicate_ip() {
        let n = Net::new().await;
        n.at(0, &[seen(7, 7)]).await;
        let r = n.at(MIN, &[seen(7, 8)]).await;
        assert!(kinds(&r).contains(&("mac_changed", "LOW")));
        let r = n.at(2 * MIN, &[seen(7, 7)]).await;
        assert_eq!(kinds(&r), [("duplicate_ip", "HIGH")]);
    }

    #[tokio::test]
    async fn one_mac_on_many_addresses() {
        let n = Net::new().await;
        let r = n.at(0, &[seen(4, 9), seen(5, 9), seen(6, 9), seen(7, 9)]).await;
        assert!(kinds(&r).contains(&("arp_multi_claim", "MEDIUM")));
        let d = devices::list(&n.pool).await.unwrap();
        assert_eq!((d.len(), d[0].other_ips.len(), d[0].confidence.as_str()), (1, 3, "low"));
        // Still the same address next time: no flapping between them.
        assert!(!n.at(MIN, &[seen(4, 9), seen(5, 9), seen(6, 9), seen(7, 9)]).await.changed);
    }

    #[tokio::test]
    async fn reply_without_mac_belongs_to_the_known_device() {
        let n = Net::new().await;
        n.at(0, &[seen(5, 5)]).await;
        let r = n.at(MIN, &[Observation { mac: None, method: "icmp", ..seen(5, 5) }]).await;
        assert_eq!(r.new_devices, 0);
        assert_eq!(devices::list(&n.pool).await.unwrap()[0].mac, Some(mac(5).to_string()));
    }

    #[tokio::test]
    async fn user_data_survives_scans() {
        let n = Net::new().await;
        n.at(0, &[seen(GW, 1)]).await;
        let u = DeviceUpdate {
            name: Some("'; DROP TABLE devices; --".into()),
            description: "x".into(),
            category: "server".into(),
            trust: "trusted".into(),
            group_name: Some("Tầng 2".into()),
            owner: Some("Lan".into()),
            tags: vec!["core".into()],
        };
        devices::update(&n.pool, 1, &u).await.unwrap();
        n.at(MIN, &[seen(GW, 1)]).await;
        let d = &devices::list(&n.pool).await.unwrap()[0];
        assert_eq!((d.category.as_str(), d.trust.as_str(), &d.name), ("server", "trusted", &u.name));
        assert_eq!(d.tags, ["core"]);
        assert_eq!(devices::update(&n.pool, 99, &u).await.unwrap_err().code(), "not_found");
        devices::delete(&n.pool, 1).await.unwrap();
        assert!(devices::history(&n.pool, 1, 10).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn attaches_ipv6_by_mac() {
        let n = Net::new().await;
        n.at(0, &[seen(5, 5)]).await;
        let nb = |idx| Neighbor { ip: "fe80::5".parse().unwrap(), mac: mac(5), if_index: idx };
        attach_ipv6(&n.pool, &[nb(7), nb(8)], 7).await.unwrap();
        assert_eq!(devices::list(&n.pool).await.unwrap()[0].ipv6, ["fe80::5"]);
    }
}
