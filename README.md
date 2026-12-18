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
      <img src="assets/screenshots/controls-en.png" alt="Center dot and outline controls" /><br />
      <sub>Center dot and outline</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/presets-en.png" alt="Saved crosshairs and built-in presets" /><br />
      <sub>Crosshair presets</sub>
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

On first launch, the marker is a 4 px green dot with a 1 px black outline at full opacity. **Reset style** restores this appearance without changing your saved presets.

- **Static crosshair.** Choose **Cross** to adjust arm length (1–48 px), thickness (1–10 px), and center gap (0–48 px). The gap spans the full distance between opposite arms before outlining. Turn on **T shape** to hide the top arm. Add a center dot (1–16 px) in a separate color or match the crosshair.
- **Appearance & live preview.** Dot, ring, and ring with a dot use a single size (1–48 px). All shapes support opacity (10–100%) and an optional outline (1–10 px). The live preview stays pinned at the top as you scroll, with **Dark / Light / Checker** backdrops and **1× / 2× / 4×** zoom.
- **Presets.** Apply a built-in design or save the current appearance with a name. Rename or delete saved presets on the **Presets** page. Each preset keeps an independent snapshot of the appearance without altering your display, offsets, or shortcut.
- **WinUI 3 ColorPicker.** Pick a quick swatch or open the built-in WinUI 3 **ColorPicker** dialog for the marker, center dot, or outline — with a hue/saturation spectrum, value slider, hex input, and expandable RGB/HSV channel editors.
- **Multi-monitor & pixel positioning.** Pick any connected display from the dropdown and inspect its position in the live display preview. Offset sliders adapt to the selected display's dimensions, and direct numeric input supports up to ±9999 px on either axis. Positive values move right or down. Use **Recenter** to reset both axes to zero.
- **Global shortcut.** Press **Ctrl + Alt + F8** to show or hide the marker. In **General**, record a different shortcut, clear it, or restore the default.
- **Windows 11 integration.** Native Mica backdrop, WinUI 3 controls and motion, light/dark/system themes, and optional launch at sign-in. Animations respect Windows Reduce Motion settings.
- **Accessibility.** Full keyboard navigation (**Tab** / **Shift + Tab**, arrow keys on sliders, **Esc** to close dialogs) with WinUI 3 dual-stroke focus rings and Windows UI Automation labels.
- **Built-in updates (`nsh-updater`).** Checks GitHub Releases via `latest.json` (no API rate limit, stable releases only) at startup or on demand. **Update & restart** verifies exact byte size and SHA-256 via `nsh-updater`, atomically swaps the executable, and performs a clean restart via `nsh`.

## Download

Download [x64 for Intel or AMD](https://github.com/alexticker/center-dot/releases/latest/download/center-dot-x64.exe) or [ARM64 for Windows on Arm](https://github.com/alexticker/center-dot/releases/latest/download/center-dot-arm64.exe). Run the standalone executable. The [release page](https://github.com/alexticker/center-dot/releases/latest) includes SHA-256 checksums and `latest.json`.

The settings window opens on first launch. To switch from Simplified Chinese to English, select **常规 → 语言 → English**. Closing Settings leaves the marker running in the tray. Click the tray icon to reopen Settings, or right-click to toggle the marker or quit.

CenterDot uses a transparent, click-through topmost window. It works best on the desktop and in windowed or borderless apps. CenterDot does not read game data or inject code into other processes. Exclusive fullscreen can cover the marker. Check the rules of your game or platform before using an overlay.

## Build

Install Rust 1.97+ with the MSVC toolchain, Visual Studio C++ Build Tools, and the Windows SDK.

```powershell
cargo build -p center-dot --release --locked
cargo test -p center-dot -p fluent-ui --release --locked
cargo clippy -p center-dot -p fluent-ui --locked --all-targets -- -D warnings
```

The standalone executable is written to `target\release\center-dot.exe`. The [release workflow](.github/workflows/release.yml) tests and builds both `x64` and `arm64`, publishes `SHA256SUMS.txt` and `latest.json`, and uses the annotated tag message for release notes.

### Architecture

- **Settings UI**: Built in pure Rust on [Native Shell (NSH)](https://nsh.dev) (`nsh-core`, `nsh-base`, `nsh-platform-windows`) with the custom WinUI 3 component crate [`crates/fluent-ui`](crates/fluent-ui) (Direct2D/DirectWrite controls, Mica backdrop, Fluent animations).
- **Crosshair overlay**: Rendered via a native Win32/GDI layered window (`WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOPMOST`) sharing a single memoized RGBA bitmap with the live preview.
- **Updater**: Powered by `nsh-updater` (`latest.json` manifest verification + streaming SHA-256 download check) and `nsh` process restart.

## Configuration

Settings are saved automatically (debounced) to `%APPDATA%\CenterDot\config.json`. Current overlay visibility and **Show on startup** are tracked independently.

## License

[MIT](LICENSE)
