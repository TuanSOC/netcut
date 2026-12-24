pub mod commands;
pub mod database;
pub mod models;
pub mod network;
pub mod routers;
pub mod services;
pub mod utils;

use std::sync::Arc;

use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, RunEvent,
};
use tauri_plugin_notification::NotificationExt;

use services::{access, cut, dns_monitor, monitor, scheduler, traffic, AppEvent, Core, EventSink};

struct TauriSink {
    handle: AppHandle,
    core: std::sync::OnceLock<std::sync::Arc<Core>>,
}

impl EventSink for TauriSink {
    fn emit(&self, event: AppEvent) {
        let sent = match event {
            AppEvent::ScanProgress(p) => self.handle.emit("scan:progress", p),
            AppEvent::ScanFinished(s) => self.handle.emit("scan:finished", s),
            AppEvent::DevicesChanged => self.handle.emit("devices:changed", ()),
            AppEvent::AlertRaised(a) => {
                if matches!(a.severity.as_str(), "CRITICAL" | "HIGH") {
                    if let Some(core) = self.core.get() {
                        if core.settings().desktop_notifications {
                            let body = format!("{}: {}", a.severity, a.kind);
                            let _ = self.handle.notification().builder()
                                .title("LAN Manager Pro")
                                .body(body)
                                .show();
                        }
                    }
                }
                self.handle.emit("alert:new", a)
            }
            AppEvent::InterfacesChanged => self.handle.emit("interfaces:changed", ()),
            AppEvent::AccessChanged => self.handle.emit("access:changed", ()),
            AppEvent::CutsChanged => self.handle.emit("cuts:changed", ()),
            AppEvent::Traffic(t) => self.handle.emit("traffic:sample", t),
            AppEvent::DeviceTrafficUpdated => self.handle.emit("device-traffic:updated", ()),
            AppEvent::SchedulesChanged => self.handle.emit("schedules:changed", ()),
        };
        if let Err(e) = sent {
            tracing::warn!(error = %e, "event not delivered");
        }
    }
}

pub fn run() {
    network::web::install_crypto();
    let app = tauri::Builder::default()
        // Two instances would scan and write twice. Must be the first plugin.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let dir = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            if let Some(guard) = utils::logging::init(&dir.join("logs")) {
                app.manage(guard);
            }
            let sink = Arc::new(TauriSink { handle: app.handle().clone(), core: std::sync::OnceLock::new() });
            let sink_ref = sink.clone();
            let core = tauri::async_runtime::block_on(async {
                let pool = database::open(&dir.join("lan-manager.db")).await?;
                let core = Core::new(pool, sink as Arc<dyn EventSink>).await?;
                let _ = sink_ref.core.set(core.clone());
                cut::recover_on_startup(&core).await;
                Ok::<_, utils::error::AppError>(core)
            })
            .inspect_err(|e| tracing::error!(error = %e, "startup failed"))?;
            app.manage(commands::DataDir(dir));
            app.manage(core.clone());

            // System tray
            let open_i = MenuItem::with_id(app, "open", "Open LAN Manager Pro", true, None::<&str>)?;
            let scan_i = MenuItem::with_id(app, "scan", "Scan Now", true, None::<&str>)?;
            let sep1 = PredefinedMenuItem::separator(app)?;
            let quit_i = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let sep2 = PredefinedMenuItem::separator(app)?;
            let menu = Menu::with_items(app, &[&open_i, &sep1, &scan_i, &sep2, &quit_i])?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&menu)
                .tooltip("LAN Manager Pro")
                .on_menu_event(|app, event| {
                    match event.id.as_ref() {
                        "open" => {
                            if let Some(w) = app.get_webview_window("main") {
                                let _ = w.show();
                                let _ = w.set_focus();
                            }
                        }
                        "scan" => {
                            if let Some(core) = app.try_state::<Arc<Core>>() {
                                let core = core.inner().clone();
                                tauri::async_runtime::spawn(async move {
                                    let _ = services::scanner::start(&core, crate::models::ScanRequest { interface_id: None, cidr: None }, "tray").await;
                                });
                            }
                            if let Some(w) = app.get_webview_window("main") {
                                let _ = w.show();
                                let _ = w.set_focus();
                            }
                        }
                        "quit" => app.exit(0),
                        _ => {}
                    }
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                        if let Some(w) = tray.app_handle().get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                })
                .build(app)?;

            // Minimize to tray on window close
            let handle = app.handle().clone();
            if let Some(window) = app.get_webview_window("main") {
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        if let Some(core) = handle.try_state::<Arc<Core>>() {
                            if core.settings().minimize_to_tray {
                                api.prevent_close();
                                if let Some(w) = handle.get_webview_window("main") {
                                    let _ = w.hide();
                                }
                            }
                        }
                    }
                });
            }

            tauri::async_runtime::spawn(monitor::watch_interfaces(core.clone()));
            tauri::async_runtime::spawn(monitor::monitor_devices(core.clone()));
            tauri::async_runtime::spawn(access::enforce_loop(core.clone()));
            tauri::async_runtime::spawn(cut::run_loop(core.clone()));
            tauri::async_runtime::spawn(traffic::sample_loop(core.clone()));
            tauri::async_runtime::spawn(traffic::device_traffic_loop(core.clone()));
            tauri::async_runtime::spawn(scheduler::run_loop(core.clone()));
            tauri::async_runtime::spawn(dns_monitor::run_loop(core));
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
            commands::get_network_timeline,
            commands::get_device_traffic,
            commands::get_top_talkers,
            commands::device_dns,
            commands::nmap::device_enrich,
            commands::check_update,
            commands::install_update,
            commands::test_webhook,
            commands::list_schedules,
            commands::add_schedule,
            commands::toggle_schedule,
            commands::delete_schedule,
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
