<p align="center">
  <img src="assets/center-dot.svg" width="96" height="96" alt="CenterDot" />
</p>

<h1 align="center">CenterDot</h1>

<p align="center">
  A click-through center marker for Windows 11.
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

---

## Screenshots

<table>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/crosshair-en.png" alt="Crosshair and live preview" /><br />
      <sub>Crosshair and live preview</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/custom-en.png" alt="Custom color picker" /><br />
      <sub>Custom color picker</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/monitor-en.png" alt="Display and pixel offsets" /><br />
      <sub>Display and pixel offsets</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/prefs-en.png" alt="Shortcuts and updates" /><br />
      <sub>Shortcuts and updates</sub>
    </td>
  </tr>
</table>

## Features

- **Custom crosshair.** Choose a dot, ring, cross, or ring with a dot. Drag a slider or type a value for size (1–20 px), opacity (10–100%), or outline (0–3 px). Press Enter to apply or Esc to cancel. Switch between actual size and 8× preview on light or dark backgrounds.
- **Custom colors.** Pick a preset or open the Windows Color dialog for the marker or outline. Use the spectrum or enter RGB values. Select **Add to Custom Colors** and then **OK** to save a swatch in the shared 16-color palette. **Esc** discards changes.
- **Pixel positioning.** Each slider covers ±256 physical pixels. Type up to ±9999 px on either axis for larger offsets. The thumb stays at the nearest end when the value exceeds the slider range. Positive values move right or down. Use **Recenter** to bring the marker back if it moves off the selected display.
- **Global shortcut.** Press **Ctrl + Alt + F8** to show or hide the marker. In **General**, record a different shortcut, clear it, or restore the default.
- **Windows 11 integration.** Mica settings, system accent colors, light and dark themes, and animations that respect Windows accessibility preferences. Launch at sign-in is optional.
- **Built-in updates.** Check for stable releases on GitHub at startup or on demand. **Update and restart** verifies the download size and SHA-256 checksum before replacing the executable.

## Download

Download [x64 for Intel or AMD](https://github.com/alexticker/center-dot/releases/latest/download/center-dot-x64.exe) or [ARM64 for Windows on Arm](https://github.com/alexticker/center-dot/releases/latest/download/center-dot-arm64.exe). Run the standalone executable. The [release page](https://github.com/alexticker/center-dot/releases/latest) includes SHA-256 checksums.

The settings window opens on first launch. To switch from Simplified Chinese to English, select **常规 → 语言 → English**. Closing Settings leaves the marker running. Click the tray icon to reopen Settings or right-click to toggle the marker or quit.

CenterDot uses a transparent topmost window. It works best on the desktop and in windowed or borderless apps. CenterDot does not read game data or inject code into other processes. Exclusive fullscreen can cover the marker. Check the rules of your game or platform before using an overlay.

## Build

Install Rust with the MSVC toolchain, Visual Studio C++ Build Tools, and the Windows SDK.

```powershell
cargo build --release --locked
cargo test --release --locked
cargo clippy --locked --all-targets -- -D warnings
```

The executable is written to `target\release\center-dot.exe`. The [release workflow](.github/workflows/release.yml) tests both architectures and uses the annotated version tag for release notes.

## Configuration

Settings are saved automatically to `%APPDATA%\CenterDot\config.json`. The current visibility and **Show on startup** are independent.

## License

[MIT](LICENSE)
