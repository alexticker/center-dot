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
| [primitives](src/primitives/mod.rs) | Shared imports for control authors. The implementations live in `input` and `text` |
| [rendering](src/rendering/mod.rs) and [draw](src/draw/mod.rs) | Retained controls, invalidation, Direct2D painting, caches and presentation |
| [style](src/style/mod.rs), [platform](src/platform/mod.rs) and [testing](src/testing/mod.rs) | Scoped resources, Windows services and the headless host |

The engine uses Windows bindings, Unicode segmentation and `ouroboros` to keep a component’s borrowed declaration and its state together for one frame. Control libraries supply interaction geometry and visuals. Applications choose page margins. Native and headless windows both start with the entire client area. Use `inset` to allocate space in a declaration or `Frame::margins` to specify horizontal margins on a custom host.

## Build a component

Compose a view with [row, column and IntoElement](src/element/builders.rs). Each child becomes an [Element](src/element/mod.rs) once. A declaration may borrow application data for the frame. A keyed component owns its [state and subscriptions](src/element/component.rs) until the key or state type changes or the component unmounts.

| Need | API |
|---|---|
| A visual with no input | `Element::canvas` |
| A measured interactive leaf | `Element::custom` |
| A container assigning child rectangles | `Element::custom_panel` |
| A wrapper with measurable, addressable children | `Element::wrap_child`, `Element::scope` |
| A widget with nested controls or a flyout | `Element::with_content`, `WidgetContext`, `input::Behavior` |
| A signal-backed leaf with one semantic target | [`Element::bound`, `rendering::Retained`](src/rendering/mod.rs) |
| A custom window or render target | `window::run_with` and `Appearance`, or `Frame::show` |

Supply hit geometry together with the skin. A slider uses the same `SliderGeometry` to position its thumb and interpret input. The built-in window host handles Win32 input, DirectWrite, Direct2D, IME and UI Automation. An application can choose a palette and hint painter for all windows in its session.

Use `wrap_child` for a decorator that locates content within its assigned rectangle. `scope` forwards the child's measurement and section lookup. Use `Ui::retained_paint` for replayable chrome. For a custom host that measures a child before presenting it, call `child.prepare(ui)` first so the measurement uses the mounted state. Standalone measurement outside a host creates a fresh scope.

## Verify incremental work

```powershell
cargo test -p mica-core --locked
cargo tree -p mica-core --depth 1
```

The [external control tests](tests/custom_elements.rs) use only public APIs. The [retained column test](src/rendering/tests.rs) checks a one-row update and reflow when intrinsic height changes. [Projection replay](src/element/live/scene.rs) records controls in paint order under any layout. It preserves their styles, clips and input indices. When damage intersects a one-shot paint callback, the host declares the view again. [Composition tests](../mica-fluent/tests/composition.rs) compare incremental and full frames. See [performance measurements](../mica-fluent/PERFORMANCE.md) for details.
