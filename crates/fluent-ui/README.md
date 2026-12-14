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

The [window host](src/platform/window/mod.rs) handles Win32 messages, DPI changes, rendering and UIA. `view` describes the window from the current model. `event` updates the model. The root page measures its scrollable content during layout.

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

## Migrating an existing application

The application, custom controls and test host all return [`Element`](src/element/mod.rs). Update the call sites together.

| Previous API | Current API |
| --- | --- |
| `rendering::View`, `Scene`, `Element::bound` or `Element::scene` | Return `Element` directly. Use [`Element::observe`](src/element/observe.rs) for a derived subtree and [value bindings](src/element/live.rs) for individual controls. The command renderer is internal. |
| `View::keyed_column` or `keyed_row` | Supply `Signal<Vec<u64>>` to `Element::keyed_stack` for a vertical collection. For other layouts map the IDs to keyed children in an observed `row`, `grid` or `wrap`. |
| `Application::page_top`, `content_height`, `ViewContext::bar` | Remove the extra extent calculations. Use `body.scrolling(page, fixed, header_height, env.scroll, chrome)` or `body.page(page, fixed, &env, title, rail, header)`. |
| `Frame::show(bar, scroll, …)` | Call `frame.show(scroll, fixed, view)`. Read `input.scroll_position()` after presentation and `input.scrollbar(client_height, scroll)` for input routing. |
| `Event::PlaceCaret { action, x, extend }` | Handle `y` for multiline text or use `..` in a single-line pattern. Route `TextSelection` and `Realize` for accessible editors and virtual collections. |
| Test builders returning retained commands | Return elements to [`TestApp`](src/testing/mod.rs). Use `semantics`, `snapshot`, `last_damage` and `stats` to check observable results. |

## Layout and scrolling

- Compose [panels](src/element/layout.rs) in device-independent pixels (DIPs). `stack` places children at their natural heights. `row` and `column` accept `Track::content()`, `Track::fixed(n)` and `Track::flex(weight)`. [Grid](src/foundation/layout/grid/measure.rs) resolves columns before measuring wrapped content and supports spans. Cyclic width and height dependencies remain unsupported.
- Use `inset` for padding, `overlay` for overlapping children, and `at` for absolute coordinates. An overlay measures the furthest edges of absolute slots. A custom canvas has no intrinsic size until its parent or its own `sized` or `measured` declaration supplies one.
- [Gallery](examples/gallery/main.rs) places its body below fixed chrome. [CenterDot](../../src/ui/mod.rs) uses a settings page with a pinned preview. Its body uses window coordinates and includes the header inset. The host clamps the requested scroll position when layout changes. Save the resulting offset when navigating away.
- Use `input.request_reveal(key)` to bring a keyed section of a root stack or grid into view after expanding it. [Nested scrolling](src/input/scroll.rs) uses `Element::scroll_view(&offset, child, height)` with an `input::ScrollOffset` kept in the model. Wheel movement reaches the innermost viewport first. Its unused distance passes up to the parent. Thumb drag, focus reveal and hit testing share the projected bounds.
- [`Element::style`](src/style.rs) scopes accent, foreground, card fill, padding, text scale and control state colors. High contrast preserves the system colors. [Settings cards](src/controls/settings/mod.rs) can wrap descriptions and move controls below their labels. `SettingsCard::height_for(width, trailing_width)` exposes their measured height.

## Data and local updates

Create signals through `env.runtime` on the UI thread and keep them in your model. A tracked `get()` subscribes to changes. `peek()` reads the current value once. Use `batch` for related writes. A [`Scope`](src/reactive/mod.rs) owns effects, derived values and cleanup. [Selectors](src/reactive/selector.rs) notify only rows whose membership changes. Use `scope.selector(current).is(id)` for single selection or `scope.set_selector(set).contains(id)` for multiple selection, keeping one selector per collection.

- Give movable siblings stable, unique keys. A [`NodeId`](src/core/mod.rs) identifies a live instance, even when multiple controls share an action. Removing the node retires its subscriptions. Store drafts that should survive removal outside the view.
- Use `Element::observe(key, read, build)` to derive a measured child. The child is built once per declaration, even when the parent measures it more than once. Keep `read` pure because measurement and subscription can both read the value. A fresh declaration reconnects the current captures.
- Bind an individual property with `button_text`, `button_enabled`, `text_value`, `check_state`, `toggle_value`, `slider_value` or `progress_value`. A `check_state` callback returning `None` displays a mixed selection. See the [Button and CheckBox previews](examples/gallery/samples/preview.rs).
- A root stack of bound rows can update changed values and reuse unaffected geometry and input targets. Structural changes, changed text height, active capture and changes to the environment can trigger a full pass. Mixed trees can still run `view` and project input during a partial repaint. A small dirty rectangle alone does not guarantee a small layout pass.
- For application-owned fields, mark each dependent with `.invalidate_on(key)` and call `input.invalidate_keys([field, preview])`. The runtime maps dependencies through scrolling, clipping and DPI. Multiple regions can be repainted in one frame. A missing key returns `false` so the host can request a full repaint. See the [CenterDot field](../../src/ui/fields.rs) and [host](../../src/app/render.rs).
- [`Task<T, E>`](src/reactive/task.rs) runs work outside the UI thread. Starting a new request cancels the previous token. Check `is_cancelled()` inside long tasks and use the window's repaint notifier to wake the UI. Read results on the UI thread with `take()`.

## Interactive examples

Search for these names in the Gallery. Each [example](examples/gallery/samples/advanced.rs) includes an interactive preview and a source snippet.

| Control | Model and events |
| --- | --- |
| [ItemsRepeater](src/controls/repeater.rs) | Keep `ItemsRepeater::new(count, estimated_height)` in the model. Give `Element::items_repeater` a stable ID function and an item builder. `set_columns` uses the tallest cell in each row. Call `invalidate(index)` for a size change and `remap(count, locate)` after edits or reordering. `navigate` and `reveal` handle keyboard and UIA navigation. |
| [AutoSuggestBox](src/controls/suggest.rs) | Start a search after a committed edit. Call `poll` before building the next view. Pass keys to `key` before the editor. Handle `Retry`, `Chosen` and pointer selection. `dismiss` cancels the request on blur. `set_results` supplies local suggestions. |
| [Multiline TextBox](src/primitives/text.rs) | Use `TextEdit::multiline` with `Element::text_box`. `place_caret_at(x, y, extend)` maps the pointer into wrapped text. The sample also switches to read-only mode. |
| [TeachingTip](src/controls/teaching.rs) | Supply distinct actions for the trigger, optional action and close button. The tip avoids the window edge, follows its clipped target and closes when the target disappears. Dismissal restores the live trigger's focus. |

The repeater sample lets you jump to the last of a million rows, insert or remove an item at the start and switch between list and grid. Unvisited rows use estimates. [Sparse height blocks](src/controls/repeater.rs) and 64-bit offsets preserve the first visible ID and its in-row offset across remeasurement. The item builder still runs for the viewport and overscan on a normal presentation. Keep long-lived item state keyed in the model. For fixed pitches, `virtual_list` and `virtual_grid` use direct indexing.

UIA clients can find a virtual item by `item/{index}` or enumerate it through ItemContainer. Handle `Event::Realize(key, index)` by calling `repeater.reveal(index)`. A membership or ordering change invalidates old virtual handles. The fixed-pitch helpers expose their materialized items.

### Editing and accessibility

[`TextInputClient`](src/primitives/text.rs) uses UTF-8 byte offsets and client DIPs. The native accessibility boundary converts to screen pixels. Text selection and deletion respect grapheme clusters. The default plain-text editor accepts 4,096 Unicode scalars, with a 128-scalar limit for search. Multiline input converts CRLF to LF. Rich text, multiple selections and visual bidirectional navigation remain unsupported.

Route `Character`, `Key`, `PlaceCaret`, `TextSelection` and `Composition` to the focused editor. Redraw on preedit and cancellation. Update search results on commit. The host uses [IMM32](src/platform/ime.rs) for composition and candidate placement. Override `Application::editing` to accept input immediately after activation. The [UIA provider](src/platform/uia/mod.rs) exposes TextPattern for selection, movement, search, bounds and scrolling. [Semantic groups](src/accessibility/mod.rs) organize lists, tabs, trees and selection relationships.

### Extending the library

[`Element::custom`](src/element/custom.rs) accepts state, measurement and presentation callbacks. Register a button, toggle, slider or passive semantic target through the supplied control context. Put drawing inside `paint` so a clean tile can skip rasterization. `Element::custom_panel` accepts child elements and a layout function returning desired size and child slots. For a noninteractive visual use `Element::canvas`.

Other built-ins include [commands](src/controls/commands.rs), [selection and navigation](src/controls/navigation/mod.rs), [feedback](src/controls/feedback/mod.rs), [integer editing](src/controls/number.rs) and the [inline color picker](src/controls/color/picker.rs). `color::choose` opens the system dialog. Use `Context::modal` for deferred native dialogs and [`Popup`](src/platform/popup.rs) for tray menus. See [library exports](src/lib.rs).

Use `Element::component(key, create, build)` for a stateful component in a stable slot. The creation callback receives a reactive scope. Register cleanup and create tasks there. The builder can borrow its state until the current frame is painted. Replacing the key or state type disposes the old scope. Assign an explicit size when a parent needs the component's preferred height.

The [external integration examples](tests/custom_elements.rs) build a slider, a scrolling panel and a virtual collection using only the public API. They also check component cleanup at replacement and window shutdown.

## Windowless tests

[`TestApp::with_model`](src/testing/mod.rs) runs a real element tree against a software Direct2D target. Supply a model, a declaration and an event function. `TestApp::new` works for simple static examples. Pointer actions can dispatch events to the model. Keyboard helpers return navigation outcomes for assertions. `theme`, `resize`, `advance` and `set_clipboard` let tests control the environment.

For a scrolling page, use `env.scroll` in the declaration and pass the application's pinned-control predicate to `app.set_fixed`. The host routes wheel movement, thumb drags, page keys, Tab and UIA reveal requests. Assert the resulting offset through `app.runtime().scroll_position()`. The [host tests](src/testing/tests.rs) also cover nested viewports and resize.

```rust
use fluent_ui::{Element, testing::TestApp};

#[test]
fn updates_preserve_keyboard_focus() {
    let mut app = TestApp::<u8, _>::with_model(
        280., 120., None,
        |model, env| {
            let n = model.get_or_insert_with(|| env.runtime.signal(0_u32)).clone();
            Element::stack(8., [
                Element::button_text("count", 1, true, move || format!("Count {}", n.get())),
                Element::button("Reset", 2, false),
            ])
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

Use `snapshot` and `assert_matches` to compare a partial frame with a freshly built full frame. For two frames of the same window, `after.changes_since(&before)` uses the native UIA differ to report structure, focus and property changes. Use `app.find` with an automation ID to obtain a live node and `app.request` to dispatch a validated provider action.

The [control integration tests](src/controls/tests/advanced.rs) exercise real hit testing, accessible names, popup placement and captured-item recycling without opening a window. Native focus, IME and COM behavior require separate integration checks.

## Rendering and diagnostics

[Window presentation](src/draw/presenter.rs) separates the requested mode from the actual backend. `D2dCanvas::for_window()` prefers hardware rasterization and falls back to software. `Auto` currently selects the DC presentation path. Choose `composition` or `dc` through `FLUENT_UI_BACKEND` before launch, or call `Context::set_presentation` with a `Presentation`. DXGI and DirectComposition are opt-in. Presentation failures can fall back to DC. The layer cache defaults to 16 MiB. Set `layer_budget` to zero to disable it or `compose_motion` to false to disable compositor animation independently.

For a custom host, keep one `WindowRuntime` per window. Pass the client update regions to `D2dCanvas::render_window` and begin the corresponding input pass with `begin_paint_regions`. Construct `Frame::new` from the surface, runtime, DIP size and scale. Call `show` once. Publish accessibility only after a successful draw. If `take_recovery_redraw()` returns true, request a full repaint. [CenterDot](../../src/app/render.rs) demonstrates the sequence.

Enable `Application::INSPECTOR` to reserve F12. In Gallery, F12 toggles the inspector, F7 pins its sample point, F8 shows damage and F9 highlights bounds. Debug frames repaint the window and are excluded from normal window timing. [FrameStats](src/diagnostics.rs) reports construction, measurement, arrangement, traversal, projection and painting.

## Performance tests

Run `cargo run --release --locked -p fluent-ui --example gallery` and open **Performance**. Compare the live DC and Composition samples and export their CSV. The rolling samples cover up to 101 frames per group. CPU elapsed time includes presentation waits. GPU execution time is unavailable.

Choose 100%, 150% or 225% and select **Run tests** for the separate [offscreen matrix](examples/gallery/performance/runner.rs). Nine scenarios cover scrolling, the settings page, a counter, CheckBox selection and two distant dirty regions. Each uses eight warm-up frames and 101 samples at 960 × 600 DIPs. Compare median, P95 and repainted area at equal DPI and load. This software path excludes desktop composition. See [performance notes](PERFORMANCE.md) for measurements and limitations.

Run the offscreen matrix and individual probes from the workspace root.

```powershell
cargo test --release --locked -p fluent-ui --example gallery gallery_frame_cost -- --ignored --nocapture --test-threads=1
cargo test --release --locked -p fluent-ui --test runtime_perf -- --ignored --nocapture --test-threads=1
cargo test --release --locked -p fluent-ui --lib stable_snapshot_cost -- --ignored --nocapture --test-threads=1
cargo test --release --locked -p center-dot --bin center-dot ui::tests::settings_frame_cost -- --ignored --nocapture --test-threads=1
```

Export BMP previews without a window or run the isolated UIA check at 150%.

```powershell
$env:GALLERY_PREVIEWS = Join-Path $env:TEMP 'fluent-ui-previews'
cargo test --release --locked -p fluent-ui --example gallery gallery_previews -- --ignored
cargo build --release --locked -p fluent-ui --example gallery
pwsh -File crates/fluent-ui/tests/gallery-isolated.ps1 -Binary target/release/examples/gallery.exe -PerformanceOnly
```

## Design references

Use only Microsoft resources for visual design. Start with [WinUI templates and theme resources](https://github.com/microsoft/microsoft-ui-xaml/tree/main/controls/dev), check the [WinUI Gallery](https://github.com/microsoft/WinUI-Gallery) for usage, and follow [Windows design guidance](https://learn.microsoft.com/windows/apps/design/). Local composite controls have their own layout choices. Shared dimensions, colors and animation timings live in [tokens](src/foundation/tokens.rs), [theme](src/foundation/theme.rs) and [motion](src/foundation/motion.rs).

[MIT license](../../LICENSE)
