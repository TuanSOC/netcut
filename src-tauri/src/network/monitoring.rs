//! Debouncing state machines used by the monitor.

use serde_json::json;

use crate::models::{AlertDraft, NetworkInterface, Severity};

/// New (online, misses) after a probe that went unanswered.
pub fn after_miss(online: bool, misses: u32, threshold: u32) -> (bool, u32) {
    let misses = misses.saturating_add(1);
    (online && misses < threshold.max(1), misses)
}

/// Reports adapter changes once they have been seen twice in a row, so a Wi-Fi
/// blip or a half-finished DHCP renewal raises nothing.
#[derive(Default)]
pub struct InterfaceWatcher {
    stable: Option<Vec<NetworkInterface>>,
    candidate: Option<Vec<NetworkInterface>>,
}

impl InterfaceWatcher {
    /// `None` while nothing (confirmed) changed. The first call sets the baseline.
    pub fn observe(&mut self, current: &[NetworkInterface]) -> Option<Vec<AlertDraft>> {
        let Some(stable) = &self.stable else {
            self.stable = Some(current.to_vec());
            return None;
        };
        if same(stable, current) {
            self.candidate = None;
            return None;
        }
        if !self.candidate.as_ref().is_some_and(|c| same(c, current)) {
            self.candidate = Some(current.to_vec());
            return None;
        }
        let drafts = diff(stable, current);
        self.stable = Some(current.to_vec());
        self.candidate = None;
        Some(drafts)
    }
}

type Key<'a> = (&'a str, bool, Vec<(&'a str, u8, bool)>, &'a [String]);

/// Only what matters for identity: link speed and temporary IPv6 addresses
/// change all the time.
fn key(i: &NetworkInterface) -> Key<'_> {
    let v4 = i.ipv4.iter().map(|a| (a.address.as_str(), a.prefix, a.duplicate)).collect();
    (&i.id, i.up, v4, &i.gateways)
}

fn same(a: &[NetworkInterface], b: &[NetworkInterface]) -> bool {
    let sorted = |s: &[NetworkInterface]| {
        let mut k: Vec<_> = s.iter().map(|i| format!("{:?}", key(i))).collect();
        k.sort();
        k
    };
    sorted(a) == sorted(b)
}

fn diff(old: &[NetworkInterface], new: &[NetworkInterface]) -> Vec<AlertDraft> {
    let mut out = vec![];
    let mut push = |i: &NetworkInterface, change: &str, severity, before: Vec<String>, after: Vec<String>| {
        out.push(AlertDraft {
            kind: "interface_changed",
            severity,
            evidence: json!({ "interface": i.name, "change": change, "before": before, "after": after }),
            device_id: None,
            dedupe_key: format!("if:{}:{change}:{after:?}", i.id),
        });
    };
    let ips = |i: &NetworkInterface| i.ipv4.iter().map(|a| a.address.clone()).collect::<Vec<_>>();
    for n in new {
        match old.iter().find(|o| o.id == n.id) {
            None => push(n, "added", Severity::Info, vec![], ips(n)),
            Some(o) if o.up && !n.up => push(n, "disconnected", Severity::Low, ips(o), vec![]),
            Some(o) if !o.up && n.up => push(n, "connected", Severity::Info, vec![], ips(n)),
            Some(o) if o.up && ips(o) != ips(n) => push(n, "address", Severity::Info, ips(o), ips(n)),
            Some(o) if o.up && o.gateways != n.gateways => {
                push(n, "gateway", Severity::Low, o.gateways.clone(), n.gateways.clone())
            }
            _ => {}
        }
    }
    for o in old.iter().filter(|o| !new.iter().any(|n| n.id == o.id)) {
        push(o, "removed", Severity::Low, ips(o), vec![]);
    }
    out
}

/// Windows' own duplicate-address detection for this computer's addresses.
pub fn local_conflicts(all: &[NetworkInterface]) -> Vec<AlertDraft> {
    all.iter()
        .flat_map(|i| i.ipv4.iter().filter(|a| a.duplicate).map(move |a| (i, a)))
        .map(|(i, a)| AlertDraft {
            kind: "duplicate_ip",
            severity: Severity::High,
            evidence: json!({ "ip": a.address, "interface": i.name, "source": "windows_dad" }),
            device_id: None,
            dedupe_key: format!("dad:{}", a.address),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{models::InterfaceKind, network::interface::tests::iface};

    fn wifi(ip: &str, gw: &str) -> NetworkInterface {
        iface("wifi", InterfaceKind::Wifi, ip, 24, Some(gw))
    }

    #[test]
    fn offline_only_after_enough_misses() {
        assert_eq!(after_miss(true, 0, 3), (true, 1));
        assert_eq!(after_miss(true, 1, 3), (true, 2));
        assert_eq!(after_miss(true, 2, 3), (false, 3));
        assert_eq!(after_miss(false, 9, 3), (false, 10));
    }

    #[test]
    fn a_blip_is_ignored() {
        let (up, down) = (vec![wifi("192.168.1.8", "192.168.1.1")], vec![]);
        let mut w = InterfaceWatcher::default();
        assert!(w.observe(&up).is_none());
        assert!(w.observe(&down).is_none());
        assert!(w.observe(&up).is_none());
        assert!(w.observe(&down).is_none(), "the earlier blip must not count");
        assert_eq!(w.observe(&down).unwrap()[0].evidence["change"], "removed");
        assert!(w.observe(&down).is_none(), "reported once");
    }

    #[test]
    fn reports_disconnect_address_and_gateway() {
        let base = wifi("192.168.1.8", "192.168.1.1");
        let change = |n: NetworkInterface| diff(std::slice::from_ref(&base), &[n])[0].evidence["change"].clone();
        assert_eq!(change(NetworkInterface { up: false, ..base.clone() }), "disconnected");
        assert_eq!(change(wifi("192.168.1.9", "192.168.1.1")), "address");
        assert_eq!(change(wifi("192.168.1.8", "192.168.1.254")), "gateway");
    }

    #[test]
    fn link_speed_is_not_a_change() {
        let a = wifi("192.168.1.8", "192.168.1.1");
        let b = NetworkInterface { link_speed_bps: Some(1), ..a.clone() };
        assert!(same(&[a], &[b]));
    }

    #[test]
    fn reports_windows_detected_conflict() {
        let mut i = wifi("192.168.1.8", "192.168.1.1");
        assert!(local_conflicts(std::slice::from_ref(&i)).is_empty());
        i.ipv4[0].duplicate = true;
        assert_eq!(local_conflicts(&[i])[0].kind, "duplicate_ip");
    }
}
