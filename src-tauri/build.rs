/// Declaring the commands makes Tauri deny each one unless a capability allows it.
const COMMANDS: &[&str] = &[
    "app_info",
    "list_interfaces",
    "get_settings",
    "save_settings",
    "start_scan",
    "cancel_scan",
    "scan_progress",
    "list_scans",
    "list_devices",
    "update_device",
    "delete_device",
    "device_history",
    "device_latency",
    "list_alerts",
    "acknowledge_alerts",
    "live_traffic",
    "traffic_history",
    "export_data",
    "list_routers",
    "probe_router",
    "add_router",
    "remove_router",
    "list_access",
    "set_access",
    "list_audit",
    "undo_access",
];

fn main() {
    println!("cargo:rerun-if-changed=migrations");
    let manifest = tauri_build::AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest)).expect("tauri build script failed");
}
