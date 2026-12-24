use std::{net::Ipv4Addr, sync::Arc};

use tauri::State;

use crate::{
    database,
    models::{Device, Enrichment},
    network::{banner, names, nmap::{self, NmapProfile, NmapResult, NmapStatus}, snmp, ssdp},
    services::{AppEvent, Core},
    utils::{
        error::{AppError, AppResult},
        now_ms,
    },
};

type S<'a> = State<'a, Arc<Core>>;

/// Gathers richer facts (UPnP/SSDP, SNMP, web banners, mDNS services) from the
/// device itself, stores them, and returns the updated device.
#[tauri::command]
pub async fn device_enrich(core: S<'_>, id: i64) -> AppResult<Device> {
    let devices = database::devices::list(&core.pool).await?;
    let device = devices.into_iter().find(|d| d.id == id).ok_or_else(|| AppError::NotFound(format!("device {id}")))?;
    let ip: Ipv4Addr = device.ip.parse().map_err(|_| AppError::InvalidInput("device IP".into()))?;
    if !(ip.is_private() || ip.is_link_local() || ip.is_loopback()) {
        return Err(AppError::PublicRange(device.ip));
    }

    let (ssdp, snmp, http, services) = tokio::join!(
        ssdp::probe(ip),
        snmp::probe(ip),
        banner::probe(ip, &device.open_ports),
        names::mdns_services(ip),
    );
    let enrichment = Enrichment { ssdp, snmp, http, mdns_services: services, scanned_at: now_ms() };
    let model = pick_model(&enrichment);

    database::devices::update_enrichment(&core.pool, id, model.as_deref(), &enrichment).await?;
    core.sink.emit(AppEvent::DevicesChanged);

    let devices = database::devices::list(&core.pool).await?;
    devices.into_iter().find(|d| d.id == id).ok_or_else(|| AppError::NotFound(format!("device {id}")))
}

/// The most specific human label the probes found, if any.
fn pick_model(e: &Enrichment) -> Option<String> {
    let ssdp = e.ssdp.as_ref();
    ssdp.and_then(|s| s.model_name.clone())
        .or_else(|| ssdp.and_then(|s| s.friendly_name.clone()))
        .or_else(|| e.snmp.as_ref().and_then(|s| s.sys_name.clone()))
        .or_else(|| e.http.iter().find_map(|b| b.title.clone()))
}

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
