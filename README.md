<p align="center">
  <img src="assets/center-dot.svg" width="84" height="84" alt="CenterDot" />
</p>

<h1 align="center">CenterDot</h1>

<p align="center">
  A click-through screen crosshair for Windows 11.
</p>

<p align="center">
  <strong>English</strong> · <a href="README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <a href="https://github.com/alexticker/center-dot/releases/latest">Download</a> ·
  <a href="#screenshots">Screenshots</a> ·
  <a href="#features">Features</a> ·
  <a href="#build">Build</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/crosshair-dark-en.png" />
    <img src="assets/screenshots/crosshair-en.png" alt="CenterDot crosshair settings and live preview" width="820" />
  </picture>
</p>

---

## Download

Grab the executable for your architecture and run it directly:

- [Windows x64 (Intel / AMD)](https://github.com/alexticker/center-dot/releases/latest/download/center-dot-x64.exe)
- [Windows ARM64](https://github.com/alexticker/center-dot/releases/latest/download/center-dot-arm64.exe)

Closing Settings keeps CenterDot running in the system tray — left-click the tray icon to reopen Settings, right-click for the tray menu, or press **Ctrl + Alt + F8** anywhere to toggle the crosshair. (To switch from Simplified Chinese to English on first launch, go to **常规 → 语言 → English**.)

The overlay is a plain transparent topmost window — it doesn't read game memory or inject into other processes. It works on the desktop, windowed, and borderless fullscreen; if a game runs in exclusive fullscreen and covers it, switch the game's display mode to borderless fullscreen.

## Screenshots

<table>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/presets-en.png" alt="Presets" /><br />
      <sub>Presets</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/display-en.png" alt="Display and pixel offsets" /><br />
      <sub>Display & pixel offsets</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/general-en.png" alt="General settings" /><br />
      <sub>General</sub>
    </td>
    <td align="center" width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/crosshair-en.png" />
        <img src="assets/screenshots/crosshair-dark-en.png" alt="Light and dark themes" />
      </picture><br />
      <sub>Light & Dark themes</sub>
    </td>
  </tr>
</table>

## Features

- **Crosshair styles & live preview** — Dot, Ring, Cross (arm length, thickness, gap, T-shape, optional center dot), and Ring + dot, with custom colors, opacity, and outline. The pinned preview supports Dark / Light / Grid backdrops and 1× / 2× / 4× zoom.
- **Presets** — Comes with built-in styles and lets you save, rename, or delete your own without touching display, offset, or shortcut settings.
- **Multi-monitor & pixel offsets** — Pick any connected monitor, drag directly inside the screen preview, or dial in exact pixel offsets and recenter in one click.
- **Native Windows 11 UI** — Mica backdrop, WinUI 3 controls and motion, Light / Dark / System themes, launch at sign-in, and a pixel-accurate Windows 11 `DesktopAcrylic` + `ThemeShadow` tray context menu with keyboard & UI Automation support.
- **Global shortcut & in-app updates** — Toggle with **Ctrl + Alt + F8** (rebindable or clearable), and check for new GitHub Releases right inside Settings with SHA-256 verification and in-place restart.

Settings are saved automatically to `%APPDATA%\CenterDot\config.json`.

## Build

Requires Windows, Rust 1.97+ (MSVC toolchain), Visual Studio C++ Build Tools, and the Windows SDK:

```powershell
cargo build -p center-dot --release --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

The binary is written to `target\release\center-dot.exe`. Releases are built for `x64` and `arm64` via [release.yml](.github/workflows/release.yml) with `build-std`.

### Workspace

- `src/` — Win32 layered overlay, settings UI, WinHTTP + Windows CNG updater, and `src/i18n/` locale tables.
- [`crates/fluent-ui`](crates/fluent-ui) — WinUI 3 controls and motion built on [NSH](https://nsh.dev).
- [`crates/fluent-tray`](crates/fluent-tray) — Standalone native Windows 11 `DesktopAcrylic` + `ThemeShadow` context menu (`Windows.UI.Composition` + Direct2D).

## License

[MIT](LICENSE)
