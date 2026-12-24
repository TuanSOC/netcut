//! Application logic: ties the network layer to the database and publishes events.

pub mod access;
pub mod cut;
pub mod dns_monitor;
pub mod export;
pub mod inventory;
pub mod monitor;
pub mod scanner;
pub mod scheduler;
pub mod traffic;

use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex, RwLock},
};

use sqlx::SqlitePool;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

use crate::{
    database,
    models::{Alert, AlertDraft, NetworkInterface, ScanProgress, ScanSession, Settings, TrafficSample},
    network::interface,
    utils::{
        error::{AppError, AppResult},
        now_ms,
    },
};

/// Pushed to the UI.
#[derive(Debug, Clone)]
pub enum AppEvent {
    ScanProgress(ScanProgress),
    ScanFinished(ScanSession),
    DevicesChanged,
    AlertRaised(Alert),
    InterfacesChanged,
    AccessChanged,
    CutsChanged,
    Traffic(Vec<TrafficSample>),
    DeviceTrafficUpdated,
    SchedulesChanged,
}

/// Keeps services independent of Tauri.
pub trait EventSink: Send + Sync + 'static {
    fn emit(&self, event: AppEvent);
}

pub struct Core {
    pub pool: SqlitePool,
    pub sink: Arc<dyn EventSink>,
    pub shutdown: CancellationToken,
    /// Wakes the monitor when settings change.
    pub monitor_wake: Notify,
    /// Wakes access enforcement when a policy changes.
    pub access_wake: Notify,
    pub(crate) access_lock: tokio::sync::Mutex<()>,
    /// Wakes the ARP cut loop when active cuts change.
    pub cut_wake: Notify,
    pub scheduler_wake: Notify,
    pub(crate) cut_lock: tokio::sync::Mutex<()>,
    pub(crate) active_cuts: Mutex<HashMap<i64, cut::ActiveCut>>,
    settings: RwLock<Settings>,
    pub(crate) scan: Mutex<Option<scanner::ActiveScan>>,
    /// Serialises inventory writes; holds the network of the previous batch.
    pub(crate) last_network: tokio::sync::Mutex<Option<String>>,
    pub(crate) live_traffic: Mutex<HashMap<String, VecDeque<TrafficSample>>>,
}

impl Core {
    pub async fn new(pool: SqlitePool, sink: Arc<dyn EventSink>) -> AppResult<Arc<Self>> {
        let settings = database::misc::load_settings(&pool).await?;
        database::misc::close_interrupted_scans(&pool).await?;
        database::misc::prune(&pool, settings.retention_days, now_ms()).await?;
        Ok(Arc::new(Self {
            pool,
            sink,
            shutdown: CancellationToken::new(),
            monitor_wake: Notify::new(),
            access_wake: Notify::new(),
            access_lock: Default::default(),
            cut_wake: Notify::new(),
            scheduler_wake: Notify::new(),
            cut_lock: Default::default(),
            active_cuts: Mutex::default(),
            settings: RwLock::new(settings),
            scan: Mutex::default(),
            last_network: Default::default(),
            live_traffic: Mutex::default(),
        }))
    }

    pub fn settings(&self) -> Settings {
        self.settings.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub async fn save_settings(&self, s: Settings) -> AppResult<()> {
        s.validate()?;
        database::misc::save_settings(&self.pool, &s).await?;
        *self.settings.write().unwrap_or_else(|e| e.into_inner()) = s;
        self.monitor_wake.notify_one();
        Ok(())
    }

    pub async fn raise(&self, drafts: Vec<AlertDraft>) -> AppResult<()> {
        let webhook_url = self.settings().webhook_url.clone();
        let mut c = self.pool.acquire().await?;
        for d in &drafts {
            if let Some(a) = database::alerts::insert(&mut c, d, now_ms()).await? {
                if let Some(url) = &webhook_url {
                    if a.severity == "CRITICAL" || a.severity == "HIGH" {
                        let url = url.clone();
                        let payload = serde_json::to_string(&a).unwrap_or_default();
                        tokio::spawn(async move {
                            let Ok(client) = reqwest::Client::builder()
                                .timeout(std::time::Duration::from_secs(5))
                                .build()
                            else {
                                return;
                            };
                            let _ = client.post(&url)
                                .header("Content-Type", "application/json")
                                .body(payload)
                                .send()
                                .await;
                        });
                    }
                }
                self.sink.emit(AppEvent::AlertRaised(a));
            }
        }
        Ok(())
    }
}

pub async fn interfaces() -> AppResult<Vec<NetworkInterface>> {
    tokio::task::spawn_blocking(interface::list).await?
}

pub async fn active_interface(preferred: Option<&str>) -> AppResult<NetworkInterface> {
    let all = interfaces().await?;
    interface::select(&all, preferred).cloned().ok_or(AppError::NoNetwork)
}
