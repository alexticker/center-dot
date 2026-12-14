# Mica Core

[English](README.md) · 简体中文

`mica-core` 是面向 Windows 的 Rust 声明式 UI 引擎。[Mica Fluent](../mica-fluent/README.zh-CN.md) 通过公开接口实现组件和主题。CenterDot 和 [Gallery](../mica-gallery/src/main.rs) 只需依赖 `mica-fluent` 即可使用这两层能力。

## 源码分工

两个库的 `src/` 根目录都只放 `lib.rs`。按职责建立模块目录，入口放在目录内的 `mod.rs`，叶子模块直接用同目录下的 `.rs` 文件。

| 目录 | 职责 |
|---|---|
| [element](src/element/mod.rs) 和 [layout](src/layout/mod.rs) | 声明、子项组合、虚拟集合，以及按约束测量和排列的算法 |
| [runtime](src/runtime/mod.rs) 和 [reactive](src/reactive/mod.rs) | 窗口上下文、节点身份、帧统计、动画、订阅与清理 |
| [input](src/input/mod.rs) 和 [accessibility](src/accessibility/mod.rs) | 事件路由、交互状态和无障碍语义。键盘和 UIA 共用[范围计算](src/input/range.rs) |
| [text](src/text/mod.rs) | 文本、数字和搜索编辑模型，以及命中测试、选区和无障碍共用的 DirectWrite 几何计算 |
| [rendering](src/rendering/mod.rs) 和 [draw](src/draw/mod.rs) | 可独立更新的控件协议、脏区、Direct2D 绘制、缓存与呈现 |
| [style](src/style/mod.rs)、[platform](src/platform/mod.rs) 和 [testing](src/testing/mod.rs) | 局部资源、Windows 服务和无窗口宿主 |

引擎使用 Windows 绑定、Unicode 分词库，以及管理组件状态与帧内借用关系的 `ouroboros`。控件库提供交互区域和视觉参数，应用决定页面边距。原生窗口和测试宿主默认都使用整个客户区。可在声明中用 `inset` 分配内容空间，自定义宿主也可用 `Frame::margins` 指定左右边距。

## 组件开发

用 [row、column 和 IntoElement](src/element/builders.rs) 组合视图。子项加入容器时转换为统一的 [Element](src/element/mod.rs)，声明可以在当前帧内借用应用数据。带键组件的[局部状态和订阅](src/element/component.rs)会在卸载、换键或状态类型变化时释放。

| 需求 | 接口 |
|---|---|
| 可重放的装饰图形或需要借用数据的单帧绘图 | `Element::visual` 或 `Element::canvas` |
| 无需订阅的标准控件 | `Element::retained(action, value)` |
| 需要测量和输入的单个控件 | `Element::custom` |
| 自定义容器和子项位置 | `Element::custom_panel` |
| 保留子项测量与定位的包装器 | `Element::wrap_child`、`Element::scope` |
| 嵌套控件或浮层 | `Element::control`、`WidgetContext`、`input::Behavior` |
| 绑定信号并独立更新单个无障碍节点 | [`Element::bound`、`rendering::Retained`](src/rendering/mod.rs) |
| 自定义窗口或渲染目标 | `window::run_with` 和 `Appearance`，或 `Frame::show` |

组件库提供交互区域的尺寸。例如，滑块用同一个 `SliderGeometry` 计算滑块位置和指针输入对应的数值。窗口宿主负责 Win32 消息、DirectWrite、Direct2D、输入法和 UI Automation。应用可以为同一会话中的窗口统一设置调色板和提示浮层的绘制方式。

`wrap_child` 可以自定义子项的测量和定位。`scope` 直接沿用子项的测量与定位。滚动条等需要重复绘制的装饰可用 `WidgetContext::retained_paint`。自定义宿主若在展示前手动测量子项，应先调用 `child.prepare(ui)` 取得挂载状态。脱离宿主单独测量时会创建新的作用域。

## 布局与帧调度

`row()` 和 `column()` 使用同一套[对齐与间距规则](src/layout/flow.rs)。`align(Align::Center)` 控制交叉轴，`justify(Justify::SpaceBetween)` 将剩余空间分给可见子项之间的间隙。单个元素可以用 `align(Align::End, Align::Center)` 在分配的空间内右对齐并垂直居中。布局查询、绘制和命中测试共用排好的矩形。

每个窗口持有一个 `WindowRuntime`。[帧调度](src/runtime/frame.rs)负责选择构建或重放路径，`WidgetContext` 仅在展示阶段借给控件。[控件声明](src/element/retained.rs)负责测量与订阅，[场景](src/rendering/scene/mod.rs)负责重放与裁剪。静态值和信号绑定共用 `Retained` 实现。纯静态面板无需保存重放命令。

`frame_stats().path` 区分普通构建、局部重放、绑定更新时因几何或交互等原因触发的重建。`cached_commands` 是当前缓存的命令数量。显式调用 `invalidate`、`invalidate_node` 或 `invalidate_keys` 表示应用数据可能已经变化，即使同一帧还有信号更新，也会重新读取视图。[回归测试](tests/subtree_damage.rs)同时检查像素、焦点、裁剪和更新范围。

## 验证增量更新

```powershell
cargo test -p mica-core --locked
cargo tree -p mica-core --depth 1
```

[外部自定义控件测试](tests/custom_elements.rs)只使用公开接口。[增量列表测试](src/rendering/tests.rs)同时验证单行更新和行高变化后的重新布局。[渲染缓存](src/rendering/scene/mod.rs)按绘制顺序记录不同布局中的控件，保留样式、裁剪范围和输入索引。如果脏区与只能执行一次的绘制回调重叠，宿主会重新构建视图。[组合测试](../mica-fluent/tests/composition.rs)对比了增量更新和完整帧，详见[性能记录](../mica-fluent/PERFORMANCE.md)。
