use std::{collections::HashMap, sync::Arc, time::Duration};

use tokio::time::{interval, MissedTickBehavior};

use super::{interfaces, AppEvent, Core};
use crate::{
    database,
    models::{NetworkInterface, TrafficPoint, TrafficSample},
    network::traffic::{read, RateTracker},
    utils::now_ms,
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
