//! Best-effort device category. A guess the user can always override.

/// `None` when the evidence is too weak to say anything.
pub fn guess_category(
    hostname: Option<&str>,
    vendor: Option<&str>,
    ports: &[u16],
    os: Option<&str>,
    is_gateway: bool,
    is_local: bool,
) -> Option<&'static str> {
    if is_gateway {
        return Some("router");
    }
    let h = hostname.unwrap_or_default().to_lowercase();
    let v = vendor.unwrap_or_default().to_lowercase();
    let host = |w: &[&str]| w.iter().any(|w| h.contains(w));
    let vend = |w: &[&str]| w.iter().any(|w| v.contains(w));
    let port = |w: &[u16]| w.iter().any(|p| ports.contains(p));

    // The host name is chosen for the device, so it beats the chip vendor.
    if host(&["iphone", "ipad", "android", "galaxy", "pixel", "redmi", "oppo", "vivo-", "huawei-p"]) || port(&[62078]) {
        Some("smartphone")
    } else if host(&["macbook", "laptop", "thinkpad", "notebook"]) {
        Some("laptop")
    } else if host(&["printer", "laserjet", "officejet", "deskjet"])
        || vend(&["brother industries", "canon inc", "seiko epson", "kyocera", "lexmark", "ricoh"])
        || port(&[9100, 515, 631])
    {
        Some("printer")
    } else if host(&["nas", "server", "srv-", "proxmox", "esxi", "synology"])
        || vend(&["synology", "qnap", "super micro"])
        || port(&[32400, 548, 5001, 2049])
    {
        Some("server")
    } else if host(&["desktop-", "imac", "-pc"]) || is_local || port(&[3389]) || (port(&[445]) && os == Some("windows"))
    {
        Some("computer")
    } else if host(&["router", "gateway", "openwrt"]) || vend(&["mikrotik", "ubiquiti", "ruckus"]) {
        Some("router")
    } else if host(&["esp-", "esp32", "esp8266", "chromecast", "smarttv", "bravia", "camera", "ipcam", "roborock"])
        || vend(&[
            "espressif",
            "tuya",
            "hikvision",
            "dahua",
            "sonos",
            "nest labs",
            "ezviz",
            "shelly",
            "signify",
            "philips lighting",
            "roborock",
            "imou",
        ])
        || port(&[1883, 8883])
    {
        Some("iot")
    } else {
        None
    }
}

/// A coarse OS family from a reply TTL. Only a hint; devices can set any TTL.
pub fn os_from_ttl(ttl: u8) -> Option<&'static str> {
    match ttl {
        0 => None,
        1..=64 => Some("unix"),
        65..=128 => Some("windows"),
        _ => Some("network"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifies_from_evidence() {
        let g = |h, v| guess_category(h, v, &[], None, false, false);
        assert_eq!(guess_category(Some("iphone"), None, &[], None, true, false), Some("router"));
        assert_eq!(guess_category(None, None, &[], None, false, true), Some("computer"));
        assert_eq!(guess_category(None, None, &[9100], None, false, false), Some("printer"));
        assert_eq!(guess_category(None, None, &[3389], None, false, false), Some("computer"));
        assert_eq!(guess_category(None, None, &[445], Some("windows"), false, false), Some("computer"));
        assert_eq!(guess_category(None, None, &[445], Some("unix"), false, false), None, "SMB alone is not enough");
        assert_eq!(os_from_ttl(64), Some("unix"));
        assert_eq!(os_from_ttl(128), Some("windows"));
        assert_eq!(os_from_ttl(250), Some("network"));
        assert_eq!(g(Some("Annas-iPhone"), Some("Apple, Inc.")), Some("smartphone"));
        assert_eq!(g(None, Some("Espressif Inc.")), Some("iot"));
        assert_eq!(g(None, Some("Brother Industries, LTD.")), Some("printer"));
        assert_eq!(g(None, Some("Apple, Inc.")), None, "a vendor that makes many kinds proves nothing");
        assert_eq!(g(None, None), None);
    }
}
