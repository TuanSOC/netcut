# Architecture

```
React UI (src/frontend)
   │ invoke (commands)        ▲ events
   ▼                          │
commands/   validate, delegate; no logic
services/   scanner, monitor, traffic, inventory, export
   │                    │
network/                database/
Windows APIs and        SQLite through SQLx,
pure detection rules    versioned migrations
```

`network/` knows nothing about Tauri or the database. `services/` publishes through the `EventSink` trait, so it is tested without a window.

## Scan

`discovery::sweep` drives a queue: at most N probes in flight, at most R new probes per second, silent hosts retried. A cancel stops waiting at once; Windows calls already in progress end on their own within about three seconds. Blocking Windows calls run on Tokio's blocking pool, never on the UI thread.

A probe sends an ARP request (`ResolveIpNetEntry2`) and a ping (`IcmpSendEcho`) together. Either answer means the host is up. ARP is skipped for addresses that are not on-link.

## Identity

A device is its MAC. Without a MAC (behind a router or VPN) it is its address within that subnet. Several addresses answered by one MAC are one device.

## Monitoring

| Loop | Period | Work |
|---|---|---|
| Interfaces | 5 s | Reports a change once it is seen twice in a row |
| Devices | 30 s (configurable) | Probes known devices and addresses in the Windows neighbour cache |
| Full scan | 15 min (configurable, 0 = off) | Same as a manual scan |
| Traffic | 2 s | Reads adapter counters, stores one-minute averages |

A device goes offline after 3 consecutive misses (configurable). If the adapter disappears during a poll, the results are discarded: silence then says nothing about the devices. Networks that were never scanned are not probed.

## Device detail

A full scan enriches each host beyond ARP and ICMP:

- **Ports.** `network/ports.rs` connects to ~19 well-known TCP ports and records the open ones. Gated by the `port_scan_enabled` setting. A poll never scans ports, and leaves the stored list untouched.
- **Names.** When reverse DNS is silent, `network/names.rs` asks the host directly over mDNS (UDP 5353) then NetBIOS (UDP 137). Both parse only the name the host already advertises.
- **OS guess.** The ping reply's TTL maps to a coarse family (`identify::os_from_ttl`); it is a hint, shown as such.
- **Latency.** Each successful ping appends to `latency_history`, pruned with the other history; the detail panel shows a sparkline of the recent samples.
- **Online duration.** Computed in the device list query as the first online or first-seen event after the last offline event.

Ports and the OS guess also feed `identify::guess_category`, but a user-set category and the host name still win.

## Access control

`access_policies` holds what the administrator wants. Every 30 seconds, and at once after a change, `services/access.rs` works out who should be blocked now, compares that with the rules on the router, applies the difference and reads the rules back. Only that last reading sets a policy to confirmed. An unreachable router leaves policies pending with their last known state.

- Nothing is sent unless this computer is on the router's network.
- A block removed by hand on the router is put back while its policy exists.
- Removing a policy keeps an `open` row until the router confirms the rule is gone. Devices and routers with policies cannot be deleted, so no rule is stranded.
- Undo restores the policy before the latest action on a device.

| Router | How | Notes |
|---|---|---|
| MikroTik, RouterOS 7.1+ | REST; drop rules in the IPv4 and IPv6 `raw` tables | Also cuts access to the router itself. Earlier `accept` rules in `raw` would win |
| OpenWrt | ubus over HTTP; `firewall` rules applied with a 30 s rollback | Connections already open can last until they end |
| UniFi | `block-sta` | Undocumented by Ubiquiti; needs a local account without two-factor sign-in |

Rules on MikroTik carry the comment `LAN Manager Pro block <MAC>`; sections on OpenWrt start with `lmp_block_`. Remove those by hand if the app's data is lost.

## Alert rules

| Kind | Severity | Condition |
|---|---|---|
| `baseline_created` | INFO | First scan of a subnet; its devices raise no alerts |
| `new_device` | LOW | Unknown identity after the baseline |
| `ip_changed` | INFO | Known MAC at a new address |
| `mac_changed` | LOW / MEDIUM | Address answered by another MAC; MEDIUM if that MAC also holds another address |
| `duplicate_ip` | HIGH | Address flips back to its earlier MAC within 10 minutes, or Windows reports a conflict |
| `arp_multi_claim` | MEDIUM | One MAC answers for 4 or more addresses |
| `gateway_mac_changed` | MEDIUM | After a reconnect or restart: possibly another network |
| | HIGH | While continuously connected |
| | CRITICAL | Continuously connected, and the new MAC also belongs to another host |
| `interface_changed` | INFO / LOW | Adapter added, removed, connected, disconnected or re-addressed |

The same finding is not repeated within 30 minutes.

## ARP Cut

Npcap is loaded at runtime from System32 paths only (`network/npcap.rs`). `network/arp_frame.rs` builds 42-byte ARP reply frames as pure byte arrays, unit-tested against every offset. `services/cut.rs` manages the lifecycle:

- **start**: validates target (not gateway, not local, has MAC, same network), resolves gateway MAC, inserts into `active_cuts` table, wakes the cut loop.
- **run_loop**: every 1 s, sends poison frames for all active cuts. On shutdown or restore, sends 3 bursts of restore frames.
- **recover_on_startup**: reads `active_cuts` from the database and resumes poisoning. Cuts survive crashes.

The database table `active_cuts` persists device_id, MAC, IP, and gateway MAC. The service holds an in-memory `HashMap` mirroring this table for the frame loop.

## Nmap integration

`network/nmap.rs` finds the Nmap binary in standard Windows install paths. Two profiles:

| Profile | Ports | Flags | Timeout |
|---------|-------|-------|---------|
| Quick | top 100 | `-sV` (service versions) | 60 s |
| Deep | top 1000 | `-sV -O` (+ OS fingerprint) | 180 s |

Subprocess runs with `CREATE_NO_WINDOW`. XML output is parsed for open ports (number, protocol, service, product, version), OS matches (name, accuracy). Results update `devices.open_ports` and `devices.os_hint`.

Only private and link-local IPs can be scanned. The command validates this before spawning Nmap.

## Wake-on-LAN

`network/wol.rs` builds the standard 102-byte magic packet (6×0xFF header + target MAC repeated 16 times) and sends it as a UDP broadcast to port 9 via `std::net::UdpSocket` with `SO_BROADCAST`. No Npcap needed, no elevated privileges.

`wake_and_verify` sends the packet then pings the target every 1 s for up to 30 s using the existing ICMP infrastructure. Returns whether the device came online and the elapsed time.

Validation matches the cut pattern: must have MAC, cannot be gateway or local machine.

## Frontend

One Zustand store holds server state and is updated by events. Pages are loaded lazily. Alerts are stored as kind plus evidence and turned into text in the UI, so old alerts follow the chosen language.
