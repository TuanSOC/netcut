use sqlx::SqlitePool;

use crate::{
    models::{DeviceTraffic, TopTalker},
    utils::error::AppResult,
};

pub async fn insert_batch(pool: &SqlitePool, rows: &[(i64, i64, i64, i64)]) -> AppResult<()> {
    let mut tx = pool.begin().await?;
    for &(device_id, at, rx, tx_val) in rows {
        sqlx::query("INSERT INTO device_traffic (device_id, at, rx_delta, tx_delta) VALUES (?1, ?2, ?3, ?4)")
            .bind(device_id)
            .bind(at)
            .bind(rx)
            .bind(tx_val)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn query_device(pool: &SqlitePool, device_id: i64, since: i64) -> AppResult<Vec<DeviceTraffic>> {
    Ok(sqlx::query_as("SELECT * FROM device_traffic WHERE device_id = ?1 AND at >= ?2 ORDER BY at")
        .bind(device_id)
        .bind(since)
        .fetch_all(pool)
        .await?)
}

pub async fn top_talkers(pool: &SqlitePool, since: i64, limit: i64) -> AppResult<Vec<TopTalker>> {
    let rows: Vec<TopTalker> = sqlx::query_as(
        "SELECT dt.device_id, d.name, d.ip,
                SUM(dt.rx_delta) AS total_rx, SUM(dt.tx_delta) AS total_tx
         FROM device_traffic dt
         JOIN devices d ON d.id = dt.device_id
         WHERE dt.at >= ?1
         GROUP BY dt.device_id
         ORDER BY (SUM(dt.rx_delta) + SUM(dt.tx_delta)) DESC
         LIMIT ?2",
    )
    .bind(since)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn prune(pool: &SqlitePool, before: i64) -> AppResult<u64> {
    let r = sqlx::query("DELETE FROM device_traffic WHERE at < ?1").bind(before).execute(pool).await?;
    Ok(r.rows_affected())
}
