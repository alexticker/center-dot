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

- **Static crosshair.** Choose **Cross** to adjust arm length (1–24 px), thickness (1–8 px), and center gap (0–32 px). The gap spans the full distance between opposite arms before outlining. Turn on **T shape** to hide the top arm. Add a center dot (1–12 px) in a separate color or match the crosshair.
- **Appearance.** Dot, ring, and ring with a dot use a single size (1–20 px). All shapes support opacity (10–100%) and an optional outline (1–3 px). The preview stays visible as you scroll. Switch between actual size and up to 8× zoom on a light or dark background.
- **Presets.** Apply a built-in design or save the current appearance with a name. Rename or delete saved presets on the **Presets** page. Each preset keeps its own copy of the appearance. Switching presets preserves your display, offsets, and shortcut.
- **Custom colors.** Pick a preset or open the Windows Color dialog for the marker or outline. Use the spectrum or enter RGB values. Select **Add to Custom Colors** and then **OK** to save a swatch in the shared 16-color palette. **Esc** discards changes.
- **Pixel positioning.** Each slider covers ±256 physical pixels. Type up to ±9999 px on either axis for larger offsets. The thumb stays at the nearest end when the value exceeds the slider range. Positive values move right or down. Use **Recenter** to bring the marker back if it moves off the selected display.
- **Global shortcut.** Press **Ctrl + Alt + F8** to show or hide the marker. In **General**, record a different shortcut, clear it, or restore the default.
- **Windows 11 integration.** Mica settings, system accent colors, light and dark themes, and animations that respect Windows accessibility preferences. Launch at sign-in is optional.
- **Accessibility.** Windows UI Automation exposes settings and tray menu controls to screen readers and automation tools. Use **Tab** or **Shift + Tab** to move between controls and the arrow keys to adjust sliders.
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

CenterDot uses [Mica Fluent](crates/mica-fluent/README.md), built on the [Mica Core runtime](crates/mica-core/README.md). Run `cargo run -p mica-gallery` to explore the controls and performance probes.

## Configuration

Settings are saved automatically to `%APPDATA%\CenterDot\config.json`. The current visibility and **Show on startup** are independent.

## License

[MIT](LICENSE)
