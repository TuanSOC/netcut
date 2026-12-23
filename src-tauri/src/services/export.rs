use chrono::{DateTime, SecondsFormat};
use serde_json::json;
use sqlx::SqlitePool;

use crate::{
    database,
    models::Device,
    utils::{error::AppResult, now_ms},
};

fn iso(ms: i64) -> String {
    DateTime::from_timestamp_millis(ms).map(|d| d.to_rfc3339_opts(SecondsFormat::Secs, true)).unwrap_or_default()
}

/// Host names come from other machines. Excel runs cells starting with these
/// characters as formulas, so such cells are prefixed with an apostrophe.
fn cell(s: &str) -> String {
    if s.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{s}")
    } else {
        s.to_string()
    }
}

pub fn devices_csv(devices: &[Device]) -> AppResult<Vec<u8>> {
    // The BOM makes Excel read UTF-8, which Vietnamese names need.
    let mut w = csv::Writer::from_writer(vec![0xEF, 0xBB, 0xBF]);
    w.write_record([
        "status",
        "name",
        "hostname",
        "ip",
        "other_ips",
        "ipv6",
        "mac",
        "vendor",
        "category",
        "trust",
        "group",
        "tags",
        "network",
        "method",
        "confidence",
        "first_seen",
        "last_seen",
        "description",
    ])?;
    for d in devices {
        w.write_record(
            [
                if d.online { "online" } else { "offline" },
                d.name.as_deref().unwrap_or_default(),
                d.hostname.as_deref().unwrap_or_default(),
                &d.ip,
                &d.other_ips.join(" "),
                &d.ipv6.join(" "),
                d.mac.as_deref().unwrap_or_default(),
                d.vendor.as_deref().unwrap_or_default(),
                &d.category,
                &d.trust,
                d.group_name.as_deref().unwrap_or_default(),
                &d.tags.join(" "),
                &d.network_cidr,
                &d.method,
                &d.confidence,
                &iso(d.first_seen),
                &iso(d.last_seen),
                &d.description,
            ]
            .map(cell),
        )?;
    }
    w.into_inner().map_err(|e| crate::utils::error::AppError::Internal(e.to_string()))
}

/// Full report: inventory, alerts and scans.
pub async fn report_json(pool: &SqlitePool) -> AppResult<Vec<u8>> {
    let report = json!({
        "generator": concat!("LAN Manager Pro ", env!("CARGO_PKG_VERSION")),
        "generatedAt": iso(now_ms()),
        "timestamps": "Unix milliseconds, UTC",
        "devices": database::devices::list(pool).await?,
        "alerts": database::alerts::list(pool, 10_000).await?,
        "scans": database::misc::list_scans(pool, 10_000).await?,
    });
    Ok(serde_json::to_vec_pretty(&report)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutralizes_formulas() {
        assert_eq!(cell("=HYPERLINK(1)"), "'=HYPERLINK(1)");
        assert_eq!(cell("@x"), "'@x");
        assert_eq!(cell("Máy in"), "Máy in");
    }

    #[tokio::test]
    async fn exports_devices() {
        let pool = database::memory().await;
        sqlx::query(
            "INSERT INTO devices (identity_key, ip, hostname, name, network_cidr, method, confidence, first_seen, last_seen)
             VALUES ('k', '10.0.0.5', '=cmd', 'Máy in, tầng 2', '10.0.0.0/24', 'arp', 'high', 0, 0)",
        )
        .execute(&pool)
        .await
        .unwrap();
        let devices = database::devices::list(&pool).await.unwrap();
        let csv = String::from_utf8(devices_csv(&devices).unwrap()).unwrap();
        assert!(csv.starts_with('\u{feff}'));
        assert!(csv.contains("\"Máy in, tầng 2\",'=cmd,10.0.0.5"));
        assert!(csv.contains("1970-01-01T00:00:00Z"));
        let v: serde_json::Value = serde_json::from_slice(&report_json(&pool).await.unwrap()).unwrap();
        assert_eq!(v["devices"][0]["ip"], "10.0.0.5");
    }
}
