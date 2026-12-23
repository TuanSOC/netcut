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
    "cut_status",
    "list_cuts",
    "cut_devices",
    "restore_devices",
    "restore_all_cuts",
    "nmap_status",
    "nmap_scan_device",
];

const WINDOWS_MANIFEST: &str = r#"
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency>
    <dependentAssembly>
      <assemblyIdentity
        type="win32"
        name="Microsoft.Windows.Common-Controls"
        version="6.0.0.0"
        processorArchitecture="*"
        publicKeyToken="6595b64144ccf1df"
        language="*"
      />
    </dependentAssembly>
  </dependency>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="requireAdministrator" uiAccess="false" />
      </requestedPrivileges>
    </security>
  </trustInfo>
</assembly>
"#;

fn main() {
    println!("cargo:rerun-if-changed=migrations");
    let manifest = tauri_build::AppManifest::new().commands(COMMANDS);
    let mut attrs = tauri_build::Attributes::new().app_manifest(manifest);
    // Embed `requireAdministrator` in release builds (installer / standalone .exe).
    // Debug builds auto-elevate via `ShellExecuteW("runas")` in `main.rs` so
    // `npm run tauri dev` and `cargo test` work from non-elevated terminals.
    if std::env::var("PROFILE").as_deref() == Ok("release") {
        attrs = attrs.windows_attributes(tauri_build::WindowsAttributes::new().app_manifest(WINDOWS_MANIFEST));
    }
    tauri_build::try_build(attrs).expect("tauri build script failed");
}
