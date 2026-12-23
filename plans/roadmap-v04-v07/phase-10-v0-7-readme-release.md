---
phase: 10
title: "v0.7 README & Release"
status: pending
effort: "2d"
priority: P1
dependencies: [8, 9]
---

# Phase 10: v0.7 README & Release

## Overview

Chuẩn bị mọi thứ cho lần phát hành public đầu tiên trên GitHub: README chuyên nghiệp với screenshots, documentation đầy đủ, license, contributing guide, và release checklist. Đây là phase cuối cùng — kết quả là một GitHub Release sạch sẽ với installer sẵn sàng tải.

## File Touchpoints

| Hành động | File |
|-----------|------|
| Create | `README.md` — project root, public-facing |
| Create | `LICENSE` — MIT (đơn giản, phổ biến cho tool) |
| Create | `CONTRIBUTING.md` — hướng dẫn đóng góp |
| Create | `screenshots/` — 4-6 PNG screenshots |
| Create | `.github/ISSUE_TEMPLATE/bug_report.md` — bug template |
| Create | `.github/ISSUE_TEMPLATE/feature_request.md` — feature template |
| Modify | `docs/ARCHITECTURE.md` — cập nhật với v0.5-v0.7 additions |
| Modify | `docs/CHANGELOG.md` — thêm entries cho v0.5, v0.6, v0.7 |
| Modify | `package.json` — version sync → 0.7.0 |
| Modify | `src-tauri/Cargo.toml` — version sync → 0.7.0 |
| Modify | `src-tauri/tauri.conf.json` — version sync → 0.7.0 |

## Implementation Steps

### Step 1: Screenshots (0.25d)

Chụp 4-6 screenshots chất lượng cao (1280×800 hoặc tương đương):

1. **overview.png** — Dashboard: address map, stats cards, traffic chart, recent alerts
2. **devices.png** — Device table với nhiều thiết bị, có filter/search active
3. **topology.png** — Interactive topology graph (Phase 3) với devices kết nối
4. **arp-cut.png** — ARP Cut tab: active cuts, device bị disconnect
5. **access-control.png** — Access Control với router policies
6. **nmap-scan.png** — Device detail sheet với Nmap results (ports, services, OS)

**Tips**: Dùng app thật với test devices. Set window size cố định trước khi chụp. Dùng light theme cho screenshots chính (dark theme cho 1 screenshot bonus nếu muốn).

### Step 2: README.md (0.5d)

```markdown
# LAN Manager Pro

> Network device management tool for Windows — monitor, scan, and control
> devices on your local network.

![Overview](screenshots/overview.png)

## Features

### 🔍 Network Discovery
- ARP + ICMP sweep for fast device detection
- Automatic vendor identification (MAC OUI lookup)
- Device naming, categorization, and trust levels
- Nmap integration for port scanning and OS detection

### 📊 Monitoring
- Real-time device online/offline tracking
- Per-device traffic monitoring (via router API)
- Interactive network topology graph
- Network timeline with event history

### 🛡️ Access Control
- ARP-based device disconnection (NetCut-style)
- Router integration: MikroTik, OpenWrt, UniFi
- Scheduled actions (time-based cut/block rules)
- Wake-on-LAN for offline devices

### 🔔 Notifications
- Windows toast notifications for network events
- New device alerts, disconnect alerts
- Webhook triggers for automation

### 💻 Desktop Experience
- System tray with background monitoring
- Auto-update from GitHub Releases
- First-run setup wizard
- Bilingual: English & Vietnamese

## Download

**[⬇️ Download Latest Release](../../releases/latest)**

> ⚠️ **Requires [Npcap](https://npcap.com/#download)** — install Npcap
> before running LAN Manager Pro (needed for ARP scanning and device
> disconnection).

## Build from Source

### Prerequisites
- [Rust](https://rustup.rs/) (stable)
- [Node.js](https://nodejs.org/) 20+
- [Npcap](https://npcap.com/#download) (runtime)
- [Npcap SDK](https://npcap.com/#download) (build only)
- [Nmap](https://nmap.org/download) (optional, for port scanning)

### Steps
\```bash
git clone https://github.com/<owner>/lan-manager-pro.git
cd lan-manager-pro
npm install
npm run tauri build
\```

The installer will be in `src-tauri/target/release/bundle/`.

## Architecture

Built with [Tauri v2](https://v2.tauri.app/) — Rust backend for
performance and system access, React 19 frontend for the UI.

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for details.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[MIT](LICENSE)
```

### Step 3: LICENSE (0.1d)

MIT License — đơn giản, permissive, phổ biến nhất cho open-source tools.

```
MIT License

Copyright (c) 2026 LAN Manager Pro Contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
...
```

### Step 4: CONTRIBUTING.md (0.25d)

```markdown
# Contributing to LAN Manager Pro

## Getting Started

1. Fork the repository
2. Clone your fork
3. Install prerequisites (see README)
4. Run `npm install` and `npm run tauri dev`

## Development

- **Frontend**: `src/frontend/` — React 19 + TypeScript
- **Backend**: `src-tauri/src/` — Rust
- **Translations**: `src/frontend/i18n/`

## Pull Requests

- One feature/fix per PR
- Include screenshots for UI changes
- Run `cargo test` and `cargo clippy` before submitting
- Update CHANGELOG.md for user-facing changes

## Reporting Issues

- Use the issue templates (bug report / feature request)
- Include Windows version and Npcap version for bug reports
- Include screenshots or logs when possible

## Code Style

- Rust: `cargo fmt` (default rustfmt config)
- TypeScript: project ESLint + Prettier config
- Commits: conventional commits (`feat:`, `fix:`, `docs:`)
```

### Step 5: Issue Templates (0.25d)

**Bug Report** (`.github/ISSUE_TEMPLATE/bug_report.md`):
```markdown
---
name: Bug Report
about: Report a bug
labels: bug
---

## Description
<!-- What happened? -->

## Steps to Reproduce
1.
2.
3.

## Expected Behavior
<!-- What should have happened? -->

## Environment
- Windows version:
- LAN Manager Pro version:
- Npcap version:
- Router model (if relevant):

## Screenshots / Logs
<!-- Paste any relevant screenshots or error messages -->
```

**Feature Request** (`.github/ISSUE_TEMPLATE/feature_request.md`):
```markdown
---
name: Feature Request
about: Suggest a feature
labels: enhancement
---

## Description
<!-- What would you like? -->

## Use Case
<!-- Why do you need this? -->

## Alternatives Considered
<!-- Any workarounds or alternatives? -->
```

### Step 6: Cập Nhật ARCHITECTURE.md (0.25d)

Thêm sections cho các tính năng mới (v0.5-v0.7):
- **Topology Graph**: Canvas-based force-directed layout, D3-force engine
- **Per-Device Traffic**: Router API polling, TrafficSample model, Recharts visualization
- **Timeline & Notifications**: Event log, Windows toast via tauri-plugin-notification
- **Scheduler**: Cron-like rule engine, ScheduledAction model, timezone handling
- **Auto-Categorize**: Vendor DB matching, webhook dispatch
- **Auto-Update**: tauri-plugin-updater + GitHub Releases
- **System Tray**: Tauri tray API, minimize-to-tray behavior

### Step 7: CHANGELOG Entries (0.25d)

Thêm vào `docs/CHANGELOG.md`:

```markdown
## v0.7.0 — Desktop Polish (YYYY-MM-DD)

### Added
- MSI/NSIS installer with Start Menu integration
- Auto-update from GitHub Releases
- System tray: minimize to tray, background monitoring
- First-run setup wizard (adapter selection, initial scan, router connect)

### Changed
- Settings page: minimize to tray toggle

---

## v0.6.0 — Automation (YYYY-MM-DD)

### Added
- Scheduled actions: time-based cut/block rules with cron-like scheduling
- Auto-categorize devices by vendor OUI database
- Webhook triggers for network events (new device, status change, alert)
- Device group management

### Changed
- Device model: added category auto-detection
- Settings: webhook configuration section

---

## v0.5.0 — Visualization (YYYY-MM-DD)

### Added
- Interactive network topology graph (force-directed, drag & zoom)
- Per-device traffic monitoring via router API (MikroTik, OpenWrt, UniFi)
- Network event timeline with filtering
- Windows toast notifications for network events
- Wake-on-LAN support (magic packet via UDP broadcast)

### Changed
- Topology page: replaced static card layout with interactive canvas
- Overview: traffic chart shows per-device breakdown
```

### Step 8: Version Sync (0.1d)

Đồng bộ version 0.7.0 ở tất cả config files:

```jsonc
// package.json
{ "version": "0.7.0" }

// src-tauri/Cargo.toml
[package]
version = "0.7.0"

// src-tauri/tauri.conf.json
{ "version": "0.7.0" }
```

### Step 9: Release Checklist (0.15d)

Checklist cuối cùng trước khi tag + release:

```
Pre-release:
  □ cargo test — all pass
  □ cargo clippy — no warnings
  □ npm run lint — no errors
  □ npm run tauri build — produces clean .msi
  □ Install .msi trên Windows sạch → app chạy OK
  □ Version numbers synced (Cargo.toml = package.json = tauri.conf.json)
  □ CHANGELOG.md complete cho v0.5, v0.6, v0.7
  □ README.md có screenshots, download link đúng
  □ LICENSE file exists
  □ .github/workflows/release.yml tested

Release:
  □ git tag v0.7.0
  □ git push origin v0.7.0
  □ CI workflow triggers, builds, publishes Release
  □ Verify: GitHub Release page có .msi, .exe, latest.json
  □ Verify: Download .msi từ Release → install → app works
  □ Verify: Updater endpoint responds correctly
  □ Edit Release notes (paste CHANGELOG v0.7.0 section)
```

## Lưu ý

- **Screenshots**: Chụp lại mỗi khi UI thay đổi đáng kể. Lưu ở resolution nhất quán
- **README length**: Giữ ngắn gọn — người dùng muốn biết "nó làm gì" và "làm sao cài" trong 30 giây
- **License choice**: MIT được chọn vì đơn giản và phổ biến. Nếu muốn copyleft (buộc fork cũng open-source), chuyển sang GPL-3.0
- **Npcap dependency**: Nhấn mạnh rõ trong README vì đây là điều kiện bắt buộc mà người dùng hay quên
- **GitHub Release draft**: CI tạo draft release — maintainer review + edit notes + publish thủ công

## Success Criteria

- [ ] README.md hiện đầy đủ trên GitHub repo page
- [ ] Screenshots rõ ràng, thể hiện đúng các tính năng chính
- [ ] Download link trong README trỏ đúng đến latest release
- [ ] Build from source instructions hoạt động trên máy sạch
- [ ] LICENSE file đúng format MIT
- [ ] CONTRIBUTING.md có đủ thông tin cho contributor mới
- [ ] Issue templates hoạt động khi tạo issue mới
- [ ] CHANGELOG.md có entries cho v0.5, v0.6, v0.7
- [ ] ARCHITECTURE.md phản ánh đúng kiến trúc hiện tại
- [ ] Version numbers đồng bộ ở tất cả config files
- [ ] `git tag v0.7.0` + push → CI build + publish Release thành công
- [ ] Release page có đủ: .msi installer, release notes, source code archives
