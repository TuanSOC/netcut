//! Counters of this computer's own adapters. Says nothing about other devices.

use std::collections::HashMap;

use windows_sys::Win32::NetworkManagement::IpHelper::{GetIfEntry2, MIB_IF_ROW2};

use crate::models::TrafficSample;

#[derive(Debug, Clone, Copy, Default)]
pub struct Counters {
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub rx_packets: u64,
    pub tx_packets: u64,
    pub link_bps: u64,
}

pub fn read(if_index: u32) -> Option<Counters> {
    let mut row = MIB_IF_ROW2 { InterfaceIndex: if_index, ..Default::default() };
    // SAFETY: `row` is a valid in/out structure with the index filled in.
    if unsafe { GetIfEntry2(&mut row) } != 0 {
        return None;
    }
    let link = row.TransmitLinkSpeed.max(row.ReceiveLinkSpeed);
    Some(Counters {
        rx_bytes: row.InOctets,
        tx_bytes: row.OutOctets,
        rx_packets: row.InUcastPkts + row.InNUcastPkts,
        tx_packets: row.OutUcastPkts + row.OutNUcastPkts,
        link_bps: if link == u64::MAX { 0 } else { link },
    })
}

/// Turns cumulative counters into rates.
#[derive(Default)]
pub struct RateTracker {
    last: HashMap<String, (i64, Counters)>,
}

impl RateTracker {
    /// `None` for the first reading and after a counter reset, where a rate
    /// would be made up.
    pub fn sample(&mut self, id: &str, at: i64, c: Counters) -> Option<TrafficSample> {
        let (t0, p) = self.last.insert(id.to_string(), (at, c))?;
        let secs = (at - t0) as f64 / 1000.0;
        if secs <= 0.0 || c.rx_bytes < p.rx_bytes || c.tx_bytes < p.tx_bytes {
            return None;
        }
        let rx_bps = (c.rx_bytes - p.rx_bytes) as f64 * 8.0 / secs;
        let tx_bps = (c.tx_bytes - p.tx_bytes) as f64 * 8.0 / secs;
        Some(TrafficSample {
            interface_id: id.to_string(),
            at,
            rx_bps,
            tx_bps,
            rx_bytes: c.rx_bytes,
            tx_bytes: c.tx_bytes,
            rx_packets: c.rx_packets,
            tx_packets: c.tx_packets,
            link_bps: c.link_bps,
            utilization: (c.link_bps > 0).then(|| (rx_bps.max(tx_bps) / c.link_bps as f64 * 100.0).min(100.0)),
        })
    }

    pub fn retain(&mut self, ids: &[String]) {
        self.last.retain(|k, _| ids.contains(k));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(rx: u64, tx: u64, link: u64) -> Counters {
        Counters { rx_bytes: rx, tx_bytes: tx, link_bps: link, ..Default::default() }
    }

    #[test]
    fn computes_bits_per_second() {
        let mut t = RateTracker::default();
        assert!(t.sample("a", 0, c(1000, 0, 1_000_000)).is_none());
        let s = t.sample("a", 2000, c(26_000, 1000, 1_000_000)).unwrap();
        assert_eq!((s.rx_bps, s.tx_bps, s.utilization), (100_000.0, 4000.0, Some(10.0)));
    }

    #[test]
    fn counter_reset_and_unknown_speed() {
        let mut t = RateTracker::default();
        t.sample("a", 0, c(5000, 0, 0));
        assert!(t.sample("a", 1000, c(10, 0, 0)).is_none());
        assert_eq!(t.sample("a", 2000, c(20, 0, 0)).unwrap().utilization, None);
    }

    #[test]
    fn reads_real_counters() {
        let up = crate::network::interface::list().unwrap().into_iter().find(|i| i.up);
        if let Some(i) = up {
            assert!(read(i.index).is_some());
        }
        assert!(read(u32::MAX).is_none());
    }
}
