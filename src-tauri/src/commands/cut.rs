use std::sync::Arc;

use tauri::State;

use crate::{
    network::npcap::{self, PcapStatus},
    services::{
        cut::{self, CutInfo},
        Core,
    },
    utils::error::AppResult,
};

type S<'a> = State<'a, Arc<Core>>;

#[tauri::command]
pub fn cut_status() -> PcapStatus {
    npcap::status()
}

#[tauri::command]
pub async fn list_cuts(core: S<'_>) -> AppResult<Vec<CutInfo>> {
    cut::list(&core).await
}

#[tauri::command]
pub async fn cut_devices(core: S<'_>, ids: Vec<i64>) -> AppResult<()> {
    cut::start(&core, &ids).await
}

#[tauri::command]
pub async fn restore_devices(core: S<'_>, ids: Vec<i64>) -> AppResult<()> {
    cut::stop(&core, &ids).await
}

#[tauri::command]
pub async fn restore_all_cuts(core: S<'_>) -> AppResult<()> {
    cut::restore_all(&core).await
}
