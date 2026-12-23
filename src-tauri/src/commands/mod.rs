//! The complete IPC surface. Each command validates its input and delegates;
//! none accepts a file path, a SQL fragment or a shell command.

pub mod access;
pub mod cut;
pub mod nmap;

use std::{path::PathBuf, sync::Arc};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use crate::{
    database,
    models::*,
    network::wol,
    services::{self, export, scanner, Core},
    utils::{
        error::{AppError, AppResult},
        mac::MacAddr,
        now_ms,
    },
};

type S<'a> = State<'a, Arc<Core>>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: &'static str,
    data_dir: String,
}

pub struct DataDir(pub PathBuf);

#[tauri::command]
pub fn app_info(dir: State<'_, DataDir>) -> AppInfo {
    AppInfo { version: env!("CARGO_PKG_VERSION"), data_dir: dir.0.display().to_string() }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InterfaceList {
    interfaces: Vec<NetworkInterface>,
    /// Adapter used for scanning and monitoring right now.
    active_id: Option<String>,
}

#[tauri::command]
pub async fn list_interfaces(core: S<'_>) -> AppResult<InterfaceList> {
    let interfaces = services::interfaces().await?;
    let preferred = core.settings().interface_id;
    let active_id = crate::network::interface::select(&interfaces, preferred.as_deref()).map(|i| i.id.clone());
    Ok(InterfaceList { interfaces, active_id })
}

#[tauri::command]
pub fn get_settings(core: S<'_>) -> Settings {
    core.settings()
}

#[tauri::command]
pub async fn save_settings(core: S<'_>, settings: Settings) -> AppResult<()> {
    core.save_settings(settings).await
}

#[tauri::command]
pub async fn start_scan(core: S<'_>, request: ScanRequest) -> AppResult<String> {
    scanner::start(&core, request, "manual").await
}

#[tauri::command]
pub fn cancel_scan(core: S<'_>) -> bool {
    scanner::cancel(&core)
}

#[tauri::command]
pub fn scan_progress(core: S<'_>) -> Option<ScanProgress> {
    scanner::progress(&core)
}

#[tauri::command]
pub async fn list_scans(core: S<'_>) -> AppResult<Vec<ScanSession>> {
    database::misc::list_scans(&core.pool, 200).await
}

#[tauri::command]
pub async fn list_devices(core: S<'_>) -> AppResult<Vec<Device>> {
    database::devices::list(&core.pool).await
}

#[tauri::command]
pub async fn update_device(core: S<'_>, id: i64, update: DeviceUpdate) -> AppResult<()> {
    database::devices::update(&core.pool, id, &update.validated()?).await
}

#[tauri::command]
pub async fn delete_device(core: S<'_>, id: i64) -> AppResult<()> {
    database::devices::delete(&core.pool, id).await
}

#[tauri::command]
pub async fn device_history(core: S<'_>, id: i64) -> AppResult<Vec<DeviceEvent>> {
    database::devices::history(&core.pool, id, 200).await
}

#[tauri::command]
pub async fn device_latency(core: S<'_>, id: i64) -> AppResult<Vec<LatencyPoint>> {
    database::devices::latency(&core.pool, id, 100).await
}

#[tauri::command]
pub async fn list_alerts(core: S<'_>) -> AppResult<Vec<Alert>> {
    database::alerts::list(&core.pool, 500).await
}

#[tauri::command]
pub async fn acknowledge_alerts(core: S<'_>, id: Option<i64>) -> AppResult<u64> {
    database::alerts::acknowledge(&core.pool, id).await
}

#[tauri::command]
pub fn live_traffic(core: S<'_>, interface_id: String) -> Vec<TrafficSample> {
    let live = core.live_traffic.lock().unwrap_or_else(|e| e.into_inner());
    live.get(&interface_id).map(|q| q.iter().cloned().collect()).unwrap_or_default()
}

#[tauri::command]
pub async fn traffic_history(core: S<'_>, interface_id: String, minutes: u32) -> AppResult<Vec<TrafficPoint>> {
    if !(1..=60 * 24 * 30).contains(&minutes) {
        return Err(AppError::InvalidInput("minutes".into()));
    }
    let now = now_ms();
    database::misc::traffic_history(&core.pool, &interface_id, now - i64::from(minutes) * 60_000, now).await
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportKind {
    Csv,
    Json,
    Backup,
}

/// The save dialog is opened here, so the web view never chooses a path.
/// Returns the saved file, or `None` if the user cancelled.
#[tauri::command]
pub async fn export_data(app: AppHandle, core: S<'_>, kind: ExportKind) -> AppResult<Option<String>> {
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let (name, ext) = match kind {
        ExportKind::Csv => (format!("devices-{stamp}.csv"), "csv"),
        ExportKind::Json => (format!("lan-report-{stamp}.json"), "json"),
        ExportKind::Backup => (format!("lan-manager-backup-{stamp}.db"), "db"),
    };
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog().file().set_file_name(name).add_filter(ext.to_uppercase(), &[ext]).save_file(move |p| {
        let _ = tx.send(p);
    });
    let Some(path) = rx.await.ok().flatten() else { return Ok(None) };
    let path = path.into_path().map_err(|e| AppError::InvalidInput(e.to_string()))?;
    match kind {
        ExportKind::Backup => database::misc::backup(&core.pool, &path).await?,
        ExportKind::Csv => {
            let devices = database::devices::list(&core.pool).await?;
            tokio::fs::write(&path, export::devices_csv(&devices)?).await?;
        }
        ExportKind::Json => tokio::fs::write(&path, export::report_json(&core.pool).await?).await?,
    }
    Ok(Some(path.display().to_string()))
}

#[tauri::command]
pub async fn wake_device(core: S<'_>, id: i64) -> AppResult<wol::WolResult> {
    let devices = database::devices::list(&core.pool).await?;
    let device = devices.into_iter().find(|d| d.id == id).ok_or_else(|| AppError::NotFound("device".into()))?;
    if device.is_gateway {
        return Err(AppError::WolGateway);
    }
    if device.is_local {
        return Err(AppError::WolLocal);
    }
    let mac_str = device.mac.as_deref().ok_or(AppError::WolNoMac)?;
    let mac: MacAddr = mac_str.parse().map_err(|_| AppError::WolNoMac)?;
    let ip: std::net::Ipv4Addr = device.ip.parse().map_err(|_| AppError::InvalidInput("bad IP".into()))?;
    wol::wake_and_verify(mac.0, ip, 30).await
}
