---
phase: 1
title: "v0.4 WoL"
status: pending
effort: "2d"
priority: P1
dependencies: []
---

# Phase 1: v0.4 — Wake-on-LAN

## Overview

Add Wake-on-LAN (WoL) capability so users can remotely power on devices from the LAN Manager Pro interface. Uses standard UDP broadcast magic packets (no Npcap dependency). After sending, the app pings the target for up to 30 seconds to verify it came online. Exposed via the existing device-actions dropdown and device-sheet detail panel.

**Design decisions (locked):**
- UDP broadcast to port 9 — works without Npcap, standard WoL port
- Magic packet: `6×0xFF + 16× target_MAC` = 102 bytes
- Pure function in `network/wol.rs`, unit-tested byte-for-byte
- Fire-and-forget with optional ping verification
- No DB persistence — stateless operation
- UI visible only when `!online && !!mac && !isLocal`

## Architecture

```
┌─────────────┐    invoke     ┌──────────────────┐    UDP broadcast    ┌────────┐
│  Frontend    │ ──────────►  │  wake_device cmd  │ ────────────────►  │ Target │
│  (button)   │              │  commands/mod.rs   │    port 9          │ Device │
└─────────────┘              └──────────────────┘                     └────────┘
                                      │                                    │
                                      │  ping loop (1s × 30)              │
                                      │◄───────────────────────────────────│
                                      │                                    │
                                      ▼
                              WolResult { sent, came_online, elapsed_ms }
```

## Files to Create

| File | Purpose |
|------|---------|
| `src-tauri/src/network/wol.rs` | `magic_packet()` builder, `send()` via UdpSocket, `wake_and_verify()` async with ping loop |

## Files to Modify

| File | Change |
|------|--------|
| `src-tauri/src/network/mod.rs` | Add `pub mod wol;` |
| `src-tauri/src/models/mod.rs` | Add `WolResult` struct |
| `src-tauri/src/commands/mod.rs` | Add `wake_device` command function |
| `src-tauri/src/lib.rs` | Register `wake_device` in `invoke_handler` |
| `src/frontend/types/index.ts` | Add `WolResult` TypeScript type |
| `src/frontend/services/api.ts` | Add `wakeDevice(id)` API wrapper |
| `src/frontend/components/device-actions.tsx` | Add "Wake" menu item (after Nmap quick scan) |
| `src/frontend/components/device-sheet.tsx` | Add "Wake" button in Details tab |
| `src/frontend/i18n/en.ts` | Add `wol.*` keys |
| `src/frontend/i18n/vi.ts` | Add `wol.*` keys |

## Implementation Steps

### Step 1: Create `network/wol.rs` — magic packet builder (0.5h)

```rust
// Pure function: builds 102-byte magic packet
pub fn magic_packet(mac: [u8; 6]) -> [u8; 102] {
    let mut pkt = [0xFFu8; 102];
    for i in 0..16 {
        pkt[6 + i * 6..12 + i * 6].copy_from_slice(&mac);
    }
    pkt
}
```

Unit tests:
- First 6 bytes are all `0xFF`
- Bytes 6..102 contain MAC repeated 16 times
- Total length is exactly 102
- Different MACs produce different packets

### Step 2: Add `send()` — UDP broadcast (0.5h)

```rust
pub fn send(mac: [u8; 6], port: u16) -> Result<(), AppError> {
    let socket = UdpSocket::bind("0.0.0.0:0")?;
    socket.set_broadcast(true)?;
    let pkt = magic_packet(mac);
    socket.send_to(&pkt, ("255.255.255.255", port))?;
    Ok(())
}
```

- Default port 9 (standard WoL)
- `SO_BROADCAST` enabled via `set_broadcast(true)`
- Binds ephemeral port on all interfaces
- Error mapped to `AppError::Wol` variant

### Step 3: Add `wake_and_verify()` — async ping verification (1h)

```rust
pub async fn wake_and_verify(
    mac: [u8; 6],
    ip: IpAddr,
    timeout_secs: u64,  // default 30
) -> WolResult {
    send(mac, 9)?;
    let start = Instant::now();
    loop {
        if start.elapsed() > Duration::from_secs(timeout_secs) {
            return WolResult { sent: true, came_online: false, elapsed_ms: None };
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        if ping(ip).await {
            let ms = start.elapsed().as_millis() as u64;
            return WolResult { sent: true, came_online: true, elapsed_ms: Some(ms) };
        }
    }
}
```

- Ping uses existing ICMP infrastructure from `network/discovery.rs`
- Checks every 1 second, up to 30 seconds
- Returns elapsed time on success for UI display

### Step 4: Add `WolResult` to models (0.25h)

In `src-tauri/src/models/mod.rs`:
```rust
#[derive(Debug, Clone, Serialize)]
pub struct WolResult {
    pub sent: bool,
    pub came_online: bool,
    pub elapsed_ms: Option<u64>,
}
```

### Step 5: Add `wake_device` command (0.5h)

In `src-tauri/src/commands/mod.rs`:
```rust
#[tauri::command]
pub async fn wake_device(id: i64, state: S<'_>) -> Result<WolResult, AppError> {
    let device = db::device::get(&*state.pool, id).await?
        .ok_or(AppError::NotFound("device"))?;
    
    // Validations (same pattern as cut)
    let mac = device.mac.as_ref().ok_or(AppError::WolNoMac)?;
    let ip = device.ip.parse::<IpAddr>()?;
    if device.is_gateway { return Err(AppError::WolGateway); }
    if device.is_local { return Err(AppError::WolLocal); }
    
    let mac_bytes = parse_mac(mac)?;
    wol::wake_and_verify(mac_bytes, ip, 30).await
}
```

Validation rules (consistent with cut validation pattern):
- Must have a MAC address
- Cannot be the gateway
- Cannot be the local machine
- IP must be parseable

### Step 6: Register command in `lib.rs` (0.1h)

Add `commands::wake_device` to the existing `invoke_handler![]` macro call, alongside the other commands.

### Step 7: Frontend types + API (0.25h)

TypeScript type in `types/index.ts`:
```typescript
export interface WolResult {
  sent: boolean;
  came_online: boolean;
  elapsed_ms: number | null;
}
```

API wrapper in `services/api.ts`:
```typescript
export const wakeDevice = (id: number) => call<WolResult>("wake_device", { id });
```

### Step 8: Add "Wake" to device-actions dropdown (0.5h)

In `device-actions.tsx`, add menu item after the Nmap quick scan item:
- Label: `t("wol.wake")` 
- Icon: Power icon from lucide-react
- Visible when: `!device.online && device.mac && !device.is_local`
- On click: call `wakeDevice(device.id)`, show spinner toast "Waking…", then success/timeout toast based on result

### Step 9: Add "Wake" to device-sheet Details (0.5h)

In `device-sheet.tsx` Details/Info tab:
- Add "Wake Device" button near the top action area
- Same visibility conditions as dropdown
- Shows inline spinner during verification
- Displays elapsed time on success: "Came online in 4.2s"

### Step 10: Add i18n keys (0.25h)

English (`en.ts`):
```typescript
wol: {
  wake: "Wake Device",
  waking: "Sending wake packet…",
  success: "Device came online in {{seconds}}s",
  timeout: "Wake packet sent but device did not respond within 30s",
  noMac: "Cannot wake: no MAC address",
}
```

Vietnamese (`vi.ts`):
```typescript
wol: {
  wake: "Đánh thức thiết bị",
  waking: "Đang gửi gói đánh thức…",
  success: "Thiết bị đã online sau {{seconds}}s",
  timeout: "Đã gửi gói đánh thức nhưng thiết bị không phản hồi trong 30s",
  noMac: "Không thể đánh thức: thiếu địa chỉ MAC",
}
```

## Error Variants to Add

In `src-tauri/src/utils/error.rs`, add to `AppError` enum:
- `WolNoMac` — "Device has no MAC address" (code: `"wol_no_mac"`)
- `WolGateway` — "Cannot wake the gateway" (code: `"wol_gateway"`)
- `WolLocal` — "Cannot wake this computer" (code: `"wol_local"`)
- `WolSend(String)` — UDP send error (code: `"wol_send"`)

## Testing Strategy

**Unit tests** (`network/wol.rs`):
- `magic_packet()` byte-level verification (6×0xFF header + 16× MAC)
- Different MACs produce different packets
- Packet length is exactly 102

**Integration test** (manual):
- Wake a known device on the LAN that supports WoL
- Verify toast shows "Waking…" then transitions to success/timeout
- Verify button is hidden for online devices
- Verify button is hidden for devices without MAC
- Verify button is hidden for gateway and local machine

## Security Notes

- Only devices with private/link-local IPs can be targeted (inherits from existing device model)
- No shell commands, no file paths, no SQL fragments in IPC surface
- UdpSocket binds ephemeral port, no elevated privileges needed
- Magic packet is a fixed-format byte array, no injection surface

## Success Criteria

- [ ] `magic_packet()` unit tests pass
- [ ] `wake_device` command callable from frontend
- [ ] Validation rejects: no MAC, gateway, local machine
- [ ] UDP broadcast sent to 255.255.255.255:9
- [ ] Ping verification loop runs up to 30s
- [ ] WolResult returned with sent/came_online/elapsed_ms
- [ ] "Wake" button visible only for offline devices with MAC
- [ ] Toast shows waking → success or timeout
- [ ] i18n keys present in both EN and VI
- [ ] `cargo test` passes
- [ ] `npm run typecheck` passes

## Risks

| Risk | Likelihood | Mitigation |
|------|-----------|------------|
| Target device doesn't support WoL | Medium | Clear timeout message, not an error — user understands it's device-dependent |
| Firewall blocks UDP broadcast | Low | Standard port 9 is rarely blocked on LAN |
| Ping blocked by target firewall | Low | WolResult still shows `sent: true` even if verify fails |
