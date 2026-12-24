use std::{collections::HashMap, sync::Arc, time::Duration};

use tokio::time::{interval, MissedTickBehavior};

use super::{interfaces, AppEvent, Core};
use crate::{
    database,
    models::{NetworkInterface, TrafficPoint, TrafficSample},
    network::traffic::{read, RateTracker},
    routers::{self, ClientTraffic, Connection, RouterKind},
    utils::{
        now_ms,
        secret::unprotect,
    },
};

const LIVE_SAMPLES: usize = 150;
const MINUTE: i64 = 60_000;

#[derive(Default)]
struct Minute {
    start: i64,
    rx: f64,
    tx: f64,
    n: f64,
}

/// Samples adapter counters every two seconds and stores one-minute averages.
pub async fn sample_loop(core: Arc<Core>) {
    let mut tracker = RateTracker::default();
    let mut minutes: HashMap<String, Minute> = HashMap::new();
    let mut up: Vec<NetworkInterface> = vec![];
    let mut tick = interval(Duration::from_secs(2));
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    for round in 0u64.. {
        tokio::select! {
            _ = core.shutdown.cancelled() => return,
            _ = tick.tick() => {}
        }
        if round % 5 == 0 {
            if let Ok(all) = interfaces().await {
                up = all.into_iter().filter(|i| i.up).collect();
                tracker.retain(&up.iter().map(|i| i.id.clone()).collect::<Vec<_>>());
            }
        }
        let now = now_ms();
        let samples: Vec<TrafficSample> =
            up.iter().filter_map(|i| tracker.sample(&i.id, now, read(i.index)?)).collect();
        for s in &samples {
            let start = now / MINUTE * MINUTE;
            let m = minutes.entry(s.interface_id.clone()).or_default();
            if m.start != start && m.n > 0.0 {
                let p = TrafficPoint { at: m.start, rx_bps: m.rx / m.n, tx_bps: m.tx / m.n };
                if let Err(e) = database::misc::insert_traffic(&core.pool, &s.interface_id, &p).await {
                    tracing::warn!(error = %e, "could not store traffic");
                }
                *m = Minute::default();
            }
            m.start = start;
            m.rx += s.rx_bps;
            m.tx += s.tx_bps;
            m.n += 1.0;
        }
        {
            let mut live = core.live_traffic.lock().unwrap_or_else(|e| e.into_inner());
            for s in &samples {
                let q = live.entry(s.interface_id.clone()).or_default();
                if q.len() >= LIVE_SAMPLES {
                    q.pop_front();
                }
                q.push_back(s.clone());
            }
        }
        if !samples.is_empty() {
            core.sink.emit(AppEvent::Traffic(samples));
        }
    }
}

/// Polls connected routers for per-client traffic and stores deltas.
pub async fn device_traffic_loop(core: Arc<Core>) {
    let mut tick = interval(Duration::from_secs(60));
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut prev: HashMap<[u8; 6], (u64, u64)> = HashMap::new();
    loop {
        tokio::select! {
            _ = core.shutdown.cancelled() => return,
            _ = tick.tick() => {}
        }
        let routers = match database::access::routers(&core.pool).await {
            Ok(r) => r,
            Err(_) => continue,
        };
        if routers.is_empty() {
            continue;
        }
        let devices = match database::devices::list(&core.pool).await {
            Ok(d) => d,
            Err(_) => continue,
        };
        let mac_to_id: HashMap<String, i64> = devices
            .iter()
            .filter_map(|d| Some((d.mac.as_ref()?.to_uppercase(), d.id)))
            .collect();
        let now = now_ms();
        let mut inserts: Vec<(i64, i64, i64, i64)> = vec![];

        for r in &routers {
            let Ok(kind) = serde_json::from_value::<RouterKind>(serde_json::Value::String(r.kind.clone())) else {
                continue;
            };
            let password = match unprotect(&r.secret) {
                Ok(p) => p,
                Err(_) => continue,
            };
            let conn = Connection {
                kind,
                base_url: r.base_url.clone(),
                username: r.username.clone(),
                password,
                site: r.site.clone(),
                cert_sha256: r.cert_sha256.clone(),
            };
            let router = match routers::connect(conn) {
                Ok(r) => r,
                Err(_) => continue,
            };
            let traffic: Vec<ClientTraffic> = match router.client_traffic().await {
                Ok(t) => t,
                Err(e) => {
                    tracing::debug!(error = %e, "client_traffic failed");
                    continue;
                }
            };
            for ct in traffic {
                let mac_key = ct.mac.to_string();
                let Some(&device_id) = mac_to_id.get(&mac_key) else { continue };
                let raw = ct.mac.0;
                if let Some(&(prev_rx, prev_tx)) = prev.get(&raw) {
                    let rx_delta = ct.rx_bytes.saturating_sub(prev_rx);
                    let tx_delta = ct.tx_bytes.saturating_sub(prev_tx);
                    if rx_delta > 0 || tx_delta > 0 {
                        inserts.push((device_id, now, rx_delta as i64, tx_delta as i64));
                    }
                }
                prev.insert(raw, (ct.rx_bytes, ct.tx_bytes));
            }
        }

        if !inserts.is_empty() {
            if let Err(e) = database::traffic::insert_batch(&core.pool, &inserts).await {
                tracing::warn!(error = %e, "device_traffic insert failed");
            }
            core.sink.emit(AppEvent::DeviceTrafficUpdated);
        }

        // Prune old data past the configured retention.
        let retention_ms = i64::from(core.settings().retention_days) * 86_400_000;
        let _ = database::traffic::prune(&core.pool, now - retention_ms).await;
    }
}
