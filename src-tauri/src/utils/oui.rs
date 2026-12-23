use std::{collections::HashMap, sync::OnceLock};

use super::mac::MacAddr;

/// IEEE registry snapshot (hex prefix, tab, organisation), sorted by prefix.
static RAW: &str = include_str!("../../resources/oui.tsv");

fn table() -> &'static HashMap<&'static str, &'static str> {
    static T: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    T.get_or_init(|| RAW.lines().filter_map(|l| l.split_once('\t')).collect())
}

/// Vendor of a MAC, longest prefix first (MA-S /36, MA-M /28, MA-L /24).
pub fn vendor(mac: &MacAddr) -> Option<&'static str> {
    if mac.is_randomized() {
        return None;
    }
    let hex: String = mac.0.iter().map(|b| format!("{b:02X}")).collect();
    [9, 7, 6].iter().find_map(|n| table().get(&hex[..*n]).copied())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_known_vendors() {
        let v = |s: &str| vendor(&s.parse().unwrap());
        assert!(v("00:50:56:E8:A7:71").unwrap().to_lowercase().contains("vmware"));
        assert_eq!(v("16:ED:8E:32:42:E8"), None, "randomized MACs have no vendor");
    }
}
