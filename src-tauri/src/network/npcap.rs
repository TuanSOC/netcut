//! Sending raw Ethernet frames through Npcap (`wpcap.dll`).
//!
//! The library is loaded at run time, so the app starts normally on computers
//! without Npcap and only the cut feature is unavailable. Adapters are opened
//! to send only; no frame is ever read or captured. Npcap normally allows this
//! to administrators only, so the feature needs an elevated app.

use std::{
    ffi::{c_char, c_int, c_void, CStr, CString, OsStr},
    os::windows::ffi::OsStrExt,
    path::PathBuf,
    sync::OnceLock,
};

use serde::Serialize;
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE},
    Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY},
    System::{
        LibraryLoader::{GetProcAddress, LoadLibraryW},
        Threading::{GetCurrentProcess, OpenProcessToken},
    },
};

use crate::utils::error::{AppError, AppResult};

type Pcap = c_void;
type PcapHandle = *mut Pcap;

/// `pcap_if_t`. Only the first fields are read; the layout of those is fixed.
#[repr(C)]
struct PcapIf {
    next: *mut PcapIf,
    name: *mut c_char,
    description: *mut c_char,
    addresses: *mut c_void,
    flags: u32,
}

type FindAllDevs = unsafe extern "system" fn(*mut *mut PcapIf, *mut c_char) -> c_int;
type FreeAllDevs = unsafe extern "system" fn(*mut PcapIf);
type OpenLive = unsafe extern "system" fn(*const c_char, c_int, c_int, c_int, *mut c_char) -> PcapHandle;
type SendPacket = unsafe extern "system" fn(PcapHandle, *const u8, c_int) -> c_int;
type Close = unsafe extern "system" fn(PcapHandle);
type GetErr = unsafe extern "system" fn(PcapHandle) -> *const c_char;
type LibVersion = unsafe extern "system" fn() -> *const c_char;

struct Api {
    find_all: FindAllDevs,
    free_all: FreeAllDevs,
    open: OpenLive,
    send: SendPacket,
    close: Close,
    geterr: GetErr,
    version: LibVersion,
}

// SAFETY: the struct holds only addresses of library functions, which are
// process-wide and keep no state between calls that we do not hold ourselves.
unsafe impl Send for Api {}
unsafe impl Sync for Api {}

const ERRBUF_LEN: usize = 256;

fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(|| {
        // SAFETY: loading a library and reading its exports is safe here.
        unsafe { load() }
    })
    .as_ref()
}

unsafe fn load() -> Option<Api> {
    // Only the two places Windows keeps Npcap/WinPcap are tried. A bare file
    // name would also search the application folder, where a planted
    // wpcap.dll would then be loaded and run.
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| OsStr::new("C:\\Windows").to_os_string());
    let module = ["System32\\Npcap\\wpcap.dll", "System32\\wpcap.dll"].into_iter().find_map(|rel| {
        let path: PathBuf = PathBuf::from(&root).join(rel);
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let h = LoadLibraryW(wide.as_ptr());
        (!h.is_null()).then_some(h)
    })?;
    // SAFETY: `GetProcAddress` runs on the module just loaded and returns the
    // signature below for each of these stable libpcap exports.
    let sym = |name: &'static [u8]| GetProcAddress(module, name.as_ptr().cast());
    macro_rules! get {
        ($name:literal, $t:ty) => {
            std::mem::transmute::<unsafe extern "system" fn() -> isize, $t>(sym(concat!($name, "\0").as_bytes())?)
        };
    }
    Some(Api {
        find_all: get!("pcap_findalldevs", FindAllDevs),
        free_all: get!("pcap_freealldevs", FreeAllDevs),
        open: get!("pcap_open_live", OpenLive),
        send: get!("pcap_sendpacket", SendPacket),
        close: get!("pcap_close", Close),
        geterr: get!("pcap_geterr", GetErr),
        version: get!("pcap_lib_version", LibVersion),
    })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PcapStatus {
    /// Npcap (or WinPcap) is installed and its library loaded.
    pub installed: bool,
    pub version: Option<String>,
    /// The app runs elevated. Npcap refuses to open adapters otherwise.
    pub elevated: bool,
}

pub fn status() -> PcapStatus {
    let version = api().map(|a| {
        // SAFETY: the library returns a static NUL-terminated string.
        let p = unsafe { (a.version)() };
        if p.is_null() {
            String::new()
        } else {
            unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
        }
    });
    PcapStatus { installed: version.is_some(), version, elevated: is_elevated() }
}

/// Whether the current process has an elevated token.
pub fn is_elevated() -> bool {
    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: the token handle is closed below; the buffer has the size passed.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            (&mut elevation as *mut TOKEN_ELEVATION).cast(),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut len,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

/// The pcap device name for an adapter GUID from `GetAdaptersAddresses`.
/// Npcap names devices `\Device\NPF_{GUID}`.
fn device_name(api: &Api, interface_id: &str) -> Option<String> {
    let mut head: *mut PcapIf = std::ptr::null_mut();
    let mut errbuf = [0 as c_char; ERRBUF_LEN];
    // SAFETY: the list is freed below; `head` is written by the call.
    unsafe {
        if (api.find_all)(&mut head, errbuf.as_mut_ptr()) != 0 {
            return None;
        }
        let wanted = interface_id.to_ascii_lowercase();
        let mut found = None;
        let mut cur = head;
        while let Some(dev) = cur.as_ref() {
            cur = dev.next;
            if dev.name.is_null() {
                continue;
            }
            let name = CStr::from_ptr(dev.name).to_string_lossy().into_owned();
            if name.to_ascii_lowercase().ends_with(&wanted) {
                found = Some(name);
                break;
            }
        }
        (api.free_all)(head);
        found
    }
}

/// One adapter opened for sending.
pub struct Adapter {
    api: &'static Api,
    handle: PcapHandle,
    pub name: String,
}

// SAFETY: libpcap handles are not thread-affine; access is serialised by the
// caller's mutex, which is what makes moving the handle to a worker safe.
unsafe impl Send for Adapter {}

impl Adapter {
    pub fn send(&mut self, frame: &[u8]) -> Result<(), String> {
        // SAFETY: the handle is valid until Drop; the buffer is `frame.len()` long.
        let rc = unsafe { (self.api.send)(self.handle, frame.as_ptr(), frame.len() as c_int) };
        if rc == 0 {
            Ok(())
        } else {
            Err(self.last_error())
        }
    }

    fn last_error(&self) -> String {
        // SAFETY: pcap_geterr returns a string owned by the handle.
        let p = unsafe { (self.api.geterr)(self.handle) };
        if p.is_null() {
            "send failed".into()
        } else {
            unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
        }
    }
}

impl Drop for Adapter {
    fn drop(&mut self) {
        // SAFETY: the handle was opened by us and is closed exactly once.
        unsafe { (self.api.close)(self.handle) }
    }
}

/// Opens the adapter with this GUID for sending. `None` in the error means the
/// network is fine but Npcap is missing; a message usually means no rights.
pub fn open(interface_id: &str) -> AppResult<Adapter> {
    let api = api().ok_or(AppError::NpcapMissing)?;
    let name = device_name(api, interface_id).ok_or_else(|| AppError::Npcap("adapter not found".into()))?;
    let cname = CString::new(name.clone()).map_err(|_| AppError::Npcap("adapter name".into()))?;
    let mut errbuf = [0 as c_char; ERRBUF_LEN];
    // snaplen 64 is enough for any ARP frame; promiscuous 0: we only send, and
    // the handle is never read from.
    let handle = unsafe { (api.open)(cname.as_ptr(), 64, 0, 1, errbuf.as_mut_ptr()) };
    if handle.is_null() {
        let text = unsafe { CStr::from_ptr(errbuf.as_ptr()) }.to_string_lossy().into_owned();
        let lower = text.to_ascii_lowercase();
        let denied = ["access is denied", "elevation", "administrator", "permission", "privilege"]
            .iter()
            .any(|w| lower.contains(w));
        return Err(if denied { AppError::NpcapDenied } else { AppError::Npcap(text) });
    }
    Ok(Adapter { api, handle, name })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_what_this_machine_has() {
        let s = status();
        // Both outcomes are valid: Npcap may or may not be installed.
        assert_eq!(s.installed, s.version.is_some());
        if let Some(v) = &s.version {
            assert!(v.to_lowercase().contains("pcap"), "unexpected version string: {v}");
        }
    }

    #[test]
    fn maps_this_computers_adapters_to_pcap_devices() {
        let Some(api) = api() else { return };
        for i in crate::network::interface::list().unwrap() {
            if i.kind == crate::models::InterfaceKind::Loopback {
                continue;
            }
            // Every real adapter GUID has a pcap device; a missing one means
            // this mapping would fail at cut time.
            assert!(device_name(api, &i.id).is_some(), "no pcap device for {} ({})", i.name, i.id);
        }
    }
}
