# Performance and validation

Measured on 2026-12-14, Windows x64, Rust 1.93.1, NVIDIA GeForce RTX 4070 SUPER. The button, Gallery and native measurements below were collected during this refactor. The CenterDot and UIA section preserves the earlier `59c4c1b` reference measurements. These results describe this machine and workloads. They are unsuitable as fixed time limits for CI.

## What to enable

Keep `PresentMode::Auto` on DC. DC uses a hardware target where available and supports a software fallback. DXGI with DirectComposition substantially reduced CPU submission times in the native probe. The explicit presentation wait dominated wall time. The DC submission ends before desktop composition, so these two timings cannot predict end-to-end input latency. Use Gallery's Performance page to compare the paths on a target device. The CSV separates the requested and actual backend and reports the adapter and scaling.

The navigation indicator exercises compositor motion. A 16 MiB per-window budget bounds independent raster layers. Size, DPI, content revision and device changes affect reuse. Translation can reuse cached pixels. Callers of `cached_layer` must change the revision when their resources or paint content change. The simple native probe shows no consistent advantage to caching its small decoration.

## Work per update

A keyed single selection among 1,000 bindings recomputes two rows when the selected key changes. Repeated equal writes do no work. Multi-selection computes the set difference. The [selector tests](../mica-core/src/reactive/selector.rs) also check synchronous reads from a memo inside a batch.

In the [bound column test](src/widget/tests.rs), one update performs zero element builds, zero sibling measurements, zero arrangements and one input projection for both 100 and 1,000 rows. Replay visits at most three rows to include antialiasing bleed. The CPU probe below includes the signal update, projection and software painting in a 140 × 320 DIP viewport. It omits reference snapshots and profiler instrumentation. Each of 101 samples averages 100 updates after 16 warm-up batches.

| Mounted buttons | Padding, DIP | P50, µs | P95, µs |
|---:|---:|---:|---:|
| 100 | 0 | 333.195 | 448.925 |
| 1,000 | 0 | 300.616 | 401.738 |
| 1,000 | 1 | 316.741 | 462.723 |

The [interaction tests](tests/incremental.rs) use 1,000 mounted rows. Pointer entry reprojects one row and crossing a row boundary reprojects two. The view builder stays idle. [Memoized rows](tests/memoized.rs) can reuse leaf construction, measurements and subscriptions across reordering. Order reconciliation and arrangement still visit the list. [Animation tests](../mica-core/tests/motion.rs) verify that target changes and ticks can replay a single visual without building, measuring or projecting controls.

The [projection cache](../mica-core/src/rendering/scene/mod.rs) uses spatial indexes for replayable commands and borrowed paint callbacks. An update can pass through the gaps between those callbacks even when the window has more regions than the OS damage budget. The [mixed paint tests](../mica-core/tests/subtree_damage.rs) compare the resulting pixels with a fresh declaration. Explicit model invalidations, geometry changes and user interaction can require a new declaration.

Inspect `FrameStats.path` to distinguish `Declare`, `Replay` and `Rebuild(reason)`. `cached_commands` counts commands available for a future replay. The Gallery exports both fields. The [composition tests](tests/composition.rs) check the work counts and compare pixels in nested panels, styled grids and scrolled viewports. The [integration tests](tests/custom_elements.rs) exercise a million-item jump and public custom controls.

### Layout and repaint regression tests

The [nested row fixture](../mica-core/src/element/builders.rs) and [adaptive card fixture](tests/builders.rs) each reached 1,024 leaf measurements at ten levels before the width probe fix. The tests now allow at most 11 and 2 measurements respectively, while checking the final wrapped height. These are work limits for the fixtures, not timing estimates.

The [intrinsic grid test](../mica-core/src/rendering/tests.rs) checks two different invalidations. A change to a meter's fill must repaint less than the 320 × 180 client area. An increase in its preferred height must move the next row, and the result must match a fresh frame. Partial painting in a grid can still involve a new declaration and input projection.

A [bound leaf](../mica-core/src/element/retained.rs) keeps one measurement inline. Repeated queries with the same constraints and text scale reuse the same slot. A second distinct query starts a short list. More than four distinct queries in one declaration trigger full layout on the next value change. This bounds the cost of recording measurements for custom panels that try many widths.

## Software offscreen

The [Gallery fixture](../mica-gallery/src/performance/runner.rs) uses 960 × 600 DIPs, eight warm-up frames and 101 samples per case. Area is the physical damage divided by the client area. Compare full and partial frames within the same build at the same scale. These values include software rendering. They do not measure GPU execution or desktop presentation.

| Scale | Scenario | P50, ms | P95, ms | Area |
|---|---|---:|---:|---:|
| 100% | Scroll · full | 2.211 | 2.576 | 100.00% |
| 100% | Scroll · pane | 1.586 | 1.877 | 70.52% |
| 100% | Settings · full | 2.346 | 2.732 | 100.00% |
| 100% | Counter · full | 2.180 | 2.616 | 100.00% |
| 100% | Counter · local | 0.274 | 0.336 | 0.94% |
| 100% | CheckBox · full | 1.921 | 2.204 | 100.00% |
| 100% | CheckBox · local | 0.268 | 0.322 | 3.60% |
| 100% | Corners · full | 1.161 | 1.300 | 100.00% |
| 100% | Corners · two | 0.145 | 0.225 | 1.41% |
| 150% | Scroll · full | 4.916 | 6.157 | 100.00% |
| 150% | Scroll · pane | 3.945 | 4.489 | 70.52% |
| 150% | Settings · full | 4.000 | 5.024 | 100.00% |
| 150% | Counter · full | 4.032 | 5.928 | 100.00% |
| 150% | Counter · local | 0.375 | 0.611 | 0.94% |
| 150% | CheckBox · full | 4.822 | 6.689 | 100.00% |
| 150% | CheckBox · local | 0.402 | 0.470 | 3.61% |
| 150% | Corners · full | 2.921 | 3.813 | 100.00% |
| 150% | Corners · two | 0.231 | 0.490 | 1.41% |
| 225% | Scroll · full | 11.916 | 17.452 | 100.00% |
| 225% | Scroll · pane | 8.762 | 15.093 | 70.55% |
| 225% | Settings · full | 10.773 | 16.493 | 100.00% |
| 225% | Counter · full | 10.364 | 15.606 | 100.00% |
| 225% | Counter · local | 0.709 | 0.986 | 0.94% |
| 225% | CheckBox · full | 10.050 | 15.487 | 100.00% |
| 225% | CheckBox · local | 0.677 | 0.853 | 3.62% |
| 225% | Corners · full | 6.759 | 9.987 | 100.00% |
| 225% | Corners · two | 0.198 | 0.283 | 1.43% |

At 150% scaling, the counter updated 0.94% of the client and replayed the existing scene in 0.375 ms at the median. A whole-window redraw took 4.032 ms. Scrolling changes most of the visible pane and has a much smaller relative benefit. The corresponding pixel checks compare the counter and checkbox against a full render.

For distant updates, the software path can share a memory section between WIC and the DIB. This avoids copying the entire bounding box at EndDraw. The Gallery corners represent 1.41% at 150%. The smaller native fixture below uses two 80 × 32 buttons with 6 px bleed at 96 DPI. Their combined damage is 8,096 px², compared with a 350,064 px² enclosing rectangle and 384,000 px² client.

## CenterDot and accessibility probes

The [CenterDot settings fixture](../../src/ui/tests.rs) renders 760 × 612 DIPs offscreen with software Direct2D. Each cell shows P50 / P95 in milliseconds after 12 warm-ups and 101 measured frames. The overlay uses a separate rendering path.

| DPI | Mark | Presets | Display | General |
|---:|---:|---:|---:|---:|
| 96 | 1.798 / 2.214 | 1.263 / 1.510 | 1.334 / 1.566 | 1.379 / 1.678 |
| 144 | 4.418 / 5.756 | 3.657 / 5.261 | 2.987 / 4.113 | 2.961 / 3.935 |
| 216 | 7.437 / 9.875 | 6.864 / 8.790 | 6.638 / 9.134 | 8.438 / 10.870 |

The full UIA publication probe moves focus in an otherwise stable snapshot. For 128, 1,024 and 4,096 nodes its medians were 0.0021, 0.0120 and 0.1138 ms. It excludes constructing the tree and calling COM. Off-client bound changes also have a separate regression test. It writes to row 1,000 repeatedly, checks that only one target is projected, and verifies both the new accessible name and identical visible pixels.

## Native presentation

Release build, 640 × 600 at 96 DPI on a private Win32 desktop. Four warm-ups and 31 measured frames per case, repeated three times. Each cell is the median of the three per-run statistics, in milliseconds. One region denotes full redraw, two denote opposite corners. Submit excludes explicit Present1 and Commit waits but can include driver synchronization. Percentiles are calculated independently.

| Path | Layer cache | Compositor animation | Regions | P50 | P95 | Submit P50 | Wait P50 |
|---|---|---|---:|---:|---:|---:|---:|
| Dc | false | false | 1 | 0.809 | 1.085 | 0.809 | 0.000 |
| Dc | false | false | 2 | 1.444 | 2.079 | 1.444 | 0.000 |
| Dc | true | false | 1 | 0.714 | 0.960 | 0.714 | 0.000 |
| Dc | true | false | 2 | 1.776 | 3.046 | 1.776 | 0.000 |
| Composition | false | false | 1 | 6.189 | 6.446 | 0.230 | 5.908 |
| Composition | false | false | 2 | 6.152 | 6.315 | 0.372 | 5.825 |
| Composition | true | false | 1 | 6.170 | 6.385 | 0.296 | 5.837 |
| Composition | true | false | 2 | 6.151 | 6.286 | 0.254 | 5.916 |
| Composition | false | true | 1 | 6.199 | 6.365 | 0.175 | 6.000 |
| Composition | false | true | 2 | 6.162 | 6.374 | 0.240 | 5.930 |
| Composition | true | true | 1 | 6.200 | 6.303 | 0.193 | 5.985 |
| Composition | true | true | 2 | 6.153 | 6.404 | 0.316 | 5.824 |

- Peak cached bitmaps reached 10,240 bytes with caching enabled and zero with it disabled. The isolated native test process peaked at 117,329,920 bytes of working set, including readback fixtures.
- Both backends received zero WM_PAINT and WM_TIMER messages in a 500 ms idle observation. This does not measure process-wide wakeups or long-term memory stability.
- The GPU test alternated regions, changed DPI and injected EndDraw, Present and Commit failures. It reconstructed submitted dirty pixels from GPU readback for comparison with a full render. GPU execution time, final desktop pixels and the separate decorative visual were not captured.

## Correctness and coverage

The [shared coverage runner](../../scripts/coverage.ps1) measured instrumented production lines on Windows x64. Core and Fluent unit tests covered 15,828 of 20,346 lines (77.79%). Including integration and Gallery tests yielded the headless totals below. It excludes test modules, benchmarks, documentation examples and desktop-only probes from these counts.

| Library | Headless lines covered | Coverage |
|---|---:|---:|
| Mica Core | 11,617 / 14,699 | 79.03% |
| Mica Fluent | 5,364 / 5,647 | 94.99% |
| Both | 16,981 / 20,346 | 83.46% |

The headless host uses a software surface. Native focus and capture, real IME composition, COM provider callbacks and GPU device recovery need a separate desktop run.

## Reproduce

Run from the workspace root in PowerShell. Run timing commands separately from coverage and other build jobs.

```powershell
cargo test --workspace --locked --all-targets
cargo test --workspace --locked --doc
cargo test --release -p mica-fluent --locked --test runtime_perf -- --ignored --nocapture
cargo test --release -p mica-gallery --locked gallery_frame_cost -- --ignored --nocapture
cargo test --release -p mica-core --locked --lib stable_snapshot_cost -- --ignored --nocapture
cargo test --release -p center-dot --locked --bin center-dot settings_frame_cost -- --ignored --nocapture
pwsh -NoProfile -File scripts/coverage.ps1
# Optional native coverage on a private Win32 desktop
pwsh -NoProfile -File scripts/coverage.ps1 -IncludeDesktop
```

The native timing test is ignored by default. Use the private-desktop launcher to run the release binary there.

```powershell
$test = cargo test -p mica-core --locked --release --lib --no-run --message-format=json |
    ConvertFrom-Json | Where-Object { $_.executable -and $_.target.name -eq 'mica_core' }
pwsh -NoProfile -File crates/mica-gallery/tests/gallery-isolated.ps1 -NativeTests -Binary $test.executable
```
