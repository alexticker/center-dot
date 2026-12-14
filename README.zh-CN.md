<p align="center">
  <img src="assets/center-dot.svg" width="96" height="96" alt="CenterDot" />
</p>

<h1 align="center">CenterDot</h1>

<p align="center">
  在 Windows 11 显示器中心放置一个可调节、鼠标可穿透的标记。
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

首次启动时，准星默认为直径 4 px 的绿色圆点，带 1 px 黑色描边，不透明度为 100%。点击「恢复默认」可还原此外观，已保存的预设不受影响。

- **静态十字**。选择「十字」后，可调整单臂长度（1–24 px）、线宽（1–8 px）和中心间隙（0–32 px）。间隙指两条相对短线内端之间的总距离，不含描边。开启「T 形」可隐藏上臂。中心点（直径 1–12 px）可以跟随主色或单独选色。
- **外观调整**。圆点、空心圆和圆环加点可调整尺寸（1–20 px）。所有样式都支持调整不透明度（10%–100%），也可开启描边（1–3 px）。滚动设置时预览区固定在顶部，可切换深浅背景、实际尺寸和最高 8 倍放大。
- **准星预设**。可直接应用内置样式，或将当前外观保存为预设。在「预设」页可重命名或删除自定义预设。调整当前准星不会改动已保存的预设，切换预设也不会改变显示器、偏移和快捷键。
- **自定义颜色**。可选预设色，或打开独立的 Windows「颜色」窗口，用色谱或 RGB 数值设置准星和描边颜色。点击「添加到自定义颜色」再点「确定」即可保存色块。准星和描边共用 16 个自定义色位。按 Esc 放弃本次修改。
- **像素定位**。选择目标显示器，拖动滑条或输入正负整数，分别调整水平和垂直偏移。滑条范围为 ±256 个物理像素，输入框可填 ±9999。超出滑条范围时，滑块停在端点，实际偏移以输入值为准。正值向右或向下移动。准星移出目标屏幕时，单击「重新居中」将两项归零。
- **全局快捷键**。按 **Ctrl + Alt + F8** 显示或隐藏准星。在「常规」中可重新录制、清除或恢复默认快捷键。
- **Windows 11 集成**。设置窗口采用云母背景，支持系统主题色、深浅主题和开机自启。界面动画跟随 Windows 动画效果设置。
- **无障碍支持**。设置窗口和托盘菜单通过 Windows UI Automation 向屏幕阅读器和自动化工具提供控件信息。按 **Tab** 或 **Shift + Tab** 切换焦点，用方向键调整滑块。
- **应用内更新**。支持启动时或手动检查 GitHub 正式版本。选择「更新并重启」后，程序会先校验文件大小和 SHA-256，再替换可执行文件。

## 下载

下载 [x64 版（Intel 或 AMD）](https://github.com/alexticker/center-dot/releases/latest/download/center-dot-x64.exe) 或 [ARM64 版（Windows on Arm）](https://github.com/alexticker/center-dot/releases/latest/download/center-dot-arm64.exe)，双击即可运行。[发布页](https://github.com/alexticker/center-dot/releases/latest) 提供 SHA-256 校验值。

首次运行会打开设置窗口。关闭窗口后，程序会留在托盘。单击托盘图标可重新打开设置，右键单击可切换准星显隐或退出。

CenterDot 使用独立的透明置顶窗口，不读取游戏数据、不注入进程。适用于桌面、窗口化和无边框全屏，独占全屏可能遮挡准星。使用前请确认游戏或平台允许第三方悬浮窗。

## 从源码构建

在 Windows 上准备 Rust MSVC 工具链、Visual Studio C++ 构建工具和 Windows SDK。

```powershell
cargo build --release --locked
cargo test --release --locked
cargo clippy --locked --all-targets -- -D warnings
```

构建产物为 `target\release\center-dot.exe`。[发布流程](.github/workflows/release.yml) 会测试两种架构，并使用版本标签的附注作为发布说明。

CenterDot 的设置窗口使用 [Mica Fluent 组件库](crates/mica-fluent/README.zh-CN.md)，底层由 [Mica Core](crates/mica-core/README.zh-CN.md) 驱动。运行 `cargo run -p mica-gallery` 可查看组件示例并测试渲染性能。

## 配置

设置自动保存到 `%APPDATA%\CenterDot\config.json`。当前显隐状态与「启动时显示准星」分别控制。

## 许可证

[MIT](LICENSE)
