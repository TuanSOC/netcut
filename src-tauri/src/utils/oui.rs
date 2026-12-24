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

const VENDOR_CATEGORY: &[(&str, &str)] = &[
    ("Apple", "smartphone"), ("Samsung", "smartphone"), ("Xiaomi", "smartphone"),
    ("Huawei", "smartphone"), ("OnePlus", "smartphone"), ("Google", "smartphone"),
    ("Sony Mobile", "smartphone"), ("OPPO", "smartphone"), ("Vivo", "smartphone"),
    ("HP", "printer"), ("Canon", "printer"), ("Brother", "printer"),
    ("Epson", "printer"), ("Lexmark", "printer"),
    ("Raspberry", "iot"), ("Espressif", "iot"), ("Arduino", "iot"),
    ("Tuya", "iot"), ("Shelly", "iot"),
    ("Intel", "computer"), ("Dell", "computer"), ("Lenovo", "computer"),
    ("ASUS", "computer"), ("Acer", "computer"), ("Microsoft", "computer"),
    ("Gigabyte", "computer"),
    ("Cisco", "router"), ("Ubiquiti", "router"), ("MikroTik", "router"),
    ("TP-Link", "router"), ("Netgear", "router"), ("D-Link", "router"), ("ZTE", "router"),
    ("Roku", "media"), ("Amazon", "media"), ("Sonos", "media"),
];

pub fn category_from_vendor(vendor: &str) -> Option<&'static str> {
    let lower = vendor.to_lowercase();
    VENDOR_CATEGORY.iter().find(|(pat, _)| lower.contains(&pat.to_lowercase())).map(|(_, cat)| *cat)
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

    #[test]
    fn categorizes_known_vendors() {
        assert_eq!(category_from_vendor("Apple, Inc."), Some("smartphone"));
        assert_eq!(category_from_vendor("HP Inc."), Some("printer"));
        assert_eq!(category_from_vendor("Raspberry Pi Foundation"), Some("iot"));
        assert_eq!(category_from_vendor("Unknown Vendor XYZ"), None);
        assert_eq!(category_from_vendor("apple, inc."), Some("smartphone"));
        assert_eq!(category_from_vendor("SAMSUNG ELECTRO-MECHANICS"), Some("smartphone"));
    }
}
