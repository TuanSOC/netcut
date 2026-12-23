use std::{collections::VecDeque, net::Ipv4Addr, sync::Arc, time::Duration};

use futures::future::BoxFuture;
use ipnet::Ipv4Net;
use tokio::{
    task::{spawn_blocking, JoinSet},
    time::{interval, timeout, MissedTickBehavior},
};
use tokio_util::sync::CancellationToken;

use super::{arp, dns, icmp, names, ports};
use crate::models::Observation;

/// Checks whether one address is in use. A trait so the engine can be tested
/// without a network.
pub trait Prober: Send + Sync + 'static {
    fn probe(&self, ip: Ipv4Addr) -> BoxFuture<'static, Option<Observation>>;
}

/// ARP and ICMP together: hosts that drop pings still answer ARP, and hosts
/// behind a router or VPN answer only ICMP.
pub struct WindowsProber {
    pub if_index: u32,
    pub on_link: Vec<Ipv4Net>,
    pub timeout_ms: u32,
    pub resolve_names: bool,
    pub scan_ports: bool,
}

impl Prober for WindowsProber {
    fn probe(&self, ip: Ipv4Addr) -> BoxFuture<'static, Option<Observation>> {
        let on_link = self.on_link.iter().any(|n| n.prefix_len() < 32 && n.contains(&ip));
        let (if_index, timeout_ms) = (self.if_index, self.timeout_ms);
        let (resolve, scan_ports) = (self.resolve_names, self.scan_ports);
        Box::pin(async move {
            let ping = spawn_blocking(move || icmp::ping(ip, timeout_ms));
            let arp = async move {
                if !on_link {
                    return None;
                }
                spawn_blocking(move || arp::resolve(ip, if_index)).await.ok().flatten()
            };
            let (echo, mut mac) = tokio::join!(ping, arp);
            let echo = echo.ok().flatten();
            let (rtt_ms, ttl) = (echo.map(|e| e.rtt_ms), echo.map(|e| e.ttl));
            if mac.is_none() && rtt_ms.is_some() && on_link {
                // The ping just made Windows learn the MAC.
                mac = spawn_blocking(move || {
                    let n = arp::neighbors().ok()?;
                    n.into_iter().find(|n| n.ip == ip && n.if_index == if_index).map(|n| n.mac)
                })
                .await
                .ok()
                .flatten();
            }
            let method = match (mac.is_some(), rtt_ms.is_some()) {
                (true, true) => "arp+icmp",
                (true, false) => "arp",
                (false, true) => "icmp",
                (false, false) => return None,
            };
            let hostname = if resolve { resolve_name(ip, on_link).await } else { None };
            let ports = if scan_ports { Some(ports::scan(ip, timeout_ms).await) } else { None };
            Some(Observation { ip, mac, rtt_ms, ttl, hostname, ports, method })
        })
    }
}

/// Reverse DNS first; for an on-link host that stays nameless, mDNS then NetBIOS.
async fn resolve_name(ip: Ipv4Addr, on_link: bool) -> Option<String> {
    if let Some(n) = lookup_name(ip).await {
        return Some(n);
    }
    if !on_link {
        return None;
    }
    if let Some(n) = names::mdns_name(ip).await {
        return Some(n);
    }
    names::netbios_name(ip).await
}

pub async fn lookup_name(ip: Ipv4Addr) -> Option<String> {
    let job = spawn_blocking(move || dns::reverse_lookup(ip));
    timeout(Duration::from_secs(3), job).await.ok()?.ok()?
}

#[derive(Debug, Clone, Copy)]
pub struct SweepOptions {
    pub concurrency: usize,
    /// New probes per second, so a scan never floods the network.
    pub rate_per_sec: u32,
    pub retries: u32,
}

#[derive(Debug, Default)]
pub struct SweepResult {
    pub found: Vec<Observation>,
    /// Addresses with a definite answer. Excludes those cut short by a cancel.
    pub scanned: Vec<Ipv4Addr>,
    pub cancelled: bool,
}

/// Probes every host once, retrying silent ones. `on_progress` receives the
/// running result after each address is settled.
pub async fn sweep(
    prober: Arc<dyn Prober>,
    hosts: &[Ipv4Addr],
    opts: SweepOptions,
    cancel: &CancellationToken,
    mut on_progress: impl FnMut(&SweepResult),
) -> SweepResult {
    let mut seen = std::collections::HashSet::new();
    let mut queue: VecDeque<(Ipv4Addr, u32)> = hosts.iter().filter(|h| seen.insert(**h)).map(|h| (*h, 0)).collect();
    let mut running = JoinSet::new();
    let mut result = SweepResult::default();
    let mut tick = interval(Duration::from_secs(1) / opts.rate_per_sec.max(1));
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);

    while !queue.is_empty() || !running.is_empty() {
        tokio::select! {
            biased;
            _ = cancel.cancelled() => {
                running.abort_all();
                result.cancelled = true;
                break;
            }
            Some(done) = running.join_next(), if !running.is_empty() => {
                let Ok((ip, attempt, outcome)) = done else { continue };
                match outcome {
                    None if attempt < opts.retries => { queue.push_back((ip, attempt + 1)); continue }
                    None => {}
                    Some(o) => result.found.push(o),
                }
                result.scanned.push(ip);
                on_progress(&result);
            }
            _ = tick.tick(), if !queue.is_empty() && running.len() < opts.concurrency.max(1) => {
                if let Some((ip, attempt)) = queue.pop_front() {
                    let probe = prober.probe(ip);
                    running.spawn(async move { (ip, attempt, probe.await) });
                }
            }
        }
    }
    result.found.sort_by_key(|o| o.ip);
    result
}

#[cfg(test)]
mod tests {
    use std::{collections::HashMap, sync::Mutex};

    use super::*;

    /// Answers on the n-th attempt; absent addresses never answer.
    struct Fake {
        answers_on: HashMap<Ipv4Addr, u32>,
        calls: Mutex<HashMap<Ipv4Addr, u32>>,
        delay: Duration,
    }

    fn fake(answers: &[(u8, u32)], delay_ms: u64) -> Arc<Fake> {
        Arc::new(Fake {
            answers_on: answers.iter().map(|(h, n)| (ip(*h), *n)).collect(),
            calls: Mutex::default(),
            delay: Duration::from_millis(delay_ms),
        })
    }

    fn ip(h: u8) -> Ipv4Addr {
        Ipv4Addr::new(10, 0, 0, h)
    }

    impl Prober for Fake {
        fn probe(&self, ip: Ipv4Addr) -> BoxFuture<'static, Option<Observation>> {
            let n = {
                let mut c = self.calls.lock().unwrap();
                let n = c.entry(ip).or_default();
                *n += 1;
                *n
            };
            let up = self.answers_on.get(&ip).is_some_and(|want| n >= *want);
            let delay = self.delay;
            Box::pin(async move {
                tokio::time::sleep(delay).await;
                up.then_some(Observation {
                    ip,
                    mac: None,
                    rtt_ms: Some(1),
                    ttl: Some(64),
                    hostname: None,
                    ports: None,
                    method: "icmp",
                })
            })
        }
    }

    const OPTS: SweepOptions = SweepOptions { concurrency: 16, rate_per_sec: 500, retries: 1 };

    #[tokio::test(start_paused = true)]
    async fn retries_silent_hosts_and_ignores_duplicates() {
        let p = fake(&[(1, 1), (2, 2), (3, 3)], 5);
        let hosts = [ip(1), ip(2), ip(3), ip(4), ip(1)];
        let mut steps = vec![];
        let r = sweep(p.clone(), &hosts, OPTS, &CancellationToken::new(), |r| steps.push(r.scanned.len())).await;
        assert_eq!(r.found.iter().map(|o| o.ip).collect::<Vec<_>>(), [ip(1), ip(2)]);
        assert_eq!(steps, [1, 2, 3, 4]);
        assert_eq!(p.calls.lock().unwrap()[&ip(1)], 1);
        assert_eq!(p.calls.lock().unwrap()[&ip(4)], 2);
        assert!(!r.cancelled);
    }

    #[tokio::test(start_paused = true)]
    async fn cancel_stops_and_keeps_partial_results() {
        let p = fake(&[(1, 1)], 1000);
        let hosts: Vec<_> = (1..=200).map(ip).collect();
        let cancel = CancellationToken::new();
        let stop = cancel.clone();
        let r = sweep(p, &hosts, SweepOptions { concurrency: 1, retries: 0, ..OPTS }, &cancel, |_| stop.cancel()).await;
        assert!(r.cancelled);
        assert_eq!((r.found.len(), r.scanned.len()), (1, 1));
    }

    #[tokio::test(start_paused = true)]
    async fn respects_rate_limit() {
        let start = tokio::time::Instant::now();
        let hosts: Vec<_> = (1..=100).map(ip).collect();
        let opts = SweepOptions { concurrency: 100, rate_per_sec: 50, retries: 0 };
        sweep(fake(&[], 0), &hosts, opts, &CancellationToken::new(), |_| {}).await;
        assert!(start.elapsed() >= Duration::from_millis(1900), "{:?}", start.elapsed());
    }

    #[tokio::test]
    async fn no_hosts_finishes() {
        let r = sweep(fake(&[], 0), &[], OPTS, &CancellationToken::new(), |_| {}).await;
        assert!(r.found.is_empty() && !r.cancelled);
    }

    #[tokio::test]
    async fn real_prober_sees_loopback() {
        let p =
            WindowsProber { if_index: 1, on_link: vec![], timeout_ms: 1000, resolve_names: false, scan_ports: false };
        let o = p.probe(Ipv4Addr::LOCALHOST).await.unwrap();
        assert_eq!(o.method, "icmp");
    }
}
