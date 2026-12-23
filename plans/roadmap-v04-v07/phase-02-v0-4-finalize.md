---
phase: 2
title: "v0.4 Finalize"
status: pending
effort: "1d"
priority: P1
dependencies: [1]
---

# Phase 2: v0.4 — Finalize Release

## Overview

Wrap up v0.4.0 release: sync version numbers, write CHANGELOG entry documenting all v0.4 features (ARP Cut, Nmap integration, Wake-on-LAN), update architecture docs, run full test suite, and prepare for tagging. This phase ensures the codebase is clean and release-ready.

## Pre-conditions

- Phase 1 (WoL) is complete and merged
- All WoL tests pass
- No open regressions from ARP Cut or Nmap features

## Files to Modify

| File | Change |
|------|--------|
| `package.json` | Bump `version` from `"0.3.0"` to `"0.4.0"` |
| `src-tauri/Cargo.toml` | Verify `version = "0.4.0"` (already set) |
| `src-tauri/tauri.conf.json` | Verify `version` matches `"0.4.0"` |
| `docs/CHANGELOG.md` | Add v0.4.0 entry |
| `docs/ARCHITECTURE.md` | Add ARP Cut, Nmap, and WoL architecture sections |
| `docs/GAP_ANALYSIS.md` | Update completed items |

## Implementation Steps

### Step 1: Version sync (0.25h)

Ensure all version references match `0.4.0`:
- `package.json` → `"version": "0.4.0"`
- `src-tauri/Cargo.toml` → `version = "0.4.0"` (verify — already bumped)
- `src-tauri/tauri.conf.json` → verify `version` field matches

### Step 2: Write CHANGELOG entry (1h)

Add to `docs/CHANGELOG.md` above existing entries:

```markdown
## [0.4.0] — 2025-XX-XX

### Added
- **ARP Cut** — Block device internet access via ARP spoofing through Npcap
  - Per-device cut/restore from device table and detail sheet
  - Persistent cuts survive app restart (crash recovery)
  - Background loop sends poison frames every 1s, restore bursts ×3
  - Safety: gateway and local machine can never be cut
  - Validates same-network, has-MAC, not-already-cut
- **Nmap Integration** — Port scanning and OS detection
  - Quick scan (top 100 ports) and Deep scan (top 1000 + OS detection)
  - Results displayed in device detail sheet Nmap tab
  - Only private/link-local IPs can be scanned
  - Nmap binary auto-detected, status shown in settings
- **Wake-on-LAN** — Remotely power on devices
  - UDP broadcast magic packet to port 9
  - Ping verification loop (up to 30s) with live status
  - Available for offline devices with known MAC address
  - Fire-and-forget with toast notifications

### Changed
- Device actions menu expanded with Cut, Nmap, and WoL options
- Settings page shows Npcap and Nmap status indicators
- Access control page reorganized into 4 tabs (Policies, ARP Cut, Audit, Router)
```

### Step 3: Update ARCHITECTURE.md (1h)

Add sections for the three new subsystems:

**ARP Cut section:**
- Npcap FFI layer (`network/npcap.rs`) — runtime DLL loading from System32 only
- Frame builder (`network/arp_frame.rs`) — pure byte construction, unit-tested
- Cut service (`services/cut.rs`) — start/stop/recover/run_loop lifecycle
- Cut persistence (`database/cut.rs`) — SQLite insert/delete/list for crash recovery
- Safety constraints: gateway/local never cut, same-network validation

**Nmap section:**
- Binary discovery (`network/nmap.rs::find_nmap()`)
- Subprocess execution with `CREATE_NO_WINDOW`
- XML output parsing for ports, services, OS matches
- Quick vs Deep scan profiles

**WoL section:**
- Magic packet builder (`network/wol.rs`)
- UDP broadcast via `std::net::UdpSocket`
- Async ping verification loop
- Validation rules (same pattern as cut)

### Step 4: Update GAP_ANALYSIS.md (0.5h)

Mark as completed:
- ✅ ARP-based access control (cut/restore)
- ✅ Port scanning (Nmap integration)
- ✅ Wake-on-LAN
- ✅ Device action menu (cut, scan, wake)

### Step 5: Run full test suite (1h)

```bash
# Rust tests
cargo test --manifest-path src-tauri/Cargo.toml

# TypeScript type checking
npm run typecheck

# Frontend tests (if any)
npm test

# Clippy lints
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
```

Fix any failures before proceeding.

### Step 6: Manual smoke test (1h)

Run the app and verify:
- [ ] Device list loads, shows online/offline status
- [ ] ARP Cut: cut a test device, verify internet blocked, restore
- [ ] Nmap: quick scan a device, verify ports shown
- [ ] WoL: wake button visible for offline device with MAC, sends packet
- [ ] Settings: Npcap and Nmap status indicators correct
- [ ] No console errors, no Rust panics

### Step 7: Commit and tag (0.25h)

```bash
git add -A
git commit -m "release: v0.4.0 — ARP Cut, Nmap integration, Wake-on-LAN"
git tag v0.4.0
```

## Success Criteria

- [ ] All version numbers in sync: `package.json`, `Cargo.toml`, `tauri.conf.json` → `0.4.0`
- [ ] CHANGELOG.md documents ARP Cut, Nmap, and WoL with feature details
- [ ] ARCHITECTURE.md has sections for all three new subsystems
- [ ] GAP_ANALYSIS.md reflects completed items
- [ ] `cargo test` passes (0 failures)
- [ ] `cargo clippy` passes (0 warnings with `-D warnings`)
- [ ] `npm run typecheck` passes
- [ ] Manual smoke test passes for all 3 features
- [ ] Clean commit with descriptive message
- [ ] `v0.4.0` tag created

## Risks

| Risk | Likelihood | Mitigation |
|------|-----------|------------|
| Test failures from WoL integration | Low | WoL is mostly isolated; only new tests + existing should still pass |
| Version mismatch missed | Low | Explicit checklist step; grep for old version string |
| Clippy warnings from new code | Medium | Fix before commit; most are style issues |
