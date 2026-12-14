# Mica Fluent

[English](README.md) · 简体中文

[`mica-fluent`](src/lib.rs) 为 Windows 桌面应用提供 Fluent 控件、主题和设计参数。[`mica-core`](../mica-core/src/lib.rs) 负责布局、响应式状态、Direct2D、DirectWrite 和 Windows UI Automation（UIA）。应用只需依赖 `mica-fluent`，通过一棵 [`Element`](../mica-core/src/element/mod.rs) 树声明整个窗口。

## 源码分工

目录沿用 [Core 的组织方式](../mica-core/README.zh-CN.md#源码分工)。`src/` 根目录只放 `lib.rs`，有子模块的目录用 `mod.rs` 作入口。

| 入口 | 职责 |
|---|---|
| [widget](src/widget/mod.rs) | 对外的声明式构建器、属性绑定和页面组合，统一返回 `Element` 或 `IntoElement` |
| [controls](src/controls/mod.rs) | 具体组件的测量、交互、语义和组合逻辑 |
| [paint](src/paint/mod.rs) | 复用绘制方法，同一外观供静态控件与绑定控件使用 |
| [theme](src/theme/mod.rs) | Fluent 配色、设计参数及随文字缩放变化的尺寸 |
| [host](src/host/mod.rs) | 为[原生窗口](src/host/window.rs)、弹出菜单和[无窗口测试](src/host/testing.rs)提供 Fluent 默认资源 |

新增组件时，先用引擎的公开协议实现控件，再从 `widget` 提供声明入口。只有可以脱离 Fluent 复用的机制才进入 [Mica Core](../mica-core/README.zh-CN.md)。[Gallery](../mica-gallery/src/main.rs) 是独立应用，和 CenterDot 一样只依赖组件库。

## 运行 Gallery

在装有 Rust 和 MSVC 构建工具的 Windows 桌面上，从工作区根目录运行以下命令。

```powershell
cargo run -p mica-gallery
```

[Gallery](../mica-gallery/src/main.rs) 的首页分为 **Featured**、**Recent** 和 **Favorites**。点击预览卡片进入交互示例，展开 **Source code** 查看和复制 Rust 代码。**All controls** 和五个分类都支持网格与列表切换。详情页标题中的分类可以点击返回。

**Examples** 中的 **Input form**、**Color picker** 和 [Lists and feedback](../mica-gallery/src/components/view.rs) 展示了多个控件的组合用法。**Performance** 和 **Settings** 固定在侧栏底部。

- 按 Ctrl+K 或 Ctrl+F 搜索名称、描述和分类。用 ↑ 和 ↓ 选择结果，Enter 打开，Esc 退出搜索。Alt+← 返回上一页并恢复滚动位置。
- 点击星标将控件加入收藏。首页还会列出最近打开的九个控件。两份列表保存在 `%LOCALAPPDATA%\FluentUiGallery\library.txt`。
- 新增示例时，在[目录](../mica-gallery/src/samples/catalog.rs)登记控件信息和 Rust 代码，在[预览](../mica-gallery/src/samples/preview.rs)中绘制控件，并在 [Demo](../mica-gallery/src/samples.rs) 中处理交互。

常规测试不会打开窗口。需要边用电脑边跑 [Gallery 测试](../mica-gallery/tests/gallery-isolated.ps1)时，在未锁屏的 Windows 会话中使用 PowerShell 7.4 或更高版本。脚本把 UI 自动化进程和 Gallery 放到同一个独立 Win32 桌面，核对两个线程所属的桌面后才开始操作。输入桌面一旦切换，脚本会停止测试。收藏和历史记录保存在临时目录中。

```powershell
cargo test -p mica-core -p mica-fluent
cargo test -p mica-gallery
cargo build --release --locked -p mica-gallery
pwsh -File crates/mica-gallery/tests/gallery-isolated.ps1 -Binary target/release/mica-gallery.exe -AllSamples
```

脚本验证键盘焦点，并向测试窗口直接发送拖动滑块的消息，检查鼠标捕获和释放。`-AllSamples` 还会逐页打开控件、展开代码并验证返回操作。脚本会统计当前桌面的前台窗口、键盘焦点、鼠标捕获和指针位置变化。正常切窗和移动鼠标不会触发失败。若检测到测试进程接管前台、焦点或捕获，脚本会报错。采样可能遗漏短暂变化，两个桌面仍共享 CPU 和 GPU。

直接运行 [gallery.ps1](../mica-gallery/tests/gallery.ps1) 会使用当前桌面，请在桌面空闲时先关闭 Gallery。如需在独立桌面运行原生窗口测试，请使用下文的 `coverage.ps1 -IncludeDesktop`。

如果自定义了 Cargo 构建目录，可通过脚本的 `-Binary` 参数指定可执行文件路径。

### 测量组件库行覆盖率

[覆盖率脚本](../../scripts/coverage.ps1) 需要 PowerShell 7.4 和与 Rust 编译器兼容的 LLVM 工具。脚本依次在 Rust 工具链、PATH 和 Visual Studio 中查找。也可以用 `-LlvmBin` 指定包含 `llvm-cov.exe` 和 `llvm-profdata.exe` 的目录。

```powershell
pwsh -File scripts/coverage.ps1
pwsh -File scripts/coverage.ps1 -IncludeDesktop
```

第一条命令无窗口运行，先汇总两个库的单元测试覆盖率，再加入集成测试和 Gallery 测试，统计合计覆盖率。第二条还会在独立桌面验证鼠标捕获、重绘、托盘菜单和 UIA 命中测试，再检查 Gallery 的全部示例、系统选色器和性能页。运行期间请保持会话解锁。插桩会影响计时结果。

逐文件报告保存在 `target/mica-coverage/<run>`。CSV 仅统计 `mica-core/src` 和 `mica-fluent/src` 中有计数的生产代码，排除测试模块。原始 LCOV 保留测试和 Gallery 源码。文档测试、性能基准和预览图导出单独运行。

## 创建窗口

该包继承工作区依赖，设置了 `publish = false`。路径相对于使用方的 `Cargo.toml`。根包采用以下写法。

```toml
[dependencies]
mica-fluent = { path = "crates/mica-fluent" }
```

Fluent 入口 `window::run` 配置[主题色板](src/theme/mod.rs)和工具提示绘制逻辑。[窗口宿主](../mica-core/src/platform/window/mod.rs)负责 Win32 消息、DPI 变化、绘制和 UIA。`view` 根据当前状态声明整个窗口，`event` 处理操作并更新状态。滚动页面在布局时自动测量内容高度。

```rust
use mica_fluent::{
    prelude::*,
    window::{self, Application, Context, Event},
};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Action { Add }

#[derive(Default)]
struct Counter(u32);

impl Application for Counter {
    type Action = Action;
    type Page = ();
    const TITLE: &'static str = "Counter";

    fn view(&mut self, _: ViewContext<Action>) -> Element<'_, Action> {
        column()
            .gap(12.)
            .padding(24.)
            .child(text(format!("Clicks {}", self.0)).typography(Typography::Subtitle))
            .child(button("Add one").accent().on_click(Action::Add))
            .into_element()
    }

    fn event(&mut self, _: &mut Context<Self>, event: Event<Action>) -> bool {
        if let Event::Activate(Action::Add) = event {
            self.0 = self.0.saturating_add(1);
            return true;
        }
        false
    }
}

fn main() {
    window::run(Counter::default()).expect("Window creation failed");
}
```

使用 `window::run_many` 可同时启动多个同类型的窗口。在事件处理函数中，`ctx.open_window(other)` 可在同一 UI 线程上打开另一种类型的窗口。每个窗口都有独立的运行时和无障碍树。最后一个窗口关闭后，消息循环退出。

## 迁移现有应用

导入 `mica_fluent::prelude::*` 即可使用[流式布局](../mica-core/src/element/builders.rs)、[Fluent 构建器](src/widget/builders.rs)和 `widget` 模块。组件函数可返回 `impl IntoElement<'_, Action>`，`.child()` 和 `.children()` 会自动接收它们。窗口的 `view` 返回 `Element`，可在根构建器上调用 `.into_element()`。

| 原有接口 | 当前写法 |
| --- | --- |
| `Application::LEFT`、`card_width()` | 原生窗口默认使用完整客户区。页面自行设置边距，通过 `content_width()` 获取内容宽度。 |
| `core::Tree`、`fluent::FluentPaint` | 使用 `runtime::Tree` 和 `paint::FluentPaint`。 |
| `Resources::card`、`card_bg`、`card_bg_hover`、`card_border`、`nav_selected_bg` | 使用 `Resources::surface`、`surface_bg`、`surface_hover`、`surface_border`、`selected_bg`。 |
| `slider_track`、`thumb_outer`、`thumb_border` | Fluent 绘制使用 `control_strong_border`、`control_solid`、`control_border`。高对比度模式下滑块外圈使用强边框色。 |
| `Element::button(label, action, true)` | `button(label).accent().on_click(action)` |
| `Element::stack(gap, items)` | `column().gap(gap).children(items).into_element()` |
| `Element::slider(...)` | `slider().name("音量").range(0, 100).value(volume).on_change(Action::Volume)` |
| `Element::text_box(id, hint, edit)` | `widget::text_box(id, hint, edit)`。其他专用控件也可从 [`widget`](src/widget/mod.rs) 导入。 |
| `rendering::View`、`Scene`、`Element::scene` | 直接返回 `Element`。派生子树用 [`Element::observe`](../mica-core/src/element/observe.rs)，单个属性用 [`bind`](src/widget/builders.rs)。 |
| `View::keyed_column`、`keyed_row` | 垂直集合用 `Element::keyed_stack`，传入 `Signal<Vec<u64>>`。其他方向可在 `observe` 中按 ID 创建带键的子项，放进 `row`、`grid` 或 `wrap`。 |
| `Application::page_top`、`content_height`、`ViewContext::bar` | 删除重复的高度计算，使用 `body.scrolling(page, fixed, header_height, env.scroll, chrome)` 或 `body.page(page, fixed, &env, title, rail, header)`。 |
| `Frame::show(bar, scroll, …)` | 调用 `frame.show(scroll, fixed, view)`。呈现后读取 `input.scroll_position()`，处理输入时调用 `input.scrollbar(client_height, scroll)`。 |
| `Event::PlaceCaret { action, x, extend }` | 多行编辑增加 `y` 坐标。单行模式可以用 `..` 忽略。支持无障碍编辑和虚拟集合时还要处理 `TextSelection` 与 `Realize`。 |
| 测试构建器返回绘制指令 | 向 [`TestApp`](../mica-core/src/testing/mod.rs) 返回元素，通过 `semantics`、`snapshot`、`last_damage` 和 `stats` 验证结果。 |

## 布局与滚动

- [布局](../mica-core/src/element/layout.rs)采用设备独立像素（DIP）。`column()` 使用子项的自然高度。`row()` 按理想宽度排列，空间不足时按比例压缩，再测量需要换行的子项。`.align_center()` 在交叉轴上居中。指定轨道时，用 `Element::row` 或 `Element::column` 配合 `Track::content()`、`Track::fixed(n)` 和 `Track::flex(weight)`。[Grid](../mica-core/src/layout/grid/measure.rs) 支持跨行和跨列，先分配列宽再测量行高，暂不支持宽高循环依赖。
- `inset` 设置内边距，`overlay` 叠放子项，`at` 指定绝对位置。叠放容器会测量绝对位置子项的最远边缘。自绘画布的尺寸由父容器分配，也可以通过 `sized` 或 `measured` 声明。
- [Gallery](../mica-gallery/src/main.rs) 把正文放在固定标题栏下方。[CenterDot](../../src/ui/mod.rs) 的设置页使用固定预览，正文坐标包含顶部预留区域。宿主根据本次布局限制滚动位置。切换页面时可保存实际偏移，返回时恢复。
- 展开根页面栈或网格中的某组内容时，可调用 `input.request_reveal(key)`，让该组在下次布局时滚入视口。[嵌套滚动](../mica-core/src/input/scroll.rs)使用 `Element::scroll_view(&offset, child, height)`，模型持有 `input::ScrollOffset`。滚轮优先交给最内层容器，剩余移动量传给父级。滚动条拖动、焦点定位和命中测试共用布局投影。
- [`Element::style`](../mica-core/src/style/mod.rs) 在子树内设置主题色、文字和卡片颜色、内边距、文字缩放与控件状态色。高对比度模式优先保留系统配色。[设置卡片](src/controls/settings/mod.rs)支持说明换行和控件下移。可用 `SettingsCard::height_for(width, trailing_width)` 获取测量高度。

## 数据与局部更新

在 UI 线程通过 `env.runtime` 创建信号，保存在应用模型中。绑定中调用 `get()` 会订阅变化，`peek()` 仅读取当前值。多次相关写入可放进 `batch`。[作用域](../mica-core/src/reactive/mod.rs)管理副作用、派生值与清理回调。[选择器](../mica-core/src/reactive/selector.rs)只通知选中状态发生变化的项。单选用 `scope.selector(current).is(id)`，多选用 `scope.set_selector(set).contains(id)`，整个集合共用一个选择器。

- 可重排的同级节点使用稳定、唯一的键。多个控件可以发送相同操作，[`NodeId`](../mica-core/src/runtime/tree/mod.rs) 对应仍然存活的具体实例。节点卸载时释放订阅，需长期保留的编辑草稿应由模型保存。
- `Element::observe(key, read, build)` 可以生成参与自动测量的子树。一次声明中即使父布局反复测量，子树也只构建一次。测量和订阅都可能读取数据，应让 `read` 保持纯函数。重新声明时会使用新闭包捕获的值。
- 用 `bind(key, read)` 绑定按钮文字、滑块数值、开关或复选框状态，例如 `slider().value(bind("volume", move || volume.get())).on_change(Action::Volume)`。复选框的 `None` 表示部分选中。启用状态、文本和进度还可用 [`widget::button_enabled`、`widget::text_value` 和 `widget::progress_value`](src/widget/bindings/mod.rs)。参见 [Gallery 示例](../mica-gallery/src/samples/preview.rs)。
- [运行时](../mica-core/src/element/live/scene.rs)在栈、网格、内边距、样式和滚动视口中都保留绑定。布局稳定时，只更新变化的输入目标，并按原顺序重绘与脏区相交的内容。结构或尺寸变化、鼠标捕获、环境改变，或脏区覆盖一次性绘制内容时，仍可能重新构建视图。
- 应用自行管理字段时，为依赖它的每一处声明 `.invalidate_on(key)`，更新时调用 `input.invalidate_keys([field, preview])`。运行时处理滚动、裁剪和 DPI 映射，并在同一帧绘制多个区域。若某个键缺失，函数返回 `false`，宿主可请求整窗重绘。参见 CenterDot 的[字段声明](../../src/ui/fields.rs)和[窗口宿主](../../src/app/render.rs)。父区域之外的子项也参与边界计算。若移动后的内容超出原脏区，运行时会补绘遗漏的区域。
- [`Task<T, E>`](../mica-core/src/reactive/task.rs) 在后台执行任务。启动新请求会取消上一次请求的令牌。耗时任务应检查 `is_cancelled()`，完成时通过重绘通知唤醒窗口，UI 线程用 `take()` 读取结果。

## 交互示例

在 Gallery 中按控件名搜索即可打开[示例](../mica-gallery/src/samples/advanced.rs)，体验交互并查看声明代码。

| 控件 | 模型和事件 |
| --- | --- |
| [ItemsRepeater](../mica-core/src/element/repeater.rs) | 在模型中保存 `ItemsRepeater::new(count, estimated_height)`。向 `Element::items_repeater` 提供稳定 ID 函数和子项构建器。`set_columns` 按每行最高单元格确定行高。尺寸变化调用 `invalidate(index)`，增删重排调用 `remap(count, locate)`。`navigate` 和 `reveal` 支持键盘及无障碍定位。 |
| [AutoSuggestBox](src/controls/suggest.rs) | 文本提交后发起查询，声明下一帧前调用 `poll`。按键先交给 `key`，再处理编辑器输入。处理 `Retry`、`Chosen` 和鼠标选择。失焦时调用 `dismiss` 取消请求。本地数据可通过 `set_results` 提供。 |
| [多行 TextBox](../mica-core/src/text/edit.rs) | 用 `TextEdit::multiline` 配合 `widget::text_box`。`place_caret_at(x, y, extend)` 支持换行后的二维命中。示例中可以切换只读模式。 |
| [TeachingTip](src/controls/teaching.rs) | 分别声明触发按钮、可选操作和关闭按钮的动作。提示会避开窗口边界，跟随裁剪后的目标。目标移出视口或卸载后提示关闭，触发按钮仍在时恢复其焦点。 |

ItemsRepeater 示例可以跳到百万行的最后一项，在开头插入或移除数据，并切换列表与网格。未访问项先使用估计高度。[稀疏高度块](../mica-core/src/element/repeater.rs)与双精度偏移在重新测量时保留首个可见项的 ID 和行内位置。常规呈现时仍会为视口与预取范围调用子项构建器，长期状态应按 ID 存在模型中。固定行高可用直接计算索引的 `widget::virtual_list` 与 `widget::virtual_grid`。

UIA 客户端可以通过 `item/{index}` 查找虚拟项，或用 ItemContainer 顺序枚举。应用在 `Event::Realize(key, index)` 中调用 `repeater.reveal(index)`。集合成员或顺序改变后旧的虚拟项句柄失效。固定行高的辅助控件仅公开已实例化的项。

### 编辑和无障碍

[`TextInputClient`](../mica-core/src/text/edit.rs) 使用 UTF-8 字节偏移与客户区 DIP，进入系统无障碍接口时再转换为屏幕像素。选择和删除遵循字素簇边界。纯文本框默认最多 4096 个 Unicode 标量，搜索框为 128 个。多行文本把 CRLF 归一为 LF。暂不支持富文本、多选区和双向文字的视觉顺序导航。

将 `Character`、`Key`、`PlaceCaret`、`TextSelection` 和 `Composition` 转发给当前编辑器。预编辑和取消时重绘，提交后更新搜索结果。宿主使用 [IMM32](../mica-core/src/platform/ime.rs) 处理组词和候选窗定位。实现 `Application::editing` 可以在控件刚激活时接受输入。[UIA 提供程序](../mica-core/src/platform/uia/mod.rs)通过 TextPattern 支持选区、移动、查找、范围矩形与滚动。[语义分组](../mica-core/src/accessibility/mod.rs)描述列表、选项卡、树和选择关系。

### 扩展控件

[`Element::custom`](../mica-core/src/element/custom.rs) 接受状态、测量与展示回调。通过控件上下文注册按钮、开关、滑块或只读语义目标。把绘制放在 `paint` 回调里，运行时可以跳过与脏区无交集的绘图。`Element::custom_panel` 接受子项和布局函数，返回理想尺寸与各项槽位。纯视觉内容可用 `Element::canvas`。

内置组件还包括[命令](src/controls/commands.rs)、[选择与导航](src/controls/navigation/mod.rs)、[反馈](src/controls/feedback/mod.rs)、[整数编辑](src/controls/number.rs)和[内嵌拾色器](src/controls/color/picker.rs)。`color::choose` 可打开系统选色器。用 `Context::modal` 延后打开原生对话框，用 [`Popup`](../mica-core/src/platform/popup.rs) 定位托盘菜单。公开模块见[库入口](src/lib.rs)。

使用 [`Element::component(key, create, build)`](../mica-core/src/element/component.rs) 持有局部状态。每次声明只构建一次子项，布局和绘制期间可以借用状态，父容器会测量子项的理想尺寸。可在创建回调的作用域里登记清理函数和异步任务。更换键或状态类型后，运行时会释放旧作用域。

要让自定义控件参与增量更新，可实现 [`Retained`](../mica-core/src/rendering/mod.rs)，再用 `Element::bound(key, action, read)` 绑定。控件负责测量、语义、输入状态和绘制。可通过 `MIN_SIZE` 声明最小尺寸，空间不足时同步跳过绘制、命中测试和无障碍节点。若属性变化不会影响尺寸，`same_layout` 可让引擎跳过重新测量。[引擎集成测试](../mica-core/tests/custom_elements.rs)展示了自绘滑块和更换控件类型时的焦点处理。[Fluent 集成测试](tests/custom_elements.rs)覆盖滚动面板、虚拟集合和组件清理。

## 无窗口测试

[`TestApp::with_model`](../mica-core/src/testing/mod.rs) 使用软件 Direct2D 目标运行真实元素树，接收应用模型、声明和事件函数。静态示例可用 `TestApp::new`。指针操作可分发事件给模型，键盘辅助函数返回导航结果供断言。可以通过 `theme`、`resize`、`advance` 和 `set_clipboard` 控制测试环境。

测试滚动页面时，在声明中使用 `env.scroll`，通过 `app.set_fixed` 指定哪些控件位置固定。宿主会处理滚轮、滚动条拖动、翻页键、Tab 键和 UIA 滚入请求。可以用 `app.runtime().scroll_position()` 断言实际偏移。[宿主测试](src/tests/host.rs)还覆盖嵌套视口与窗口大小变化。

```rust
use mica_fluent::{prelude::*, testing::TestApp};

#[test]
fn updates_preserve_keyboard_focus() {
    let mut app = TestApp::<u8, _>::with_model(
        280., 120., None,
        |model, env| {
            let n = model.get_or_insert_with(|| env.runtime.signal(0_u32)).clone();
            column()
                .gap(8.)
                .child(button(bind("count", move || format!("Count {}", n.get())))
                    .accent()
                    .on_click(1))
                .child(button("Reset").on_click(2))
                .into_element()
        },
        |_, _| false,
    );
    let first = app.tab().unwrap();
    assert_eq!(app.enter(), Some(1));
    app.model.as_ref().unwrap().set(1);
    let nodes = app.semantics(|id| id.to_string());
    assert_eq!(nodes[0].name(), "Count 1");
    assert_eq!(app.focused_node(), Some(first));
}
```

用 `snapshot` 和 `assert_matches` 比较局部更新后的帧与全新构建的完整帧。对于同一窗口的前后两帧，`after.changes_since(&before)` 通过原生 UIA 的快照比较逻辑返回结构、焦点和属性变化。可以用 `app.find` 按自动化 ID 查找节点，再用 `app.request` 验证并分发无障碍操作。

[控件集成测试](src/controls/tests/advanced.rs)在内存中验证真实命中、无障碍名称、弹层定位和捕获项回收。原生焦点、输入法及 COM 行为需另做集成测试。

## 渲染和诊断

[窗口呈现](../mica-core/src/draw/presenter/mod.rs)分别记录请求的呈现模式和实际后端。`D2dCanvas::for_window()` 优先使用硬件光栅化，失败后回退软件模式。`Auto` 当前默认使用 DC 呈现。可在启动前将 `MICA_BACKEND` 设为 `composition` 或 `dc`，也可向 `Context::set_presentation` 传入 `Presentation`。DXGI 和 DirectComposition 需要主动启用，呈现出错可回退到 DC。图层缓存默认预算为 16 MiB。将 `layer_budget` 设为零可关闭缓存，将 `compose_motion` 设为 false 可单独关闭合成动画。

自定义宿主为每个窗口保留一个 `WindowRuntime`，用 `theme::current_palette(dark)` 获取 Fluent 配色。将客户区更新区域传给 `D2dCanvas::render_window`，用 `begin_paint_regions` 开始对应的输入投影。用绘制目标、运行时、DIP 尺寸和缩放比例构造 `Frame::new`，每帧调用一次 `show`。成功绘制后再发布无障碍树。若 `take_recovery_redraw()` 返回 true，请求完整重绘。可参考 [CenterDot 宿主](../../src/app/render.rs)。

开启 `Application::INSPECTOR` 后，F12 用于切换检查器。Gallery 中按 F7 可固定采样点，F8 显示脏区，F9 高亮布局边界。调试帧会整窗重绘，单独排除在正常窗口耗时统计之外。[`FrameStats`](../mica-core/src/runtime/diagnostics.rs) 记录构建、测量、排列、遍历、输入投影及绘制数量。

## 性能测试

运行 `cargo run --release --locked -p mica-gallery`，打开 **Performance** 页。可以比较实际窗口的 DC 与 Composition 样本并导出 CSV。每组最多记录最近 101 帧。CPU 经过时间包含呈现等待，无法直接推算 GPU 执行时间。

选择 100%、150% 或 225% 后点击 **Run tests**，运行单独的[离屏基准](../mica-gallery/src/performance/runner.rs)。九种场景覆盖滚动、设置页、计数器、CheckBox 选中状态与两处相距很远的脏区。每项在 960 × 600 DIP 的画布上预热 8 帧，采集 101 帧。在相同 DPI 和负载下比较中位数、P95 与重绘面积。离屏软件渲染不包含桌面合成耗时。测量结果和适用范围见[性能说明](PERFORMANCE.md)。

在工作区根目录运行离屏矩阵与单项测试。

```powershell
cargo test --release --locked -p mica-gallery gallery_frame_cost -- --ignored --nocapture --test-threads=1
cargo test --release --locked -p mica-fluent --test runtime_perf -- --ignored --nocapture --test-threads=1
cargo test --release --locked -p mica-core --lib stable_snapshot_cost -- --ignored --nocapture --test-threads=1
cargo test --release --locked -p center-dot --bin center-dot ui::tests::settings_frame_cost -- --ignored --nocapture --test-threads=1
```

下面的命令可以无窗口导出 BMP 预览，并在独立桌面执行 150% 下的 UIA 测试。

```powershell
$env:GALLERY_PREVIEWS = Join-Path $env:TEMP 'mica-previews'
cargo test --release --locked -p mica-gallery gallery_previews -- --ignored
cargo build --release --locked -p mica-gallery
pwsh -File crates/mica-gallery/tests/gallery-isolated.ps1 -Binary target/release/mica-gallery.exe -PerformanceOnly
```

## 设计参考

视觉设计只参考微软资源。优先核对 [WinUI 控件模板和主题资源](https://github.com/microsoft/microsoft-ui-xaml/tree/main/controls/dev)，交互用法参照 [WinUI Gallery](https://github.com/microsoft/WinUI-Gallery) 和 [Windows 设计指南](https://learn.microsoft.com/windows/apps/design/)。自定义组合控件的布局尺寸由本项目定义。通用尺寸、颜色和动画时长分别见[设计参数](src/theme/tokens.rs)、[主题](src/theme/mod.rs)和[动画](../mica-core/src/runtime/motion.rs)。

[MIT 许可证](../../LICENSE)
