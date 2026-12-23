---
phase: 6
title: "v0.6 Scheduled Actions"
status: pending
effort: "4d"
priority: P1
dependencies: [2]
---

# Phase 6: v0.6 Scheduled Actions

## Overview

Cron-like scheduled cut/block actions. Users define recurring rules such as "Cut device X every day 22:00–06:00" or "Block group 'kids' weekdays after 21:00". The scheduler service checks every 60 s which schedules should be active based on local time and day-of-week, then starts or stops cut/block actions automatically.

## Architecture

### Database — `schedules` table

```sql
-- migrations/0006_schedules.sql
CREATE TABLE IF NOT EXISTS schedules (
    id         INTEGER PRIMARY KEY,
    device_id  INTEGER NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
    action     TEXT    NOT NULL CHECK(action IN ('cut','block')),
    cron_days  INTEGER NOT NULL DEFAULT 127,   -- bit field: bit 0 = Mon … bit 6 = Sun; 127 = every day
    start_min  INTEGER NOT NULL CHECK(start_min >= 0 AND start_min < 1440),
    end_min    INTEGER NOT NULL CHECK(end_min   >= 0 AND end_min   < 1440),
    enabled    INTEGER NOT NULL DEFAULT 1,
    created_at TEXT    NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX idx_schedules_device ON schedules(device_id);
```

`start_min` / `end_min` are minutes-from-midnight (0–1439). Overnight spans (e.g. 22:00–06:00 → start_min=1320, end_min=360) are supported: "active" when `now >= start OR now < end`. Same-value means "entire day".

### Rust model

```rust
pub struct Schedule {
    pub id: i64,
    pub device_id: i64,
    pub action: String,        // "cut" | "block"
    pub cron_days: u8,         // bit field
    pub start_min: u16,        // 0–1439
    pub end_min: u16,          // 0–1439
    pub enabled: bool,
    pub created_at: String,
}
```

### Scheduler service (`services/scheduler.rs`)

- Runs a tokio loop: `select!` on `scheduler_wake.notified()` or `sleep(60s)` or `cancel.cancelled()`.
- Each tick: query all enabled schedules, compute which should be active NOW (local time + weekday), diff against currently running cuts/blocks.
  - For `cut` actions: call `cut::start()` / `cut::stop()` via Core.
  - For `block` actions: call `access::set_access()` with `blocked` / `open` policy.
- Tracks `active_schedule_actions: HashSet<i64>` (schedule IDs currently enforced) to know what to stop.
- On schedule CRUD, the command notifies `scheduler_wake` for immediate re-evaluation.

### Guard rails

- Cannot schedule gateway IP or local machine IP (same validation as cut).
- `cut` schedules require Npcap loaded + app running elevated.
- `block` schedules require a connected router for the device's network.
- Validation happens at add/update time AND at enforcement time (skip if precondition lost).

## Related Code Files

### Create

| File | Purpose |
|------|---------|
| `src-tauri/migrations/0006_schedules.sql` | schedules table |
| `src-tauri/src/database/schedules.rs` | CRUD: list, insert, update, delete, list_enabled |
| `src-tauri/src/services/scheduler.rs` | Scheduler loop: tick → evaluate → enforce |
| `src-tauri/src/commands/schedule.rs` | IPC: list_schedules, add_schedule, update_schedule, delete_schedule |
| `src/frontend/components/schedule-dialog.tsx` | Add/edit schedule dialog (device picker, action, days, times) |

### Modify

| File | Change |
|------|--------|
| `src-tauri/src/database/mod.rs` | Add `pub mod schedules;` |
| `src-tauri/src/services/mod.rs` | Add `pub mod scheduler;`, `AppEvent::SchedulesChanged`, `Core.scheduler_wake: Arc<Notify>` |
| `src-tauri/src/commands/mod.rs` | Register schedule commands |
| `src-tauri/src/lib.rs` | Register IPC commands, spawn `scheduler::run_loop` in background |
| `src-tauri/src/models/mod.rs` | Add `Schedule` struct + serde |
| `src/frontend/types/index.ts` | `Schedule` interface |
| `src/frontend/services/api.ts` | `listSchedules`, `addSchedule`, `updateSchedule`, `deleteSchedule` |
| `src/frontend/stores/app.ts` | `schedules` state, `loadSchedules()`, subscribe `SchedulesChanged` |
| `src/frontend/pages/access.tsx` | New "Schedules" tab alongside Policies / ARP Cut / Audit / Router |
| `src/frontend/components/device-actions.tsx` | "Add Schedule" menu item |
| `src/frontend/components/device-sheet.tsx` | Show active schedules for device in Details tab |
| `src/frontend/i18n/en.ts` | ~15 keys: schedule.*, access.schedules tab label |
| `src/frontend/i18n/vi.ts` | Vietnamese translations |

## Implementation Steps

### Step 1 — Migration & DB layer (0.5d)

1. Create `src-tauri/migrations/0006_schedules.sql` with the schema above.
2. Bump migration version in `database/mod.rs`.
3. Create `src-tauri/src/database/schedules.rs`:
   - `list_all(pool) -> Vec<Schedule>`
   - `list_enabled(pool) -> Vec<Schedule>`
   - `list_by_device(pool, device_id) -> Vec<Schedule>`
   - `insert(pool, schedule) -> Schedule`
   - `update(pool, schedule) -> Schedule`
   - `delete(pool, id) -> ()`

### Step 2 — Model & Core wiring (0.25d)

1. Add `Schedule` to `models/mod.rs` with `Serialize, Deserialize, sqlx::FromRow`.
2. In `services/mod.rs`:
   - Add `AppEvent::SchedulesChanged`.
   - Add `scheduler_wake: Arc<Notify>` to `Core`.
   - Initialize in `Core::new()`.

### Step 3 — Scheduler service (1.5d)

1. Create `services/scheduler.rs`:
   - `pub async fn run_loop(core: Arc<Core>, cancel: CancellationToken)`
   - Helper `fn is_active_now(schedule: &Schedule, local_time: NaiveTime, weekday: Weekday) -> bool`
     - Convert weekday to bit index (Mon=0..Sun=6), check `cron_days & (1 << idx) != 0`.
     - If `start_min <= end_min`: active when `now_min >= start_min && now_min < end_min`.
     - If `start_min > end_min` (overnight): active when `now_min >= start_min || now_min < end_min`.
     - If `start_min == end_min`: active all day on matching days.
   - Main loop: query enabled schedules, compute desired active set, diff with current active set.
   - Start actions for newly-active schedules, stop actions for no-longer-active.
   - Wrap each enforce call in `match` to log and skip on error (don't crash loop).
2. Unit tests for `is_active_now`:
   - Same-day span, overnight span, single day, all days, edge cases (midnight boundary).

### Step 4 — IPC commands (0.25d)

1. Create `commands/schedule.rs`:
   - `list_schedules(state) -> Vec<Schedule>` — returns all schedules with device info.
   - `add_schedule(state, device_id, action, cron_days, start_min, end_min)` — validates target, inserts, notifies scheduler_wake, emits SchedulesChanged.
   - `update_schedule(state, id, ...)` — validates, updates, notifies.
   - `delete_schedule(state, id)` — deletes, notifies (scheduler will stop any active enforcement on next tick).
2. Register in `commands/mod.rs` and `lib.rs`.

### Step 5 — Frontend types & API (0.25d)

1. Add `Schedule` interface to `types/index.ts`:
   ```ts
   interface Schedule {
     id: number;
     deviceId: number;
     action: 'cut' | 'block';
     cronDays: number;
     startMin: number;
     endMin: number;
     enabled: boolean;
     createdAt: string;
   }
   ```
2. Add API calls in `services/api.ts`.
3. Add state + event subscription in `stores/app.ts`.

### Step 6 — Schedule dialog component (0.5d)

1. Create `components/schedule-dialog.tsx`:
   - Device picker (dropdown or search, pre-filled when opened from device context).
   - Action radio: Cut / Block.
   - Day picker: 7 toggle buttons (Mon–Sun), "Every day" / "Weekdays" / "Weekends" presets.
   - Time range: two time inputs (HH:MM), with visual indicator for overnight spans.
   - Validation: show warning if cut selected but Npcap not available.
2. Reuse for both add and edit modes (pass existing schedule for edit).

### Step 7 — Access page Schedules tab (0.5d)

1. Add "Schedules" tab to `pages/access.tsx`.
2. Table columns: Device (name + IP), Action, Days (visual day badges), Time Range, Enabled (toggle switch), Actions (edit/delete).
3. "Add Schedule" button opens dialog.
4. Enable/disable toggle calls `update_schedule` inline.
5. Empty state: "No schedules configured. Add one to automate network access."

### Step 8 — Device integration & i18n (0.25d)

1. Add "Add Schedule" to device-actions dropdown menu.
2. In device-sheet Details tab, show "Active Schedules" section if any exist for this device.
3. Add bulk action: "Schedule Cut/Block" for selected devices in devices page.
4. Add all i18n keys (en + vi).

## Success Criteria

- [ ] `schedules` table created via migration, CRUD operations work
- [ ] Scheduler service correctly evaluates active schedules every 60s
- [ ] `is_active_now` handles same-day, overnight, and all-day spans correctly
- [ ] Cut schedules start/stop ARP cut automatically at configured times
- [ ] Block schedules apply/remove router block at configured times
- [ ] Guard rails prevent scheduling gateway/local device
- [ ] Schedule CRUD triggers immediate re-evaluation (no 60s wait)
- [ ] UI: Schedules tab shows all schedules with working toggle/edit/delete
- [ ] UI: Schedule dialog validates inputs and shows precondition warnings
- [ ] UI: Can add schedule from device-actions menu and bulk selection
- [ ] Unit tests pass for `is_active_now` with edge cases

## Risk Assessment

| Risk | Impact | Mitigation |
|------|--------|------------|
| App not running during scheduled window → missed enforcement | Medium | On startup, scheduler immediately evaluates all schedules and enforces current state |
| Cut requires Npcap + elevated — user may not have these | Low | Validate at schedule creation time; skip with log at enforcement time |
| Router disconnected during block schedule | Low | Log warning, retry on next tick; show status indicator in UI |
| Time zone / DST changes mid-schedule | Low | Use `chrono::Local::now()` each tick; overnight spans handle day boundary naturally |
