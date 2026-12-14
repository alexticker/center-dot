# Mica Core

English · [简体中文](README.zh-CN.md)

Mica Core provides a Windows UI runtime and [unstyled primitives](src/primitives/mod.rs). [Mica Fluent](../mica-fluent/README.md) implements themed components with these public contracts. CenterDot and the [Gallery](../mica-gallery/src/main.rs) depend on both crates.

## Source layout

Both libraries keep only `lib.rs` at the root of `src/`. Each module directory has a `mod.rs` entry point and contains the `.rs` files for its leaf modules.

| Directory | Responsibility |
|---|---|
| [element](src/element/mod.rs) and [layout](src/layout/mod.rs) | Declarations, builders, virtualization, constrained measurement and arrangement |
| [runtime](src/runtime/mod.rs) and [reactive](src/reactive/mod.rs) | Window context, node identity, frame counters, animation, subscriptions and cleanup |
| [input](src/input/mod.rs) and [accessibility](src/accessibility/mod.rs) | Event routing, interaction state and semantics. Keyboard input and UIA share [range calculations](src/input/range.rs) |
| [text](src/text/mod.rs) | Text, number and search editing, plus DirectWrite geometry for hit testing, selection and accessibility |
| [rendering](src/rendering/mod.rs) and [draw](src/draw/mod.rs) | Retained controls, invalidation, Direct2D painting, caches and presentation |
| [style](src/style/mod.rs), [platform](src/platform/mod.rs) and [testing](src/testing/mod.rs) | Scoped resources, Windows services and the headless host |

The engine uses Windows bindings, Unicode segmentation and `ouroboros` to keep a component’s borrowed declaration and its state together for one frame. Control libraries supply interaction geometry and visuals. Applications choose page margins. Native and headless windows both start with the entire client area. Use `inset` to allocate space in a declaration or `Frame::margins` to specify horizontal margins on a custom host.

## Build a component

Compose a view with [row, column and IntoElement](src/element/builders.rs). Each child becomes an [Element](src/element/mod.rs) once. A declaration may borrow application data for the frame. A keyed component owns its [state and subscriptions](src/element/component.rs) until the key or state type changes or the component unmounts.

| Need | API |
|---|---|
| Replayable decoration or a painter borrowing the current model | `Element::visual` or `Element::canvas` |
| A control with a concrete value and no subscription | `Element::retained(action, value)` |
| A measured interactive leaf | `Element::custom` |
| A container assigning child rectangles | `Element::custom_panel` |
| A wrapper with measurable, addressable children | `Element::wrap_child`, `Element::scope` |
| A widget with nested controls or a flyout | `Element::control`, `WidgetContext`, `input::Behavior` |
| A signal-backed leaf with one semantic target | [`Element::bound`, `rendering::Retained`](src/rendering/mod.rs) |
| A custom window or render target | `window::run_with` and `Appearance`, or `Frame::show` |

Supply hit geometry together with the skin. A slider uses the same `SliderGeometry` to position its thumb and interpret input. The built-in window host handles Win32 input, DirectWrite, Direct2D, IME and UI Automation. An application can choose a palette and hint painter for all windows in its session.

Use `wrap_child` for a decorator that locates content within its assigned rectangle. `scope` forwards the child's measurement and section lookup. Use `WidgetContext::retained_paint` for replayable chrome. For a custom host that measures a child before presenting it, call `child.prepare(ui)` first so the measurement uses the mounted state. Standalone measurement outside a host creates a fresh scope.

## Layout and frame dispatch

`row()` and `column()` share [alignment and spacing rules](src/layout/flow.rs). Use `align(Align::Center)` across the flow and `justify(Justify::SpaceBetween)` to distribute extra space between visible children. On a single element, `align(Align::End, Align::Center)` places it at the right edge and centers it vertically. Section lookup, drawing and hit testing share the arranged rectangles.

One `WindowRuntime` owns each window's [frame state](src/runtime/frame.rs). Controls borrow `WidgetContext` during presentation. The [declaration](src/element/retained.rs) owns measurement and subscriptions. The [scene](src/rendering/scene/mod.rs) handles clipping and replay. Static values and reactive bindings share the same `Retained` implementation. Static interactive controls retain their projections for hover changes. A panel of plain decorations can skip the scene cache.

Inspect `frame_stats().path` to distinguish a declaration, a replay and a rebuild with its reason. `cached_commands` counts the retained commands. Calling `invalidate`, `invalidate_node` or `invalidate_keys` marks application data as potentially changed, even when a signal fires in the same frame. The [regression tests](tests/subtree_damage.rs) check pixels, focus, clipping and update scope together.

## Runtime contracts

- [Control and Skin](src/primitives/mod.rs) separate behavior and automation from measurement and painting. The eight primitives are Button, Link, ListRow, Toggle, Radio, Slider, Label and Progress. A custom primitive can implement the same contracts.
- [Prop](src/reactive/prop.rs) accepts constants, signals, memos and derived values. Use `map` and `zip` for independently tracked inputs. A leaf can use `property`, a decoration can use `decoration`, and structural changes can use `watch` or keyed `observe`.
- [Templates and named slots](src/element/template.rs) let content borrow model data. Providers are type scoped. Pass a signal to [Context](src/element/context.rs) for mutable shared data. Register `on_mount` and `on_cleanup` in a component factory. Mount runs after presentation, and a standalone measurement never mounts a component.
- [Taffy](src/layout/engine.rs) computes flex and grid placement. Use `row().item(style, child)` to customize a flex item or `Element::taffy(style, children)` for CSS Grid. The explicit `Track` API retains its own intrinsic sizing rules.
- [Keyed memoization](src/element/retained/cache.rs) caches owned retained leaves. Pass model and inherited style revisions in the version. Structural changes still traverse the order and arrange rows. Use [ItemsRepeater](src/element/repeater.rs) to bound work by viewport size.
- [Routed events](src/input/events/mod.rs) support capture, bubbling, command mapping, shortcuts and local focus traversal. Native and offscreen windows share the same dispatcher.
- [Animation](src/animation/mod.rs) supports timed transitions, damped springs and repeating keyframes. Bind a target with `Element::animated_prop` or declare a `timeline`. Use `TestHost::tick` to advance active visuals only. [Tests](tests/motion.rs) cover reversals, reduced motion, clipping and idle shutdown. A full-client invalidation or overlap with immediate content can still trigger a declaration.
- A [Resource](src/reactive/resource.rs) publishes the latest result on the UI thread. The built-in hosts drain completions. Custom hosts install a task waker and drain tasks on the UI thread. Cancellation is cooperative.

## Drive a visual from a signal

The signal below controls distance in DIPs. A new target during motion preserves the spring's current position and velocity. The visual reserves enough space for its full travel. The painter clamps overshoot to that space.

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

Use the host's runtime to create the signal. A stateful component must know its mounted parent before its content can be measured. Let a panel measure it or call `prepare(ui)` in a custom host. A declaration measured outside the host is for standalone inspection only.

## Verify incremental work

```powershell
cargo test -p mica-core --locked
cargo tree -p mica-core --depth 1
```

The [external control tests](tests/custom_elements.rs) use only public APIs. The [retained column test](src/rendering/tests.rs) checks a one-row update and reflow when intrinsic height changes. [Projection replay](src/rendering/scene/mod.rs) records controls in paint order under any layout. It preserves their styles, clips and input indices. When damage intersects a one-shot paint callback, the host declares the view again. [Composition tests](../mica-fluent/tests/composition.rs) compare incremental and full frames. See [performance measurements](../mica-fluent/PERFORMANCE.md) for details.
