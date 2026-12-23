use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::{
    database::access::{self as db, Access, AuditEntry, Policy, RouterRow},
    routers::{self, RouterKind},
    services::{access, Core},
    utils::error::AppResult,
};

type S<'a> = State<'a, Arc<Core>>;

#[tauri::command]
pub async fn list_routers(core: S<'_>) -> AppResult<Vec<RouterRow>> {
    db::routers(&core.pool).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Probe {
    base_url: String,
    /// `None` for plain HTTP.
    cert_sha256: Option<String>,
}

/// First step of connecting: shows the certificate. No credentials are sent.
#[tauri::command]
pub async fn probe_router(base_url: String) -> AppResult<Probe> {
    let base_url = routers::parse_base_url(&base_url)?;
    let cert_sha256 = routers::fingerprint(&base_url).await?;
    Ok(Probe { base_url, cert_sha256 })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RouterInput {
    kind: RouterKind,
    base_url: String,
    username: String,
    password: String,
    site: String,
    cert_sha256: Option<String>,
}

#[tauri::command]
pub async fn add_router(core: S<'_>, router: RouterInput) -> AppResult<()> {
    let r = router;
    access::add_router(
        &core,
        access::NewRouter {
            kind: r.kind,
            base_url: r.base_url,
            username: r.username,
            password: r.password,
            site: r.site,
            cert_sha256: r.cert_sha256,
        },
    )
    .await
}

#[tauri::command]
pub async fn remove_router(core: S<'_>, id: i64) -> AppResult<()> {
    db::delete_router(&core.pool, id).await
}

#[tauri::command]
pub async fn list_access(core: S<'_>) -> AppResult<Vec<Access>> {
    db::list(&core.pool).await
}

#[tauri::command]
pub async fn set_access(core: S<'_>, ids: Vec<i64>, policy: Policy, reason: String) -> AppResult<()> {
    access::set(&core, &ids, &policy, &reason).await
}

#[tauri::command]
pub async fn list_audit(core: S<'_>) -> AppResult<Vec<AuditEntry>> {
    db::list_audit(&core.pool, 500).await
}

#[tauri::command]
pub async fn undo_access(core: S<'_>, id: i64) -> AppResult<()> {
    access::undo(&core, id).await
}
