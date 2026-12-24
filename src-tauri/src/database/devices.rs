use std::collections::HashMap;

use sqlx::SqlitePool;

use crate::{
    models::{Device, DeviceEvent, DeviceUpdate, LatencyPoint, TimelinePoint},
    utils::error::{AppError, AppResult},
};

async fn tags(pool: &SqlitePool) -> AppResult<HashMap<i64, Vec<String>>> {
    let rows: Vec<(i64, String)> =
        sqlx::query_as("SELECT device_id, tag FROM device_tags ORDER BY tag").fetch_all(pool).await?;
    let mut map: HashMap<i64, Vec<String>> = HashMap::new();
    for (id, tag) in rows {
        map.entry(id).or_default().push(tag);
    }
    Ok(map)
}

pub async fn list(pool: &SqlitePool) -> AppResult<Vec<Device>> {
    let mut devices: Vec<Device> = sqlx::query_as(
        "SELECT *, COALESCE((SELECT MIN(at) FROM device_observations o WHERE o.device_id = devices.id
             AND o.kind IN ('online', 'first_seen')
             AND o.at > COALESCE((SELECT MAX(at) FROM device_observations x
                 WHERE x.device_id = devices.id AND x.kind = 'offline'), 0)), first_seen) AS online_since
         FROM devices ORDER BY id",
    )
    .fetch_all(pool)
    .await?;
    let mut tags = tags(pool).await?;
    for d in &mut devices {
        d.tags = tags.remove(&d.id).unwrap_or_default();
    }
    Ok(devices)
}

pub async fn update(pool: &SqlitePool, id: i64, u: &DeviceUpdate) -> AppResult<()> {
    let mut tx = pool.begin().await?;
    // The category only becomes the user's once they actually change it.
    let r = sqlx::query(
        "UPDATE devices SET name = ?1, description = ?2,
         category_by_user = category_by_user OR category <> ?3, category = ?3,
         trust = ?4, group_name = ?5, owner = ?7 WHERE id = ?6",
    )
    .bind(&u.name)
    .bind(&u.description)
    .bind(&u.category)
    .bind(&u.trust)
    .bind(&u.group_name)
    .bind(id)
    .bind(&u.owner)
    .execute(&mut *tx)
    .await?;
    if r.rows_affected() == 0 {
        return Err(AppError::NotFound(format!("device {id}")));
    }
    sqlx::query("DELETE FROM device_tags WHERE device_id = ?").bind(id).execute(&mut *tx).await?;
    for t in &u.tags {
        sqlx::query("INSERT INTO device_tags (device_id, tag) VALUES (?, ?)")
            .bind(id)
            .bind(t)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn delete(pool: &SqlitePool, id: i64) -> AppResult<()> {
    // Deleting the policy with the device would strand its rule on the router.
    let policy: Option<i64> = sqlx::query_scalar("SELECT device_id FROM access_policies WHERE device_id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await?;
    if policy.is_some() {
        return Err(AppError::PolicyActive);
    }
    let cut: Option<i64> = sqlx::query_scalar("SELECT device_id FROM cuts WHERE device_id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await?;
    if cut.is_some() {
        return Err(AppError::CutActive);
    }
    let r = sqlx::query("DELETE FROM devices WHERE id = ?").bind(id).execute(pool).await?;
    if r.rows_affected() == 0 {
        return Err(AppError::NotFound(format!("device {id}")));
    }
    Ok(())
}

pub async fn history(pool: &SqlitePool, id: i64, limit: i64) -> AppResult<Vec<DeviceEvent>> {
    Ok(sqlx::query_as(
        "SELECT id, at, kind, ip, mac, detail FROM device_observations WHERE device_id = ?
         ORDER BY at DESC, id DESC LIMIT ?",
    )
    .bind(id)
    .bind(limit)
    .fetch_all(pool)
    .await?)
}

/// Recent round-trip samples for one device, oldest first.
pub async fn latency(pool: &SqlitePool, id: i64, limit: i64) -> AppResult<Vec<LatencyPoint>> {
    let mut rows: Vec<LatencyPoint> =
        sqlx::query_as("SELECT at, rtt_ms FROM latency_history WHERE device_id = ? ORDER BY at DESC LIMIT ?")
            .bind(id)
            .bind(limit)
            .fetch_all(pool)
            .await?;
    rows.reverse();
    Ok(rows)
}

pub async fn timeline(pool: &SqlitePool, since: i64, bucket_ms: i64) -> AppResult<Vec<TimelinePoint>> {
    Ok(sqlx::query_as(
        "SELECT (at / ?1) * ?1 AS at, COUNT(DISTINCT device_id) AS count
         FROM device_observations
         WHERE at >= ?2 AND kind IN ('online', 'first_seen')
         GROUP BY at / ?1
         ORDER BY at",
    )
    .bind(bucket_ms)
    .bind(since)
    .fetch_all(pool)
    .await?)
}

/// Stores deep-enrichment facts and the derived model label. The category is
/// filled in only while still "unknown", never overwriting the user's choice.
pub async fn update_enrichment(
    pool: &SqlitePool,
    id: i64,
    model: Option<&str>,
    enrichment: &crate::models::Enrichment,
) -> AppResult<()> {
    let json = serde_json::to_string(enrichment)?;
    sqlx::query("UPDATE devices SET model = ?1, enrichment = ?2 WHERE id = ?3")
        .bind(model)
        .bind(json)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Persists open ports and optional OS/hostname findings from an Nmap scan.
pub async fn update_nmap_findings(
    pool: &SqlitePool,
    id: i64,
    open_ports: &[u16],
    os_hint: Option<&str>,
    hostname: Option<&str>,
) -> AppResult<()> {
    let ports_json = serde_json::to_string(open_ports)?;
    sqlx::query(
        "UPDATE devices
         SET open_ports = ?1,
             os_hint = COALESCE(?2, os_hint),
             hostname = COALESCE(hostname, ?3)
         WHERE id = ?4",
    )
    .bind(ports_json)
    .bind(os_hint)
    .bind(hostname)
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}
