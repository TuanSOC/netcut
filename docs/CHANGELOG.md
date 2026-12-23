# Changelog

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
