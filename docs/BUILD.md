# Build

```powershell
npm install
npm run tauri build
```

Output in `src-tauri\target\release\`:

- `lan-manager-pro.exe`
- `bundle\nsis\*-setup.exe`: per user, no administrator rights, English or Vietnamese
- `bundle\msi\*.msi`: all users, needs administrator rights

One format only: `npm run tauri build -- --bundles nsis`. The first build downloads WiX and NSIS. The installers fetch WebView2 if the computer lacks it.

The installers are not code signed. To sign them, set `bundle.windows.certificateThumbprint` in `tauri.conf.json`.

To release, change the version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`, and update `CHANGELOG.md`.
