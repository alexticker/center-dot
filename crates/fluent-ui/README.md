# fluent-ui

English · [简体中文](README.zh-CN.md)

Build Windows desktop apps in Rust with Direct2D, DirectWrite and Windows UI Automation (UIA). Return the whole window as an [`Element`](src/element/mod.rs) tree. The application owns its data, actions and translations.

## Run the Gallery

Use a Windows desktop with Rust and the MSVC build tools. Run these commands from the workspace root.

```powershell
cargo run -p fluent-ui --example gallery
```

The [Gallery](examples/gallery/main.rs) opens with **Featured**, **Recent** and **Favorites**. Open a preview to interact with the control, then expand **Source code** to copy its Rust declaration. **All controls** and the five categories support both grid and list layouts. Select the category in a detail page's heading to return to it.

Under **Examples**, try **Input form**, **Color picker** and [Lists and feedback](examples/gallery/components/view.rs) to see controls working together. **Performance** and **Settings** stay at the bottom of the navigation pane.

- Press Ctrl+K or Ctrl+F to search by name, description or category. Use ↑ and ↓ to select a result, Enter to open it and Esc to leave search. Alt+← returns to the previous page and restores its scroll position.
- Star a control to pin it to Favorites. Home also lists the last nine controls you opened. The Gallery stores both lists in `%LOCALAPPDATA%\FluentUiGallery\library.txt`.
- To add a sample, register its metadata and Rust code in the [catalog](examples/gallery/samples/catalog.rs), compose its [preview](examples/gallery/samples/preview.rs) and handle actions in [Demo](examples/gallery/samples.rs).

Regular tests run without opening windows. To run the [Gallery checks](tests/gallery-isolated.ps1) while using your desktop, use PowerShell 7.4 or later in an unlocked Windows session. The runner starts the UI Automation client and Gallery on a separate Win32 desktop. It verifies both threads before sending any UI actions and stops if the input desktop changes. It uses a temporary library for favorites and history.

```powershell
cargo test -p fluent-ui
cargo test -p fluent-ui --example gallery
cargo build --release --locked -p fluent-ui --example gallery
pwsh -File crates/fluent-ui/tests/gallery-isolated.ps1 -Binary target/release/examples/gallery.exe -AllSamples
```

The checks exercise keyboard focus and mouse capture by dragging a slider through messages sent directly to the test window. `-AllSamples` also visits every control, expands its code and checks Back navigation. The observer reports foreground, focus, capture and pointer changes on your desktop. A change alone does not fail the run. Seeing a test process own foreground, focus or capture does. Sampling can miss brief changes. The two desktops share CPU and GPU resources.

Use [gallery.ps1](tests/gallery.ps1) directly only on an idle desktop with Gallery closed. To include native window tests on a private desktop, use `coverage.ps1 -IncludeDesktop` below.

For a custom Cargo target directory, pass the executable path to the script with `-Binary`.

### Measure library line coverage

The [coverage script](tests/coverage.ps1) uses PowerShell 7.4 and LLVM tools compatible with your Rust compiler. It looks in the Rust toolchain, PATH and Visual Studio. Pass `-LlvmBin` to select the directory containing `llvm-cov.exe` and `llvm-profdata.exe`.

```powershell
pwsh -File crates/fluent-ui/tests/coverage.ps1
pwsh -File crates/fluent-ui/tests/coverage.ps1 -IncludeDesktop
```

The first command runs without windows. It reports library unit tests alone, then adds Gallery tests. The second command also tests mouse capture, repainting, tray popup placement and UI Automation hit testing on a private desktop. It then checks all Gallery samples, the native color editor and the performance page. Keep the session unlocked for this run. Instrumentation affects timings.

The per-file CSVs in `target/fluent-ui-coverage/<run>` count instrumented lines under `src/`. They exclude `tests.rs`, `tests/` and inline `#[cfg(test)]` items. Doc tests, benchmarks and preview generation run separately. The raw LCOV exports retain test code and examples.

## Add a window

This package inherits workspace dependencies and is marked `publish = false`. Use a path relative to the consuming manifest. The root package uses this entry.

```toml
[dependencies]
fluent-ui = { path = "crates/fluent-ui" }
```

The [window host](src/platform/window/mod.rs) handles Win32 messages, DPI changes, rendering and UIA. `view` describes the window from the current model. `event` updates the model. For scrollable pages, return the measured content extent from `content_height`.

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

`window::run_many` starts several windows of the same application type. In an event handler, `ctx.open_window(other)` can open a different application type on the same UI thread. Each window has its own runtime and accessibility tree. The message loop exits when the last window closes.

## Layout and updates

- Use `Element::column`, `row`, `stack`, `grid` and `wrap` to compose a page. [Grid](src/foundation/layout/grid/measure.rs) resolves widths before measuring the height of wrapped text. `Track::content()` measures the child, `Track::flex(1.)` shares the extra space and `GridCell::span` spans multiple tracks. The layout engine does not solve cycles where width and height depend on each other.
- Give a reorderable child a stable key with `.key(Key("item", id))`. Sibling keys must be unique. Multiple controls can send the same action. A live [`NodeId`](src/core/mod.rs) identifies a specific instance until removal.
- The host calls `view` for each presentation. A returned tree can borrow from the model. Use [`Element::bound`](src/element/mod.rs) for a subtree driven by signals. Its builder runs once per parent and key. Set the slot size with a parent track or `.sized(width, height)`. Removing the subtree releases its subscriptions. Keep data that must survive removal in the model.
- Create signals on the UI thread through `env.runtime`. Inside a binding, `get` tracks dependencies, `peek` reads once and `batch` coalesces updates. A [`Scope`](src/reactive/mod.rs) owns effects, bindings, derived values and cleanup callbacks. Capturing a new value in the builder alone has no effect on an existing mount.
- [`Element::observe`](src/element/observe.rs) binds any subtree to a value in a stable slot. For a dynamic label that moves neighboring controls, wrap a model-owned scene in [`Element::scene`](src/element/layout.rs). Create the scene with the window's `env.runtime` and place it in a content track.
- [`Scene::measure`](src/rendering/mod.rs) reports the desired size under the supplied constraints. `Scene::prepare` patches changed commands. Label changes reflow content tracks and wrapping panels. A fixed layout reuses its geometry for text changes. State updates such as a slider value keep the existing layout.
- [`View::keyed_column` and `keyed_row`](src/rendering/view.rs) keep subscriptions and identity across reordering. Changes in membership or order repack the scene. All items stay mounted and get equal space. Use `Element::virtual_list` or `virtual_grid` for large data sets.

### Bind control state

The [Gallery CheckBox sample](examples/gallery/samples/preview.rs) uses `bind_checked` for the options and `bind_check_state` for their parent. Returning `None` shows a mixed selection. Use `bind_text` independently to change a label. The host applies actions to its signals.

This standalone example shares one signal across a slider, a read-only progress bar and a button. `bind_enabled` applies to push buttons. Disabled buttons stay accessible and leave the tab order.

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

## Partial repainting

The [window host](src/platform/window/mod.rs) sends the Windows update rectangle to the [Direct2D canvas](src/draw/canvas.rs). Local painting reduces rasterization and copying. The framework still visits controls to update input, animation and accessibility.

- Use `Element::canvas` for custom graphics and `Element::interactive` for an accessible click target. Both skip drawing outside their bounds. Include the full visual in the allocated rectangle.
- Tracked bindings request a repaint automatically. An event that changes ordinary model fields without invalidating a binding defaults to a full repaint. If the same event changes bound values and untracked content elsewhere, call `ctx.refresh()` to request the full window. Reflow can also invalidate a containing scene or the whole window when its parent depends on the measured size.
- The Gallery uses `Application::scroll_bounds` to limit wheel updates to the viewport. For a custom host, pass `PAINTSTRUCT.rcPaint` and matching DPI to `D2dCanvas::render_region` and `input.begin_paint`. Schedule animations with `input.schedule_frame(&frames)`.

Create the signal once on the window runtime and store it in the model. This counter reserves a fixed slot. Calling `value.update(|n| *n += 1)` in response to action 1 repaints the button at its latest position.

```rust
use fluent_ui::{Element, reactive::Signal};

fn counter(value: &Signal<u32>) -> Element<'static, u8> {
    let read = value.clone();
    Element::observe("counter", move || read.get(), |n| {
        Element::button(format!("Clicks {n}"), 1, true)
    }).sized(144., 32.)
}
```

## Single-line editing and IME

Keep [`TextEdit`](src/primitives/text.rs) in application state. It powers `Element::text_box`, `SearchBox` and `NumberEdit`. These editors support Shift selection, Home and End, copy, cut, paste, undo and redo. The default buffer accepts 4096 Unicode scalars with 64 undo steps. Positions use UTF-8 byte offsets. Movement, deletion and selection respect extended grapheme clusters, including emoji sequences. Ctrl+Arrow uses Unicode word boundaries. Editing follows logical text order. Rich text, bidirectional visual navigation and TSF reconversion remain unsupported.

Route `Event::Character`, `Key`, `PlaceCaret` and `Composition` to the focused editor's `insert`, `key_modifiers`, `place_caret` and `composition` methods. Repaint on preedit and cancellation. Update search results only when the committed text changes. [Gallery search](examples/gallery/routing.rs) preserves undo history across result-page transitions.

The built-in host uses [IMM32](src/platform/ime.rs) for inline composition and candidate positioning. Override `Application::editing` to accept input before the first paint after activation. For custom hosts, see the [CenterDot message loop](../../src/app/messages.rs) and [caret placement](../../src/app/render.rs). Headless tests can supply `Composition` directly and inject paste text and a copy callback into `TextEdit::input`.

## Test without opening a window

[`TestApp`](src/testing/mod.rs) drives a retained `View` in memory. It returns actions for the test to handle. `commands` and `semantics` apply pending updates. This example checks focus and layout reuse after a keyboard action. The [desktop checks](tests/gallery.ps1) exercise native UIA separately.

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

Use `click`, `tab`, `shift_tab` and `resize` to test pointer input, focus and layout. `stats()` counts layout passes and patched commands. `passes()` counts input rebuilds. The harness creates no drawing target or COM providers.

## Gallery performance tests

Run `cargo run --release -p fluent-ui --example gallery`, open **Performance**, choose **100%**, **150%** or **225%**, then select **Run tests**. A worker thread measures seven scenarios on a private memory bitmap. You can cancel between frames. The page keeps the latest report for each scale until you close the Gallery.

The [benchmark](examples/gallery/performance/runner.rs) renders the actual Gallery at 960 × 600 DIPs. Each case warms up for 8 frames, then records 101 frames. **Median** and **P95** are elapsed milliseconds per update using nearest-rank percentiles. **Repainted** is the mean fraction of the client rectangle repainted. All bars share a time scale. **Time vs. full** compares each partial update with a full redraw of the same scenario. A negative value means the partial update took less time. Lower timing values mean less time spent per update.

- **Scroll** moves the All controls page by 48 DIPs and back. Compare repainting the full window with repainting the scroll viewport.
- **Settings** measures a full frame of the settings page.
- **Counter** and **CheckBox** update live bindings. The full and local cases apply the same changes. Local bounds come from the runtime. A separate regression test compares pixels after both directions of each update.

Timing includes the state change, layout and input projection, software Direct2D rendering, and a GDI flush. The opaque target uses a fixed light palette with animations and UIA disabled. These measurements exclude desktop composition and game rendering. Compare results from the same build profile and a similar system load.

Run the complete matrix without a window from the workspace root.

```powershell
cargo test --release --locked -p fluent-ui --example gallery gallery_frame_cost -- --ignored --nocapture --test-threads=1
```

The isolated UI Automation test exercises the live performance page at 150% and verifies report retention.

```powershell
cargo build --release --locked -p fluent-ui --example gallery
pwsh -File crates/fluent-ui/tests/gallery-isolated.ps1 -Binary target/release/examples/gallery.exe -PerformanceOnly
```

Export light, dark, narrow and report previews to BMP files without opening a window. A release build measures all seven scenarios at 100% for the report.

```powershell
$env:GALLERY_PREVIEWS = Join-Path $env:TEMP 'fluent-ui-previews'
cargo test --release --locked -p fluent-ui --example gallery gallery_previews -- --ignored
```

## Runtime and settings microbenchmarks

Run these probes from the workspace root. Each warms up before measuring 101 samples and reporting median and P95 times. The default test run skips these probes.

```powershell
cargo test --release --locked -p fluent-ui --lib stable_snapshot_cost -- --ignored --nocapture --test-threads=1
cargo test --release --locked -p fluent-ui --test runtime_perf -- --ignored --nocapture --test-threads=1
cargo test --release --locked -p center-dot --bin center-dot ui::tests::settings_frame_cost -- --ignored --nocapture --test-threads=1
```

The [snapshot probe](src/platform/uia/tests.rs) times focus updates on a stable UIA tree, excluding input construction and COM calls. The [runtime probe](tests/runtime_perf.rs) measures input projection, node lookup, Tab navigation, animation sampling, layout reuse and text bindings without drawing. The [settings probe](../../src/ui/tests.rs) renders the four CenterDot pages at 760 × 612 DIPs using software Direct2D and an opaque memory DC. These probes exclude desktop composition, a UIA client or the overlay. A scene can reuse its layout and still repaint the full window.

## Integrate a custom host

[`D2dCanvas::for_window`](src/draw/canvas.rs) prefers hardware acceleration with software fallback. `D2dCanvas::new()` uses software for repeatable offscreen draws. If `render_region` returns `false`, skip UIA publication for that frame. Request one full repaint if `take_recovery_redraw()` returns `true`.

1. Keep one [`WindowRuntime`](src/input/mod.rs) per window. Build a `Frame` from `Surface`, the runtime, the client size and scale. Apply `.margins(left, padding)` and call `.show(bar, scroll, fixed, |env| ...)` with a closure that returns the whole `Element` tree. Publish UIA after a successful draw. See the [CenterDot host](../../src/app/render.rs).
2. Route mouse events through `mouse`. Let the active editor handle keys before `navigate`. `begin_frame` connects reactive updates to Win32 invalidation. Call `detach_window` before destroying a window if its runtime will outlive it.
3. Call [`uia::message`](src/platform/uia/mod.rs) before borrowing mutable application state. Handle queued requests on the UI thread with [`take_request`](src/input/semantics.rs), using the same automation ID mapping as publication. It checks the live target so a stale request cannot operate on a replacement control.

Use the [Gallery directory](examples/gallery/pages.rs) as a reference for custom cards. A single interactive element owns the accessible name and hit target. Its thumbnail draws with [`Surface`](src/ui.rs) and adds no extra tab stops.

## Components and limits

| Area | APIs and behavior |
| --- | --- |
| Layout and clipping | [`Track`, `row`, `column`, `Stack`](src/foundation/layout.rs) and [`Grid`](src/foundation/layout/grid.rs) use device-independent pixels. [`Element::viewport(dx, dy, clip)`](src/element/mod.rs) clips in parent coordinates and translates child coordinates for drawing, hit testing and UIA. |
| Layers | The [top layer](src/layers/mod.rs) receives input. Escape closes both flyouts and dialogs. Outside clicks dismiss flyouts. Closing restores focus to the anchor if it still exists. |
| Accessibility | [Semantic containers](src/accessibility/mod.rs) group controls without adding tab stops. Lists, tabs, trees and selection groups expose selection relationships. `Element::disabled_action` keeps a disabled button discoverable. |
| Collections | [`virtual_list`](src/controls/collections/list.rs) and [`virtual_grid`](src/controls/collections/grid.rs) expose only materialized items, including overscan, to UIA. `tree_view` derives accessible parents from visible rows in depth-first order. `tree_item` draws a single row. The app owns expansion and selection. |
| Settings and feedback | [Settings](src/controls/settings/mod.rs) includes adaptive cards, toggles and expanders. Use `Element::adaptive_setting` to measure the trailing control, or [`Element::settings_group`](src/element/settings.rs) to place optional rows under a header. Measure the content tree with `height_for(width)` for scrolling. [Feedback](src/controls/feedback/mod.rs) includes badges, info bars, progress indicators and tooltips. |
| Editing and color | [`NumberEdit`](src/controls/number.rs) keeps an integer draft. Enter commits, Esc cancels and Tab commits before navigation. [`dialog::prompt`](src/platform/dialog.rs) uses a native single-line edit with IME support. [`ColorPicker`](src/controls/color/picker.rs) is inline. `color::choose` opens the system dialog. |
| Commands | [CommandItem](src/controls/commands.rs) carries a label, icon, enabled state and action for `command_toggle`, `drop_down_button`, `split_button` and `command_bar`. Give each command within a menu a distinct action. Extra toolbar commands move into the overflow menu. |
| Switching views | [selector_bar and icon_selector](src/controls/navigation/selector.rs) support left and right arrow navigation and UIA selection. The first uses text tabs. The second uses compact icons with separate accessible names. |
| Menus and dialogs | [`Element::combo_box`](src/controls/combo.rs) uses [input routing](src/input/routing.rs). Its flyout state belongs to the trigger node. `Application::tooltip` supplies hints and UIA help text. [`Popup`](src/platform/popup.rs) positions native tray menus. Use `Context::modal` to defer a native dialog until the event handler returns. |

[lib.rs](src/lib.rs) lists public modules. [Drawing and resource caches](src/draw/mod.rs) are shared by the [control families](src/controls/mod.rs). Existing `fluent_ui::extras` imports still work. New code can import `collections`, `feedback` and `navigation` directly.

## Design references

Use only Microsoft resources for visual design. Start with [WinUI templates and theme resources](https://github.com/microsoft/microsoft-ui-xaml/tree/main/controls/dev), check the [WinUI Gallery](https://github.com/microsoft/WinUI-Gallery) for usage, and follow [Windows design guidance](https://learn.microsoft.com/windows/apps/design/). Local composite controls have their own layout choices. Shared dimensions, colors and animation timings live in [tokens](src/foundation/tokens.rs), [theme](src/foundation/theme.rs) and [motion](src/foundation/motion.rs).

[MIT license](../../LICENSE)
