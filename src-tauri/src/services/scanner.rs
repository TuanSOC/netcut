use std::{net::Ipv4Addr, sync::Arc};

use ipnet::Ipv4Net;
use tokio_util::sync::CancellationToken;

use super::{active_interface, inventory, AppEvent, Core};
use crate::{
    database,
    models::{NetworkContext, NetworkInterface, Observation, ScanProgress, ScanRequest, ScanSession},
    network::{
        arp,
        discovery::{sweep, Prober, SweepOptions, WindowsProber},
    },
    utils::{
        error::{AppError, AppResult},
        now_ms, subnet,
    },
};

pub struct ActiveScan {
    pub progress: ScanProgress,
    pub cancel: CancellationToken,
}

pub struct Target {
    pub interface: NetworkInterface,
    pub cidr: Ipv4Net,
    /// Network the results are filed under: the interface's own subnet when the
    /// scanned range lies inside it.
    pub network: Ipv4Net,
}

pub async fn resolve_target(core: &Core, req: &ScanRequest) -> AppResult<Target> {
    let preferred = req.interface_id.clone().or(core.settings().interface_id);
    let interface = active_interface(preferred.as_deref()).await?;
    let (_, own) = interface.primary_ipv4().ok_or(AppError::NoNetwork)?;
    let cidr = match req.cidr.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => subnet::parse_cidr(s)?,
        // Same checks as manual input: a public address on the adapter is not a LAN.
        None => subnet::parse_cidr(&own.to_string())?,
    };
    let network = if own.contains(&cidr) { own } else { cidr };
    Ok(Target { interface, cidr, network })
}

/// Starts a scan in the background and returns its id at once.
pub async fn start(core: &Arc<Core>, req: ScanRequest, origin: &'static str) -> AppResult<String> {
    let target = resolve_target(core, &req).await?;
    let s = core.settings();
    let prober = Arc::new(WindowsProber {
        if_index: target.interface.index,
        on_link: target.interface.on_link(),
        timeout_ms: s.scan_timeout_ms,
        resolve_names: true,
        scan_ports: s.port_scan_enabled,
    });
    start_with(core, target, prober, origin).await
}

pub async fn start_with(
    core: &Arc<Core>,
    target: Target,
    prober: Arc<dyn Prober>,
    origin: &'static str,
) -> AppResult<String> {
    let id = uuid::Uuid::new_v4().to_string();
    let cancel = core.shutdown.child_token();
    let hosts = subnet::hosts(&target.cidr);
    let session = ScanSession {
        id: id.clone(),
        cidr: target.cidr.to_string(),
        interface_name: target.interface.name.clone(),
        origin: origin.into(),
        status: "running".into(),
        started_at: now_ms(),
        finished_at: None,
        hosts_total: hosts.len() as i64,
        hosts_scanned: 0,
        hosts_found: 0,
        new_devices: 0,
        error: None,
    };
    {
        let mut slot = core.scan.lock().unwrap_or_else(|e| e.into_inner());
        if slot.is_some() {
            return Err(AppError::ScanRunning);
        }
        let progress = ScanProgress {
            id: id.clone(),
            cidr: session.cidr.clone(),
            total: hosts.len(),
            scanned: 0,
            found: 0,
            latest: None,
        };
        *slot = Some(ActiveScan { progress, cancel: cancel.clone() });
    }
    if let Err(e) = database::misc::insert_scan(&core.pool, &session).await {
        clear(core);
        return Err(e);
    }
    tracing::info!(scan = %id, cidr = %session.cidr, origin, "scan started");
    tokio::spawn(run(core.clone(), session, target, hosts, prober, cancel));
    Ok(id)
}

fn clear(core: &Core) {
    *core.scan.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

pub fn cancel(core: &Core) -> bool {
    let slot = core.scan.lock().unwrap_or_else(|e| e.into_inner());
    slot.as_ref().inspect(|s| s.cancel.cancel()).is_some()
}

pub fn progress(core: &Core) -> Option<ScanProgress> {
    core.scan.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|s| s.progress.clone())
}

async fn run(
    core: Arc<Core>,
    mut session: ScanSession,
    target: Target,
    hosts: Vec<Ipv4Addr>,
    prober: Arc<dyn Prober>,
    cancel: CancellationToken,
) {
    let s = core.settings();
    let opts = SweepOptions {
        concurrency: s.scan_concurrency as usize,
        rate_per_sec: s.scan_rate_per_sec,
        retries: s.scan_retries,
    };
    let result = sweep(prober, &hosts, opts, &cancel, |r| {
        let latest = r.found.last().map(|o| o.ip.to_string());
        let mut slot = core.scan.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(a) = slot.as_mut() {
            a.progress.scanned = r.scanned.len();
            a.progress.found = r.found.len();
            a.progress.latest = latest;
            core.sink.emit(AppEvent::ScanProgress(a.progress.clone()));
        }
    })
    .await;

    // Without the monitor nothing else would ever mark devices offline.
    let offline_after = if s.monitoring_enabled { s.offline_after_misses } else { 1 };
    session.hosts_scanned = result.scanned.len() as i64;
    session.hosts_found = result.found.len() as i64;
    let saved =
        save(&core, &target.interface, target.network, target.cidr, result.found, &result.scanned, offline_after).await;
    session.status = if result.cancelled { "cancelled" } else { "completed" }.into();
    match saved {
        Ok(new) => session.new_devices = new as i64,
        Err(e) => {
            session.status = "failed".into();
            session.error = Some(e.to_string());
        }
    }
    session.finished_at = Some(now_ms());
    if let Err(e) = database::misc::finish_scan(&core.pool, &session).await {
        tracing::error!(error = %e, "could not store scan result");
    }
    tracing::info!(scan = %session.id, status = %session.status, found = session.hosts_found, "scan finished");
    clear(&core);
    core.sink.emit(AppEvent::ScanFinished(session));
}

/// Files a batch in the inventory and publishes what came of it.
pub async fn save(
    core: &Core,
    interface: &NetworkInterface,
    network: Ipv4Net,
    probed_net: Ipv4Net,
    mut found: Vec<Observation>,
    probed: &[Ipv4Addr],
    offline_after: u32,
) -> AppResult<usize> {
    if let Some(local) = inventory::local_observation(interface).filter(|l| probed_net.contains(&l.ip)) {
        found.retain(|o| o.ip != local.ip);
        found.push(local);
    }
    let gateway = interface.gateway_v4();
    let key = format!("{}|{network}|{gateway:?}", interface.id);
    let mut last = core.last_network.lock().await;
    let ctx = NetworkContext { cidr: network, gateway, continuous: last.as_deref() == Some(&key) };
    let batch = inventory::Batch { ctx: &ctx, observations: &found, probed, offline_after, now: now_ms() };
    let report = inventory::ingest(&core.pool, batch).await?;
    *last = Some(key);
    drop(last);

    let index = interface.index;
    if let Ok(Ok(n)) = tokio::task::spawn_blocking(arp::neighbors).await {
        inventory::attach_ipv6(&core.pool, &n, index).await?;
    }
    for a in report.alerts {
        core.sink.emit(AppEvent::AlertRaised(a));
    }
    super::access::quarantine(core, &report.newcomers).await?;
    core.sink.emit(AppEvent::DevicesChanged);
    Ok(report.new_devices)
}

#[cfg(test)]
mod tests {
    use std::{sync::Mutex, time::Duration};

    use futures::future::BoxFuture;

    use super::*;
    use crate::{database::memory, models::InterfaceKind, network::interface::tests::iface, services::EventSink};

    #[derive(Default)]
    struct Log(Mutex<Vec<AppEvent>>);
    impl EventSink for Log {
        fn emit(&self, e: AppEvent) {
            self.0.lock().unwrap().push(e);
        }
    }

    struct Slow;
    impl Prober for Slow {
        fn probe(&self, ip: Ipv4Addr) -> BoxFuture<'static, Option<Observation>> {
            Box::pin(async move {
                tokio::time::sleep(Duration::from_millis(20)).await;
                (ip.octets()[3] == 1).then_some(Observation {
                    ip,
                    mac: None,
                    rtt_ms: Some(1),
                    ttl: None,
                    hostname: None,
                    ports: None,
                    method: "icmp",
                })
            })
        }
    }

    fn target(cidr: &str) -> Target {
        let interface = iface("wifi", InterfaceKind::Wifi, "10.0.0.8", 24, Some("10.0.0.1"));
        Target { interface, cidr: cidr.parse().unwrap(), network: "10.0.0.0/24".parse().unwrap() }
    }

    async fn finished(log: &Log) -> ScanSession {
        for _ in 0..500 {
            tokio::time::sleep(Duration::from_millis(10)).await;
            let events = log.0.lock().unwrap();
            if let Some(s) = events.iter().find_map(|e| match e {
                AppEvent::ScanFinished(s) => Some(s.clone()),
                _ => None,
            }) {
                return s;
            }
        }
        panic!("scan did not finish");
    }

    #[tokio::test]
    async fn completes_and_stores_results() {
        let log = Arc::new(Log::default());
        let core = Core::new(memory().await, log.clone()).await.unwrap();
        start_with(&core, target("10.0.0.0/28"), Arc::new(Slow), "manual").await.unwrap();
        let s = finished(&log).await;
        // The gateway plus this computer.
        assert_eq!((s.status.as_str(), s.hosts_scanned, s.hosts_found, s.new_devices), ("completed", 14, 1, 2));
        assert_eq!(database::devices::list(&core.pool).await.unwrap().len(), 2);
        assert!(progress(&core).is_none());
    }

    #[tokio::test]
    async fn one_scan_at_a_time_and_cancel() {
        let log = Arc::new(Log::default());
        let core = Core::new(memory().await, log.clone()).await.unwrap();
        start_with(&core, target("10.0.0.0/24"), Arc::new(Slow), "manual").await.unwrap();
        let again = start_with(&core, target("10.0.0.0/24"), Arc::new(Slow), "manual").await;
        assert_eq!(again.unwrap_err().code(), "scan_running");
        assert!(cancel(&core));
        assert_eq!(finished(&log).await.status, "cancelled");
        assert!(!cancel(&core));
        start_with(&core, target("10.0.0.0/30"), Arc::new(Slow), "manual").await.unwrap();
    }

    #[tokio::test]
    async fn unknown_interface_is_no_network() {
        let core = Core::new(memory().await, Arc::new(Log::default())).await.unwrap();
        let req = ScanRequest { interface_id: Some("{missing}".into()), cidr: None };
        assert_eq!(start(&core, req, "manual").await.unwrap_err().code(), "no_network");
    }
}
