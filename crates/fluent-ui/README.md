# fluent-ui

English · [简体中文](README.zh-CN.md)

A Rust crate for Windows desktop apps using Direct2D, DirectWrite and Windows UI Automation (UIA). A window can mix per-frame controls and retained components. The app owns domain data, actions and translations.

## Run the Gallery

Use a Windows desktop with Rust and the MSVC build tools. Run these commands from the workspace root.

```powershell
cargo run -p fluent-ui --example gallery
```

The [Gallery](examples/gallery/main.rs) opens with **Featured**, **Recent** and **Favorites**. Open a preview to interact with the control, then expand **Source code** to copy its Rust drawing function. **All controls** and the five categories support both grid and list layouts. Select the category in a detail page's heading to return to it.

Under **Examples**, try **Input form**, **Color picker** and [Lists and feedback](examples/gallery/components/view.rs) to see controls working together. **Performance** and **Settings** stay at the bottom of the navigation pane.

- Press Ctrl+K or Ctrl+F to search by name, description or category. Use ↑ and ↓ to select a result, Enter to open it and Esc to leave search. Alt+← returns to the previous page and restores its scroll position.
- Star a control to pin it to Favorites. Home also lists the last nine controls you opened. The Gallery stores both lists in `%LOCALAPPDATA%\FluentUiGallery\library.txt`.
- To add a sample, register its metadata and Rust code in the [catalog](examples/gallery/samples/catalog.rs), draw its [preview](examples/gallery/samples/preview.rs) and handle actions in [Demo](examples/gallery/samples.rs).

Regular tests run without opening windows. To run the [Gallery checks](tests/gallery-isolated.ps1) while using your desktop, use PowerShell 7.4 or later in an unlocked Windows session. The runner starts the UI Automation client and Gallery on a separate Win32 desktop. It verifies both threads before sending any UI actions and stops if the input desktop changes. It uses a temporary library for favorites and history.

```powershell
cargo test -p fluent-ui
cargo test -p fluent-ui --example gallery
cargo build --release --locked -p fluent-ui --example gallery
pwsh -File crates/fluent-ui/tests/gallery-isolated.ps1 -Binary target/release/examples/gallery.exe -AllSamples
```

The checks exercise keyboard focus and mouse capture by dragging a slider through messages sent directly to the test window. `-AllSamples` also visits every control, expands its code and checks Back navigation. The observer reports foreground, focus, capture and pointer changes on your desktop. A change alone does not fail the run. Seeing a test process own foreground, focus or capture does. Sampling can miss brief changes. The two desktops share CPU and GPU resources.

Use [gallery.ps1](tests/gallery.ps1) directly only on an idle desktop with Gallery closed. The native window tests also use the current desktop. Run those separately with `cargo test -p fluent-ui --lib platform::tests:: -- --ignored --test-threads=1`.

For a custom Cargo target directory, pass the executable path to the script with `-Binary`.

### Measure library line coverage

The [coverage script](tests/coverage.ps1) uses PowerShell 7.4 and LLVM tools compatible with your Rust compiler. It looks in the Rust toolchain, PATH and Visual Studio. Pass `-LlvmBin` to select the directory containing `llvm-cov.exe` and `llvm-profdata.exe`.

```powershell
pwsh -File crates/fluent-ui/tests/coverage.ps1
pwsh -File crates/fluent-ui/tests/coverage.ps1 -IncludeDesktop
```

The first command runs without windows. It reports library unit tests alone, then adds Gallery tests. The second command also runs the isolated desktop checks for all samples, the native color dialog and the performance page. Keep the session unlocked for this run. Instrumentation affects timings.

The per-file CSVs in `target/fluent-ui-coverage/<run>` count instrumented lines under `src/`. They exclude `tests.rs`, `tests/` and inline `#[cfg(test)]` items. Doc tests and ignored tests run separately. The raw LCOV exports retain test code and examples.

## Add a window

This package inherits workspace dependencies and is marked `publish = false`. Use a path relative to the consuming manifest. The root package uses this entry.

```toml
[dependencies]
fluent-ui = { path = "crates/fluent-ui" }
```

The [single-window host](src/platform/window/mod.rs) handles Win32 messages, DPI, drawing and UIA. In this example, `paint` draws a heading every frame and mounts a counter once. The [Gallery Button sample](examples/gallery/samples/preview.rs) also uses `Ui::mount`.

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

## What changes between frames

- **Identity.** Keep one [`WindowRuntime<A, P>`](src/input/mod.rs) per window. `Input` remains an alias. An action is a message, so multiple controls can send it. Wrap a reorderable row in `ui.keyed(Key("item", item.id), |ui| ... )` with a stable `u64` ID unique among siblings. For a custom hit target use `register_keyed`. Use a live [`NodeId`](src/core/mod.rs) with `focus_node` to target one instance. A removed node's handle expires at the end of the pass.
- **Lifetime.** Call `Ui::mount` on every pass where the component belongs. Its builder runs once per parent and key. Omitting the component for a pass drops its subscriptions and local state. Keep values that must survive removal in the app. `Ui::retained` also accepts a constructor and a per-frame drawing closure for custom stateful controls. Changing the key or state type replaces the subtree. For data that changes, read a signal in a binding or pass the current value to the per-frame closure. Capturing a new value in the builder alone has no effect on an existing mount.
- **Bindings.** Create signals from the window's [reactive runtime](src/reactive/mod.rs) on the UI thread. `get` tracks a dependency inside a binding, `peek` reads once, and `batch` coalesces updates. A `Scope` owns effects, bindings, derived values and cleanup callbacks. Equal outputs skip delivery.
- **Rendering.** [`Scene::prepare`](src/rendering/mod.rs) reuses layout while the outer rectangle and collection structure stay unchanged. A label and a state binding on the same control update one cached command. [`View`](src/rendering/view.rs) composes rows, columns, buttons, hyperlinks, text, dividers, spacers, checkboxes, switches, radio groups, sliders, progress bars and rings. You can draw other controls alongside it with `Ui`.

- **Content measurement.** [`Grid::measure_with`](src/foundation/layout/grid/measure.rs) accepts a child measurement callback. Use `Track::content()` for intrinsic dimensions and `GridCell::span` for cells crossing rows or columns. It resolves widths before measuring wrapped height. Cyclic width-for-height dependencies and automatic layout scheduling remain outside this API.
- **Keyed collections.** [`View::keyed_column` and `keyed_row`](src/rendering/view.rs) retain each item's identity and subscriptions across reordering. Supply unique, stable `u64` keys. Changing their order or membership relays out the scene and invalidates the collection bounds. Items share available space equally and stay mounted. For large lists use `virtual_list` or `virtual_grid`.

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

The [window host](src/platform/window/mod.rs) passes the Windows update rectangle to the [Direct2D canvas](src/draw/canvas.rs). The canvas clears, draws and copies pixels within that rectangle. Layout and caret positions stay in full-window DIPs. Retained scenes skip drawing commands outside the rectangle while projecting every control for input, animation and accessibility.

- Hover, local animations and bindings use the last projected bounds. If a control paints beyond its hit target, call `input.set_paint_bounds(area)` after registration. Use `input.needs_paint(area)` to skip expensive bitmap work while keeping registration and state updates active.
- Call `ctx.repaint_from_bindings()` when an event changes only bound values. Add `input.invalidate(area)` for any other known changes. The Gallery limits wheel updates to `Application::scroll_bounds` when the rest of the window stays unchanged. Layout, navigation and theme changes can require a full repaint. This is the default for application events.
- In a custom host, pass `PAINTSTRUCT.rcPaint` and the same DPI to `D2dCanvas::render_region` and `input.begin_paint`. Create one `motion::FrameQueue` per window and call `input.schedule_frame(&frames)` after projection. Use `input.begin_offscreen` for a memory canvas.

## Single-line editing and IME

Keep [`TextEdit`](src/primitives/text.rs) in application state. It powers `ui.text_box`, `SearchBox` and `NumberEdit`. These editors support Shift selection, Home and End, copy, cut, paste, undo and redo. The default buffer accepts 4096 Unicode scalars with 64 undo steps. Positions use UTF-8 byte offsets. Movement, deletion and selection respect extended grapheme clusters, including emoji sequences. Ctrl+Arrow uses Unicode word boundaries. Editing follows logical text order. Rich text, bidirectional visual navigation and TSF reconversion remain unsupported.

Route `Event::Character`, `Key`, `PlaceCaret` and `Composition` to the focused editor's `insert`, `key_modifiers`, `place_caret` and `composition` methods. Repaint on preedit and cancellation. Update search results only when the committed text changes. [Gallery search](examples/gallery/routing.rs) preserves undo history across result-page transitions.

The built-in host uses [IMM32](src/platform/ime.rs) for inline composition and candidate positioning. Override `Application::editing` to accept input before the first paint after activation. For custom hosts, see the [CenterDot message loop](../../src/app/messages.rs) and [caret placement](../../src/app/render.rs). Headless tests can supply `Composition` directly and inject paste text and a copy callback into `TextEdit::input`.

## Test without opening a window

Append this test to the counter example. [`TestApp`](src/testing/mod.rs) mounts the scene in memory. Its input methods return actions for the test to handle. `commands` and `semantics` apply pending updates. The [desktop checks](tests/gallery.ps1) cover native UIA separately.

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

The [canvas](src/draw/canvas.rs) attempts to recreate a lost Direct2D target. If `render_region` returns `false`, skip UIA publication for that frame and call `take_recovery_redraw()`. Request one full repaint if it returns `true`. A successful presentation enables the next retry.

1. Call `begin_frame(hwnd)` on the window runtime. Draw base content with [`Ui`](src/ui.rs) and any open layers in order from bottom to top. Call `ui.finish(fixed)` once to draw the combo flyout, retire missing controls and draw focus. Then call `publish` or `publish_with_help`. The built-in host already performs these steps.
2. Route mouse events through `mouse`. Let the active editor handle keys before `navigate`. `begin_frame` connects reactive updates to Win32 invalidation. Call `detach_window` before destroying a window if its runtime will outlive it.
3. Call [`uia::message`](src/platform/uia/mod.rs) before borrowing mutable application state. Handle queued requests on the UI thread with [`take_request`](src/input/semantics.rs), using the same automation ID mapping as publication. It checks the live target so a stale request cannot operate on a replacement control.

For custom controls, the [interaction primitives](src/primitives/mod.rs) expose button, toggle and slider state independently of drawing. Use the [Fluent painters](src/fluent.rs) on `Surface` or supply your own visuals. The [display page](../../src/ui/display.rs) mixes a mounted Recenter button with existing controls.

## Components and limits

| Area | APIs and behavior |
| --- | --- |
| Layout and clipping | [`Track`, `row`, `column`, `Stack`](src/foundation/layout.rs) and [`Grid`](src/foundation/layout/grid.rs) use device-independent pixels. [`ui.viewport(dx, dy, clip, paint)`](src/controls/navigation/mod.rs) clips in parent coordinates and translates child coordinates for drawing, hit testing and UIA. |
| Layers | [`open_layer(anchor, policy)`](src/layers/mod.rs) opens an input scope for a live `NodeId`. Draw its contents with `ui.layer(anchor, ...)`. The top layer receives input. Escape closes both `Policy::FLYOUT` and `Policy::DIALOG`, while outside clicks dismiss only the flyout. Closing restores focus to a surviving anchor. |
| Accessibility | [`ui.group_scope`](src/input/semantics.rs) creates a named [semantic container](src/accessibility/mod.rs) without a pointer target or tab stop. Lists, tabs, trees and choice groups expose selection relationships. Use `disabled_action` for discoverable disabled buttons. |
| Collections | [`virtual_list`](src/controls/collections/list.rs) and [`virtual_grid`](src/controls/collections/grid.rs) expose only materialized items, including overscan, to UIA. `tree_view` derives accessible parents from visible rows in depth-first order. `tree_item` draws a single row. The app owns expansion and selection. |
| Settings and feedback | [Settings](src/controls/settings/mod.rs) includes adaptive cards, toggles and expanders. Use `SettingsCard::height_for` to calculate scroll extents. [Feedback](src/controls/feedback/mod.rs) includes badges, info bars, progress indicators and tooltips. |
| Editing and color | [`NumberEdit`](src/controls/number.rs) keeps an integer draft. Enter commits, Esc cancels and Tab commits before navigation. [`dialog::prompt`](src/platform/dialog.rs) uses a native single-line edit with IME support. [`ColorPicker`](src/controls/color/picker.rs) is inline. `color::choose` opens the system dialog. |
| Commands | [CommandItem](src/controls/commands.rs) carries a label, icon, enabled state and action for `command_toggle`, `drop_down_button`, `split_button` and `command_bar`. Give each command within a menu a distinct action. Extra toolbar commands move into the overflow menu. |
| Switching views | [selector_bar and icon_selector](src/controls/navigation/selector.rs) support left and right arrow navigation and UIA selection. The first uses text tabs. The second uses compact icons with separate accessible names. |
| Menus and dialogs | The host handles [`Ui::combo_box`](src/controls/combo.rs). `Application::tooltip` supplies hints and UIA help text. [`Popup`](src/platform/popup.rs) positions native tray menus. Use `Context::modal` to defer a native dialog until the event handler returns. |

[lib.rs](src/lib.rs) lists public modules. [Drawing and resource caches](src/draw/mod.rs) are shared by the [control families](src/controls/mod.rs). Existing `fluent_ui::extras` imports still work. New code can import `collections`, `feedback` and `navigation` directly.

## Design references

Use only Microsoft resources for visual design. Start with [WinUI templates and theme resources](https://github.com/microsoft/microsoft-ui-xaml/tree/main/controls/dev), check the [WinUI Gallery](https://github.com/microsoft/WinUI-Gallery) for usage, and follow [Windows design guidance](https://learn.microsoft.com/windows/apps/design/). Local composite controls have their own layout choices. Shared dimensions, colors and animation timings live in [tokens](src/foundation/tokens.rs), [theme](src/foundation/theme.rs) and [motion](src/foundation/motion.rs).

[MIT license](../../LICENSE)
