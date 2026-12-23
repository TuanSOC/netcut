//! Passive detection rules. Pure functions: evidence in, severity out.

use crate::{models::Severity, utils::mac::MacAddr};

/// An address flapping between two MACs within this window is a conflict,
/// not a new DHCP lease.
pub const FLAP_WINDOW_MS: i64 = 10 * 60 * 1000;
/// One MAC answering for at least this many addresses is worth a look.
pub const MULTI_CLAIM_THRESHOLD: usize = 4;

#[derive(Debug, Clone)]
pub struct BindingChange {
    pub old_mac: MacAddr,
    pub new_mac: MacAddr,
    /// MAC before `old_mac`, and when that earlier change happened.
    pub previous: Option<(MacAddr, i64)>,
    pub now: i64,
    pub is_gateway: bool,
    /// See `NetworkContext::continuous`.
    pub continuous: bool,
    /// The new MAC recently answered for a different address too.
    pub new_mac_has_other_ip: bool,
}

/// Judges an address that is now answered by a different MAC.
pub fn classify_binding_change(c: &BindingChange) -> (&'static str, Severity) {
    if c.is_gateway {
        // Classic ARP-spoofing picture: a known host now claims to be the gateway.
        return if c.new_mac_has_other_ip && c.continuous {
            ("gateway_mac_changed", Severity::Critical)
        } else if c.continuous {
            ("gateway_mac_changed", Severity::High)
        } else {
            // Probably another network that uses the same addresses.
            ("gateway_mac_changed", Severity::Medium)
        };
    }
    let flapped = c.previous.is_some_and(|(mac, at)| mac == c.new_mac && c.now - at <= FLAP_WINDOW_MS);
    if flapped {
        ("duplicate_ip", Severity::High)
    } else if c.new_mac_has_other_ip {
        ("mac_changed", Severity::Medium)
    } else {
        ("mac_changed", Severity::Low)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change() -> BindingChange {
        BindingChange {
            old_mac: MacAddr([0, 0, 0, 0, 0, 1]),
            new_mac: MacAddr([0, 0, 0, 0, 0, 2]),
            previous: None,
            now: 1_000_000_000,
            is_gateway: false,
            continuous: true,
            new_mac_has_other_ip: false,
        }
    }

    #[test]
    fn dhcp_reassignment_is_low() {
        assert_eq!(classify_binding_change(&change()), ("mac_changed", Severity::Low));
    }

    #[test]
    fn flapping_is_a_duplicate_ip_only_inside_the_window() {
        let at = |ago| BindingChange { previous: Some((change().new_mac, change().now - ago)), ..change() };
        assert_eq!(classify_binding_change(&at(60_000)), ("duplicate_ip", Severity::High));
        assert_eq!(classify_binding_change(&at(FLAP_WINDOW_MS + 1)).0, "mac_changed");
    }

    #[test]
    fn gateway_severity_depends_on_evidence() {
        let gw = BindingChange { is_gateway: true, ..change() };
        assert_eq!(classify_binding_change(&gw).1, Severity::High);
        let spoof = BindingChange { new_mac_has_other_ip: true, ..gw.clone() };
        assert_eq!(classify_binding_change(&spoof).1, Severity::Critical);
        let other_network = BindingChange { continuous: false, ..spoof };
        assert_eq!(classify_binding_change(&other_network).1, Severity::Medium);
    }
}
