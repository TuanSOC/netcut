//! Scan sessions, settings, interfaces, traffic history and maintenance.

use std::path::Path;

use sqlx::SqlitePool;

use crate::{
    models::{NetworkInterface, ScanSession, Settings, TrafficPoint},
    utils::error::{AppError, AppResult},
};

const DAY_MS: i64 = 24 * 3600 * 1000;

pub async fn insert_scan(pool: &SqlitePool, s: &ScanSession) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO scan_sessions (id, cidr, interface_name, origin, status, started_at, hosts_total)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&s.id)
    .bind(&s.cidr)
    .bind(&s.interface_name)
    .bind(&s.origin)
    .bind(&s.status)
    .bind(s.started_at)
    .bind(s.hosts_total)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn finish_scan(pool: &SqlitePool, s: &ScanSession) -> AppResult<()> {
    sqlx::query(
        "UPDATE scan_sessions SET status = ?, finished_at = ?, hosts_scanned = ?, hosts_found = ?,
         new_devices = ?, error = ? WHERE id = ?",
    )
    .bind(&s.status)
    .bind(s.finished_at)
    .bind(s.hosts_scanned)
    .bind(s.hosts_found)
    .bind(s.new_devices)
    .bind(&s.error)
    .bind(&s.id)
    .execute(pool)
    .await?;
    Ok(())
}

/// Scans still "running" at startup were cut off by a crash or shutdown.
pub async fn close_interrupted_scans(pool: &SqlitePool) -> AppResult<u64> {
    let r =
        sqlx::query("UPDATE scan_sessions SET status = 'interrupted' WHERE status = 'running'").execute(pool).await?;
    Ok(r.rows_affected())
}

pub async fn list_scans(pool: &SqlitePool, limit: i64) -> AppResult<Vec<ScanSession>> {
    Ok(sqlx::query_as("SELECT * FROM scan_sessions ORDER BY started_at DESC LIMIT ?")
        .bind(limit)
        .fetch_all(pool)
        .await?)
}

/// Missing or unreadable values fall back to defaults.
pub async fn load_settings(pool: &SqlitePool) -> AppResult<Settings> {
    let rows: Vec<(String, String)> = sqlx::query_as("SELECT key, value FROM settings").fetch_all(pool).await?;
    let map: serde_json::Map<String, serde_json::Value> =
        rows.into_iter().filter_map(|(k, v)| Some((k, serde_json::from_str(&v).ok()?))).collect();
    let s: Settings = serde_json::from_value(map.into()).unwrap_or_default();
    Ok(if s.validate().is_ok() { s } else { Settings::default() })
}

pub async fn save_settings(pool: &SqlitePool, s: &Settings) -> AppResult<()> {
    let serde_json::Value::Object(map) = serde_json::to_value(s)? else {
        return Err(AppError::Internal("settings are not an object".into()));
    };
    let mut tx = pool.begin().await?;
    for (k, v) in map {
        sqlx::query(
            "INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        )
        .bind(k)
        .bind(v.to_string())
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn upsert_interfaces(pool: &SqlitePool, all: &[NetworkInterface], now: i64) -> AppResult<()> {
    let mut tx = pool.begin().await?;
    for i in all {
        let kind = serde_json::to_value(i.kind)?;
        sqlx::query(
            "INSERT INTO network_interfaces (id, name, description, kind, mac, details, first_seen, last_seen)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)
             ON CONFLICT (id) DO UPDATE SET name = excluded.name, description = excluded.description,
             kind = excluded.kind, mac = excluded.mac, details = excluded.details, last_seen = excluded.last_seen",
        )
        .bind(&i.id)
        .bind(&i.name)
        .bind(&i.description)
        .bind(kind.as_str())
        .bind(&i.mac)
        .bind(serde_json::to_string(i)?)
        .bind(now)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn insert_traffic(pool: &SqlitePool, interface_id: &str, p: &TrafficPoint) -> AppResult<()> {
    sqlx::query("INSERT OR REPLACE INTO traffic_history (interface_id, at, rx_bps, tx_bps) VALUES (?, ?, ?, ?)")
        .bind(interface_id)
        .bind(p.at)
        .bind(p.rx_bps)
        .bind(p.tx_bps)
        .execute(pool)
        .await?;
    Ok(())
}

/// Averages the range down to at most ~300 points.
pub async fn traffic_history(
    pool: &SqlitePool,
    interface_id: &str,
    from: i64,
    to: i64,
) -> AppResult<Vec<TrafficPoint>> {
    let bucket = ((to - from) / 300).max(60_000);
    Ok(sqlx::query_as(
        "SELECT (at / ?1) * ?1 AS at, AVG(rx_bps) AS rx_bps, AVG(tx_bps) AS tx_bps FROM traffic_history
         WHERE interface_id = ?2 AND at BETWEEN ?3 AND ?4 GROUP BY at / ?1 ORDER BY 1",
    )
    .bind(bucket)
    .bind(interface_id)
    .bind(from)
    .bind(to)
    .fetch_all(pool)
    .await?)
}

/// Deletes history past its retention. Devices themselves are never deleted.
pub async fn prune(pool: &SqlitePool, retention_days: u32, now: i64) -> AppResult<()> {
    let cutoff = now - i64::from(retention_days) * DAY_MS;
    for sql in [
        "DELETE FROM alerts WHERE at < ?",
        "DELETE FROM device_observations WHERE at < ? AND kind <> 'first_seen'",
        "DELETE FROM scan_sessions WHERE started_at < ?",
        "DELETE FROM traffic_history WHERE at < ?",
        "DELETE FROM latency_history WHERE at < ?",
        "DELETE FROM device_traffic WHERE at < ?",
        "DELETE FROM dns_queries WHERE last_seen < ?",
    ] {
        sqlx::query(sql).bind(cutoff).execute(pool).await?;
    }
    Ok(())
}

/// Consistent copy of the live database. Written next to the destination and
/// then renamed, so a failure never destroys an existing backup.
pub async fn backup(pool: &SqlitePool, dest: &Path) -> AppResult<()> {
    let mut tmp = dest.as_os_str().to_owned();
    tmp.push(format!(".{}.tmp", uuid::Uuid::new_v4().simple()));
    let tmp = std::path::PathBuf::from(tmp);
    let name = tmp.to_str().ok_or_else(|| AppError::InvalidInput("path is not valid Unicode".into()))?;
    let copied = sqlx::query("VACUUM INTO ?").bind(name).execute(pool).await;
    let done = match copied {
        Ok(_) => tokio::fs::rename(&tmp, dest).await.map_err(AppError::from),
        Err(e) => Err(e.into()),
    };
    if done.is_err() {
        let _ = tokio::fs::remove_file(&tmp).await;
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database;

    #[tokio::test]
    async fn settings_round_trip_and_survive_corruption() {
        let pool = database::memory().await;
        assert_eq!(load_settings(&pool).await.unwrap(), Settings::default());
        let s = Settings { language: "en".into(), poll_interval_secs: 60, ..Default::default() };
        save_settings(&pool, &s).await.unwrap();
        assert_eq!(load_settings(&pool).await.unwrap(), s);
        sqlx::query("UPDATE settings SET value = '-5' WHERE key = 'pollIntervalSecs'").execute(&pool).await.unwrap();
        assert_eq!(load_settings(&pool).await.unwrap(), Settings::default());
    }

    #[tokio::test]
    async fn interrupted_scans_are_closed() {
        let pool = database::memory().await;
        let s = ScanSession {
            id: "x".into(),
            cidr: "10.0.0.0/24".into(),
            interface_name: "wifi".into(),
            origin: "manual".into(),
            status: "running".into(),
            started_at: 1,
            finished_at: None,
            hosts_total: 254,
            hosts_scanned: 0,
            hosts_found: 0,
            new_devices: 0,
            error: None,
        };
        insert_scan(&pool, &s).await.unwrap();
        assert_eq!(close_interrupted_scans(&pool).await.unwrap(), 1);
        assert_eq!(list_scans(&pool, 5).await.unwrap()[0].status, "interrupted");
    }

    #[tokio::test]
    async fn migrates_file_and_backs_up() {
        let dir = tempfile::tempdir().unwrap();
        let pool = database::open(&dir.path().join("a.db")).await.unwrap();
        save_settings(&pool, &Settings { retention_days: 7, ..Default::default() }).await.unwrap();
        let dest = dir.path().join("bản sao.db");
        backup(&pool, &dest).await.unwrap();
        backup(&pool, &dest).await.unwrap(); // overwriting works
        pool.close().await;
        let copy = database::open(&dest).await.unwrap();
        assert_eq!(load_settings(&copy).await.unwrap().retention_days, 7);
        copy.close().await;
    }

    #[tokio::test]
    async fn traffic_is_bucketed_and_pruned() {
        let pool = database::memory().await;
        for m in 0..10 {
            let p = TrafficPoint { at: m * 60_000, rx_bps: 10.0, tx_bps: m as f64 };
            insert_traffic(&pool, "i", &p).await.unwrap();
        }
        assert_eq!(traffic_history(&pool, "i", 0, 600_000).await.unwrap().len(), 10);
        assert!(traffic_history(&pool, "i", 0, 300 * 600_000).await.unwrap().len() <= 1);
        prune(&pool, 1, DAY_MS + 300_000).await.unwrap();
        assert_eq!(traffic_history(&pool, "i", 0, 600_000).await.unwrap().len(), 5);
    }

    #[tokio::test]
    async fn per_device_activity_is_pruned() {
        let pool = database::memory().await;
        sqlx::query(
            "INSERT INTO devices (id, identity_key, ip, network_cidr, method, confidence, first_seen, last_seen)
             VALUES (1, 'k', '10.0.0.2', '10.0.0.0/24', 'arp', 'high', 1, 1)",
        )
        .execute(&pool)
        .await
        .unwrap();
        for (domain, at) in [("old.example", 1), ("new.example", DAY_MS)] {
            database::dns::upsert(&pool, 1, domain, "A", at).await.unwrap();
            database::traffic::insert_batch(&pool, &[(1, at, 5, 5)]).await.unwrap();
        }
        prune(&pool, 1, DAY_MS + 100).await.unwrap();
        let left = database::dns::top_domains(&pool, 1, 10).await.unwrap();
        assert_eq!(left.iter().map(|q| q.domain.as_str()).collect::<Vec<_>>(), ["new.example"]);
        assert_eq!(database::traffic::query_device(&pool, 1, 0).await.unwrap().len(), 1);
    }
}
