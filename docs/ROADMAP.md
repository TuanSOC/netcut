# Roadmap: v0.4 → v0.7

Target: open-source release on GitHub. Full-time development (~2 months total).

## v0.4.0 — Control (~1 week)

Ship ARP Cut, Nmap integration and Wake-on-LAN together.

### Already built (uncommitted)

- **ARP Cut (NetCut-style):** Npcap raw frame sending, poison/restore loop, crash recovery on startup, per-device and bulk UI, access page "ARP Cut" tab.
- **Nmap integration:** quick (top 100 ports + services) and deep (top 1000 + OS) profiles, XML parser, device sheet "Ports & Nmap" tab, open ports badge in device list.

### To build

| Feature | Effort | Files |
|---------|--------|-------|
| Wake-on-LAN | 2d | `network/wol.rs` (new), `commands/mod.rs`, `api.ts`, `types/index.ts`, `device-actions.tsx`, `device-sheet.tsx`, `i18n/{en,vi}.ts` |
| Sync package.json version to 0.4.0 | 10m | `package.json` |
| CHANGELOG entry | 30m | `docs/CHANGELOG.md` |

### WoL design

- **Transport:** UDP broadcast to port 9. No Npcap dependency.
- **Packet:** 6×0xFF + 16× target MAC = 102 bytes. Pure function in `network/wol.rs`, unit-tested like `arp_frame.rs`.
- **Command:** `wake_device(id) -> WolResult { sent, came_online, elapsed_ms }`. Validates: must have MAC, not gateway/local. Sends packet, pings every 1s for 30s.
- **UI:** "Wake" button in device-actions dropdown + device-sheet details. Visible only when `!online && !!mac && !isLocal`. Spinner during verify. Toast: success or timeout.
- **No persistence** — fire-and-forget, no DB table.

---

## v0.5.0 — Visibility (~2 weeks)

### Interactive topology graph

Replace static card layout with force-directed graph.

- **Renderer:** HTML Canvas with custom force layout (no d3 dependency — keep bundle small). Nodes = devices, edges = gateway connections.
- **Visual encoding:** color by trust (green/yellow/red), size by category, opacity for offline, pulsing ring for cut/blocked.
- **Interaction:** click → open device sheet, drag to rearrange, scroll to zoom, double-click → center on node.
- **Layout:** gateway as center hub, local device nearby, same-segment devices in inner ring, routed devices in outer ring. Reuse `layers()` function.
- **Performance target:** smooth at 500 nodes.
- **Files:** replace `pages/topology.tsx` entirely, new `components/network-graph.tsx`.

### Per-device bandwidth

- **Source:** router API counters (MikroTik `/interface/wireless/registration-table` or `/ip/accounting/snapshot`; OpenWrt `luci-rpc` traffic; UniFi client stats).
- **Router trait extension:** add optional `async fn client_traffic(&self) -> AppResult<Vec<ClientTraffic>>` with default returning empty.
- **Storage:** new `device_traffic` table: `(device_id, at, rx_bytes, tx_bytes)`, pruned with retention.
- **UI:** "Top talkers" card on Overview showing top 5 devices by bandwidth. Per-device traffic chart in device sheet.
- **Fallback:** "Connect a router to see per-device traffic" when no router.
- **Files:** `routers/{mikrotik,openwrt,unifi}.rs`, `database/misc.rs`, `services/traffic.rs`, new migration, `pages/overview.tsx`, `device-sheet.tsx`.

### Network timeline

- **Data:** query `device_observations` grouped by hour → online count per hour.
- **Chart:** Recharts AreaChart on Overview, below the throughput chart. Toggle: 24h / 7d / 30d.
- **Files:** `database/devices.rs` (new query), `pages/overview.tsx`.

### Windows notifications

- **Plugin:** `tauri-plugin-notification` (Tauri 2 official).
- **Trigger:** critical/high alerts only. Setting to disable.
- **Files:** `Cargo.toml`, `lib.rs` (plugin init), `services/mod.rs` (Core gets notification sender), `Settings` (new `desktop_notifications` bool).

---

## v0.6.0 — Automation (~2 weeks)

### Scheduled actions

- **Model:** new `schedules` table: `(id, device_id, action, cron_days, start_min, end_min, enabled)`. Action = `cut` or `block`.
- **Service:** `services/scheduler.rs` — checks every 60s which schedules are active now, starts/stops cuts or sets access policies accordingly. Uses `cut_wake` and `access_wake` to trigger immediately.
- **UI:** new "Schedules" tab in Access page. Add schedule from device sheet or bulk selection. Day picker + time range (reuse existing day-bits pattern from access policies).
- **Guard rails:** cannot schedule gateway or local device. Cut schedules require Npcap+elevated. Block schedules require connected router.
- **Files:** new migration, `database/schedules.rs`, `services/scheduler.rs`, `commands/schedule.rs`, `pages/access.tsx`, `types/index.ts`, `api.ts`, i18n.

### Auto-categorization

- **Rules:** match vendor OUI prefix → category. Built-in table: `Apple` → smartphone, `HP`/`Canon`/`Brother` → printer, `Raspberry` → iot, `Intel`/`Dell`/`Lenovo` → computer, etc.
- **Application:** runs in `inventory::upsert` only on first discovery (never overwrites user edits).
- **User rules:** optional, stored in settings as `[(vendor_pattern, category)]`.
- **Files:** `services/inventory.rs`, `utils/oui.rs` (extend existing), `models/mod.rs`.

### Webhook triggers

- **Settings:** `webhook_url: Option<String>` in Settings. POST alert JSON on critical/high alerts.
- **Implementation:** fire-and-forget `reqwest::post` in `Core::raise()`. No retry, no auth (keep simple).
- **Files:** `models/mod.rs` (Settings), `services/mod.rs` (Core::raise), `pages/settings.tsx`, i18n.

---

## v0.7.0 — Ship It (~2 weeks)

### Installer

- **WiX MSI** via Tauri's built-in bundler (`tauri build`). Already have MSI mentioned in CHANGELOG 0.1.0.
- **Npcap:** bundle Npcap OEM silent installer as optional component, or document manual install.
- **Config:** `tauri.conf.json` → bundle settings, app icon, publisher name, shortcuts.
- **Files:** `src-tauri/tauri.conf.json`, `src-tauri/icons/`, build scripts.

### Auto-update

- **Plugin:** `tauri-plugin-updater` checks GitHub Releases endpoint.
- **Flow:** on startup + every 6h, check for new release. If found, show banner in header. User clicks → download + restart.
- **Signing:** Tauri updater key pair (generated once, public key in `tauri.conf.json`).
- **Files:** `Cargo.toml`, `lib.rs`, `tauri.conf.json`, `components/header.tsx`.

### System tray

- **Plugin:** `tauri-plugin-tray` — minimize to tray, right-click menu (Open / Scan now / Quit).
- **Behavior:** closing window minimizes to tray (setting to change). Monitoring continues in background.
- **Files:** `Cargo.toml`, `lib.rs`, `tauri.conf.json`, `models/mod.rs` (Settings).

### First-run wizard

- **Detection:** `first_run` flag in settings (default true, set false after wizard completes).
- **Steps:** 1) Select adapter, 2) Run first scan (progress bar), 3) Optionally connect router.
- **UI:** full-screen overlay, 3 steps, skip button.
- **Files:** new `components/wizard.tsx`, `App.tsx` (conditional render), `models/mod.rs`.

### README for GitHub

- **Sections:** what it does, screenshots (4-6), features list, download link, build from source, architecture overview (link to docs/), contributing, license.
- **Screenshots:** overview, devices table, device detail with Nmap, topology graph, ARP cut active, access control.

---

## Architecture notes

### Principles (preserved across all versions)

1. `network/` knows nothing about Tauri or the database
2. `services/` publishes through `EventSink` trait — testable without a window
3. `commands/` validates + delegates, no logic
4. All SQL parameters are bound, no string concatenation
5. No file paths, SQL fragments or shell commands from the frontend
6. Gateway and local device are never targetable

### New tables (cumulative)

```sql
-- v0.5: per-device traffic
CREATE TABLE IF NOT EXISTS device_traffic (
  device_id INTEGER NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
  at        INTEGER NOT NULL,
  rx_bytes  INTEGER NOT NULL,
  tx_bytes  INTEGER NOT NULL
);

-- v0.6: scheduled actions
CREATE TABLE IF NOT EXISTS schedules (
  id        INTEGER PRIMARY KEY,
  device_id INTEGER NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
  action    TEXT    NOT NULL CHECK (action IN ('cut', 'block')),
  cron_days INTEGER NOT NULL DEFAULT 127,
  start_min INTEGER NOT NULL DEFAULT 0,
  end_min   INTEGER NOT NULL DEFAULT 0,
  enabled   INTEGER NOT NULL DEFAULT 1,
  created_at INTEGER NOT NULL
);
```

### Deferred (post v0.7)

- Multi-language expansion (ja, ko, zh)
- SNMP device polling
- Continuous ping graph
- MAC randomization tracking
- Plugin system for router adapters
- Cross-subnet WoL (directed broadcast)
- Linux/macOS port
