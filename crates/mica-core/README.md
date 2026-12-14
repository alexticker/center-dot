# Mica Core

English · [简体中文](README.zh-CN.md)

`mica-core` is a Windows UI runtime for Rust. The [Fluent component library](../mica-fluent/README.md) depends on this crate. CenterDot and the [Gallery](../mica-gallery/src/main.rs) can use the entire stack through `mica-fluent`.

## Build a component

Compose a view with [row, column and IntoElement](src/element/builders.rs). Each child becomes an [Element](src/element/mod.rs) once. A declaration may borrow application data for the frame. A keyed component owns its [state and subscriptions](src/element/custom.rs) until the key or state type changes or the component unmounts.

| Need | API |
|---|---|
| A visual with no input | `Element::canvas` |
| A measured interactive leaf | `Element::custom` |
| A container assigning child rectangles | `Element::custom_panel` |
| A widget with nested controls or a flyout | `Element::with_content`, `WidgetContext`, `input::Behavior` |
| A signal-backed leaf with one semantic target | [`Element::bound`, `rendering::Retained`](src/rendering/mod.rs) |
| A custom window or render target | `window::run_with` and `Appearance`, or `Frame::show` |

Supply hit geometry together with the skin. A slider uses the same `SliderGeometry` to position its thumb and interpret input. The built-in window host handles Win32 input, DirectWrite, Direct2D, IME and UI Automation. An application can choose a palette and hint painter for all windows in its session.

## Verify incremental work

```powershell
cargo test -p mica-core --locked
cargo tree -p mica-core --depth 1
```

The [external control tests](tests/custom_elements.rs) use only public APIs. The [retained column test](src/rendering/tests.rs) checks a one-row update and reflow when intrinsic height changes. The short path currently applies to a root stack of bound leaves. Mixed trees can rebuild. See [performance measurements](../mica-fluent/PERFORMANCE.md) for details.
