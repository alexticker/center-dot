<p align="center">
  <img src="assets/center-dot.svg" width="96" height="96" alt="CenterDot" />
</p>

<h1 align="center">CenterDot</h1>

<p align="center">
  在 Windows 11 显示器中心放置一个可调节、鼠标可穿透的准星标记。
</p>

<p align="center">
  <a href="README.md">English</a> · <strong>简体中文</strong>
</p>

<p align="center">
  <a href="https://github.com/alexticker/center-dot/releases/latest">下载</a> ·
  <a href="#界面预览">界面预览</a> ·
  <a href="#主要功能">主要功能</a> ·
  <a href="#从源码构建">从源码构建</a>
</p>

---

## 界面预览

<table>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/crosshair-zh.png" alt="准星与实时预览" /><br />
      <sub>准星与实时预览</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/controls-zh.png" alt="中心点与描边设置" /><br />
      <sub>中心点与描边</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/presets-zh.png" alt="自定义准星和内置预设" /><br />
      <sub>准星预设</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/custom-zh.png" alt="自定义颜色" /><br />
      <sub>自定义颜色</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/monitor-zh.png" alt="显示器与像素偏移" /><br />
      <sub>显示器与像素偏移</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/prefs-zh.png" alt="快捷键与更新" /><br />
      <sub>快捷键与更新</sub>
    </td>
  </tr>
</table>

## 主要功能

首次启动时，准星默认为直径 4 px 的绿色圆点，带 1 px 黑色描边，不透明度 100%。点击「恢复默认」可还原此外观，已保存的预设不受影响。

- **静态十字**。选择「十字」后，可调整单臂长度（1–48 px）、线宽（1–10 px）和中心间隙（0–48 px）。间隙指两条相对短线内端之间的总距离（不含描边）。开启「T 形」可隐藏上臂；中心点（直径 1–16 px）可跟随主色或单独选色。
- **外观与实时预览**。圆点、空心圆和圆环加点支持调整尺寸（1–48 px），所有样式支持不透明度（10%–100%）和可选描边（1–10 px）。滚动设置时预览区固定在顶部，支持切换 **深色 / 浅色 / 格纹** 背景及 **1× / 2× / 4×** 缩放。
- **准星预设**。可直接应用内置预设，或将当前外观命名保存。在「预设」页可重命名或删除自定义预设；调整当前准星不会改动已保存的预设，切换预设也不会影响显示器、偏移和快捷键设置。
- **WinUI 3 颜色选择器**。可直接点击预设色块，或打开内置的 WinUI 3 `ColorPicker` 弹窗自定义主色、中心点色和描边色，支持色谱选色、明度滑条、十六进制色值以及可展开的 RGB / HSV 通道微调。
- **多显示器与像素定位**。在「显示器」页通过下拉框切换目标显示器并在实时示意图上预览位置。水平和垂直偏移滑条会自动适配当前显示器尺寸，输入框支持正负整数（最高 ±9999 px，正值向右或向下）。单击「重新居中」可一键归零。
- **全局快捷键**。默认按 **Ctrl + Alt + F8** 切换准星显隐，在「常规」页可重新录制、清除或恢复默认快捷键。
- **Windows 11 集成**。原生云母（Mica）背景、WinUI 3 控件与流畅动效，支持跟随系统/浅色/深色主题和开机自动启动，动画尊重 Windows 减弱动态效果设置。
- **无障碍与键盘操作**。完整支持键盘导航（**Tab** / **Shift + Tab** 切换焦点、方向键调节滑条、**Esc** 关闭弹窗）、WinUI 3 双层焦点外框和 Windows UI Automation 语义标签。
- **应用内更新（`nsh-updater`）**。支持启动时或手动通过 GitHub Releases 的 `latest.json` 检查正式版本（无需调用 GitHub API、不受限流影响）。选择「更新并重启」后，使用 `nsh-updater` 校验文件大小与 SHA-256，安全原子替换可执行文件并经由 `nsh` 平滑重启。

## 下载

下载 [x64 版（Intel 或 AMD）](https://github.com/alexticker/center-dot/releases/latest/download/center-dot-x64.exe) 或 [ARM64 版（Windows on Arm）](https://github.com/alexticker/center-dot/releases/latest/download/center-dot-arm64.exe)，绿色单文件双击即可运行。[发布页](https://github.com/alexticker/center-dot/releases/latest) 同时提供 `SHA256SUMS.txt` 与 `latest.json`。

首次运行会打开设置窗口。关闭窗口后程序常驻托盘：单击托盘图标重新打开设置，右键单击可切换准星显隐或退出。

CenterDot 使用独立的透明置顶窗口，不读取游戏数据、不注入其他进程。适用于桌面、窗口化和无边框全屏，独占全屏可能遮挡准星。使用前请确认目标游戏或平台允许第三方悬浮窗。

## 从源码构建

在 Windows 上安装 Rust 1.97+（MSVC 工具链）、Visual Studio C++ 构建工具和 Windows SDK。

```powershell
cargo build -p center-dot --release --locked
cargo test -p center-dot -p fluent-ui --release --locked
cargo clippy -p center-dot -p fluent-ui --locked --all-targets -- -D warnings
```

构建产物为 `target\release\center-dot.exe`。[发布流程](.github/workflows/release.yml) 会自动测试并构建 `x64` / `arm64` 两个架构，生成 `SHA256SUMS.txt` 与 `latest.json`，并使用版本标签附注作为发布说明。

### 技术架构

- **设置界面**：纯 Rust 基于 [Native Shell (NSH)](https://nsh.dev)（`nsh-core`、`nsh-base`、`nsh-platform-windows`）及自研 WinUI 3 组件库 [`crates/fluent-ui`](crates/fluent-ui)（Direct2D / DirectWrite 控件、云母背景、Fluent 动效）构建。
- **准星悬浮层**：采用原生 Win32 / GDI 分层窗口（`WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOPMOST`）渲染，并与实时预览共享单份缓存位图。
- **自动更新**：基于 `nsh-updater`（`latest.json` 清单校验 + 流式 SHA-256 下载验证）与 `nsh` 进程重启机制实现。

## 配置

设置会自动防抖保存到 `%APPDATA%\CenterDot\config.json`。当前准星显隐状态与「启动时显示准星」相互独立。

## 许可证

[MIT](LICENSE)
