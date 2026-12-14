# Mica Core

[English](README.md) · 简体中文

`mica-core` 是面向 Windows 的 Rust 声明式 UI 引擎。[Mica Fluent](../mica-fluent/README.zh-CN.md) 通过公开接口实现组件和主题。CenterDot 和 [Gallery](../mica-gallery/src/main.rs) 只需依赖 `mica-fluent` 即可使用这两层能力。

## 组件开发

用 [row、column 和 IntoElement](src/element/builders.rs) 组合视图。子项加入容器时转换为统一的 [Element](src/element/mod.rs)，声明可以在当前帧内借用应用数据。带键组件的[局部状态和订阅](src/element/custom.rs)会在卸载、换键或状态类型变化时释放。

| 需求 | 接口 |
|---|---|
| 只绘制内容 | `Element::canvas` |
| 需要测量和输入的单个控件 | `Element::custom` |
| 自定义容器和子项位置 | `Element::custom_panel` |
| 嵌套控件或浮层 | `Element::with_content`、`WidgetContext`、`input::Behavior` |
| 绑定信号并独立更新单个无障碍节点 | [`Element::bound`、`rendering::Retained`](src/rendering/mod.rs) |
| 自定义窗口或渲染目标 | `window::run_with` 和 `Appearance`，或 `Frame::show` |

组件库提供交互区域的尺寸。例如，滑块用同一个 `SliderGeometry` 计算滑块位置和指针输入对应的数值。窗口宿主负责 Win32 消息、DirectWrite、Direct2D、输入法和 UI Automation。应用可以为同一会话中的窗口统一设置调色板和提示浮层的绘制方式。

## 验证增量更新

```powershell
cargo test -p mica-core --locked
cargo tree -p mica-core --depth 1
```

[外部自定义控件测试](tests/custom_elements.rs)只使用公开接口。[增量列表测试](src/rendering/tests.rs)同时验证单行更新和行高变化后的重新布局。当前仅由绑定叶节点组成的根纵向列表可以跳过整棵树的构建。混合布局仍可能重新构建，详见[性能记录](../mica-fluent/PERFORMANCE.md)。
