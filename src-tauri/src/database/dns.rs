use std::net::Ipv4Addr;

use sqlx::SqlitePool;

use crate::{
    models::DnsQuery,
    utils::{error::AppResult, mac::MacAddr},
};

/// The device that sent a query. DHCP reuses addresses, so the MAC decides; the
/// IP only counts for frames relayed by the gateway or this computer, or for
/// devices whose MAC was never learned.
pub async fn device_for(pool: &SqlitePool, mac: Option<MacAddr>, ip: Ipv4Addr) -> AppResult<Option<i64>> {
    let mac = mac.map(|m| m.to_string());
    let ip = ip.to_string();
    let by_mac: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM devices WHERE mac = ?1 AND (ip = ?2 OR (is_gateway = 0 AND is_local = 0))
         ORDER BY online DESC, last_seen DESC LIMIT 1",
    )
    .bind(&mac)
    .bind(&ip)
    .fetch_optional(pool)
    .await?;
    if by_mac.is_some() {
        return Ok(by_mac);
    }
    Ok(sqlx::query_scalar(
        "SELECT id FROM devices WHERE ip = ?2 AND (mac IS NULL OR EXISTS
             (SELECT 1 FROM devices r WHERE r.mac = ?1 AND (r.is_gateway = 1 OR r.is_local = 1)))
         ORDER BY online DESC, last_seen DESC LIMIT 1",
    )
    .bind(&mac)
    .bind(&ip)
    .fetch_optional(pool)
    .await?)
}

pub async fn upsert(pool: &SqlitePool, device_id: i64, domain: &str, query_type: &str, now: i64) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO dns_queries (device_id, domain, query_type, count, first_seen, last_seen)
         VALUES (?1, ?2, ?3, 1, ?4, ?4)
         ON CONFLICT (device_id, domain) DO UPDATE SET
           count = count + 1, last_seen = ?4, query_type = ?3",
    )
    .bind(device_id)
    .bind(domain)
    .bind(query_type)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn top_domains(pool: &SqlitePool, device_id: i64, limit: i64) -> AppResult<Vec<DnsQuery>> {
    Ok(sqlx::query_as(
        "SELECT * FROM dns_queries WHERE device_id = ?1 ORDER BY last_seen DESC LIMIT ?2",
    )
    .bind(device_id)
    .bind(limit)
    .fetch_all(pool)
    .await?)
}

pub async fn recent_all(pool: &SqlitePool, since: i64, limit: i64) -> AppResult<Vec<DnsQuery>> {
    Ok(sqlx::query_as(
        "SELECT * FROM dns_queries WHERE last_seen >= ?1 ORDER BY last_seen DESC LIMIT ?2",
    )
    .bind(since)
    .bind(limit)
    .fetch_all(pool)
    .await?)
}

pub async fn cleanup(pool: &SqlitePool, before: i64) -> AppResult<u64> {
    let r = sqlx::query("DELETE FROM dns_queries WHERE last_seen < ?1")
        .bind(before)
        .execute(pool)
        .await?;
    Ok(r.rows_affected())
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn device(pool: &SqlitePool, id: i64, ip: &str, mac: &str, online: bool, gateway: bool) {
        sqlx::query(
            "INSERT INTO devices (id, identity_key, ip, mac, network_cidr, method, confidence, online,
                 is_gateway, first_seen, last_seen)
             VALUES (?1, ?3, ?2, ?3, '192.168.1.0/24', 'arp', 'high', ?4, ?5, 1, ?1)",
        )
        .bind(id)
        .bind(ip)
        .bind(mac)
        .bind(online)
        .bind(gateway)
        .execute(pool)
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn reused_ip_is_attributed_by_mac() {
        let pool = crate::database::memory().await;
        let (gw, a, b) = ("DC:F8:B9:E6:85:7A", "02:11:22:33:44:01", "02:11:22:33:44:02");
        device(&pool, 1, "192.168.1.1", gw, true, true).await;
        device(&pool, 2, "192.168.1.24", a, false, false).await;
        device(&pool, 3, "192.168.1.24", b, true, false).await;
        let ip = Ipv4Addr::new(192, 168, 1, 24);
        let find = |mac: &str| device_for(&pool, mac.parse().ok(), ip);

        assert_eq!(find(a).await.unwrap(), Some(2));
        assert_eq!(find(b).await.unwrap(), Some(3));
        // Relayed by the gateway: whoever holds the address now.
        assert_eq!(find(gw).await.unwrap(), Some(3));
        // A device no scan has found yet must not be credited to a previous holder.
        assert_eq!(find("02:00:00:00:00:01").await.unwrap(), None);
    }
}
