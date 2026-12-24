use sqlx::SqlitePool;

use crate::{
    models::{NewSchedule, Schedule},
    utils::error::AppResult,
};

pub async fn list(pool: &SqlitePool) -> AppResult<Vec<Schedule>> {
    Ok(sqlx::query_as("SELECT * FROM schedules ORDER BY id").fetch_all(pool).await?)
}

pub async fn list_enabled(pool: &SqlitePool) -> AppResult<Vec<Schedule>> {
    Ok(sqlx::query_as("SELECT * FROM schedules WHERE enabled = 1 ORDER BY id").fetch_all(pool).await?)
}

pub async fn insert(pool: &SqlitePool, s: &NewSchedule, now: i64) -> AppResult<Schedule> {
    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO schedules (device_id, action, cron_days, start_min, end_min, created_at) VALUES (?1,?2,?3,?4,?5,?6) RETURNING id",
    )
    .bind(s.device_id)
    .bind(&s.action)
    .bind(s.cron_days)
    .bind(s.start_min)
    .bind(s.end_min)
    .bind(now)
    .fetch_one(pool)
    .await?;
    Ok(Schedule {
        id,
        device_id: s.device_id,
        action: s.action.clone(),
        cron_days: s.cron_days,
        start_min: s.start_min,
        end_min: s.end_min,
        enabled: true,
        created_at: now,
    })
}

pub async fn update_enabled(pool: &SqlitePool, id: i64, enabled: bool) -> AppResult<()> {
    sqlx::query("UPDATE schedules SET enabled = ?1 WHERE id = ?2")
        .bind(enabled)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn delete(pool: &SqlitePool, id: i64) -> AppResult<()> {
    sqlx::query("DELETE FROM schedules WHERE id = ?1").bind(id).execute(pool).await?;
    Ok(())
}
