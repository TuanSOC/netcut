use sqlx::SqlitePool;

use crate::utils::error::AppResult;

/// One active cut as stored. The addresses are kept as text exactly as they
/// went into the frames, so a restore after a crash is identical to a normal one.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct CutRow {
    pub device_id: i64,
    pub interface_id: String,
    pub victim_ip: String,
    pub victim_mac: String,
    pub gateway_ip: String,
    pub gateway_mac: String,
    pub started_at: i64,
    pub actor: String,
}

pub async fn list(pool: &SqlitePool) -> AppResult<Vec<CutRow>> {
    Ok(sqlx::query_as("SELECT * FROM cuts ORDER BY device_id").fetch_all(pool).await?)
}

pub async fn insert(pool: &SqlitePool, c: &CutRow) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO cuts (device_id, interface_id, victim_ip, victim_mac, gateway_ip, gateway_mac, started_at, actor)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT (device_id) DO UPDATE SET interface_id = ?2, victim_ip = ?3, victim_mac = ?4,
           gateway_ip = ?5, gateway_mac = ?6, started_at = ?7, actor = ?8",
    )
    .bind(c.device_id)
    .bind(&c.interface_id)
    .bind(&c.victim_ip)
    .bind(&c.victim_mac)
    .bind(&c.gateway_ip)
    .bind(&c.gateway_mac)
    .bind(c.started_at)
    .bind(&c.actor)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn delete(pool: &SqlitePool, device_id: i64) -> AppResult<()> {
    sqlx::query("DELETE FROM cuts WHERE device_id = ?").bind(device_id).execute(pool).await?;
    Ok(())
}

pub async fn clear(pool: &SqlitePool) -> AppResult<()> {
    sqlx::query("DELETE FROM cuts").execute(pool).await?;
    Ok(())
}
