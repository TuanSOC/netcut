# Changelog

## 0.3.0

Richer device detail. A full scan now also probes a short list of well-known TCP ports (on by default, switchable in Settings) and, for hosts that answer no reverse DNS, asks for an mDNS or NetBIOS name. Each device shows an OS guess from the ping TTL, its open services, how long it has been online, and a sparkline of recent latency. Port scanning runs only on the network you chose to scan and needs no administrator rights.

## 0.2.0

Access control through MikroTik, OpenWrt and UniFi: block and unblock, bulk actions, temporary and scheduled policies, optional quarantine, audit log, undo. Device owner. The adapters are tested against simulated routers only.

## 0.1.0

First version: adapter detection, LAN scanner, device inventory and history, monitoring, security alerts, traffic of the local computer, topology, CSV/JSON export, database backup, Vietnamese and English interface, MSI and NSIS installers.

Not included: per-device or router traffic, Npcap, active IPv6 scanning.
