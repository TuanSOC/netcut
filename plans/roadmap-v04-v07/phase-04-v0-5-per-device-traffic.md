---
phase: 4
title: "v0.5 Per-Device Traffic"
status: pending
effort: "3d"
priority: P2
dependencies: [2]
---

# Phase 4: v0.5 — Per-Device Traffic

## Overview

Add per-device bandwidth monitoring by polling connected routers for client traffic statistics. Currently, traffic monitoring only tracks this computer's own NIC counters. This phase extends the Router trait with an optional `client_traffic()` method, stores per-device rx/tx deltas in a new `device_traffic` table, and surfaces the data as a "Top Talkers" card on Overview and a traffic chart in the device sheet.

## Architecture

### Data Flow

```
Router API (60s poll) → ClientTraffic { mac, rx_bytes, tx_bytes }
  → match MAC to device_id in DB
  → compute delta from previous sample
  → INSERT device_traffic (device_id, at, rx_delta, tx_delta)
  → emit AppEvent::TrafficUpdated
  → Frontend: TopTalkers card refreshes, device sheet chart updates
```

### Router Implementations

| Router | API Endpoint | Data Available |
|--------|-------------|----------------|
| MikroTik | `POST /rest/ip/accounting/snapshot/take` then `GET /rest/ip/accounting/snapshot` | src/dst IP + bytes, match via ARP table for MACs |
| OpenWrt | `ubus call luci-rpc getRealtimeStats` or `conntrack` dump | Per-connection bytes, aggregate by source MAC |
| UniFi | `GET /api/s/{site}/stat/sta` | Per-client `rx_bytes`, `tx_bytes` cumulative |

### Database Schema

```sql
CREATE TABLE device_traffic (
    id          INTEGER PRIMARY KEY,
    device_id   INTEGER NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
    at          TEXT    NOT NULL DEFAULT (datetime('now')),  -- ISO-8601 UTC
    rx_delta    INTEGER NOT NULL,  -- bytes received since last sample
    tx_delta    INTEGER NOT NULL   -- bytes sent since last sample
);

CREATE INDEX idx_device_traffic_device_at ON device_traffic(device_id, at);
```

Retention: prune rows older than `settings.traffic_retention_days` (default 7) on each poll cycle.

## Related Code Files

| File | Role |
|------|------|
| `src-tauri/src/routers/mod.rs` | Router trait — add `client_traffic()` |
| `src-tauri/src/routers/mikrotik.rs` | MikroTik implementation |
| `src-tauri/src/routers/openwrt.rs` | OpenWrt implementation |
| `src-tauri/src/routers/unifi.rs` | UniFi implementation |
| `src-tauri/src/services/traffic.rs` | Current NIC traffic loop — extend with per-device polling |
| `src-tauri/src/services/mod.rs` | Core struct, AppEvent enum |
| `src-tauri/src/commands/mod.rs` | IPC commands |
| `src-tauri/src/database/mod.rs` | DB module registry |
| `src-tauri/src/models/mod.rs` | Shared types |
| `src/frontend/pages/overview.tsx` | Add TopTalkers card |
| `src/frontend/components/device-sheet.tsx` | Add traffic tab |
| `src/frontend/services/api.ts` | Add API calls |
| `src/frontend/types/index.ts` | Add TS types |
| `src/frontend/i18n/en.ts` | English keys |
| `src/frontend/i18n/vi.ts` | Vietnamese keys |

## New Files

| File | Purpose |
|------|---------|
| `src-tauri/migrations/0005_device_traffic.sql` | Migration for device_traffic table + index |
| `src-tauri/src/database/traffic.rs` | DB queries: insert, query by device/range, prune, top talkers |
| `src/frontend/components/top-talkers.tsx` | Top 5 devices by bandwidth card |

## Implementation Steps

### Step 1: Database migration

- [ ] Create `src-tauri/migrations/0005_device_traffic.sql` with table + index
- [ ] Verify migration runs cleanly on existing DB (test with `sqlx::migrate!()`)

### Step 2: Rust types

- [ ] Add `ClientTraffic { mac: MacAddr, rx_bytes: u64, tx_bytes: u64 }` to `routers/mod.rs`
- [ ] Add `DeviceTraffic { id: i64, device_id: i64, at: String, rx_delta: i64, tx_delta: i64 }` to `models/mod.rs`
- [ ] Add `TrafficSummary { device_id: i64, display_name: String, ip: String, total_rx: i64, total_tx: i64 }` for top talkers query

### Step 3: Router trait extension

- [ ] Add default method to Router trait: `async fn client_traffic(&self) -> Result<Vec<ClientTraffic>>` returning `Ok(vec![])`
- [ ] This makes it opt-in: routers that don't support it return empty without breaking

### Step 4: MikroTik client_traffic

- [ ] `POST /rest/ip/accounting/snapshot/take` to freeze counters
- [ ] `GET /rest/ip/accounting/snapshot` to read per-IP byte counters
- [ ] `GET /rest/ip/arp` to map IPs → MACs
- [ ] Join: IP counters + ARP table → `Vec<ClientTraffic>`
- [ ] Handle: accounting not enabled → return empty vec (log warning)

### Step 5: OpenWrt client_traffic

- [ ] Try `ubus call luci-rpc getRealtimeStats` for interface-level stats
- [ ] Fallback: parse `/proc/net/arp` + iptables accounting rules if available
- [ ] Note: OpenWrt per-client traffic is router-config-dependent; return empty vec if unavailable

### Step 6: UniFi client_traffic

- [ ] `GET /api/s/{site}/stat/sta` returns all associated clients with `rx_bytes`, `tx_bytes`
- [ ] Map `mac` field directly to `ClientTraffic`
- [ ] These are cumulative counters — delta computed in service layer

### Step 7: Database queries (`database/traffic.rs`)

- [ ] `insert_traffic(pool, device_id, rx_delta, tx_delta)` — single row insert
- [ ] `insert_traffic_batch(pool, entries: &[(i64, i64, i64)])` — batch insert for efficiency
- [ ] `query_device_traffic(pool, device_id, since: &str) -> Vec<DeviceTraffic>` — for device sheet chart
- [ ] `query_top_talkers(pool, since: &str, limit: i64) -> Vec<TrafficSummary>` — aggregated by device
- [ ] `prune_traffic(pool, before: &str)` — delete old rows
- [ ] Register module in `database/mod.rs`

### Step 8: Per-device traffic service loop

- [ ] In `services/traffic.rs`, add `run_device_traffic_loop(core)`:
  - Every 60s (configurable via settings): check if router is connected
  - Call `router.client_traffic()`
  - For each `ClientTraffic`: find device by MAC in DB
  - Compute delta from previous sample (store last seen counters in HashMap)
  - Batch insert deltas into `device_traffic`
  - Prune old rows per retention setting
  - Emit `AppEvent::DeviceTrafficUpdated`
- [ ] Spawn loop in `lib.rs` alongside existing traffic loop
- [ ] Respect `CancellationToken` for graceful shutdown

### Step 9: IPC commands

- [ ] `get_device_traffic(device_id, hours)` → `Vec<DeviceTraffic>` — for device sheet
- [ ] `get_top_talkers(hours, limit)` → `Vec<TrafficSummary>` — for overview card
- [ ] Register in `commands/mod.rs`

### Step 10: Frontend types + API

- [ ] Add `DeviceTraffic`, `TrafficSummary` to `types/index.ts`
- [ ] Add `getDeviceTraffic(deviceId, hours)`, `getTopTalkers(hours, limit)` to `api.ts`
- [ ] Add `DeviceTrafficUpdated` to Events interface for real-time subscription

### Step 11: TopTalkers component

- [ ] `components/top-talkers.tsx`: card showing top 5 devices by total bandwidth
- [ ] Each row: device name/IP, download bar, upload bar, total formatted (KB/MB/GB)
- [ ] Auto-refresh on `DeviceTrafficUpdated` event
- [ ] Empty state: "Connect a router to see per-device traffic" with link to Access page
- [ ] Add to Overview page in the grid layout

### Step 12: Device sheet traffic section

- [ ] Add "Traffic" tab to device sheet tabs
- [ ] Recharts AreaChart: rx (download, blue) and tx (upload, green) over time
- [ ] Time range selector: 1h / 24h / 7d
- [ ] Show total rx/tx for selected period
- [ ] Empty state if no traffic data for this device

### Step 13: Settings + i18n

- [ ] Add `traffic_retention_days: i64` to Settings model (default 7, range 1–90)
- [ ] Add setting to settings page under "Data" section
- [ ] i18n keys: `traffic.top_talkers`, `traffic.per_device`, `traffic.no_router`, `traffic.retention`, `traffic.download`, `traffic.upload`, `traffic.total`

## Success Criteria

- [ ] Router trait has `client_traffic()` with default empty implementation
- [ ] At least MikroTik implementation returns real per-client data
- [ ] `device_traffic` table stores samples with correct deltas
- [ ] TopTalkers card on Overview shows top 5 devices by bandwidth
- [ ] Device sheet shows traffic chart for selected device
- [ ] Data auto-prunes per retention setting
- [ ] No traffic data gracefully handled (empty state, no errors)
- [ ] Loop respects shutdown token and doesn't poll when no router connected

## Risk Assessment

| Risk | Impact | Mitigation |
|------|--------|------------|
| Router API doesn't expose per-client traffic | High | Default empty vec; show "not supported" in UI; document which routers support it |
| MikroTik accounting not enabled by default | Medium | Log warning, show setup instructions in UI tooltip |
| Cumulative counter overflow / reset on router reboot | Medium | Detect negative delta → treat as counter reset, skip that sample |
| High DB write volume (many devices × 60s interval) | Low | Batch inserts, prune aggressively, WAL mode handles concurrent writes |
| MAC mismatch between router ARP and device table | Medium | Normalize MAC format (lowercase, colon-separated) before matching |
