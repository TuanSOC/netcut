pub mod commands;
pub mod database;
pub mod models;
pub mod network;
pub mod routers;
pub mod services;
pub mod utils;

use std::sync::Arc;

use tauri::{AppHandle, Emitter, Manager, RunEvent};

use services::{access, cut, monitor, traffic, AppEvent, Core, EventSink};

struct TauriSink(AppHandle);

impl EventSink for TauriSink {
    fn emit(&self, event: AppEvent) {
        let sent = match event {
            AppEvent::ScanProgress(p) => self.0.emit("scan:progress", p),
            AppEvent::ScanFinished(s) => self.0.emit("scan:finished", s),
            AppEvent::DevicesChanged => self.0.emit("devices:changed", ()),
            AppEvent::AlertRaised(a) => self.0.emit("alert:new", a),
            AppEvent::InterfacesChanged => self.0.emit("interfaces:changed", ()),
            AppEvent::AccessChanged => self.0.emit("access:changed", ()),
            AppEvent::CutsChanged => self.0.emit("cuts:changed", ()),
            AppEvent::Traffic(t) => self.0.emit("traffic:sample", t),
        };
        if let Err(e) = sent {
            tracing::warn!(error = %e, "event not delivered");
        }
    }
}

pub fn run() {
    let app = tauri::Builder::default()
        // Two instances would scan and write twice. Must be the first plugin.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            if let Some(guard) = utils::logging::init(&dir.join("logs")) {
                app.manage(guard);
            }
            let sink = Arc::new(TauriSink(app.handle().clone()));
            let core = tauri::async_runtime::block_on(async {
                let pool = database::open(&dir.join("lan-manager.db")).await?;
                let core = Core::new(pool, sink).await?;
                cut::recover_on_startup(&core).await;
                Ok::<_, utils::error::AppError>(core)
            })
            .inspect_err(|e| tracing::error!(error = %e, "startup failed"))?;
            app.manage(commands::DataDir(dir));
            app.manage(core.clone());
            tauri::async_runtime::spawn(monitor::watch_interfaces(core.clone()));
            tauri::async_runtime::spawn(monitor::monitor_devices(core.clone()));
            tauri::async_runtime::spawn(access::enforce_loop(core.clone()));
            tauri::async_runtime::spawn(cut::run_loop(core.clone()));
            tauri::async_runtime::spawn(traffic::sample_loop(core));
            tracing::info!(version = env!("CARGO_PKG_VERSION"), "started");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::list_interfaces,
            commands::get_settings,
            commands::save_settings,
            commands::start_scan,
            commands::cancel_scan,
            commands::scan_progress,
            commands::list_scans,
            commands::list_devices,
            commands::update_device,
            commands::delete_device,
            commands::device_history,
            commands::device_latency,
            commands::list_alerts,
            commands::acknowledge_alerts,
            commands::live_traffic,
            commands::traffic_history,
            commands::export_data,
            commands::access::list_routers,
            commands::access::probe_router,
            commands::access::add_router,
            commands::access::remove_router,
            commands::access::list_access,
            commands::access::set_access,
            commands::access::list_audit,
            commands::access::undo_access,
            commands::cut::cut_status,
            commands::cut::list_cuts,
            commands::cut::cut_devices,
            commands::cut::restore_devices,
            commands::cut::restore_all_cuts,
            commands::nmap::nmap_status,
            commands::nmap::nmap_scan_device,
            commands::wake_device,
        ])
        .build(tauri::generate_context!())
        .expect("failed to start LAN Manager Pro");

    app.run(|handle, event| {
        if let RunEvent::Exit = event {
            if let Some(core) = handle.try_state::<Arc<Core>>() {
                core.shutdown.cancel();
                tauri::async_runtime::block_on(async {
                    let _ = tokio::time::timeout(std::time::Duration::from_secs(2), cut::restore_all(&core)).await;
                    core.pool.close().await;
                });
            }
        }
    });
}
