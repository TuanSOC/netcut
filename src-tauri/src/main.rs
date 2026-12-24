// No console window next to the app in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
fn relaunch_as_admin() -> bool {
    use std::{ffi::OsStr, mem, os::windows::ffi::OsStrExt, ptr};

    const SEE_MASK_NOCLOSEPROCESS: u32 = 0x0000_0040;
    const SW_SHOWNORMAL: i32 = 1;
    const INFINITE: u32 = 0xFFFF_FFFF;

    #[repr(C)]
    struct ShellExecuteInfoW {
        cb_size: u32,
        f_mask: u32,
        hwnd: isize,
        lp_verb: *const u16,
        lp_file: *const u16,
        lp_parameters: *const u16,
        lp_directory: *const u16,
        n_show: i32,
        h_inst_app: isize,
        lp_id_list: *mut core::ffi::c_void,
        lp_class: *const u16,
        hkey_class: isize,
        dw_hot_key: u32,
        h_icon_or_monitor: isize,
        h_process: isize,
    }

    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteExW(p_exec_info: *mut ShellExecuteInfoW) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn WaitForSingleObject(h_handle: isize, dw_milliseconds: u32) -> u32;
        fn CloseHandle(h_object: isize) -> i32;
    }

    fn wide(s: &OsStr) -> Vec<u16> {
        s.encode_wide().chain(std::iter::once(0)).collect()
    }

    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let verb = wide(OsStr::new("runas"));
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

    let mut info = ShellExecuteInfoW {
        cb_size: mem::size_of::<ShellExecuteInfoW>() as u32,
        f_mask: SEE_MASK_NOCLOSEPROCESS,
        hwnd: 0,
        lp_verb: verb.as_ptr(),
        lp_file: file.as_ptr(),
        lp_parameters: if args.is_empty() { ptr::null() } else { params.as_ptr() },
        lp_directory: cwd.as_ref().map_or(ptr::null(), |d| d.as_ptr()),
        n_show: SW_SHOWNORMAL,
        h_inst_app: 0,
        lp_id_list: ptr::null_mut(),
        lp_class: ptr::null(),
        hkey_class: 0,
        dw_hot_key: 0,
        h_icon_or_monitor: 0,
        h_process: 0,
    };

    let ok = unsafe { ShellExecuteExW(&mut info) } != 0;
    if ok && info.h_process != 0 {
        // Stay alive until the elevated app closes so `tauri dev` does not
        // kill the Vite dev server (http://127.0.0.1:1420) prematurely.
        unsafe {
            WaitForSingleObject(info.h_process, INFINITE);
            CloseHandle(info.h_process);
        }
    }
    ok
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
