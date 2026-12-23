# IPC API

Types are in `src/frontend/types/index.ts`. Times are Unix milliseconds. Failures are `{ code, message }`.

## Commands

| Command | Arguments | Returns |
|---|---|---|
| `app_info` | | `AppInfo` |
| `list_interfaces` | | `InterfaceList` |
| `get_settings` | | `Settings` |
| `save_settings` | `settings` | |
| `start_scan` | `request: { interfaceId?, cidr? }` | scan id, immediately |
| `cancel_scan` | | whether a scan was running |
| `scan_progress` | | `ScanProgress` or null |
| `list_scans` | | latest 200 `ScanSession` |
| `list_devices` | | `Device[]` |
| `update_device` | `id`, `update: DeviceUpdate` | |
| `delete_device` | `id` | |
| `device_history` | `id` | latest 200 `DeviceEvent` |
| `list_alerts` | | latest 500 `Alert` |
| `acknowledge_alerts` | `id` or null for all | number changed |
| `live_traffic` | `interfaceId` | last 5 minutes of `TrafficSample` |
| `traffic_history` | `interfaceId`, `minutes` | about 300 `TrafficPoint` at most |
| `export_data` | `kind`: `csv`, `json` or `backup` | saved path, or null if cancelled |

| `list_routers` | | `RouterInfo[]`, never the password |
| `probe_router` | `baseUrl` | normalised URL and certificate fingerprint; sends no credentials |
| `add_router` | `router: RouterInput` | stored only if sign-in works |
| `remove_router` | `id` | |
| `list_access` | | `Access[]` |
| `set_access` | `ids`, `policy: Policy`, `reason` | all devices or none; `mode: "open"` unblocks |
| `list_audit` | | latest 500 `AuditEntry` |
| `undo_access` | `id` of the audit entry | |

## Events

| Event | Payload |
|---|---|
| `scan:progress` | `ScanProgress` |
| `scan:finished` | `ScanSession` |
| `devices:changed` | none; reload the list |
| `alert:new` | `Alert` |
| `interfaces:changed` | none; reload the list |
| `access:changed` | none; reload routers and policies |
| `traffic:sample` | `TrafficSample[]`, one per connected adapter |

## Error codes

`invalid_input`, `invalid_cidr`, `public_range`, `range_too_large`, `no_network`, `scan_running`, `router_auth`, `router_unreachable`, `router_certificate`, `router`, `no_router`, `policy_active`, `protected`, `undo_conflict`, `not_found`, `windows_api`, `database`, `io`, `internal`
