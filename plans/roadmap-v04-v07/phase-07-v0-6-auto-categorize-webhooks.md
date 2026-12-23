---
phase: 7
title: "v0.6 Auto-Categorize & Webhooks"
status: pending
effort: "3d"
priority: P2
dependencies: [2]
---

# Phase 7: v0.6 Auto-Categorize & Webhooks

## Overview

Two complementary features that make the app smarter out of the box:

1. **Auto-Categorize** — On first discovery, automatically assign a device category based on its vendor OUI prefix. "Apple Inc." → smartphone, "HP Inc." → printer, etc. Never overwrites user edits.
2. **Webhook Triggers** — POST alert JSON to a configured URL on critical/high severity alerts. Fire-and-forget, no retry, no auth. Enables integration with Slack, Discord, Home Assistant, etc.

## Architecture

### Auto-Categorize

#### OUI → Category mapping

Extend `utils/oui.rs` with a `category_from_vendor(vendor: &str) -> Option<&str>` function. Uses a static lookup table of vendor name patterns → categories:

```rust
const VENDOR_CATEGORY_RULES: &[(&str, &str)] = &[
    // Smartphones / tablets
    ("Apple",        "smartphone"),
    ("Samsung",      "smartphone"),
    ("Xiaomi",       "smartphone"),
    ("Huawei",       "smartphone"),
    ("OnePlus",      "smartphone"),
    ("Google",       "smartphone"),
    ("Sony Mobile",  "smartphone"),
    // Printers
    ("HP",           "printer"),    // matched after "HP Inc." vendor string
    ("Canon",        "printer"),
    ("Brother",      "printer"),
    ("Epson",        "printer"),
    ("Lexmark",      "printer"),
    // IoT
    ("Raspberry",    "iot"),
    ("Espressif",    "iot"),
    ("Arduino",      "iot"),
    ("Tuya",         "iot"),
    ("Shelly",       "iot"),
    // Computers
    ("Intel",        "computer"),
    ("Dell",         "computer"),
    ("Lenovo",       "computer"),
    ("ASUS",         "computer"),
    ("Acer",         "computer"),
    ("Microsoft",    "computer"),
    ("Gigabyte",     "computer"),
    // Network equipment
    ("Cisco",        "router"),
    ("Ubiquiti",     "router"),
    ("MikroTik",     "router"),
    ("TP-Link",      "router"),
    ("Netgear",      "router"),
    ("D-Link",       "router"),
    ("ZTE",          "router"),
    // Media / entertainment
    ("Roku",         "media"),
    ("Amazon",       "media"),     // Fire TV, Echo
    ("Sonos",        "media"),
];
```

Matching is case-insensitive substring match against the vendor string from OUI lookup. First match wins. Returns `None` if no rule matches (category stays as whatever the existing default is).

#### Integration point

In `services/inventory.rs`, during the device upsert path:
- Only on **first_seen** (new device insert, not update).
- If the device has a resolved vendor AND no user-set category: call `category_from_vendor()`.
- If a category is returned, set it on the device before insert.
- Never overwrite: if the device already has a category (from a previous user edit or re-discovery), skip.

### Webhook Triggers

#### Settings extension

Add to `Settings` model:

```rust
pub webhook_url: Option<String>,  // e.g. "https://hooks.slack.com/services/..."
```

Default: `None`. Stored in the JSON settings blob (no migration needed — `serde` handles missing field as `None`).

#### Fire-and-forget POST

In `Core::raise()` (the central alert-raising method), after persisting the alert to DB and emitting the event:

```rust
if let Some(url) = &settings.webhook_url {
    if alert.severity == "critical" || alert.severity == "high" {
        let url = url.clone();
        let payload = serde_json::to_string(&alert).unwrap_or_default();
        tokio::spawn(async move {
            let client = reqwest::Client::builder()
                .timeout(Duration::from_secs(5))
                .build()
                .ok();
            if let Some(client) = client {
                let _ = client.post(&url)
                    .header("Content-Type", "application/json")
                    .body(payload)
                    .send()
                    .await;
            }
        });
    }
}
```

No retry. No auth headers (user puts token in URL for Slack-style webhooks). Failure is silently logged at `warn` level. `reqwest` is already in Cargo.toml dependencies.

#### Webhook payload

Standard alert JSON, same shape as `Alert` model:

```json
{
  "id": 42,
  "device_id": 7,
  "severity": "critical",
  "kind": "new_device",
  "title": "New device detected",
  "message": "Unknown device 192.168.1.105 (AA:BB:CC:DD:EE:FF) joined the network",
  "created_at": "2026-12-24T10:30:00Z"
}
```

#### Test webhook button

Settings page gets a "Test Webhook" button that sends a sample alert payload to the configured URL and shows success/failure toast. Backend command: `test_webhook(url) -> Result<u16>` returns HTTP status code.

## Related Code Files

### Modify

| File | Change |
|------|--------|
| `src-tauri/src/utils/oui.rs` | Add `category_from_vendor()` function with static mapping table |
| `src-tauri/src/services/inventory.rs` | Call `category_from_vendor()` on new device insert path |
| `src-tauri/src/models/mod.rs` | Add `webhook_url: Option<String>` to `Settings`, add `#[serde(default)]` |
| `src-tauri/src/services/mod.rs` | Add webhook POST logic in `Core::raise()` |
| `src-tauri/src/commands/mod.rs` | Register `test_webhook` command |
| `src/frontend/types/index.ts` | Add `webhookUrl?: string` to `Settings` interface |
| `src/frontend/services/api.ts` | Add `testWebhook(url)` API call |
| `src/frontend/pages/settings.tsx` | Webhook URL input field + test button |
| `src/frontend/i18n/en.ts` | ~8 keys: settings.webhook_url, settings.test_webhook, etc. |
| `src/frontend/i18n/vi.ts` | Vietnamese translations |

### Create

| File | Purpose |
|------|---------|
| `src-tauri/src/commands/webhook.rs` | `test_webhook` IPC command (or inline in existing commands file) |

## Implementation Steps

### Step 1 — Auto-categorize: mapping function (0.5d)

1. In `src-tauri/src/utils/oui.rs`, add `VENDOR_CATEGORY_RULES` const array.
2. Implement `pub fn category_from_vendor(vendor: &str) -> Option<&'static str>`:
   - Iterate rules, case-insensitive `vendor.contains()` check.
   - Return first match.
3. Unit tests:
   - `"Apple, Inc."` → `Some("smartphone")`
   - `"HP Inc."` → `Some("printer")`
   - `"Raspberry Pi Foundation"` → `Some("iot")`
   - `"Unknown Vendor XYZ"` → `None`
   - Case insensitivity: `"apple, inc."` → `Some("smartphone")`
   - Ambiguity ordering: ensure "HP" matches printer not something else.

### Step 2 — Auto-categorize: inventory integration (0.25d)

1. In `services/inventory.rs`, locate the new-device insert path.
2. After vendor is resolved but before DB insert:
   ```rust
   if device.category.is_none() || device.category.as_deref() == Some("unknown") {
       if let Some(vendor) = &device.vendor {
           if let Some(cat) = oui::category_from_vendor(vendor) {
               device.category = Some(cat.to_string());
           }
       }
   }
   ```
3. Verify this only triggers on first_seen path, not on update/re-discovery.

### Step 3 — Webhook: Settings model update (0.25d)

1. Add `webhook_url` field to `Settings` in `models/mod.rs`:
   ```rust
   #[serde(default)]
   pub webhook_url: Option<String>,
   ```
2. Add to `Settings::validate()`: if `webhook_url` is `Some`, verify it starts with `http://` or `https://` and is under 2048 chars.
3. Update frontend `Settings` type in `types/index.ts`.

### Step 4 — Webhook: POST in Core::raise (0.5d)

1. In `services/mod.rs`, in the `Core::raise()` method:
   - Read current settings.
   - If `webhook_url` is set and alert severity is `critical` or `high`:
     - Serialize alert to JSON.
     - `tokio::spawn` a fire-and-forget POST with 5s timeout.
     - Log result at debug/warn level.
2. Ensure `reqwest` client is reused or cheaply constructed (single-use is fine for low-frequency alerts).

### Step 5 — Webhook: test command (0.25d)

1. Add `test_webhook` command (in `commands/webhook.rs` or inline):
   ```rust
   #[tauri::command]
   pub async fn test_webhook(url: String) -> Result<u16, AppError> {
       // validate URL
       // POST sample alert JSON
       // return status code
   }
   ```
2. Sample payload uses `severity: "info"`, `kind: "test"`, `title: "LAN Manager Pro webhook test"`.

### Step 6 — Frontend: settings page webhook UI (0.5d)

1. In `pages/settings.tsx`, add a new section "Webhooks":
   - Text input for webhook URL with placeholder `https://hooks.slack.com/services/...`
   - "Test" button: calls `testWebhook(url)`, shows toast with result (green for 2xx, red otherwise).
   - Helper text: "Receive alerts for critical and high-severity events via webhook."
2. URL is saved with the rest of settings on form submit.

### Step 7 — i18n (0.25d)

1. Add English keys:
   - `settings.webhook_url`: "Webhook URL"
   - `settings.webhook_url_placeholder`: "https://hooks.slack.com/services/..."
   - `settings.webhook_url_help`: "POST alerts (critical/high) to this URL"
   - `settings.test_webhook`: "Test"
   - `settings.webhook_test_success`: "Webhook test succeeded (status {code})"
   - `settings.webhook_test_failed`: "Webhook test failed: {error}"
   - `settings.auto_categorize_notice`: "New devices are automatically categorized by vendor"
2. Add Vietnamese translations.

### Step 8 — Integration testing (0.5d)

1. Test auto-categorize end-to-end: mock a device discovery with a known vendor, verify category is set.
2. Test that re-discovered devices don't get their category overwritten.
3. Test webhook: mock HTTP server, trigger alert, verify POST received with correct payload.
4. Test webhook with unreachable URL: verify no crash, warn log emitted.
5. Test settings round-trip: save webhook URL, reload, verify persisted.

## Success Criteria

- [ ] `category_from_vendor()` correctly maps 30+ vendor patterns to categories
- [ ] New devices get auto-categorized on first discovery
- [ ] Existing device categories are never overwritten by auto-categorize
- [ ] `webhook_url` field persists in Settings (save/load round-trip)
- [ ] URL validation rejects non-HTTP URLs
- [ ] Critical/high alerts trigger webhook POST with correct JSON payload
- [ ] Webhook POST is fire-and-forget (doesn't block alert flow)
- [ ] 5s timeout prevents hanging on unresponsive endpoints
- [ ] Failed webhooks are logged but don't surface errors to user
- [ ] Test webhook button works and shows result toast
- [ ] Settings page shows webhook section with clear helper text
- [ ] All i18n keys added for en + vi

## Risk Assessment

| Risk | Impact | Mitigation |
|------|--------|------------|
| Vendor string doesn't exactly match rules (e.g. "Hewlett Packard" vs "HP Inc.") | Low | Use substring match; add common aliases; users can manually re-categorize |
| Webhook URL leaks internal network info | Low | User configures URL themselves; alert payload only contains LAN-scoped data |
| High-frequency alerts flood webhook endpoint | Low | Only critical+high severity triggers; alerts are rate-limited by monitoring interval |
| `reqwest` adds binary size | None | Already a dependency in Cargo.toml |
