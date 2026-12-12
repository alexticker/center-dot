# CenterDot

CenterDot 在选定显示器的物理中心显示一个可调节的标记。它使用 Rust 和 windows-rs 开发，面向 Windows 11，单文件运行。

![CenterDot 准星设置](assets/settings.png)

## 使用

首次打开 `center-dot.exe` 会显示设置窗口，默认准星是直径 4 像素的亮绿圆点，外加 1 像素黑色描边。关闭设置窗口后，程序留在通知区域。再次运行同一个程序可以找回设置窗口。

| 操作 | 效果 |
| --- | --- |
| Ctrl + Alt + F8 | 切换准星显隐 |
| 左键单击托盘图标 | 打开设置 |
| 右键单击托盘图标 | 显示或隐藏准星、打开设置、退出 |
| 单击预览右上角 | 切换深浅背景 |
| 单击预览右下角 | 在实际像素和放大预览之间切换 |
| Tab、方向键、空格、Esc | 切换焦点、微调滑块、激活控件、关闭设置 |

**准星**支持圆点、空心圆、十字和圆环加点。尺寸范围为 1–20 px，不透明度为 10%–100%，描边为 0–3 px。单击描边色块可选色，将粗细调到 0 即可关闭描边。小尺寸下圆环的空隙可能被描边填满，可增大尺寸或减小描边。

**显示器**可切换目标屏幕。水平和垂直偏移各支持 ±100 个物理像素。单击「重新居中」将两项偏移归零。定位基于整块显示器，包含任务栏区域。

**常规**可修改显隐快捷键、开机启动、启动时是否显示准星、主题和语言。若快捷键被占用，可换用 F1–F11 或 Ctrl / Alt 配合字母或数字。开机启动默认关闭。

设置自动保存到 `%APPDATA%\CenterDot\config.json`。当前显隐状态与下次启动时的显示选项互相独立。

## 检查更新

在「常规」中选择「检查更新」，或保留默认开启的「启动时检查更新」。应用会向 GitHub 查询 [CenterDot 正式版本](https://github.com/alexticker/center-dot/releases)，跳过预发布版。未发布首个正式版本时会看到「暂无正式版本」。

选择「更新并重启」后，应用会下载与当前架构匹配的文件，核对文件大小和 SHA-256。校验失败会中止更新。新程序无法启动时，应用会尝试恢复原文件。更新需要程序所在目录的写入权限。

![常规与更新](assets/general.png)

## 兼容性

准星是独立的透明置顶窗口，允许鼠标穿透，不读取游戏数据、不注入进程、不截取屏幕。桌面、窗口化和无边框全屏是主要使用场景。独占全屏或其他置顶窗口可能遮挡准星。请先确认所用竞技平台的规则允许第三方悬浮显示。

## 构建

在 Windows 上准备 Rust MSVC 工具链、Visual Studio C++ 构建工具和 Windows SDK。

```powershell
cargo build --release --locked
cargo test --release --locked
cargo clippy --locked --all-targets -- -D warnings
```

输出为 `target\release\center-dot.exe`。构建脚本从 [SVG 图标](assets/center-dot.svg) 生成不同缩放比例和明暗主题需要的图标，再通过 `winresource` 嵌入程序。

## 发布

推送与 `Cargo.toml` 版本一致的稳定版标签（如 `v0.1.0`）会触发 [发布流程](.github/workflows/release.yml)。两种架构都通过测试和构建后，工作流才会把 `center-dot-x64.exe`、`center-dot-arm64.exe` 和 `SHA256SUMS.txt` 发布到 GitHub Releases。

## 许可

[MIT](LICENSE)
