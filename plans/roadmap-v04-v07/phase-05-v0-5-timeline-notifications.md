---
phase: 5
title: "v0.5 Timeline & Notifications"
status: pending
effort: "3d"
priority: P2
dependencies: [2]
---

# Phase 5: v0.5 — Timeline & Windows Notifications

## Overview

Two complementary features that complete the v0.5 release:

1. **Network Timeline**: An area chart on the Overview page showing online device count over time (24h/7d/30d), built from existing `device_observations` data. Gives users a quick sense of network activity patterns.

2. **Windows Desktop Notifications**: Push native Windows toast notifications for critical/high severity alerts using `tauri-plugin-notification`. Keeps the user informed even when the app is minimized or in the system tray (tray added in Phase 9).

## Architecture

### Network Timeline

```
device_observations (existing table)
  → GROUP BY strftime('%H', first_seen) for 24h
  → GROUP BY strftime('%Y-%m-%d %H', first_seen) for 7d
  → GROUP BY date(first_seen) for 30d
  → { timestamp, online_count } []
  → Recharts AreaChart on Overview
```

No new tables needed — queries aggregate existing observation data.

### Windows Notifications

```
Core::raise(alert)
  → if alert.severity ∈ {critical, high} AND settings.desktop_notifications
  → tauri_plugin_notification::NotificationBuilder::new()
      .title("LAN Manager Pro")
      .body(alert.message)
      .show()
```

Uses Tauri 2 plugin system. Requires `notification` permission in capabilities.

## Related Code Files

| File | Role |
|------|------|
| `src-tauri/Cargo.toml` | Add `tauri-plugin-notification` dependency |
| `src-tauri/src/lib.rs` | Init notification plugin |
| `src-tauri/src/services/mod.rs` | Core struct, `raise()` method, AppEvent |
| `src-tauri/src/models/mod.rs` | Settings — add `desktop_notifications` field |
| `src-tauri/src/database/devices.rs` | Add timeline aggregation query |
| `src-tauri/src/commands/mod.rs` | Add `get_network_timeline` command |
| `src/frontend/pages/overview.tsx` | Add NetworkTimeline component |
| `src/frontend/pages/settings.tsx` | Add notification toggle |
| `src/frontend/services/api.ts` | Add API call |
| `src/frontend/types/index.ts` | Add TS types |
| `src/frontend/i18n/en.ts` | English keys |
| `src/frontend/i18n/vi.ts` | Vietnamese keys |
| `src-tauri/capabilities/main.json` | Add notification permission |

## New Files

| File | Purpose |
|------|---------|
| `src/frontend/components/network-timeline.tsx` | Recharts AreaChart component for device count over time |

## Implementation Steps

### Part A: Network Timeline

#### Step 1: Database query

- [ ] Add `query_network_timeline(pool, range: &str) -> Vec<TimelinePoint>` to `database/devices.rs`
- [ ] `TimelinePoint { timestamp: String, online_count: i64 }`
- [ ] SQL for 24h range:
  ```sql
  SELECT strftime('%Y-%m-%dT%H:00', last_seen) as timestamp,
         COUNT(DISTINCT id) as online_count
  FROM devices
  WHERE last_seen >= datetime('now', '-24 hours')
  GROUP BY timestamp
  ORDER BY timestamp
  ```
- [ ] SQL for 7d: group by hour, 30d: group by day
- [ ] Fill gaps with zero counts for missing time buckets (in Rust or frontend)

#### Step 2: IPC command

- [ ] Add `get_network_timeline(range: String)` command — range: "24h" | "7d" | "30d"
- [ ] Validate range parameter, default to "24h"
- [ ] Register in `commands/mod.rs`

#### Step 3: Frontend types + API

- [ ] Add `TimelinePoint { timestamp: string; online_count: number }` to `types/index.ts`
- [ ] Add `getNetworkTimeline(range: string): Promise<TimelinePoint[]>` to `api.ts`

#### Step 4: NetworkTimeline component

- [ ] `components/network-timeline.tsx`:
  - Recharts `AreaChart` with `Area` fill (gradient blue)
  - X-axis: time labels (HH:00 for 24h, ddd for 7d, MMM dd for 30d)
  - Y-axis: device count (integer)
  - Tooltip: exact count + timestamp
  - Toggle buttons for 24h / 7d / 30d (default 24h)
  - `useEffect` to fetch data on range change
  - Responsive: fills container width
- [ ] Add below the existing throughput chart on Overview page
- [ ] Section header: "Network Activity" with time range toggle

#### Step 5: Timeline i18n

- [ ] `timeline.title` = "Network Activity" / "Hoạt động mạng"
- [ ] `timeline.devices_online` = "Devices online" / "Thiết bị trực tuyến"
- [ ] `timeline.24h`, `timeline.7d`, `timeline.30d` range labels

### Part B: Windows Notifications

#### Step 6: Add tauri-plugin-notification

- [ ] Add to `src-tauri/Cargo.toml`:
  ```toml
  [dependencies]
  tauri-plugin-notification = "2"
  ```
- [ ] Add to capabilities in `src-tauri/capabilities/main.json`:
  ```json
  "notification:default"
  ```
- [ ] Init plugin in `lib.rs`:
  ```rust
  .plugin(tauri_plugin_notification::init())
  ```

#### Step 7: Settings field

- [ ] Add `desktop_notifications: bool` to `Settings` in `models/mod.rs` (default `true`)
- [ ] Add to `Settings::validate()` — no validation needed for bool, just ensure migration default
- [ ] Add migration or handle missing field gracefully (default true if column absent)

#### Step 8: Send notifications from Core::raise

- [ ] In `services/mod.rs`, modify `Core::raise()` or the alert handling path:
  - Check `self.settings.read().await.desktop_notifications`
  - Check `alert.severity` is `critical` or `high`
  - If both: use `tauri_plugin_notification::NotificationBuilder` to send
  - Notification title: "LAN Manager Pro"
  - Notification body: alert message (truncate to 200 chars)
  - Catch and log errors (notification may fail if OS denies permission)
- [ ] Note: `NotificationBuilder` requires app handle — store `AppHandle` in Core or pass via EventSink

#### Step 9: AppHandle in Core

- [ ] The notification API needs `app.notification()` from `AppHandle`
- [ ] Option A: Store `Option<AppHandle>` in Core (set during app setup, None in tests)
- [ ] Option B: Send notification via EventSink (add `Notify` variant to AppEvent, handle in Tauri event listener)
- [ ] Prefer Option A: simpler, `AppHandle` is `Clone + Send + Sync`

#### Step 10: Settings UI

- [ ] Add toggle to Settings page under "General" section:
  - Label: "Desktop notifications" / "Thông báo Windows"
  - Description: "Show Windows notifications for critical alerts"
  - Toggle/checkbox bound to `settings.desktop_notifications`
- [ ] Save triggers settings update command (existing flow)

#### Step 11: Notification i18n

- [ ] `notif.title` = "Desktop Notifications" / "Thông báo"
- [ ] `notif.description` = "Show Windows notifications for critical and high severity alerts"
- [ ] `notif.enabled` / `notif.disabled` toggle labels

### Step 12: Integration testing

- [ ] Verify timeline chart renders with real device data
- [ ] Verify notification fires on critical alert (manual test: trigger a test alert)
- [ ] Verify notification respects the toggle (off = no toast)
- [ ] Verify no crash when notification permission denied by Windows

## Success Criteria

- [ ] Network Timeline area chart visible on Overview page
- [ ] 24h/7d/30d range toggle works with correct data granularity
- [ ] Chart shows device count pattern (peaks during work hours, dips at night)
- [ ] `tauri-plugin-notification` integrated and initialized
- [ ] Critical/high alerts trigger Windows toast notifications
- [ ] Notification toggle in settings works (enable/disable)
- [ ] No notification spam: only critical + high severity
- [ ] Notifications work when app is minimized
- [ ] Timeline handles empty data gracefully (no devices = flat line at 0)
- [ ] All new strings in both en.ts and vi.ts

## Risk Assessment

| Risk | Impact | Mitigation |
|------|--------|------------|
| `device_observations` table may not have enough historical data | Low | Timeline shows whatever data exists; empty periods show 0 |
| Notification permission denied by Windows | Low | Catch error, log warning, don't crash; show hint in settings |
| Notification spam if many alerts fire rapidly | Medium | Debounce: max 1 notification per 30 seconds, batch if multiple |
| AppHandle not available in Core for notification API | Medium | Store Option<AppHandle>, None in tests; check before sending |
| Recharts bundle size increase | Low | Already using Recharts for throughput chart; no new dependency |
| Timeline query slow on large device tables | Low | Index on `last_seen` already exists; query is simple GROUP BY |
