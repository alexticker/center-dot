# fluent-ui

[English](README.md) · 简体中文

面向 Windows 桌面应用的 Rust 组件库，使用 Direct2D、DirectWrite 和 Windows UI Automation（UIA）。应用通过 [`Element`](src/element/mod.rs) 树声明整个窗口，管理业务数据、操作和本地化文案。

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

直接运行 [gallery.ps1](tests/gallery.ps1) 会使用当前桌面，请在桌面空闲时先关闭 Gallery。如需在独立桌面运行原生窗口测试，请使用下文的 `coverage.ps1 -IncludeDesktop`。

如果自定义了 Cargo 构建目录，可通过脚本的 `-Binary` 参数指定可执行文件路径。

### 测量组件库行覆盖率

[覆盖率脚本](tests/coverage.ps1) 需要 PowerShell 7.4 和与 Rust 编译器兼容的 LLVM 工具。脚本依次在 Rust 工具链、PATH 和 Visual Studio 中查找。也可以用 `-LlvmBin` 指定包含 `llvm-cov.exe` 和 `llvm-profdata.exe` 的目录。

```powershell
pwsh -File crates/fluent-ui/tests/coverage.ps1
pwsh -File crates/fluent-ui/tests/coverage.ps1 -IncludeDesktop
```

第一条命令全程无窗口，先统计组件库单测，再加入 Gallery 测试。第二条还会在独立桌面验证鼠标捕获、窗口重绘、托盘弹窗定位和 UI 自动化命中测试，再检查 Gallery 的全部示例、原生颜色编辑对话框和性能页。运行期间请保持会话解锁。插桩会影响计时结果。

每次运行在 `target/fluent-ui-coverage/<run>` 下生成逐文件 CSV，只统计 `src/` 中有计数的源码行，排除 `tests.rs`、`tests/` 和内联 `#[cfg(test)]` 项。文档测试、性能基准和预览图生成任务单独运行。原始 LCOV 导出仍保留测试代码和示例。

## 创建窗口

该包继承工作区依赖，设置了 `publish = false`。路径相对于使用方的 `Cargo.toml`。根包采用以下写法。

```toml
[dependencies]
fluent-ui = { path = "crates/fluent-ui" }
```

[窗口宿主](src/platform/window/mod.rs)负责 Win32 消息、DPI 变化、绘制和 UIA。`view` 根据当前状态声明整个窗口，`event` 处理操作并更新状态。需要滚动的页面可用 `content_height` 返回内容的测量高度。

```rust
use fluent_ui::{
    Element, ViewContext, layout::Track,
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

    fn view(&mut self, env: ViewContext<Action>) -> Element<'_, Action> {
        let count = Element::label(format!("Clicks {}", self.0), 20., env.pal.text_primary);
        let add = Element::button("Add one", Action::Add, true);
        Element::column(12., [
            (Track::content(), count),
            (Track::content(), add),
        ]).inset([24.; 4])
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

## 布局与更新

- 用 `Element::column`、`row`、`stack`、`grid` 和 `wrap` 组合页面。[Grid](src/foundation/layout/grid/measure.rs) 先确定宽度，再测量文本换行后的高度。`Track::content()` 按内容分配空间，`Track::flex(1.)` 按权重分配剩余空间，`GridCell::span` 支持跨行和跨列。布局引擎不处理宽高相互依赖的循环。
- 对可重排的子项使用 `.key(Key("item", id))`，键应稳定并且在同级内唯一。多个控件可以发送相同的操作。通过 [`NodeId`](src/core/mod.rs) 可定位到特定实例，控件移除后句柄失效。
- 每次呈现时，宿主调用 `view` 获取可借用应用数据的声明树。使用 [`Element::bound`](src/element/mod.rs) 挂载由信号驱动的子树。构建函数在同一父节点和键下只调用一次。通过父布局的轨道或 `.sized(width, height)` 指定空间。移除子树会释放订阅，需要继续保留的数据由应用持有。
- 在 UI 线程上通过 `env.runtime` 创建信号。绑定中的 `get` 跟踪依赖，`peek` 仅读取当前值，`batch` 合并更新。[`Scope`](src/reactive/mod.rs) 管理副作用、绑定、派生值和清理回调。只改变构建函数捕获的值不会更新已挂载的组件。
- [`Element::observe`](src/element/observe.rs) 可在稳定的布局区域内将任意子树绑定到某个值。若动态标签需要推动相邻控件，请通过窗口的 `env.runtime` 创建场景，保存在应用中，再用 [`Element::scene`](src/element/layout.rs) 放进按内容测量的轨道。
- [`Scene::measure`](src/rendering/mod.rs) 根据约束返回理想尺寸，`Scene::prepare` 更新变化的指令。标签变化会重新排布按内容定尺寸的轨道和换行容器。固定布局中的文本变化和滑块数值等状态更新会复用原有几何信息。
- [`View::keyed_column` 和 `keyed_row`](src/rendering/view.rs) 在重排时保留订阅和控件身份。增删或重排会重新整理整个场景的指令。各项等分空间并全部保持挂载。大集合请使用 `Element::virtual_list` 或 `virtual_grid`。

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

[窗口宿主](src/platform/window/mod.rs)将 Windows 的更新矩形传给 [Direct2D 画布](src/draw/canvas.rs)。局部重绘减少光栅化和像素复制，框架仍会遍历控件，更新输入、动画和无障碍信息。

- 使用 `Element::canvas` 绘制自定义图形，使用 `Element::interactive` 声明可点击且带无障碍信息的控件。两个方法都会跳过更新矩形之外的绘制，分配的区域应包含全部视觉内容。
- 绑定变化会自动请求局部重绘。只修改普通业务字段、没有触发绑定失效的事件默认刷新全窗。如果一次事件同时修改绑定值和其他未被覆盖的内容，请调用 `ctx.refresh()` 请求全窗刷新。重新布局时会扩大到容器范围，如果父级依赖测量结果，还可能刷新整个窗口。
- Gallery 用 `Application::scroll_bounds` 将滚轮更新限制在视口内。自定义宿主将 `PAINTSTRUCT.rcPaint` 和相同的 DPI 传给 `D2dCanvas::render_region` 和 `input.begin_paint`，用 `input.schedule_frame(&frames)` 调度动画。

在窗口运行时中创建一次信号并存入应用状态。下面的计数器给按钮分配固定空间。处理操作 1 时调用 `value.update(|n| *n += 1)`，窗口会重绘按钮最近一次布局所在的区域。

```rust
use fluent_ui::{Element, reactive::Signal};

fn counter(value: &Signal<u32>) -> Element<'static, u8> {
    let read = value.clone();
    Element::observe("counter", move || read.get(), |n| {
        Element::button(format!("Clicks {n}"), 1, true)
    }).sized(144., 32.)
}
```

## 单行编辑与输入法

[`TextEdit`](src/primitives/text.rs) 由应用持有，`Element::text_box`、`SearchBox` 和 `NumberEdit` 共用其编辑逻辑。支持 Shift 扩选、Home 和 End、复制、剪切、粘贴、撤销与重做。默认可输入 4096 个 Unicode 标量，最多保留 64 步撤销。光标和选区使用 UTF-8 字节偏移，移动、删除和选择按扩展字素簇处理，能保留组合字符和多码点表情的完整性。Ctrl 加方向键按 Unicode 单词边界移动。目前按文本逻辑顺序编辑，尚未覆盖富文本、双向文本的视觉导航和 TSF 重转换。

将焦点编辑器的 `Event::Character`、`Key`、`PlaceCaret` 和 `Composition` 分别交给 `insert`、`key_modifiers`、`place_caret` 和 `composition`。搜索只在提交文本改变时重新过滤。组字更新和取消仍需刷新显示。[Gallery 搜索示例](examples/gallery/routing.rs)保留了结果页切换前后的撤销历史。

内置宿主用 [IMM32](src/platform/ime.rs) 接收预编辑文本并定位候选窗。若激活编辑器后可能在第一帧之前收到组字消息，实现 `Application::editing` 返回当前编辑状态。自定义宿主可参考 [CenterDot 的消息处理](../../src/app/messages.rs)和[光标定位](../../src/app/render.rs)。无窗口测试直接传递 `Composition`，用 `TextEdit::input` 注入粘贴内容和复制回调。

## 无窗口测试

[`TestApp`](src/testing/mod.rs) 在内存中驱动保留式 `View`。输入方法返回操作消息，由测试代码处理。`commands` 和 `semantics` 会先应用待处理的更新。以下示例验证键盘激活后的焦点和布局复用。原生 UIA 另由[桌面测试](tests/gallery.ps1)验证。

```rust
#[test]
fn binding_preserves_keyboard_focus() {
    use fluent_ui::{rendering::View, testing::TestApp};

    let (mut app, count) = TestApp::with_state(160., 32., |rt| {
        let count = rt.signal(0);
        let label = count.clone();
        let button = View::button("", 1).bind_text(move || format!("Clicks {}", label.get()));
        (button, count)
    });
    let add = app.node_at(0).unwrap();
    assert!(app.focus_node(add));
    assert_eq!(app.enter(), Some(1));
    count.update(|n| *n += 1);
    assert_eq!(app.commands()[0].label, "Clicks 1");
    assert_eq!(app.stats().layouts, 1);
    assert_eq!(app.focused_node(), Some(add));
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

[`D2dCanvas::for_window`](src/draw/canvas.rs) 优先使用硬件加速，必要时回退到软件绘制。`D2dCanvas::new()` 使用软件绘制，便于重复离屏测试。若 `render_region` 返回 `false`，跳过该帧的 UIA 发布。只在 `take_recovery_redraw()` 返回 `true` 时请求一次全窗重绘。

1. 每个窗口保留一份 [`WindowRuntime`](src/input/mod.rs)。用 `Surface`、运行时、客户区尺寸和缩放比例构建 `Frame`。调用 `.margins(left, padding)` 设置边距，再通过 `.show(bar, scroll, fixed, |env| ...)` 返回完整的 `Element` 树。绘制成功后发布 UIA。可参考 [CenterDot 宿主](../../src/app/render.rs)。
2. 通过 `mouse` 处理鼠标事件。先让当前编辑器处理按键，再把剩余按键交给 `navigate`。`begin_frame` 会自动将响应式更新接到窗口重绘。如果运行时的生命周期比窗口长，在销毁窗口前调用 `detach_window`。
3. 在可变借用应用状态前调用 [`uia::message`](src/platform/uia/mod.rs)。在 UI 线程上通过 [`take_request`](src/input/semantics.rs) 处理排队的请求，并使用与发布时相同的自动化 ID 映射。它会核对当前控件身份，防止过期请求误操作替换后的控件。

自定义卡片可参考 [Gallery 目录](examples/gallery/pages.rs)。每个卡片仅用一个交互元素声明无障碍名称和命中区域。缩略图通过 [`Surface`](src/ui.rs) 绘制，不增加 Tab 停靠点。

## 组件和适用范围

| 类别 | 接口和行为 |
| --- | --- |
| 布局与裁剪 | [`Track`、`row`、`column`、`Stack`](src/foundation/layout.rs) 和 [`Grid`](src/foundation/layout/grid.rs) 使用设备无关像素（DIP）。[`Element::viewport(dx, dy, clip)`](src/element/mod.rs) 以父坐标裁剪并平移子坐标，绘制、命中测试和 UIA 共用这套变换。 |
| 浮层 | [顶层浮层](src/layers/mod.rs)接收输入。按 Esc 可关闭浮出控件和对话框，点击外部可关闭浮出控件。关闭后焦点返回仍然存在的锚点。 |
| 无障碍 | [语义容器](src/accessibility/mod.rs)可将控件分组，不增加 Tab 停靠点。列表、页签、树和选择组向 UIA 提供选中关系。`Element::disabled_action` 可让无障碍工具识别禁用按钮。 |
| 集合 | [`virtual_list`](src/controls/collections/list.rs) 和 [`virtual_grid`](src/controls/collections/grid.rs) 仅将已生成的项提供给 UIA，包括预绘区域。`tree_view` 从按深度优先排列的可见行推导无障碍父子关系。`tree_item` 绘制单行。应用管理展开和选中状态。 |
| 设置与反馈 | [设置组件](src/controls/settings/mod.rs)包括自适应卡片、开关和展开器。用 `Element::adaptive_setting` 自动测量行尾控件，或用 [`Element::settings_group`](src/element/settings.rs) 将可选子项排在标题下。调用整棵内容树的 `height_for(width)` 计算滚动范围。[反馈组件](src/controls/feedback/mod.rs)包括徽章、信息栏、进度指示器和工具提示。 |
| 编辑与颜色 | [`NumberEdit`](src/controls/number.rs) 保存整数草稿。Enter 提交，Esc 取消，Tab 先提交再移动焦点。[`dialog::prompt`](src/platform/dialog.rs) 使用支持输入法的原生单行编辑框。[`ColorPicker`](src/controls/color/picker.rs) 可内嵌在页面中，`color::choose` 打开系统选色对话框。 |
| 命令 | [CommandItem](src/controls/commands.rs) 提供标签、图标、启用状态和操作。用 `command_toggle`、`drop_down_button`、`split_button` 或 `command_bar` 组合命令。一个菜单里的操作必须各不相同。溢出命令自动移入菜单。 |
| 视图切换 | [selector_bar 和 icon_selector](src/controls/navigation/selector.rs) 支持左右方向键和 UIA 选择。前者显示文本页签，后者为紧凑的图标组，仍需为每项提供无障碍名称。 |
| 菜单与对话框 | [`Element::combo_box`](src/controls/combo.rs) 通过[输入路由](src/input/routing.rs)接收操作，浮层状态随触发控件一起释放。`Application::tooltip` 同时提供提示和 UIA 帮助文本。[`Popup`](src/platform/popup.rs) 定位原生托盘菜单。使用 `Context::modal` 可在事件处理函数返回后再打开原生对话框。 |

[库入口](src/lib.rs) 列出了公开模块。[各类控件](src/controls/mod.rs)共用[绘制函数和资源缓存](src/draw/mod.rs)。原有 `fluent_ui::extras` 导入仍可使用，新代码可直接从 `collections`、`feedback` 和 `navigation` 导入。

## 设计参考

视觉设计只参考微软资源。优先核对 [WinUI 控件模板和主题资源](https://github.com/microsoft/microsoft-ui-xaml/tree/main/controls/dev)，交互用法参照 [WinUI Gallery](https://github.com/microsoft/WinUI-Gallery) 和 [Windows 设计指南](https://learn.microsoft.com/windows/apps/design/)。自定义组合控件的布局尺寸由本项目定义。通用尺寸、颜色和动画时长分别见[设计参数](src/foundation/tokens.rs)、[主题](src/foundation/theme.rs)和[动画](src/foundation/motion.rs)。

[MIT 许可证](../../LICENSE)
