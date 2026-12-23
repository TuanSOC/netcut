use std::{net::Ipv4Addr, sync::Arc};

use tauri::State;

use crate::{
    database,
    network::nmap::{self, NmapProfile, NmapResult, NmapStatus},
    services::{AppEvent, Core},
    utils::error::{AppError, AppResult},
};

type S<'a> = State<'a, Arc<Core>>;

#[tauri::command]
pub async fn nmap_status() -> NmapStatus {
    tokio::task::spawn_blocking(nmap::status).await.unwrap_or(NmapStatus {
        installed: false,
        version: None,
        path: None,
    })
}

#[tauri::command]
pub async fn nmap_scan_device(core: S<'_>, id: i64, profile: Option<NmapProfile>) -> AppResult<NmapResult> {
    let devices = database::devices::list(&core.pool).await?;
    let device = devices
        .into_iter()
        .find(|d| d.id == id)
        .ok_or_else(|| AppError::NotFound(format!("device {id}")))?;
    let ip: Ipv4Addr = device
        .ip
        .parse()
        .map_err(|_| AppError::InvalidInput("device IP".into()))?;
    if !(ip.is_private() || ip.is_link_local() || ip.is_loopback()) {
        return Err(AppError::PublicRange(device.ip));
    }

    let result = nmap::scan_host(id, ip, profile.unwrap_or_default()).await?;

    let mut open_ports: Vec<u16> = result
        .ports
        .iter()
        .filter(|p| p.protocol == "tcp" && p.state == "open")
        .map(|p| p.port)
        .collect();
    open_ports.sort_unstable();
    open_ports.dedup();

    let os_hint = result
        .os_matches
        .first()
        .and_then(|m| nmap::os_hint_from_name(&m.name));

    database::devices::update_nmap_findings(&core.pool, id, &open_ports, os_hint, result.hostname.as_deref()).await?;
    core.sink.emit(AppEvent::DevicesChanged);
    Ok(result)
}
