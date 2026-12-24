use std::{collections::HashMap, sync::Arc, time::Duration};

use chrono::{Datelike, Local, Timelike};

use super::Core;
use crate::{database, models::Schedule};

#[derive(Clone)]
struct ActiveInfo {
    device_id: i64,
    action: String,
}

fn is_active_now(s: &Schedule, now_min: i64, weekday_bit: i64) -> bool {
    if !s.enabled {
        return false;
    }
    if s.cron_days >> weekday_bit & 1 == 0 {
        return false;
    }
    if s.start_min == s.end_min {
        return true; // entire day
    }
    if s.start_min < s.end_min {
        now_min >= s.start_min && now_min < s.end_min
    } else {
        // overnight span
        now_min >= s.start_min || now_min < s.end_min
    }
}

pub async fn run_loop(core: Arc<Core>) {
    let mut active: HashMap<i64, ActiveInfo> = HashMap::new();
    loop {
        tokio::select! {
            _ = core.shutdown.cancelled() => return,
            _ = core.scheduler_wake.notified() => {},
            _ = tokio::time::sleep(Duration::from_secs(60)) => {},
        }
        let schedules = match database::schedules::list_enabled(&core.pool).await {
            Ok(s) => s,
            Err(_) => continue,
        };
        let now = Local::now();
        let now_min = i64::from(now.hour() * 60 + now.minute());
        let weekday_bit = i64::from(now.weekday().num_days_from_monday());

        let should_be_active: HashMap<i64, ActiveInfo> = schedules
            .iter()
            .filter(|s| is_active_now(s, now_min, weekday_bit))
            .map(|s| (s.id, ActiveInfo { device_id: s.device_id, action: s.action.clone() }))
            .collect();

        // Start newly active
        for (id, info) in &should_be_active {
            if !active.contains_key(id) {
                if info.action == "cut" {
                    if let Err(e) = crate::services::cut::start(&core, &[info.device_id]).await {
                        tracing::debug!(schedule = id, error = %e, "scheduled cut start failed");
                    }
                }
            }
        }

        // Stop no-longer-active (uses stored info so disabled/deleted schedules still get stopped)
        for (id, info) in &active {
            if !should_be_active.contains_key(id) && info.action == "cut" {
                let _ = crate::services::cut::stop(&core, &[info.device_id]).await;
            }
        }

        active = should_be_active;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sched(start: i64, end: i64, days: i64) -> Schedule {
        Schedule {
            id: 1, device_id: 1, action: "cut".into(), cron_days: days,
            start_min: start, end_min: end, enabled: true, created_at: 0,
        }
    }

    #[test]
    fn same_day_span() {
        let s = sched(480, 1020, 127); // 8:00-17:00 every day
        assert!(is_active_now(&s, 500, 0));
        assert!(!is_active_now(&s, 1020, 0));
        assert!(!is_active_now(&s, 400, 0));
    }

    #[test]
    fn overnight_span() {
        let s = sched(1320, 360, 127); // 22:00-06:00
        assert!(is_active_now(&s, 1400, 0)); // 23:20
        assert!(is_active_now(&s, 100, 0)); // 01:40
        assert!(!is_active_now(&s, 720, 0)); // 12:00
    }

    #[test]
    fn all_day() {
        let s = sched(0, 0, 127);
        assert!(is_active_now(&s, 0, 0));
        assert!(is_active_now(&s, 720, 3));
    }

    #[test]
    fn day_filtering() {
        let s = sched(0, 0, 0b0000001); // Monday only
        assert!(is_active_now(&s, 720, 0)); // Mon
        assert!(!is_active_now(&s, 720, 1)); // Tue
    }

    #[test]
    fn disabled() {
        let mut s = sched(0, 0, 127);
        s.enabled = false;
        assert!(!is_active_now(&s, 720, 0));
    }
}
