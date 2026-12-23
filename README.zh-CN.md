<p align="center">
  <img src="assets/center-dot.svg" width="84" height="84" alt="CenterDot" />
</p>

<h1 align="center">CenterDot</h1>

<p align="center">
  Windows 11 上的屏幕准星小工具，置顶显示、鼠标穿透。
</p>

<p align="center">
  <a href="README.md">English</a> · <strong>简体中文</strong>
</p>

<p align="center">
  <a href="https://github.com/alexticker/center-dot/releases/latest">下载</a> ·
  <a href="#界面预览">界面预览</a> ·
  <a href="#功能">功能</a> ·
  <a href="#从源码构建">构建</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/crosshair-dark-zh.png" />
    <img src="assets/screenshots/crosshair-zh.png" alt="CenterDot 准星设置与实时预览" width="820" />
  </picture>
</p>

---

## 下载

直接下对应架构的 exe，双击就能跑：

- [Windows x64（Intel / AMD）](https://github.com/alexticker/center-dot/releases/latest/download/center-dot-x64.exe)
- [Windows ARM64](https://github.com/alexticker/center-dot/releases/latest/download/center-dot-arm64.exe)

关掉设置窗口后，程序会缩到右下角托盘继续运行——左键点托盘图标重新打开设置，右键呼出托盘菜单，也可以随时按 **Ctrl + Alt + F8** 开关准星。

准星是一个独立的透明置顶窗口，不读游戏内存，也不会注入其他进程。桌面、窗口化和无边框全屏下都能正常显示；如果游戏开了独占全屏看不到准星，在游戏画面设置里切到无边框全屏即可。

## 界面预览

<table>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/presets-zh.png" alt="准星预设" /><br />
      <sub>预设</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/display-zh.png" alt="显示器与像素偏移" /><br />
      <sub>显示器与像素偏移</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/general-zh.png" alt="常规设置" /><br />
      <sub>常规设置</sub>
    </td>
    <td align="center" width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/crosshair-zh.png" />
        <img src="assets/screenshots/crosshair-dark-zh.png" alt="浅色与深色主题" />
      </picture><br />
      <sub>浅色 / 深色主题</sub>
    </td>
  </tr>
</table>

## 功能

- **准星样式与实时预览**：支持圆点、空心圆、十字（可分别调节臂长、线宽、中心间隙、T 形和中心点）与圆环加点，可调颜色、不透明度和描边。顶部预览区常驻显示，支持深色 / 浅色 / 格纹背景和 1× / 2× / 4× 放大查看。
- **预设**：内置几套常用准星，也可以把当前样式存成自己的预设，随时切换、重命名或删除，不会改掉显示器、偏移和快捷键设置。
- **多显示器与像素微调**：下拉选择目标屏幕，可以在示意屏里直接拖动，也可以用滑条或输入框按像素精确偏移，一键重新居中。
- **原生 Win11 界面**：Mica 云母背景、WinUI 3 控件和动效，支持浅色 / 深色 / 跟随系统与开机自启；托盘右键菜单采用像素级对齐 WinUI 3 的 `DesktopAcrylic` + `ThemeShadow` 材质，支持完整键盘与 UI Automation 交互。
- **快捷键与更新**：默认 **Ctrl + Alt + F8** 切换准星显隐，支持重新录制或清除；设置页内可直接检查 GitHub Releases 新版本，核对 SHA-256 后原地更新并重启。

配置保存在 `%APPDATA%\CenterDot\config.json`，修改会自动生效。

## 从源码构建

需要 Windows、Rust 1.97+（MSVC 工具链）、Visual Studio C++ 构建工具和 Windows SDK：

```powershell
cargo build -p center-dot --release --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

产物输出在 `target\release\center-dot.exe`。正式发版通过 [release.yml](.github/workflows/release.yml) 配合 `build-std` 编译 `x64` 和 `arm64` 版本。

### 目录结构

- `src/`：Win32 分层准星悬浮窗、设置界面、WinHTTP + Windows CNG 更新器，以及 `src/i18n/` 多语言文案表。
- [`crates/fluent-ui`](crates/fluent-ui)：基于 [NSH](https://nsh.dev) 实现的 WinUI 3 组件与动效。
- [`crates/fluent-tray`](crates/fluent-tray)：独立的 Windows 11 原生 `DesktopAcrylic` + `ThemeShadow` 托盘右键菜单（`Windows.UI.Composition` + Direct2D）。

## 许可证

[MIT](LICENSE)
