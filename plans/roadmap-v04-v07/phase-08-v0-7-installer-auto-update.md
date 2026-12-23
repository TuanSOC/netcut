---
phase: 8
title: "v0.7 Installer & Auto-Update"
status: pending
effort: "5d"
priority: P1
dependencies: [6, 7]
---

# Phase 8: v0.7 Installer & Auto-Update

## Overview

Chuyển từ chế độ dev-build sang quy trình phân phối chuyên nghiệp: installer MSI qua WiX bundler tích hợp của Tauri v2, và tính năng auto-update dựa trên GitHub Releases với `tauri-plugin-updater`. Đây là điều kiện tiên quyết để phát hành public (Phase 10).

## Kiến trúc

```
GitHub Releases (endpoint)
    │
    ▼
tauri-plugin-updater  ──check──▶  latest.json (tự động bởi CI)
    │                                  │
    ▼                                  ▼
UpdateBanner (React)        .msi + .msi.zip.sig (signed)
    │
    ▼
Download → Install → Restart
```

**Npcap**: Không bundle (cần Npcap OEM license $). README sẽ hướng dẫn cài thủ công. Installer kiểm tra Npcap tồn tại và hiện cảnh báo nếu thiếu.

## File Touchpoints

| Hành động | File |
|-----------|------|
| Modify | `src-tauri/Cargo.toml` — thêm `tauri-plugin-updater` |
| Modify | `src-tauri/tauri.conf.json` — bundle config, updater endpoint, pubkey, icons |
| Modify | `src-tauri/src/lib.rs` — `.plugin(tauri_plugin_updater::init())` |
| Modify | `src-tauri/capabilities/main.json` — thêm `updater:default` permission |
| Create | `src-tauri/icons/icon.ico` — app icon 256×256 (+ 32×32, 128×128 embedded) |
| Create | `src-tauri/icons/icon.png` — 512×512 PNG cho Linux/macOS (tương lai) |
| Create | `src/frontend/components/update-banner.tsx` — banner thông báo có update |
| Modify | `src/frontend/components/header.tsx` — render UpdateBanner khi có update |
| Modify | `src/frontend/stores/app.ts` — state: `updateAvailable`, `updateVersion`, `checkForUpdate()` |
| Modify | `src/frontend/services/api.ts` — thêm `checkUpdate()`, `installUpdate()` invoke wrappers |
| Modify | `src/frontend/i18n/en.ts` — update keys |
| Modify | `src/frontend/i18n/vi.ts` — update keys |
| Create | `.github/workflows/release.yml` — CI: build → sign → publish to GitHub Releases |

## Implementation Steps

### Step 1: Cấu hình Bundle & Icons (0.5d)

**tauri.conf.json** — bundle section:
```jsonc
{
  "bundle": {
    "active": true,
    "targets": ["msi", "nsis"],
    "icon": ["icons/icon.ico", "icons/icon.png"],
    "windows": {
      "wix": {
        "language": "en-US",
        "template": null,
        "upgradeCode": "<generate-uuid>"  // cố định, không đổi giữa các version
      },
      "nsis": {
        "installMode": "currentUser",
        "displayLanguageSelector": false
      },
      "certificateThumbprint": null,  // self-sign hoặc skip cho open-source
      "timestampUrl": ""
    },
    "copyright": "© 2026 LAN Manager Pro Contributors",
    "shortDescription": "Network device management tool",
    "longDescription": "Monitor, manage, and control devices on your local network"
  }
}
```

**Icons**: Tạo icon set từ SVG/PNG gốc:
- `icon.ico` — multi-resolution (16, 32, 48, 128, 256)
- `icon.png` — 512×512
- Dùng tool `cargo tauri icon <source.png>` để generate tất cả sizes

**Verify**: `npm run tauri build` tạo được `.msi` và `.exe` trong `src-tauri/target/release/bundle/`

### Step 2: Thêm tauri-plugin-updater (0.5d)

```toml
# src-tauri/Cargo.toml
[dependencies]
tauri-plugin-updater = "2"
```

```rust
// src-tauri/src/lib.rs — trong builder chain
.plugin(tauri_plugin_updater::init())
```

```jsonc
// src-tauri/capabilities/main.json
{
  "permissions": [
    // ... existing ...
    "updater:default"
  ]
}
```

### Step 3: Cấu hình Updater Endpoint (0.5d)

**Generate key pair**:
```bash
npx tauri signer generate -w ~/.tauri/lan-manager-pro.key
```
- Private key → dùng trong CI (GitHub Secret: `TAURI_SIGNING_PRIVATE_KEY`)
- Password → GitHub Secret: `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`
- Public key → paste vào tauri.conf.json

```jsonc
// tauri.conf.json
{
  "plugins": {
    "updater": {
      "pubkey": "<public-key-from-generate>",
      "endpoints": [
        "https://github.com/<owner>/lan-manager-pro/releases/latest/download/latest.json"
      ],
      "windows": {
        "installMode": "passive"  // quiet install, no full UI
      }
    }
  }
}
```

### Step 4: Backend Update Check Command (0.5d)

```rust
// src-tauri/src/commands/mod.rs — thêm commands
#[tauri::command]
async fn check_update(app: tauri::AppHandle) -> Result<Option<String>, AppError> {
    let updater = app.updater_builder().build()?;
    match updater.check().await? {
        Some(update) => Ok(Some(update.version.clone())),
        None => Ok(None),
    }
}

#[tauri::command]
async fn install_update(app: tauri::AppHandle) -> Result<(), AppError> {
    let updater = app.updater_builder().build()?;
    if let Some(update) = updater.check().await? {
        update.download_and_install(|_, _| {}, || {}).await?;
    }
    Ok(())
}
```

Register trong `invoke_handler`: `check_update`, `install_update`

### Step 5: Frontend UpdateBanner Component (1d)

```tsx
// src/frontend/components/update-banner.tsx
export function UpdateBanner() {
  const { updateAvailable, updateVersion, installUpdate } = useAppStore();
  if (!updateAvailable) return null;

  return (
    <div className="bg-blue-600 text-white px-4 py-2 flex items-center justify-between">
      <span>{t('update.available', { version: updateVersion })}</span>
      <div className="flex gap-2">
        <Button size="sm" variant="secondary" onClick={installUpdate}>
          {t('update.install')}
        </Button>
        <Button size="sm" variant="ghost" onClick={dismiss}>
          {t('update.later')}
        </Button>
      </div>
    </div>
  );
}
```

**Store integration** (`app.ts`):
```typescript
// Thêm vào AppStore
updateAvailable: false,
updateVersion: null as string | null,
updateDismissed: false,

checkForUpdate: async () => {
  const version = await invoke<string | null>('check_update');
  if (version) {
    set({ updateAvailable: true, updateVersion: version });
  }
},

installUpdate: async () => {
  await invoke('install_update');
  // App sẽ restart tự động sau install
},
```

**Auto-check**: Gọi `checkForUpdate()` khi app load và mỗi 6 giờ:
```typescript
// Trong load() hoặc subscribe()
store.getState().checkForUpdate();
setInterval(() => store.getState().checkForUpdate(), 6 * 60 * 60 * 1000);
```

### Step 6: GitHub Actions Release Workflow (1.5d)

```yaml
# .github/workflows/release.yml
name: Release
on:
  push:
    tags: ['v*']

permissions:
  contents: write

jobs:
  build:
    runs-on: windows-latest
    steps:
      - uses: actions/checkout@v4

      - name: Setup Node
        uses: actions/setup-node@v4
        with:
          node-version: 20
          cache: npm

      - name: Setup Rust
        uses: dtolnay/rust-toolchain@stable

      - name: Rust cache
        uses: swatinem/rust-cache@v2
        with:
          workspaces: src-tauri

      - name: Install Npcap SDK
        run: |
          # Download Npcap SDK for build (headers only, not runtime)
          Invoke-WebRequest -Uri "https://npcap.com/dist/npcap-sdk-1.13.zip" -OutFile npcap-sdk.zip
          Expand-Archive npcap-sdk.zip -DestinationPath npcap-sdk
          echo "LIB=$env:GITHUB_WORKSPACE\npcap-sdk\Lib\x64" >> $env:GITHUB_ENV

      - name: Install frontend deps
        run: npm ci

      - name: Build Tauri app
        uses: tauri-apps/tauri-action@v0
        env:
          GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}
          TAURI_SIGNING_PRIVATE_KEY: ${{ secrets.TAURI_SIGNING_PRIVATE_KEY }}
          TAURI_SIGNING_PRIVATE_KEY_PASSWORD: ${{ secrets.TAURI_SIGNING_PRIVATE_KEY_PASSWORD }}
        with:
          tagName: ${{ github.ref_name }}
          releaseName: "LAN Manager Pro ${{ github.ref_name }}"
          releaseBody: "See CHANGELOG.md for details."
          releaseDraft: true
          prerelease: false
```

`tauri-action` tự động:
- Build `.msi` và `.exe`
- Sign artifacts với updater key
- Upload artifacts + `latest.json` lên GitHub Release
- `latest.json` chứa version, download URL, signature — đúng format cho updater

### Step 7: i18n Keys (0.25d)

```typescript
// en.ts
update: {
  available: "Version {version} is available",
  install: "Update now",
  later: "Later",
  downloading: "Downloading update...",
  restarting: "Restarting to apply update...",
}

// vi.ts
update: {
  available: "Phiên bản {version} đã sẵn sàng",
  install: "Cập nhật ngay",
  later: "Để sau",
  downloading: "Đang tải bản cập nhật...",
  restarting: "Đang khởi động lại để cập nhật...",
}
```

### Step 8: Test Full Update Cycle (0.25d)

1. Build v0.7.0, install trên máy test
2. Bump version lên v0.7.1, build lại
3. Tạo GitHub Release (hoặc local HTTP server mock) với v0.7.1 artifacts
4. Mở app v0.7.0 → verify banner hiện → click Update → app restart với v0.7.1
5. Verify rollback: nếu download fail → banner vẫn hiện, app không crash

## Lưu ý Kỹ thuật

- **upgradeCode** trong WiX config phải cố định vĩnh viễn — đây là ID để Windows nhận diện "cùng app, version khác"
- **Updater key pair** là critical secret — mất private key = không thể publish update. Backup ở nơi an toàn
- **Npcap runtime**: Installer KHÔNG bundle Npcap. README + installer wizard page sẽ hướng dẫn tải từ npcap.com
- **Code signing**: Bỏ qua cho bản open-source đầu tiên (Windows SmartScreen sẽ cảnh báo). Thêm sau khi có certificate

## Success Criteria

- [ ] `npm run tauri build` tạo `.msi` chạy được trên Windows sạch
- [ ] Installer tạo Start Menu shortcut và Desktop shortcut
- [ ] Uninstall sạch qua Windows Settings → Apps
- [ ] Upgrade in-place giữ nguyên SQLite database
- [ ] Updater check thành công từ GitHub Releases endpoint
- [ ] UpdateBanner hiện khi có version mới
- [ ] Click "Update now" → download + install + restart thành công
- [ ] CI workflow build + publish Release khi push tag `v*`
- [ ] `latest.json` được tạo đúng format trên Release
