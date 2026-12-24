---
title: LAN Manager Pro v0.4-v0.7 Roadmap
description: >-
  Full implementation roadmap from v0.4 (WoL, finalize) through v0.7 (installer,
  tray, release) — 4 releases, 10 phases
status: completed
priority: P2
branch: main
tags: []
blockedBy: []
blocks: []
created: '2026-12-23T17:40:17.850Z'
createdBy: 'ck:plan'
source: skill
---

# LAN Manager Pro v0.4-v0.7 Roadmap

## Overview

LAN Manager Pro roadmap covering 4 releases (v0.4 → v0.7), 10 implementation phases.

**Stack**: Tauri v2 (Rust backend) + React 19 / TypeScript / Vite 8 / TailwindCSS v4 frontend, SQLite (WAL mode, sqlx).

**Current state (pre-v0.4)**: ARP Cut via Npcap and Nmap integration are built but uncommitted. The app can discover, monitor, scan ports, disconnect devices (ARP spoof), and block via router APIs (MikroTik/OpenWrt/UniFi).

### Release summary

| Release | Theme | Key features |
|---------|-------|-------------|
| **v0.4** | Wake & Ship | Wake-on-LAN (UDP magic packet + ping verify), version sync, CHANGELOG, first tagged release |
| **v0.5** | Visibility | Interactive force-directed topology graph, per-device traffic via router API counters, network timeline, Windows toast notifications |
| **v0.6** | Automation | Cron-like scheduled cut/block actions, OUI-based auto-categorization, alert webhooks (Discord/Slack/generic) |
| **v0.7** | Distribution | WiX MSI installer, Tauri updater plugin (GitHub Releases), system tray with minimize-to-tray, first-run wizard, README + open-source release |

## Phases

| Phase | Name | Status |
|-------|------|--------|
| 1 | [v0.4 WoL](./phase-01-v0-4-wol.md) | Completed |
| 2 | [v0.4 Finalize](./phase-02-v0-4-finalize.md) | Completed |
| 3 | [v0.5 Topology](./phase-03-v0-5-topology.md) | Completed |
| 4 | [v0.5 Per-Device Traffic](./phase-04-v0-5-per-device-traffic.md) | Completed |
| 5 | [v0.5 Timeline & Notifications](./phase-05-v0-5-timeline-notifications.md) | Completed |
| 6 | [v0.6 Scheduled Actions](./phase-06-v0-6-scheduled-actions.md) | Completed |
| 7 | [v0.6 Auto-Categorize & Webhooks](./phase-07-v0-6-auto-categorize-webhooks.md) | Completed |
| 8 | [v0.7 Installer & Auto-Update](./phase-08-v0-7-installer-auto-update.md) | Completed |
| 9 | [v0.7 System Tray & Wizard](./phase-09-v0-7-system-tray-wizard.md) | Completed |
| 10 | [v0.7 README & Release](./phase-10-v0-7-readme-release.md) | Completed |

## Dependencies

```
Phase 1 (WoL) ──► Phase 2 (Finalize v0.4)
                        │
            ┌───────────┼───────────┐
            ▼           ▼           ▼
      Phase 3       Phase 4       Phase 5
     (Topology)   (Traffic)    (Timeline)
            └───────────┼───────────┘
                        │
                ┌───────┴───────┐
                ▼               ▼
          Phase 6           Phase 7
        (Scheduled)    (Auto-cat/Webhooks)
                └───────┬───────┘
                        │
                ┌───────┴───────┐
                ▼               ▼
          Phase 8           Phase 9
        (Installer)      (Tray/Wizard)
                └───────┬───────┘
                        ▼
                    Phase 10
                (README/Release)
```

- **v0.4**: Phase 2 depends on Phase 1 (ship WoL before tagging)
- **v0.5**: Phases 3, 4, 5 are independent — can be built in parallel within v0.5
- **v0.6**: Phases 6, 7 are independent within v0.6, but require v0.5 complete
- **v0.7**: Phase 10 (release) depends on both Phase 8 (installer) and Phase 9 (tray/wizard)

## Architecture principles

- No new native dependencies beyond Npcap (already required) and Nmap (optional)
- Router API integrations reuse existing `routers/` trait pattern
- All new tables follow existing SQLite migration pattern (sqlx)
- Frontend pages follow established Zustand store + Tauri event subscription model
- IPC commands follow existing `commands/` → `services/` delegation pattern
