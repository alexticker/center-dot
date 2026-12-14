# Mica Core

[English](README.md) · 简体中文

Mica Core 提供 Windows UI 运行时和[无样式原语](src/primitives/mod.rs)。[Mica Fluent](../mica-fluent/README.zh-CN.md) 通过公开接口封装带样式的组件。CenterDot 和 [Gallery](../mica-gallery/src/main.rs) 分别依赖这两个包。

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

每个窗口持有一个 `WindowRuntime`。[帧调度](src/runtime/frame.rs)负责选择构建或重放路径，`WidgetContext` 仅在展示阶段借给控件。[控件声明](src/element/retained.rs)负责测量与订阅，[场景](src/rendering/scene/mod.rs)负责重放与裁剪。静态值和信号绑定共用 `Retained` 实现。静态交互控件也保留投影以处理悬停更新。纯装饰面板可以跳过场景缓存。

`frame_stats().path` 区分普通构建、局部重放、绑定更新时因几何或交互等原因触发的重建。`cached_commands` 是当前缓存的命令数量。显式调用 `invalidate`、`invalidate_node` 或 `invalidate_keys` 表示应用数据可能已经变化，即使同一帧还有信号更新，也会重新读取视图。[回归测试](tests/subtree_damage.rs)同时检查像素、焦点、裁剪和更新范围。

## 运行时能力

- [Control 和 Skin](src/primitives/mod.rs) 分别负责行为与无障碍、测量与绘制。Core 内置 Button、Link、ListRow、Toggle、Radio、Slider、Label 和 Progress 八种原语，自定义原语也使用同一协议。
- [Prop](src/reactive/prop.rs) 支持常量、信号、记忆化派生值和计算闭包。用 `map` 和 `zip` 组合独立依赖。交互叶用 `property`，装饰用 `decoration`。结构变化用 `watch` 或带键的 `observe`。
- [模板和具名插槽](src/element/template.rs) 允许内容借用模型数据。[Context](src/element/context.rs) 按类型查找最近的提供者，共享可变数据可传入信号。在组件工厂中注册 `on_mount` 和 `on_cleanup`。首次展示提交后才执行挂载回调，脱离宿主单独测量不会触发挂载。
- [Taffy](src/layout/engine.rs) 计算弹性布局和网格布局。用 `row().item(style, child)` 配置单个弹性项，用 `Element::taffy(style, children)` 声明 CSS Grid。显式 `Track` 网格保留独立的内容测量规则。
- [带键缓存](src/element/retained/cache.rs) 可复用拥有自身数据的保留式叶节点。模型和继承样式变化需传入新版本。调整顺序时仍需遍历并排列行。大列表使用 [ItemsRepeater](src/element/repeater.rs)，仅构建视口附近的行。
- [事件路由](src/input/events/mod.rs) 支持捕获、冒泡、命令映射、快捷键和局部焦点遍历。原生窗口和无窗口宿主共用分发逻辑。
- [动画](src/animation/mod.rs) 支持定时过渡、阻尼弹簧和循环关键帧。用 `Element::animated_prop` 绑定目标值，或用 `timeline` 声明时间轴。`TestHost::tick` 只推进需要更新的画面。[回归测试](tests/motion.rs) 覆盖中途反向、减少动画、裁剪和停帧。全窗失效或与即时绘制内容重叠时仍可能重新声明。
- [Resource](src/reactive/resource.rs) 在 UI 线程发布最新请求的结果。内置宿主自动接收完成通知。自定义宿主需设置任务唤醒回调，在 UI 线程派发完成结果。取消采用协作方式。

## 用信号驱动画面

下例用信号控制进度条宽度，单位为 DIP。动画中途改变目标值会保留弹簧的当前位置和速度。绘制时将宽度限制在布局分配的范围内，避免回弹时画到相邻控件上。

```rust
use mica_core::{draw::{fill_rect, rect_f}, prelude::*};

fn meter(value: Signal<f32>) -> Element<'static, u8> {
    Element::animated_prop(
        "meter", value, Transition::spring(Spring::new(3., 0.85)),
        |surface, area, width: f32| {
            let width = width.clamp(0., (area.right - area.left).max(0.));
            let bar = rect_f(area.left, area.top, width, area.bottom - area.top);
            fill_rect(surface.rt, bar, surface.pal.accent);
        },
    ).sized(160., 4.)
}
```

用所在窗口的运行时创建信号。有状态组件需要先确定挂载位置，才能测量其内容。通常交给父布局处理，自定义宿主可先调用 `prepare(ui)`。在宿主外单独测量过的声明仅供检查，挂载时需创建新声明。

## 验证增量更新

```powershell
cargo test -p mica-core --locked
cargo tree -p mica-core --depth 1
```

[外部自定义控件测试](tests/custom_elements.rs)只使用公开接口。[增量列表测试](src/rendering/tests.rs)同时验证单行更新和行高变化后的重新布局。[渲染缓存](src/rendering/scene/mod.rs)按绘制顺序记录不同布局中的控件，保留样式、裁剪范围和输入索引。如果脏区与只能执行一次的绘制回调重叠，宿主会重新构建视图。[组合测试](../mica-fluent/tests/composition.rs)对比了增量更新和完整帧，详见[性能记录](../mica-fluent/PERFORMANCE.md)。
