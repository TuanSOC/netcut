//! Background loops: adapter changes every few seconds, devices every poll interval.

use std::{
    collections::BTreeSet,
    net::{IpAddr, Ipv4Addr},
    sync::Arc,
    time::Duration,
};

use tokio::time::{sleep, Instant};

use super::{active_interface, interfaces, scanner, AppEvent, Core};
use crate::{
    database,
    models::ScanRequest,
    network::{
        arp,
        discovery::{lookup_name, sweep, SweepOptions, WindowsProber},
        monitoring::{local_conflicts, InterfaceWatcher},
    },
    utils::{error::AppResult, now_ms},
};

const INTERFACE_POLL: Duration = Duration::from_secs(5);
const PRUNE_EVERY: Duration = Duration::from_secs(6 * 3600);

pub async fn watch_interfaces(core: Arc<Core>) {
    let mut watcher = InterfaceWatcher::default();
    let mut first = true;
    let mut last_prune = Instant::now();
    loop {
        match interfaces().await {
            Ok(all) => {
                let changes = watcher.observe(&all);
                if first || changes.is_some() {
                    if let Err(e) = database::misc::upsert_interfaces(&core.pool, &all, now_ms()).await {
                        tracing::warn!(error = %e, "could not store interfaces");
                    }
                    first = false;
                }
                if changes.is_some() {
                    // Whatever comes next may be a different network.
                    *core.last_network.lock().await = None;
                    core.sink.emit(AppEvent::InterfacesChanged);
                    core.monitor_wake.notify_one();
                }
                let mut drafts = changes.unwrap_or_default();
                drafts.extend(local_conflicts(&all));
                if let Err(e) = core.raise(drafts).await {
                    tracing::warn!(error = %e, "could not store alert");
                }
            }
            Err(e) => tracing::warn!(error = %e, "could not read interfaces"),
        }
        if last_prune.elapsed() > PRUNE_EVERY {
            last_prune = Instant::now();
            let _ = database::misc::prune(&core.pool, core.settings().retention_days, now_ms()).await;
        }
        tokio::select! {
            _ = core.shutdown.cancelled() => return,
            _ = sleep(INTERFACE_POLL) => {}
        }
    }
}

pub async fn monitor_devices(core: Arc<Core>) {
    // Counted from startup: the first full scan is the user's decision.
    let mut last_full = Instant::now();
    loop {
        let s = core.settings();
        if s.monitoring_enabled && scanner::progress(&core).is_none() {
            let due = s.full_scan_interval_mins > 0
                && last_full.elapsed() >= Duration::from_secs(u64::from(s.full_scan_interval_mins) * 60);
            let done = if due {
                last_full = Instant::now();
                scanner::start(&core, ScanRequest::default(), "monitor").await.map(|_| ())
            } else {
                poll(&core).await
            };
            if let Err(e) = done {
                // No network is a normal state: devices keep their last status.
                tracing::debug!(error = %e, "poll skipped");
            }
        }
        tokio::select! {
            _ = core.shutdown.cancelled() => return,
            _ = core.monitor_wake.notified() => {}
            _ = sleep(Duration::from_secs(u64::from(s.poll_interval_secs))) => {}
        }
    }
}

/// Probes known devices plus addresses Windows has recently talked to.
async fn poll(core: &Core) -> AppResult<()> {
    let s = core.settings();
    let interface = active_interface(s.interface_id.as_deref()).await?;
    let Some((local, net)) = interface.primary_ipv4() else { return Ok(()) };

    let known = database::devices::list(&core.pool).await?;
    let cidr = net.to_string();
    let here: Vec<_> = known.iter().filter(|d| d.network_cidr == cidr).collect();
    // Nothing is probed on a network the user has not scanned yet.
    if here.is_empty() {
        return Ok(());
    }
    let mut targets: BTreeSet<Ipv4Addr> =
        here.iter().flat_map(|d| std::iter::once(&d.ip).chain(&d.other_ips)).filter_map(|i| i.parse().ok()).collect();
    targets.extend(interface.gateway_v4());
    let index = interface.index;
    for n in tokio::task::spawn_blocking(arp::neighbors).await?? {
        if let IpAddr::V4(ip) = n.ip {
            if n.if_index == index && net.contains(&ip) {
                targets.insert(ip);
            }
        }
    }
    targets.remove(&local);
    let targets: Vec<_> = targets.into_iter().collect();

    let prober = Arc::new(WindowsProber {
        if_index: index,
        on_link: interface.on_link(),
        timeout_ms: s.scan_timeout_ms,
        resolve_names: false,
        scan_ports: false,
    });
    let opts = SweepOptions { concurrency: 32, rate_per_sec: s.scan_rate_per_sec, retries: 0 };
    let mut r = sweep(prober, &targets, opts, &core.shutdown, |_| {}).await;
    if r.cancelled {
        return Ok(());
    }
    // If the adapter went away mid-poll, silence says nothing about the devices.
    let still = active_interface(s.interface_id.as_deref()).await?;
    if still.id != interface.id || still.ipv4 != interface.ipv4 {
        return Ok(());
    }
    for o in &mut r.found {
        let mac = o.mac.map(|m| m.to_string());
        if !here.iter().any(|d| d.mac == mac && mac.is_some()) {
            o.hostname = lookup_name(o.ip).await;
        }
    }
    scanner::save(core, &interface, net, net, r.found, &r.scanned, s.offline_after_misses).await?;
    Ok(())
}
