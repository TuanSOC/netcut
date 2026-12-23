// No console window next to the app in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
fn relaunch_as_admin() -> bool {
    use std::{ffi::OsStr, os::windows::ffi::OsStrExt, ptr};

    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: isize,
            lp_operation: *const u16,
            lp_file: *const u16,
            lp_parameters: *const u16,
            lp_directory: *const u16,
            n_show_cmd: i32,
        ) -> isize;
    }

    fn wide(s: &OsStr) -> Vec<u16> {
        s.encode_wide().chain(std::iter::once(0)).collect()
    }

    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let op = wide(OsStr::new("runas"));
    let file = wide(exe.as_os_str());
    let args: String = std::env::args_os()
        .skip(1)
        .map(|a| {
            let s = a.to_string_lossy();
            if s.contains(' ') {
                format!("\"{s}\"")
            } else {
                s.into_owned()
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    let params = wide(OsStr::new(&args));
    let cwd = std::env::current_dir().ok().map(|d| wide(d.as_os_str()));

    // SW_SHOWNORMAL = 1; return value > 32 indicates ShellExecuteW succeeded.
    let rc = unsafe {
        ShellExecuteW(
            0,
            op.as_ptr(),
            file.as_ptr(),
            if args.is_empty() { ptr::null() } else { params.as_ptr() },
            cwd.as_ref().map_or(ptr::null(), |d| d.as_ptr()),
            1,
        )
    };
    rc > 32
}

fn main() {
    #[cfg(windows)]
    if std::env::var_os("LAN_MANAGER_NO_ELEVATE").is_none()
        && !lan_manager_pro_lib::network::npcap::is_elevated()
        && relaunch_as_admin()
    {
        return;
    }

    lan_manager_pro_lib::run();
}
