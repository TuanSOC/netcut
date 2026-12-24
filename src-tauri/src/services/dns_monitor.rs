use std::sync::Arc;

use super::Core;
use crate::{database, network::dns_capture, utils::now_ms};

fn find_pcap_device(interface_id: &str) -> Option<String> {
    use std::ffi::{c_char, c_void, CStr, OsStr};
    use std::os::windows::ffi::OsStrExt;
    use std::path::PathBuf;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

    type FindAllDevs = unsafe extern "system" fn(*mut *mut PcapIf, *mut c_char) -> i32;
    type FreeAllDevs = unsafe extern "system" fn(*mut PcapIf);

    #[repr(C)]
    struct PcapIf {
        next: *mut PcapIf,
        name: *mut c_char,
        description: *mut c_char,
        addresses: *mut c_void,
        flags: u32,
    }

    unsafe {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| OsStr::new("C:\\Windows").to_os_string());
        let module = ["System32\\Npcap\\wpcap.dll", "System32\\wpcap.dll"].into_iter().find_map(|rel| {
            let path: PathBuf = PathBuf::from(&root).join(rel);
            let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
            let h = LoadLibraryW(wide.as_ptr());
            (!h.is_null()).then_some(h)
        })?;
        let sym = |name: &'static [u8]| GetProcAddress(module, name.as_ptr().cast());
        let find_all: FindAllDevs = std::mem::transmute(sym(b"pcap_findalldevs\0")?);
        let free_all: FreeAllDevs = std::mem::transmute(sym(b"pcap_freealldevs\0")?);

        let mut head: *mut PcapIf = std::ptr::null_mut();
        let mut errbuf = [0 as c_char; 256];
        if find_all(&mut head, errbuf.as_mut_ptr()) != 0 {
            return None;
        }
        let wanted = interface_id.to_ascii_lowercase();
        let mut found = None;
        let mut cur = head;
        while let Some(dev) = cur.as_ref() {
            cur = dev.next;
            if dev.name.is_null() { continue; }
            let name = CStr::from_ptr(dev.name).to_string_lossy().into_owned();
            if name.to_ascii_lowercase().ends_with(&wanted) {
                found = Some(name);
                break;
            }
        }
        free_all(head);
        found
    }
}

pub async fn run_loop(core: Arc<Core>) {
    loop {
        tokio::select! {
            _ = core.shutdown.cancelled() => return,
            _ = tokio::time::sleep(std::time::Duration::from_secs(10)) => {},
        }

        // Find the active interface
        let iface = match crate::services::interfaces().await.ok().and_then(|list| {
            let pref = core.settings().interface_id;
            crate::network::interface::select(&list, pref.as_deref()).cloned()
        }) {
            Some(i) => i,
            None => continue,
        };

        // Find pcap device name
        let pcap_name = match find_pcap_device(&iface.id) {
            Some(n) => n,
            None => {
                tracing::debug!("DNS capture: no pcap device for {}", iface.id);
                tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                continue;
            }
        };

        tracing::info!(device = %pcap_name, "DNS capture starting");

        // Open capture in a blocking thread
        let cap = match tokio::task::spawn_blocking({
            let name = pcap_name.clone();
            move || dns_capture::open_dns_capture(&name)
        }).await {
            Ok(Ok(cap)) => Arc::new(cap),
            Ok(Err(e)) => {
                tracing::debug!(error = %e, "DNS capture open failed");
                tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                continue;
            }
            Err(_) => continue,
        };

        // Capture loop
        let cap_ref = cap.clone();
        let core_ref = core.clone();
        let capture_task = tokio::task::spawn_blocking(move || {
            loop {
                match dns_capture::next_dns_event(&cap_ref) {
                    Ok(Some(event)) => {
                        // Skip private/internal DNS noise
                        if event.domain.ends_with(".local")
                            || event.domain.ends_with(".lan")
                            || event.domain.ends_with(".arpa")
                            || event.domain.is_empty()
                        {
                            continue;
                        }
                        let core = core_ref.clone();
                        let ev = event;
                        // Fire-and-forget async upsert
                        tokio::runtime::Handle::current().spawn(async move {
                            let owner = database::dns::device_for(&core.pool, ev.src_mac, ev.src_ip).await;
                            if let Ok(Some(device_id)) = owner {
                                let _ = database::dns::upsert(
                                    &core.pool, device_id, &ev.domain, &ev.query_type, now_ms(),
                                ).await;
                            }
                        });
                    }
                    Ok(None) => {} // timeout, loop again
                    Err(_) => break, // breakloop or error
                }
            }
        });

        // Wait for shutdown or interface change
        tokio::select! {
            _ = core.shutdown.cancelled() => {
                cap.stop();
                let _ = capture_task.await;
                return;
            }
            _ = tokio::time::sleep(std::time::Duration::from_secs(300)) => {
                // Re-check interface every 5 minutes
                cap.stop();
                let _ = capture_task.await;
            }
        }
    }
}
