use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};

use crate::utils::error::{AppError, AppResult};

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct RouterRow {
    pub id: i64,
    pub kind: String,
    pub network_cidr: String,
    pub base_url: String,
    pub username: String,
    #[serde(skip)]
    pub secret: Vec<u8>,
    pub site: String,
    pub cert_sha256: Option<String>,
    pub identity: String,
    pub last_ok_at: Option<i64>,
    pub last_error: Option<String>,
}

/// The administrator's intent, as also stored in the audit log for undo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Policy {
    /// `blocked`, `quarantined`, `allowed_until`, `scheduled` or `open`.
    pub mode: String,
    /// Unix ms. End of a block, or end of permitted access for `allowed_until`.
    pub until: Option<i64>,
    /// Bit 0 is Monday. The day on which a window starts.
    pub days: i64,
    /// Minutes after local midnight.
    pub start_min: i64,
    pub end_min: i64,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Access {
    pub device_id: i64,
    #[sqlx(flatten)]
    #[serde(flatten)]
    pub policy: Policy,
    pub reason: String,
    pub actor: String,
    pub updated_at: i64,
    /// `pending`, `confirmed` or `failed`.
    pub state: String,
    /// What the router last reported, not what was asked for.
    pub blocked: bool,
    pub error: Option<String>,
    pub checked_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct AuditEntry {
    pub id: i64,
    pub at: i64,
    pub actor: String,
    pub action: String,
    pub device_id: Option<i64>,
    pub target: String,
    pub reason: String,
    pub policy_before: Option<String>,
    pub policy_after: Option<String>,
    pub result: String,
    pub error: Option<String>,
    pub undone: bool,
}

pub async fn routers(pool: &SqlitePool) -> AppResult<Vec<RouterRow>> {
    Ok(sqlx::query_as("SELECT * FROM routers ORDER BY id").fetch_all(pool).await?)
}

/// Replaces the router of the same network, which is how credentials are updated.
pub async fn save_router(pool: &SqlitePool, r: &RouterRow) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO routers (kind, network_cidr, base_url, username, secret, site, cert_sha256, identity, last_ok_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
         ON CONFLICT (network_cidr) DO UPDATE SET kind = ?1, base_url = ?3, username = ?4, secret = ?5, site = ?6,
           cert_sha256 = ?7, identity = ?8, last_ok_at = ?9, last_error = NULL",
    )
    .bind(&r.kind)
    .bind(&r.network_cidr)
    .bind(&r.base_url)
    .bind(&r.username)
    .bind(&r.secret)
    .bind(&r.site)
    .bind(&r.cert_sha256)
    .bind(&r.identity)
    .bind(r.last_ok_at)
    .execute(pool)
    .await?;
    Ok(())
}

/// Refused while policies exist: their rules would stay on the router unnoticed.
pub async fn delete_router(pool: &SqlitePool, id: i64) -> AppResult<()> {
    let r = sqlx::query(
        "DELETE FROM routers WHERE id = ?1 AND NOT EXISTS (SELECT 1 FROM access_policies p
         JOIN devices d ON d.id = p.device_id WHERE d.network_cidr = routers.network_cidr)",
    )
    .bind(id)
    .execute(pool)
    .await?;
    if r.rows_affected() == 1 {
        return Ok(());
    }
    let exists = routers(pool).await?.iter().any(|r| r.id == id);
    Err(if exists { AppError::PolicyActive } else { AppError::NotFound(format!("router {id}")) })
}

pub async fn router_result(pool: &SqlitePool, id: i64, error: Option<&str>, now: i64) -> AppResult<()> {
    sqlx::query(
        "UPDATE routers SET last_error = ?2, last_ok_at = CASE WHEN ?2 IS NULL THEN ?3 ELSE last_ok_at END WHERE id = ?1",
    )
    .bind(id)
    .bind(error)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn list(pool: &SqlitePool) -> AppResult<Vec<Access>> {
    Ok(sqlx::query_as("SELECT * FROM access_policies ORDER BY device_id").fetch_all(pool).await?)
}

pub async fn get_policy(c: &mut SqliteConnection, device_id: i64) -> AppResult<Option<Policy>> {
    Ok(sqlx::query_as("SELECT mode, until, days, start_min, end_min FROM access_policies WHERE device_id = ?")
        .bind(device_id)
        .fetch_optional(c)
        .await?)
}

pub async fn put_policy(
    c: &mut SqliteConnection,
    device_id: i64,
    p: &Policy,
    reason: &str,
    actor: &str,
    now: i64,
) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO access_policies (device_id, mode, until, days, start_min, end_min, reason, actor, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
         ON CONFLICT (device_id) DO UPDATE SET mode = ?2, until = ?3, days = ?4, start_min = ?5, end_min = ?6,
           reason = ?7, actor = ?8, updated_at = ?9, state = 'pending', error = NULL",
    )
    .bind(device_id)
    .bind(&p.mode)
    .bind(p.until)
    .bind(p.days)
    .bind(p.start_min)
    .bind(p.end_min)
    .bind(reason)
    .bind(actor)
    .bind(now)
    .execute(c)
    .await?;
    Ok(())
}

pub struct NewAudit<'a> {
    pub at: i64,
    pub actor: &'a str,
    pub action: &'a str,
    pub device_id: i64,
    pub reason: &'a str,
    pub before: Option<&'a Policy>,
    pub after: Option<&'a Policy>,
    pub result: &'a str,
}

pub async fn audit(c: &mut SqliteConnection, a: NewAudit<'_>) -> AppResult<()> {
    let text = |p: Option<&Policy>| p.map(serde_json::to_string).transpose();
    sqlx::query(
        "INSERT INTO audit_log (at, actor, action, device_id, target, reason, policy_before, policy_after, result)
         SELECT ?1, ?2, ?3, id, COALESCE(name, hostname, vendor, '') || ' ' || ip || ' ' || COALESCE(mac, ''),
           ?5, ?6, ?7, ?8 FROM devices WHERE id = ?4",
    )
    .bind(a.at)
    .bind(a.actor)
    .bind(a.action)
    .bind(a.device_id)
    .bind(a.reason)
    .bind(text(a.before)?)
    .bind(text(a.after)?)
    .bind(a.result)
    .execute(c)
    .await?;
    Ok(())
}

pub async fn list_audit(pool: &SqlitePool, limit: i64) -> AppResult<Vec<AuditEntry>> {
    Ok(sqlx::query_as("SELECT * FROM audit_log ORDER BY id DESC LIMIT ?").bind(limit).fetch_all(pool).await?)
}
