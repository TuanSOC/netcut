# Gap analysis: 0.1.0 to advanced management

Compares the expansion request with the code as it is. "Router" means an authorized management API: OpenWrt, MikroTik or UniFi.

## Already there, to be reused

| Request | Where |
|---|---|
| Tags, notes, groups, trust levels | `devices`, `device_tags`, `DeviceSheet` |
| New device, IP, MAC and gateway change detection | `services/inventory.rs`, `network/alerts.rs` |
| Online/offline history | `device_observations` (one row per change) |
| Severity, evidence, acknowledgement | `alerts`, `AlertList` |
| Live refresh, search, filters | events in `stores/app.ts`, `pages/devices.tsx` |
| Traffic per adapter, retention, exports | `services/traffic.rs`, `services/export.rs`, `database/misc.rs` |

## Missing

| Area | Gap | Needs a router |
|---|---|---|
| ~~Router integration~~ | ✅ Done in 0.2.0 (MikroTik, OpenWrt, UniFi) | yes |
| ~~Block, unblock, bulk, undo~~ | ✅ Done in 0.2.0 | yes |
| Quarantine, schedules, temporary access, expiry | No policy model or scheduler | yes, to enforce |
| ~~Audit: who, why, result~~ | ✅ Done in 0.2.0 | no |
| ~~Owner of a device~~ | ✅ Done in 0.2.0 | no |
| Limits, profiles, priority, quotas | Nothing | yes |
| Usage per device, top consumers | Only this computer is measured | yes |
| Connection duration, timeline, comparison | Events are stored, not presented | no |
| Incidents: correlation, assignment, notes, report | Alerts are independent rows | no |
| Rogue DHCP detection | Nothing listens for DHCP offers | no |
| Rogue access point indicators | Wi-Fi networks are not listed | no |
| Traffic by subnet or VLAN, SNMP | Nothing | yes |

### Completed in 0.4.0

| Area | What |
|---|---|
| ~~ARP-based access control~~ | ✅ ARP Cut via Npcap: per-device cut/restore, crash-safe, background loop |
| ~~Port scanning~~ | ✅ Nmap integration: quick + deep profiles, service + OS detection |
| ~~Wake-on-LAN~~ | ✅ UDP broadcast magic packet + ping verification |

## Rules for enforcement

1. Only through a router the administrator has connected with their own credentials. ARP Cut is also available via Npcap for direct network disruption.
2. Each adapter declares its capabilities. The UI offers nothing the router cannot do.
3. After every change the state is read back. A device is shown as blocked only when the router confirms it; otherwise the action is pending or failed.
4. The gateway and this computer can never be blocked, in bulk actions and automatic policies included.
5. Automatic quarantine is off by default.
6. Rules created by the app carry its own marker. It never edits or deletes any other rule.
7. Passwords are encrypted with Windows DPAPI and are never logged, exported or returned to the web view.

A block by MAC does not stop a device that changes its MAC. The UI must say so.

## Order

Step 1 and 2 are done in 0.2.0. Device detail (ports, names, OS guess, online duration, latency) is done in 0.3.0. ARP Cut, Nmap, and Wake-on-LAN are done in 0.4.0. The rest is open.

1. Router adapters, credentials, block and unblock with confirmation, audit log and undo
2. Policies: temporary access, schedules, expiry, quarantine
3. Bandwidth limits and profiles; usage, quotas and top consumers from router counters
4. Security Center: incidents, correlation, notes, report; rogue DHCP
5. Timeline, connection duration, comparison
6. Analytics by subnet and VLAN, SNMP

Section 7 of the request (Enterprise Device Management) arrived with a heading and no content, so it is not planned.
