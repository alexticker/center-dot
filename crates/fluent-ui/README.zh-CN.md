# fluent-ui

[English](README.md) · 简体中文

用于 Windows 桌面应用的 Rust 组件库，使用 Direct2D、DirectWrite 和 Windows UI Automation（UIA）。同一个窗口可以混用逐帧绘制的控件和保留式组件。应用负责业务数据、操作和本地化文案。

## 运行 Gallery

在装有 Rust 和 MSVC 构建工具的 Windows 桌面上，从工作区根目录运行以下命令。

```powershell
cargo run -p fluent-ui --example gallery
```

[Gallery](examples/gallery/main.rs) 的首页分为 **Featured**、**Recent** 和 **Favorites**。点击预览卡片进入交互示例，展开 **Source code** 查看和复制 Rust 代码。**All controls** 和五个分类都支持网格与列表切换。详情页标题中的分类可以点击返回。

**Examples** 中的 **Input form**、**Color picker** 和 [Lists and feedback](examples/gallery/components/view.rs) 展示了多个控件的组合用法。**Performance** 和 **Settings** 固定在侧栏底部。

- 按 Ctrl+K 或 Ctrl+F 搜索名称、描述和分类。用 ↑ 和 ↓ 选择结果，Enter 打开，Esc 退出搜索。Alt+← 返回上一页并恢复滚动位置。
- 点击星标将控件加入收藏。首页还会列出最近打开的九个控件。两份列表保存在 `%LOCALAPPDATA%\FluentUiGallery\library.txt`。
- 新增示例时，在[目录](examples/gallery/samples/catalog.rs)登记控件信息和 Rust 代码，在[预览](examples/gallery/samples/preview.rs)中绘制控件，并在 [Demo](examples/gallery/samples.rs) 中处理交互。

常规测试不会打开窗口。需要边用电脑边跑 [Gallery 测试](tests/gallery-isolated.ps1)时，在未锁屏的 Windows 会话中使用 PowerShell 7.4 或更高版本。脚本把 UI 自动化进程和 Gallery 放到同一个独立 Win32 桌面，核对两个线程所属的桌面后才开始操作。输入桌面一旦切换，脚本会停止测试。收藏和历史记录保存在临时目录中。

```powershell
cargo test -p fluent-ui
cargo test -p fluent-ui --example gallery
cargo build --release --locked -p fluent-ui --example gallery
pwsh -File crates/fluent-ui/tests/gallery-isolated.ps1 -Binary target/release/examples/gallery.exe -AllSamples
```

脚本验证键盘焦点，并向测试窗口直接发送拖动滑块的消息，检查鼠标捕获和释放。`-AllSamples` 还会逐页打开控件、展开代码并验证返回操作。脚本会统计当前桌面的前台窗口、键盘焦点、鼠标捕获和指针位置变化。正常切窗和移动鼠标不会触发失败。若检测到测试进程接管前台、焦点或捕获，脚本会报错。采样可能遗漏短暂变化，两个桌面仍共享 CPU 和 GPU。

直接运行 [gallery.ps1](tests/gallery.ps1) 会使用当前桌面，请在桌面空闲时先关闭 Gallery。原生窗口测试也会使用当前桌面，可在空闲时单独运行 `cargo test -p fluent-ui --lib platform::tests:: -- --ignored --test-threads=1`。

如果自定义了 Cargo 构建目录，可通过脚本的 `-Binary` 参数指定可执行文件路径。

### 测量组件库行覆盖率

[覆盖率脚本](tests/coverage.ps1) 需要 PowerShell 7.4 和与 Rust 编译器兼容的 LLVM 工具。脚本依次在 Rust 工具链、PATH 和 Visual Studio 中查找。也可以用 `-LlvmBin` 指定包含 `llvm-cov.exe` 和 `llvm-profdata.exe` 的目录。

```powershell
pwsh -File crates/fluent-ui/tests/coverage.ps1
pwsh -File crates/fluent-ui/tests/coverage.ps1 -IncludeDesktop
```

第一条命令全程无窗口，先统计组件库单测，再加入 Gallery 测试。第二条还会在独立桌面运行全部示例、原生颜色编辑对话框和性能页检查，运行期间请保持会话解锁。插桩会影响计时结果。

每次运行在 `target/fluent-ui-coverage/<run>` 下生成逐文件 CSV，只统计 `src/` 中有计数的源码行，排除 `tests.rs`、`tests/` 和内联 `#[cfg(test)]` 项。文档测试和标记为忽略的测试单独运行。原始 LCOV 导出仍保留测试代码和示例。

## 创建窗口

该包继承工作区依赖，设置了 `publish = false`。路径相对于使用方的 `Cargo.toml`。根包采用以下写法。

```toml
[dependencies]
fluent-ui = { path = "crates/fluent-ui" }
```

[单窗口宿主](src/platform/window/mod.rs)负责 Win32 消息、DPI、绘制和 UIA。下面的 `paint` 每帧绘制标题，计数器只在首次挂载时构建。[Gallery 的 Button 示例](examples/gallery/samples/preview.rs)也使用了 `Ui::mount`。

```rust
use fluent_ui::{
    ScrollBar, Ui, draw::rect_f, layout::Track,
    reactive::Signal, rendering::View,
    window::{self, Application, Context, Event},
};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Action { Add, Count }

fn counter(count: Signal<u32>) -> View<Action> {
    let label = View::text("")
        .accessible(Action::Count, "Clicks")
        .bind_text(move || count.get().to_string());
    View::row(12., [
        (Track::fixed(104.), View::button("Add", Action::Add).accent()),
        (Track::flex(1.), label),
    ])
}

#[derive(Default)]
struct Demo { count: Option<Signal<u32>> }

impl Application for Demo {
    type Action = Action;
    type Page = ();
    const TITLE: &'static str = "Counter";
    const LEFT: f32 = 24.;

    fn content_height(&self, _: f32) -> f32 { 112. }

    fn paint(&mut self, ui: &mut Ui<'_, Action, ()>, _: ScrollBar, _: f32) {
        ui.input.motion.begin((), Self::fixed);
        ui.section_title(16., "Actions");
        let count = self.count.get_or_insert_with(|| ui.input.reactive().signal(0));
        let area = rect_f(ui.left, 56., ui.card_width(), 32.);
        ui.mount("counter", area, || counter(count.clone()));
    }

    fn event(&mut self, ctx: &mut Context<Self>, event: Event<Action>) -> bool {
        if let (Event::Activate(Action::Add), Some(n)) = (event, &self.count) {
            ctx.repaint_from_bindings();
            n.update(|v| *v = v.saturating_add(1));
            return true;
        }
        false
    }
}

fn main() {
    window::run(Demo::default()).expect("Window creation failed");
}
```

## 跨帧状态与更新

- **控件身份。** 每个窗口保留一份 [`WindowRuntime<A, P>`](src/input/mod.rs)，原来的 `Input` 仍可作为别名使用。多个控件可以发送同一条操作消息。对于支持重排的行，用 `ui.keyed(Key("item", item.id), |ui| ... )` 包裹每一行，`item.id` 应为同级内唯一且稳定的 `u64`。自定义命中区域可用 `register_keyed`。用有效的 [`NodeId`](src/core/mod.rs) 调用 `focus_node`，可聚焦到具体实例。控件移除后，句柄在该帧结束时失效。
- **生命周期。** 组件存在的每一帧都调用 `Ui::mount`。同一父节点和键下，构建函数只运行一次。某帧省略该组件会释放订阅和局部状态。移除后仍需保留的数据应由应用持有。自定义有状态控件还可用 `Ui::retained` 分别传入构建函数和逐帧绘制函数。改变键或状态类型会替换整棵子树。动态数据可以在绑定中读取信号，或在逐帧绘制函数中传入当前值。只改构建函数捕获的值，已挂载组件不会更新。
- **属性绑定。** 在 UI 线程上通过窗口的[响应式运行时](src/reactive/mod.rs)创建信号。绑定中的 `get` 会跟踪依赖，`peek` 仅读取当前值，`batch` 合并多次更新。`Scope` 管理副作用、绑定、派生值和清理回调。绑定结果相同时跳过通知。
- **绘制。** 外部矩形和集合结构都不变时，[`Scene::prepare`](src/rendering/mod.rs) 复用布局。同一控件的标签和状态一起变化时，只更新一条绘制指令。[`View`](src/rendering/view.rs) 支持行、列、按钮、超链接、文本、分隔线、占位、复选框、开关、单选组、滑块、进度条和进度环。其他控件可继续用 `Ui` 绘制。

- **内容测量。** [`Grid::measure_with`](src/foundation/layout/grid/measure.rs) 通过回调获取子项尺寸，`Track::content()` 按内容分配空间，`GridCell::span` 支持跨行和跨列。先确定宽度，再按分配宽度测量换行高度。目前不处理宽高相互依赖的循环，也没有自动布局调度队列。
- **动态集合。** [`View::keyed_column` 和 `keyed_row`](src/rendering/view.rs) 使用稳定、唯一的 `u64` 键。重排时保留控件身份和订阅。增删或重排会重新布局场景，重绘范围限定在集合内。各项等分空间并常驻内存，长列表可选用 `virtual_list` 或 `virtual_grid`。

### 绑定控件状态

[Gallery 的 CheckBox 示例](examples/gallery/samples/preview.rs) 用 `bind_checked` 绑定子选项，用 `bind_check_state` 绑定“全选”复选框。返回 `None` 表示部分选中。标签可单独用 `bind_text` 更新。应用收到操作消息后负责更新信号。

下面的独立示例让滑块、只读进度条和按钮共用一个信号。`bind_enabled` 用于普通按钮。禁用后，按钮仍在无障碍树中，按 Tab 时会跳过它。

```rust
use fluent_ui::{layout::Track, rendering::View, testing::TestApp, Pointer, input::Phase};

let (mut app, value) = TestApp::with_state(200., 80., |rt| {
    let value = rt.signal(0);
    let (slider, progress, ready) = (value.clone(), value.clone(), value.clone());
    let view = View::column(0., [
        (Track::fixed(36.), View::slider("Level", 1, (0, 100), 0)
            .bind_value(move || slider.get())),
        (Track::fixed(12.), View::progress("Level", 2, 0)
            .bind_value(move || progress.get())),
        (Track::fixed(32.), View::button("Apply", 3)
            .bind_enabled(move || ready.get() > 0)),
    ]);
    (view, value)
});
assert_eq!(app.click(12., 64.), None);
if let Pointer::Set(1, level) = app.pointer(Phase::Down, 100., 16.) {
    value.set(level);
}
app.pointer(Phase::Up, 100., 16.);
assert_eq!(value.get(), 50);
assert_eq!(app.click(12., 64.), Some(3));
assert_eq!(app.stats().layouts, 1);
```

## 局部重绘

[窗口宿主](src/platform/window/mod.rs)把 Windows 合并后的更新区域传给 [Direct2D 画布](src/draw/canvas.rs)。画布只清除、绘制和复制该矩形内的像素。布局和光标继续使用整个窗口的 DIP 坐标。声明式场景跳过区域外的绘制指令，仍为所有控件更新输入、动画和无障碍信息。

- 悬停、局部动画和绑定更新使用上次绘制的控件边界。控件背景超出命中区域时，在注册后调用 `input.set_paint_bounds(area)`。自定义绘制可用 `input.needs_paint(area)` 跳过昂贵的位图生成。保留控件注册和状态更新。
- 如果一次事件只修改绑定值，可以调用 `ctx.repaint_from_bindings()`。其他局部变化可同时调用 `input.invalidate(area)`。Gallery 在其他区域不受影响时，把滚轮更新限制在 `Application::scroll_bounds` 指定的区域。布局、页面或主题变化仍可能需要完整重绘。未标明范围的事件默认重绘整个窗口。
- 自定义宿主将 `PAINTSTRUCT.rcPaint` 和同一个 DPI 传入 `D2dCanvas::render_region` 与 `input.begin_paint`，帧结束后调用 `input.schedule_frame(&frames)`。每个窗口创建一个 `motion::FrameQueue`。内存画布使用 `input.begin_offscreen`。

## 单行编辑与输入法

[`TextEdit`](src/primitives/text.rs) 由应用持有，`ui.text_box`、`SearchBox` 和 `NumberEdit` 共用其编辑逻辑。支持 Shift 扩选、Home 和 End、复制、剪切、粘贴、撤销与重做。默认可输入 4096 个 Unicode 标量，最多保留 64 步撤销。光标和选区使用 UTF-8 字节偏移，移动、删除和选择按扩展字素簇处理，能保留组合字符和多码点表情的完整性。Ctrl 加方向键按 Unicode 单词边界移动。目前按文本逻辑顺序编辑，尚未覆盖富文本、双向文本的视觉导航和 TSF 重转换。

将焦点编辑器的 `Event::Character`、`Key`、`PlaceCaret` 和 `Composition` 分别交给 `insert`、`key_modifiers`、`place_caret` 和 `composition`。搜索只在提交文本改变时重新过滤。组字更新和取消仍需刷新显示。[Gallery 搜索示例](examples/gallery/routing.rs)保留了结果页切换前后的撤销历史。

内置宿主用 [IMM32](src/platform/ime.rs) 接收预编辑文本并定位候选窗。若激活编辑器后可能在第一帧之前收到组字消息，实现 `Application::editing` 返回当前编辑状态。自定义宿主可参考 [CenterDot 的消息处理](../../src/app/messages.rs)和[光标定位](../../src/app/render.rs)。无窗口测试直接传递 `Composition`，用 `TextEdit::input` 注入粘贴内容和复制回调。

## 无窗口测试

将下面的测试追加到计数器示例中。[`TestApp`](src/testing/mod.rs) 在内存中挂载场景。输入方法返回操作消息，由测试代码处理。`commands` 和 `semantics` 会先应用待处理的更新。原生 UIA 另由[桌面测试](tests/gallery.ps1)验证。

```rust
#[test]
fn counter_updates_without_relayout() {
    use fluent_ui::testing::TestApp;

    let (mut app, count) = TestApp::with_state(240., 32., |rt| {
        let count = rt.signal(0);
        (counter(count.clone()), count)
    });
    let add = app.node_at(0).unwrap();
    assert!(app.focus_node(add));
    assert_eq!(app.enter(), Some(Action::Add));
    count.update(|n| *n += 1);
    assert_eq!(app.commands()[1].label, "1");
    assert_eq!(app.stats().layouts, 1);
    assert_eq!(app.focused_node(), Some(add));
    let nodes = app.semantics(|a| format!("{a:?}"));
    assert_eq!(nodes[1].name(), "Clicks: 1");
}
```

使用 `click`、`tab`、`shift_tab` 和 `resize` 验证指针操作、焦点和布局。`stats()` 统计布局次数和更新的指令数，`passes()` 统计输入信息重建次数。测试宿主不会创建绘制目标或 COM 提供程序。

## Gallery 性能测试

从工作区根目录运行 `cargo run --release -p fluent-ui --example gallery`，打开 **Performance**，选择 **100%**、**150%** 或 **225%**，点击 **Run tests**。后台线程在独立的内存位图中测量七种场景。可以随时取消，当前帧结束后停止。各缩放档的最近一次报告保留到关闭 Gallery。

[基准程序](examples/gallery/performance/runner.rs)使用实际 Gallery 页面，逻辑尺寸固定为 960 × 600 DIP。每项预热 8 帧，再记录 101 帧。**Median** 和 **P95** 分别为单次更新耗时的中位数和第 95 百分位数，按排序后向上取整的名次计算，单位为毫秒。**Repainted** 是平均重绘面积占客户区的比例。各行的条形共用同一耗时刻度。**Time vs. full** 表示局部重绘相对同一场景全量重绘的中位耗时变化，负值表示更快。

- **Scroll** 让全部控件页向下滚动 48 DIP 再回到原位，对比全窗重绘和滚动区域重绘。
- **Settings** 测量设置页完整绘制一帧的耗时。
- **Counter** 和 **CheckBox** 分别修改计数和勾选状态。全窗与局部测试执行相同的状态变更，局部范围由运行时计算。另有回归测试逐像素核对正反两次更新的结果。

计时包括状态变更、布局、输入信息更新、软件 Direct2D 绘制和 GDI 刷新。目标位图使用不透明浅色背景，关闭动画和 UIA。结果不包含桌面合成或游戏渲染。对比不同版本时，请使用相同构建配置和相近系统负载。

在工作区根目录执行下面的命令，可无窗口测完三个缩放档。

```powershell
cargo test --release --locked -p fluent-ui --example gallery gallery_frame_cost -- --ignored --nocapture --test-threads=1
```

可选的 UI 自动化测试会在独立桌面打开 Gallery，运行 150% 档并验证切换缩放后能恢复结果。

```powershell
cargo build --release --locked -p fluent-ui --example gallery
pwsh -File crates/fluent-ui/tests/gallery-isolated.ps1 -Binary target/release/examples/gallery.exe -PerformanceOnly
```

无需打开窗口即可导出浅色、深色、窄窗口和性能报告等 BMP 预览。Release 构建会为报告实际运行 100% 缩放档的七项测量。

```powershell
$env:GALLERY_PREVIEWS = Join-Path $env:TEMP 'fluent-ui-previews'
cargo test --release --locked -p fluent-ui --example gallery gallery_previews -- --ignored
```

## 运行时和设置页基准

在工作区根目录运行以下基准。每项预热后取 101 组样本，报告中位耗时和第 95 百分位数。默认测试会跳过这些测量。

```powershell
cargo test --release --locked -p fluent-ui --lib stable_snapshot_cost -- --ignored --nocapture --test-threads=1
cargo test --release --locked -p fluent-ui --test runtime_perf -- --ignored --nocapture --test-threads=1
cargo test --release --locked -p center-dot --bin center-dot ui::tests::settings_frame_cost -- --ignored --nocapture --test-threads=1
```

[快照基准](src/platform/uia/tests.rs)测量向结构稳定的 UIA 树发布新焦点的耗时，不计构造输入节点和 COM 通信。[运行时基准](tests/runtime_perf.rs)测量输入投影、按节点查找操作、Tab 导航、动画采样、布局缓存和文本绑定，不绘制像素。[设置页基准](../../src/ui/tests.rs)使用软件 Direct2D 和不透明内存 DC 绘制 CenterDot 的四个页面，逻辑尺寸为 760 × 612 DIP。这些基准都不包含桌面合成、UIA 客户端和准星浮窗。场景复用布局时，窗口仍可能整帧重绘。

## 接入自定义宿主

[画布](src/draw/canvas.rs)会在 Direct2D 目标丢失时尝试重建。若 `render_region` 返回 `false`，跳过该帧的 UIA 发布，检查 `take_recovery_redraw()`，只在它返回 `true` 时请求一次全窗重绘。成功呈现后才会重新允许这次重试。

1. 调用窗口运行时的 `begin_frame(hwnd)`。使用 [`Ui`](src/ui.rs) 先绘制基础内容，再从下到上绘制已打开的浮层。调用一次 `ui.finish(fixed)` 绘制组合框弹层、释放本帧已移除的控件并绘制焦点，最后调用 `publish` 或 `publish_with_help`。内置宿主已负责这些步骤。
2. 通过 `mouse` 处理鼠标事件。先让当前编辑器处理按键，再把剩余按键交给 `navigate`。`begin_frame` 会自动将响应式更新接到窗口重绘。如果运行时的生命周期比窗口长，在销毁窗口前调用 `detach_window`。
3. 在可变借用应用状态前调用 [`uia::message`](src/platform/uia/mod.rs)。在 UI 线程上通过 [`take_request`](src/input/semantics.rs) 处理排队的请求，并使用与发布时相同的自动化 ID 映射。它会核对当前控件身份，防止过期请求误操作替换后的控件。

自定义控件可以通过[交互原语](src/primitives/mod.rs)获取按钮、开关和滑块状态，再用 `Surface` 上的 [Fluent 绘制方法](src/fluent.rs)或自行绘制。[显示器页](../../src/ui/display.rs)在现有控件之间挂载了“重新居中”按钮。

## 组件和适用范围

| 类别 | 接口和行为 |
| --- | --- |
| 布局与裁剪 | [`Track`、`row`、`column`、`Stack`](src/foundation/layout.rs) 和 [`Grid`](src/foundation/layout/grid.rs) 使用设备无关像素（DIP）。[`ui.viewport(dx, dy, clip, paint)`](src/controls/navigation/mod.rs) 以父坐标裁剪并平移子坐标，绘制、命中测试和 UIA 共用这套变换。 |
| 浮层 | [`open_layer(anchor, policy)`](src/layers/mod.rs) 以有效的 `NodeId` 为锚点打开输入作用域。用 `ui.layer(anchor, ...)` 绘制内容，只有顶层接收输入。Esc 可关闭 `Policy::FLYOUT` 和 `Policy::DIALOG`，点击外部只关闭前者。关闭后，焦点返回仍存在的锚点。 |
| 无障碍 | [`ui.group_scope`](src/input/semantics.rs) 创建命名的[语义容器](src/accessibility/mod.rs)，不增加命中区域或 Tab 停靠点。列表、标签页、树和选择组向 UIA 提供选中关系。需要让 UIA 发现禁用按钮时使用 `disabled_action`。 |
| 集合 | [`virtual_list`](src/controls/collections/list.rs) 和 [`virtual_grid`](src/controls/collections/grid.rs) 仅将已生成的项提供给 UIA，包括预绘区域。`tree_view` 从按深度优先排列的可见行推导无障碍父子关系。`tree_item` 绘制单行。应用管理展开和选中状态。 |
| 设置与反馈 | [设置组件](src/controls/settings/mod.rs)包括自适应卡片、开关和展开器。用 `SettingsCard::height_for` 计算滚动范围。[反馈组件](src/controls/feedback/mod.rs)包括徽章、信息栏、进度指示器和工具提示。 |
| 编辑与颜色 | [`NumberEdit`](src/controls/number.rs) 保存整数草稿。Enter 提交，Esc 取消，Tab 先提交再移动焦点。[`dialog::prompt`](src/platform/dialog.rs) 使用支持输入法的原生单行编辑框。[`ColorPicker`](src/controls/color/picker.rs) 可内嵌在页面中，`color::choose` 打开系统选色对话框。 |
| 命令 | [CommandItem](src/controls/commands.rs) 提供标签、图标、启用状态和操作。用 `command_toggle`、`drop_down_button`、`split_button` 或 `command_bar` 组合命令。一个菜单里的操作必须各不相同。溢出命令自动移入菜单。 |
| 视图切换 | [selector_bar 和 icon_selector](src/controls/navigation/selector.rs) 支持左右方向键和 UIA 选择。前者显示文本页签，后者为紧凑的图标组，仍需为每项提供无障碍名称。 |
| 菜单与对话框 | 宿主负责 [`Ui::combo_box`](src/controls/combo.rs) 的交互。`Application::tooltip` 同时提供提示和 UIA 帮助文本。[`Popup`](src/platform/popup.rs) 定位原生托盘菜单。使用 `Context::modal` 可在事件处理函数返回后再打开原生对话框。 |

[库入口](src/lib.rs) 列出了公开模块。[各类控件](src/controls/mod.rs)共用[绘制函数和资源缓存](src/draw/mod.rs)。原有 `fluent_ui::extras` 导入仍可使用，新代码可直接从 `collections`、`feedback` 和 `navigation` 导入。

## 设计参考

视觉设计只参考微软资源。优先核对 [WinUI 控件模板和主题资源](https://github.com/microsoft/microsoft-ui-xaml/tree/main/controls/dev)，交互用法参照 [WinUI Gallery](https://github.com/microsoft/WinUI-Gallery) 和 [Windows 设计指南](https://learn.microsoft.com/windows/apps/design/)。自定义组合控件的布局尺寸由本项目定义。通用尺寸、颜色和动画时长分别见[设计参数](src/foundation/tokens.rs)、[主题](src/foundation/theme.rs)和[动画](src/foundation/motion.rs)。

[MIT 许可证](../../LICENSE)
