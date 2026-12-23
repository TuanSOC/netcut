---
phase: 9
title: "v0.7 System Tray & Wizard"
status: pending
effort: "3d"
priority: P2
dependencies: [6, 7]
---

# Phase 9: v0.7 System Tray & Wizard

## Overview

Hai tính năng UX hoàn thiện trải nghiệm desktop: (1) System tray cho phép app chạy nền khi đóng cửa sổ — monitoring và scheduled actions tiếp tục hoạt động; (2) First-run wizard hướng dẫn người dùng mới qua 3 bước setup cơ bản thay vì đối mặt với UI trống.

## Kiến trúc

```
┌─────────────────────────────────────────┐
│  System Tray (Rust - tauri::tray)       │
│  ┌─────────────────────────────┐        │
│  │ Icon: app icon (16×16)      │        │
│  │ Tooltip: "LAN Manager Pro   │        │
│  │   — 12 devices online"      │        │
│  │                             │        │
│  │ Right-click menu:           │        │
│  │   Open LAN Manager Pro      │        │
│  │   ─────────────────         │        │
│  │   Scan Now                  │        │
│  │   ─────────────────         │        │
│  │   Quit                      │        │
│  └─────────────────────────────┘        │
│                                         │
│  Window close → hide (minimize to tray) │
│  "Quit" menu → real exit                │
└─────────────────────────────────────────┘

┌─────────────────────────────────────────┐
│  First-Run Wizard (React overlay)       │
│                                         │
│  Step 1: Welcome + chọn network adapter │
│  Step 2: Chạy scan đầu tiên (auto)     │
│  Step 3: Kết nối router (tùy chọn)     │
│                                         │
│  [Skip] có ở mọi bước                  │
│  Hoàn thành → first_run = false         │
└─────────────────────────────────────────┘
```

## File Touchpoints

| Hành động | File |
|-----------|------|
| Modify | `src-tauri/src/lib.rs` — tray setup, window close event handler |
| Modify | `src-tauri/tauri.conf.json` — tray icon path |
| Modify | `src-tauri/src/models/mod.rs` — Settings: `minimize_to_tray`, `first_run` |
| Modify | `src-tauri/src/database/settings.rs` — migration thêm 2 columns |
| Create | `src/frontend/components/wizard.tsx` — 3-step wizard overlay |
| Modify | `src/frontend/App.tsx` — render wizard khi `first_run === true` |
| Modify | `src/frontend/pages/settings.tsx` — toggle minimize to tray |
| Modify | `src/frontend/types/index.ts` — Settings type update |
| Modify | `src/frontend/i18n/en.ts` — tray + wizard keys |
| Modify | `src/frontend/i18n/vi.ts` — tray + wizard keys |

## Implementation Steps

### Step 1: System Tray Setup (0.5d)

```rust
// src-tauri/src/lib.rs — trong setup() hoặc builder chain
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

// Tạo tray menu
let open_i = MenuItem::with_id(app, "open", "Open LAN Manager Pro", true, None::<&str>)?;
let scan_i = MenuItem::with_id(app, "scan", "Scan Now", true, None::<&str>)?;
let sep = PredefinedMenuItem::separator(app)?;
let quit_i = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
let menu = Menu::with_items(app, &[&open_i, &sep, &scan_i, &sep, &quit_i])?;

TrayIconBuilder::new()
    .icon(app.default_window_icon().unwrap().clone())
    .menu(&menu)
    .tooltip("LAN Manager Pro")
    .on_menu_event(move |app, event| {
        match event.id.as_ref() {
            "open" => {
                if let Some(w) = app.get_webview_window("main") {
                    w.show().ok();
                    w.set_focus().ok();
                }
            }
            "scan" => {
                // Trigger scan via Core
                let core = app.state::<Arc<Core>>();
                // fire-and-forget scan start
                tauri::async_runtime::spawn(async move {
                    core.start_scan(/* default target */).await.ok();
                });
            }
            "quit" => {
                app.exit(0);
            }
            _ => {}
        }
    })
    .on_tray_icon_event(|tray, event| {
        // Double-click tray icon → open window
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event {
            if let Some(w) = tray.app_handle().get_webview_window("main") {
                w.show().ok();
                w.set_focus().ok();
            }
        }
    })
    .build(app)?;
```

### Step 2: Minimize to Tray on Window Close (0.5d)

```rust
// src-tauri/src/lib.rs — trong setup()
let app_handle = app.handle().clone();
if let Some(window) = app.get_webview_window("main") {
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::CloseRequested { api, .. } = event {
            // Đọc setting minimize_to_tray
            let settings = app_handle.state::<Arc<RwLock<Settings>>>();
            let minimize = settings.blocking_read().minimize_to_tray;
            if minimize {
                api.prevent_close();
                if let Some(w) = app_handle.get_webview_window("main") {
                    w.hide().ok();
                }
            }
            // else: để window close bình thường, app sẽ exit
        }
    });
}
```

### Step 3: Tray Tooltip Cập Nhật Device Count (0.25d)

```rust
// Trong background loop hoặc sau mỗi scan complete
// Cập nhật tooltip với số device online
if let Some(tray) = app.tray_icon_by_id("main") {
    let online_count = core.get_online_device_count().await?;
    tray.set_tooltip(Some(&format!(
        "LAN Manager Pro — {} devices online", online_count
    )))?;
}
```

### Step 4: Settings Fields (0.25d)

```rust
// src-tauri/src/models/mod.rs — thêm vào Settings struct
pub minimize_to_tray: bool,  // default: true
pub first_run: bool,         // default: true
```

**Migration** (thêm vào migration chain):
```sql
ALTER TABLE settings ADD COLUMN minimize_to_tray BOOLEAN NOT NULL DEFAULT 1;
ALTER TABLE settings ADD COLUMN first_run BOOLEAN NOT NULL DEFAULT 1;
```

**TypeScript type** (`types/index.ts`):
```typescript
interface Settings {
  // ... existing fields ...
  minimize_to_tray: boolean;
  first_run: boolean;
}
```

### Step 5: Wizard Component (1d)

```tsx
// src/frontend/components/wizard.tsx
import { useState } from 'react';
import { useAppStore } from '@/stores/app';

type WizardStep = 'welcome' | 'scan' | 'router';

export function FirstRunWizard() {
  const [step, setStep] = useState<WizardStep>('welcome');
  const { interfaces, settings, updateSettings, startScan, scanProgress } = useAppStore();

  const complete = async () => {
    await updateSettings({ ...settings, first_run: false });
  };

  return (
    <div className="fixed inset-0 z-50 bg-background/95 flex items-center justify-center">
      <div className="w-full max-w-lg p-8 space-y-6">
        {/* Progress indicator */}
        <div className="flex gap-2 justify-center">
          {['welcome', 'scan', 'router'].map((s, i) => (
            <div key={s} className={cn(
              "h-2 w-16 rounded-full",
              stepIndex(step) >= i ? "bg-primary" : "bg-muted"
            )} />
          ))}
        </div>

        {step === 'welcome' && (
          <WelcomeStep
            interfaces={interfaces}
            onNext={(interfaceId) => {
              // Save selected interface
              updateSettings({ ...settings, interface_id: interfaceId });
              setStep('scan');
            }}
            onSkip={complete}
          />
        )}

        {step === 'scan' && (
          <ScanStep
            scanProgress={scanProgress}
            onStartScan={() => startScan()}
            onNext={() => setStep('router')}
            onSkip={complete}
          />
        )}

        {step === 'router' && (
          <RouterStep
            onComplete={complete}
            onSkip={complete}
          />
        )}
      </div>
    </div>
  );
}
```

**WelcomeStep**: Logo + mô tả ngắn + dropdown chọn network adapter (từ `listInterfaces`) + "Get Started" button

**ScanStep**: Auto-start scan khi mount. Hiện progress bar từ `ScanProgress` event. Khi complete → hiện summary ("Found X devices") + "Continue" button

**RouterStep**: Form đơn giản: Router type dropdown (MikroTik/OpenWrt/UniFi), IP, username, password. "Connect & Test" button. Hoặc "Skip — I'll set this up later"

### Step 6: Integrate Wizard into App.tsx (0.25d)

```tsx
// src/frontend/App.tsx
import { FirstRunWizard } from '@/components/wizard';

function App() {
  const { settings } = useAppStore();

  return (
    <>
      {settings?.first_run && <FirstRunWizard />}
      {/* ... existing app content ... */}
    </>
  );
}
```

### Step 7: Settings Page Toggle (0.25d)

Thêm vào Settings page, section "General":
```tsx
<div className="flex items-center justify-between">
  <div>
    <Label>{t('settings.minimizeToTray')}</Label>
    <p className="text-sm text-muted-foreground">
      {t('settings.minimizeToTrayDesc')}
    </p>
  </div>
  <Switch
    checked={settings.minimize_to_tray}
    onCheckedChange={(v) => updateSettings({ ...settings, minimize_to_tray: v })}
  />
</div>
```

### Step 8: i18n Keys (0.25d)

```typescript
// en.ts
tray: {
  open: "Open LAN Manager Pro",
  scanNow: "Scan Now",
  quit: "Quit",
},
wizard: {
  welcome: {
    title: "Welcome to LAN Manager Pro",
    description: "Let's set up your network monitoring in a few quick steps.",
    selectAdapter: "Select your network adapter",
    getStarted: "Get Started",
  },
  scan: {
    title: "Discovering Your Network",
    description: "Scanning for devices on your network...",
    found: "Found {count} devices",
    continue: "Continue",
  },
  router: {
    title: "Connect Your Router (Optional)",
    description: "Connect to your router for advanced features like bandwidth monitoring and access control.",
    skipNote: "You can always set this up later in Access Control.",
    connect: "Connect & Test",
    skip: "Skip for now",
  },
  skip: "Skip setup",
},
settings: {
  minimizeToTray: "Minimize to system tray",
  minimizeToTrayDesc: "Keep the app running in the background when you close the window",
}

// vi.ts — tương tự với bản dịch tiếng Việt
```

## Lưu ý Kỹ thuật

- **Tray icon size**: Windows system tray dùng 16×16 hoặc 32×32 (DPI scaling). Tauri tự scale từ app icon
- **Window close vs quit**: Phân biệt rõ: close button = hide (nếu minimize_to_tray), tray Quit = thật sự exit. Nếu `minimize_to_tray = false`, close = quit
- **Wizard state**: Không persist wizard step — nếu user đóng app giữa wizard, lần sau mở lại sẽ bắt đầu từ step 1 (đơn giản hơn)
- **first_run detection**: Dùng Settings DB field, không dùng file marker. Migration set default = true cho existing installs sẽ KHÔNG hiện wizard (vì đã có row trong DB → first_run giữ giá trị cũ). Chỉ DB mới (fresh install) mới có first_run = true

## Success Criteria

- [ ] Tray icon hiện khi app chạy
- [ ] Right-click menu hoạt động: Open, Scan Now, Quit
- [ ] Double-click tray icon mở cửa sổ
- [ ] Đóng cửa sổ → app ẩn vào tray (khi setting bật)
- [ ] Tooltip hiện số device online, cập nhật sau mỗi scan
- [ ] Monitoring/scheduled actions tiếp tục chạy khi minimize to tray
- [ ] Wizard hiện cho fresh install (first_run = true)
- [ ] Step 1: Chọn adapter thành công
- [ ] Step 2: Scan tự chạy, hiện progress, hiện kết quả
- [ ] Step 3: Router connect form hoạt động (hoặc skip)
- [ ] Sau wizard: first_run = false, không hiện lại
- [ ] Skip ở bất kỳ step nào đều hoàn thành wizard
- [ ] Settings page: toggle minimize to tray hoạt động
