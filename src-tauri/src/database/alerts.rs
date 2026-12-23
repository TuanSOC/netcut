use sqlx::{SqliteConnection, SqlitePool};

use crate::{
    models::{Alert, AlertDraft},
    utils::error::AppResult,
};

/// The same finding is not raised again within this time.
pub const COOLDOWN_MS: i64 = 30 * 60 * 1000;

const COLUMNS: &str = "id, at, kind, severity, evidence, device_id, acknowledged";

/// Stores the alert unless it repeats a recent one.
pub async fn insert(c: &mut SqliteConnection, d: &AlertDraft, now: i64) -> AppResult<Option<Alert>> {
    let recent: Option<i64> = sqlx::query_scalar("SELECT id FROM alerts WHERE dedupe_key = ? AND at > ? LIMIT 1")
        .bind(&d.dedupe_key)
        .bind(now - COOLDOWN_MS)
        .fetch_optional(&mut *c)
        .await?;
    if recent.is_some() {
        return Ok(None);
    }
    let sql = format!(
        "INSERT INTO alerts (at, kind, severity, evidence, device_id, dedupe_key)
         VALUES (?, ?, ?, ?, ?, ?) RETURNING {COLUMNS}"
    );
    let a = sqlx::query_as(&sql)
        .bind(now)
        .bind(d.kind)
        .bind(d.severity.as_str())
        .bind(d.evidence.to_string())
        .bind(d.device_id)
        .bind(&d.dedupe_key)
        .fetch_one(c)
        .await?;
    Ok(Some(a))
}

pub async fn list(pool: &SqlitePool, limit: i64) -> AppResult<Vec<Alert>> {
    let sql = format!("SELECT {COLUMNS} FROM alerts ORDER BY at DESC, id DESC LIMIT ?");
    Ok(sqlx::query_as(&sql).bind(limit).fetch_all(pool).await?)
}

/// `None` acknowledges everything.
pub async fn acknowledge(pool: &SqlitePool, id: Option<i64>) -> AppResult<u64> {
    let r = sqlx::query("UPDATE alerts SET acknowledged = 1 WHERE acknowledged = 0 AND (?1 IS NULL OR id = ?1)")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(r.rows_affected())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{database, models::Severity};

    #[tokio::test]
    async fn cooldown_and_acknowledge() {
        let pool = database::memory().await;
        let d = AlertDraft {
            kind: "duplicate_ip",
            severity: Severity::High,
            evidence: serde_json::json!({ "ip": "10.0.0.1" }),
            device_id: None,
            dedupe_key: "k".into(),
        };
        let mut c = pool.acquire().await.unwrap();
        assert!(insert(&mut c, &d, 1_000).await.unwrap().is_some());
        assert!(insert(&mut c, &d, 2_000).await.unwrap().is_none());
        assert!(insert(&mut c, &d, 1_001 + COOLDOWN_MS).await.unwrap().is_some());
        drop(c);

        let all = list(&pool, 10).await.unwrap();
        assert_eq!((all.len(), all[0].severity.as_str()), (2, "HIGH"));
        assert_eq!(all[0].evidence["ip"], "10.0.0.1");
        assert_eq!(acknowledge(&pool, Some(all[0].id)).await.unwrap(), 1);
        assert_eq!(acknowledge(&pool, None).await.unwrap(), 1);
    }
}
