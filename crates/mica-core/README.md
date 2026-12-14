# Mica Core

English · [简体中文](README.zh-CN.md)

`mica-core` is a Windows UI runtime for Rust. The [Fluent component library](../mica-fluent/README.md) depends on this crate. CenterDot and the [Gallery](../mica-gallery/src/main.rs) can use the entire stack through `mica-fluent`.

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

One `WindowRuntime` owns each window's [frame state](src/runtime/frame.rs). Controls borrow `WidgetContext` during presentation. The [declaration](src/element/retained.rs) owns measurement and subscriptions. The [scene](src/rendering/scene/mod.rs) handles clipping and replay. Static values and reactive bindings share the same `Retained` implementation. A fully static panel can paint without retaining a command list.

Inspect `frame_stats().path` to distinguish a declaration, a replay and a rebuild with its reason. `cached_commands` counts the retained commands. Calling `invalidate`, `invalidate_node` or `invalidate_keys` marks application data as potentially changed, even when a signal fires in the same frame. The [regression tests](tests/subtree_damage.rs) check pixels, focus, clipping and update scope together.

## Verify incremental work

```powershell
cargo test -p mica-core --locked
cargo tree -p mica-core --depth 1
```

The [external control tests](tests/custom_elements.rs) use only public APIs. The [retained column test](src/rendering/tests.rs) checks a one-row update and reflow when intrinsic height changes. [Projection replay](src/rendering/scene/mod.rs) records controls in paint order under any layout. It preserves their styles, clips and input indices. When damage intersects a one-shot paint callback, the host declares the view again. [Composition tests](../mica-fluent/tests/composition.rs) compare incremental and full frames. See [performance measurements](../mica-fluent/PERFORMANCE.md) for details.
