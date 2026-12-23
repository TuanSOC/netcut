# Development

Requirements: Windows 10/11 x64, Node 22+, Rust 1.82+ (MSVC), Visual Studio Build Tools with C++ and a Windows SDK, WebView2 (part of Windows 11).

```powershell
npm install
npm run tauri dev
```

The UI needs the backend; opening the Vite URL in a browser shows a load error. There is no mock mode.

## Checks

```powershell
npm run typecheck
npm test
cd src-tauri
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo run --example scan    # real scan of the active subnet, prints to the console
```

`cargo test` reads real adapters and the neighbour cache, and pings loopback. It sends nothing to the LAN.

## Test scenarios

| Scenario | Test |
|---|---|
| No network | `no_network_selects_nothing`, `unknown_interface_is_no_network`, "explains a missing network" |
| Several adapters, VPN | `prefers_physical_default_route_over_vpn_and_virtual` |
| Device blocks ICMP | `device_that_only_answers_arp_stays_online` |
| Duplicate IP | `flapping_mac_is_a_duplicate_ip`, `reports_windows_detected_conflict` |
| MAC change | `dhcp_reassignment_is_low` |
| Gateway change | `gateway_spoof_is_critical_only_with_continuity`, `reports_disconnect_address_and_gateway` |
| Interrupted scan | `cancel_stops_and_keeps_partial_results`, `interrupted_scans_are_closed` |
| Disconnect while monitoring | `a_blip_is_ignored`; discarding a poll when the adapter disappears has no automated test |

## Adding things

- **Command**: write it in `commands/mod.rs`, then list it in `lib.rs`, `build.rs` and `capabilities/main.json`. Missing any one makes the call fail.
- **Text**: add the key to both `i18n/vi.ts` and `i18n/en.ts`; the type checker and a test compare them.
- **Schema**: add a new file in `migrations/`. Never edit one that has shipped.
- **Vendor list**: `resources/oui.tsv` is `hex prefix<TAB>organisation`, from the IEEE registry via the npm package `oui-data` 2.1.87 (BSD-2-Clause, silverwind).

Set `LMP_LOG=debug` for more logging.
