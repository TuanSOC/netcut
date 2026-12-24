# Changelog

## 0.7.0

Visibility, automation, and the first public release.

### Added

- **Interactive topology** — force-directed graph on a canvas: drag nodes, zoom and pan, pulsing rings for cut/blocked devices. Replaces the static card layout.
- **Per-device traffic** — byte counters polled from the router API (MikroTik/OpenWrt/UniFi), with a top-talkers list.
- **Network timeline** — area chart of online device count over 24h/7d/30d.
- **Windows notifications** — toasts for critical and high-severity alerts, with a toggle in Settings.
- **Scheduled actions** — weekly time windows that cut or block a device automatically; handles same-day, overnight, and all-day spans.
- **Auto-categorize** — new devices get a category from their vendor OUI; a user-set category is never overwritten.
- **Webhooks** — fire-and-forget POST to a configured URL on critical/high alerts.
- **Device activity** — the apps and domains each device looks up, captured from plain DNS via Npcap and attributed by source MAC.
- **System tray** — minimize to tray with background monitoring and a "Scan Now" item.
- **Auto-update** — checks GitHub Releases and installs signed updates.
- **First-run wizard** — adapter selection and an initial scan.

### Changed

- History retention now also prunes per-device traffic and DNS activity.

## 0.4.0

Three new capabilities: network disruption, deep scanning, and remote power-on.

### Added

- **ARP Cut** — Block a device's internet by ARP-spoofing its gateway entry via Npcap raw frames.
  - Per-device and bulk cut/restore from device table, detail sheet, and Access page "ARP Cut" tab.
  - Persistent: active cuts survive app restart (crash-safe recovery from SQLite).
  - Background loop sends poison frames every 1 s; restore sends 3 bursts.
  - Safety: gateway and local machine can never be targeted; same-network and has-MAC validation.
  - Requires Npcap installed and administrator elevation.
- **Nmap integration** — Port scanning and OS detection via local Nmap binary.
  - Quick scan (top 100 TCP ports + service versions) and Deep scan (top 1000 + OS fingerprint).
  - Results in device detail sheet "Ports & Nmap" tab; open-port count badge in device table.
  - Only private / link-local IPs accepted; Nmap auto-detected in standard install paths.
  - XML output parsed for ports, services, products, and OS matches.
- **Wake-on-LAN** — Remotely power on offline devices.
  - UDP broadcast magic packet (6×FF + 16×MAC) to port 9.
  - Ping verification loop checks every 1 s for up to 30 s; toast reports success or timeout.
  - "Wake" button in device-actions dropdown and device-sheet details, visible only for offline devices with known MAC.
  - No Npcap dependency, no elevated privileges needed.

### Changed

- Device actions menu expanded with Cut, Nmap Quick Scan, and Wake options.
- Settings page shows Npcap installation/elevation status and Nmap version.
- Access control page reorganised into 4 tabs: Policies, ARP Cut, Audit, Router.
- Version synced across package.json, Cargo.toml, and tauri.conf.json.

## 0.3.0

Richer device detail. A full scan now also probes a short list of well-known TCP ports (on by default, switchable in Settings) and, for hosts that answer no reverse DNS, asks for an mDNS or NetBIOS name. Each device shows an OS guess from the ping TTL, its open services, how long it has been online, and a sparkline of recent latency. Port scanning runs only on the network you chose to scan and needs no administrator rights.

## 0.2.0

Access control through MikroTik, OpenWrt and UniFi: block and unblock, bulk actions, temporary and scheduled policies, optional quarantine, audit log, undo. Device owner. The adapters are tested against simulated routers only.

## 0.1.0

First version: adapter detection, LAN scanner, device inventory and history, monitoring, security alerts, traffic of the local computer, topology, CSV/JSON export, database backup, Vietnamese and English interface, MSI and NSIS installers.

Not included: per-device or router traffic, Npcap, active IPv6 scanning.
