# Performance and validation

Measured on 2026-12-14, Windows x64, Rust 1.93.1, NVIDIA GeForce RTX 4070 SUPER. The headless results below use the source at `59c4c1b`. The native presentation section retains historical measurements. These results describe this machine and workloads. They are unsuitable as fixed time limits for CI.

## What to enable

Keep `PresentMode::Auto` on DC. DC uses a hardware target where available and supports a software fallback. DXGI with DirectComposition substantially reduced CPU submission times in the native probe. The explicit presentation wait dominated wall time. The DC submission ends before desktop composition, so these two timings cannot predict end-to-end input latency. Use Gallery's Performance page to compare the paths on a target device. The CSV separates the requested and actual backend and reports the adapter and scaling.

The navigation indicator exercises compositor motion. A 16 MiB per-window budget bounds independent raster layers. Size, DPI, content revision and device changes affect reuse. Translation can reuse cached pixels. Callers of `cached_layer` must change the revision when their resources or paint content change. The simple native probe shows no consistent advantage to caching its small decoration.

## Work per update

A keyed single selection among 1,000 bindings recomputes two rows when the selected key changes. Repeated equal writes do no work. Multi-selection computes the set difference. The [selector tests](../mica-core/src/reactive/selector.rs) also check synchronous reads from a memo inside a batch.

In the [bound column test](src/widget/tests.rs), one update performs zero element builds, zero sibling measurements, zero arrangements and one input projection for both 100 and 1,000 rows. Replay visits at most three rows to include antialiasing bleed. The CPU probe below includes the signal update, projection and software painting in a 140 × 320 DIP viewport. It omits reference snapshots and profiler instrumentation. Each of 101 samples averages 100 updates after 16 warm-up batches.

| Mounted buttons | Padding, DIP | P50, µs | P95, µs |
|---:|---:|---:|---:|
| 100 | 0 | 314.191 | 421.737 |
| 1,000 | 0 | 321.598 | 449.245 |
| 1,000 | 1 | 349.793 | 533.800 |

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
| 100% | Scroll · full | 2.190 | 2.558 | 100.00% |
| 100% | Scroll · pane | 1.524 | 1.701 | 70.52% |
| 100% | Settings · full | 1.967 | 2.221 | 100.00% |
| 100% | Counter · full | 1.767 | 1.914 | 100.00% |
| 100% | Counter · local | 0.260 | 0.294 | 0.94% |
| 100% | CheckBox · full | 1.840 | 2.164 | 100.00% |
| 100% | CheckBox · local | 0.274 | 0.331 | 3.60% |
| 100% | Corners · full | 1.147 | 1.336 | 100.00% |
| 100% | Corners · two | 0.138 | 0.177 | 1.41% |
| 150% | Scroll · full | 4.613 | 5.134 | 100.00% |
| 150% | Scroll · pane | 3.503 | 4.160 | 70.52% |
| 150% | Settings · full | 3.598 | 3.979 | 100.00% |
| 150% | Counter · full | 3.434 | 4.672 | 100.00% |
| 150% | Counter · local | 0.339 | 0.425 | 0.94% |
| 150% | CheckBox · full | 3.801 | 5.714 | 100.00% |
| 150% | CheckBox · local | 0.389 | 0.518 | 3.61% |
| 150% | Corners · full | 2.603 | 3.880 | 100.00% |
| 150% | Corners · two | 0.193 | 0.648 | 1.41% |
| 225% | Scroll · full | 11.564 | 18.324 | 100.00% |
| 225% | Scroll · pane | 8.815 | 13.299 | 70.55% |
| 225% | Settings · full | 10.270 | 12.848 | 100.00% |
| 225% | Counter · full | 9.428 | 11.264 | 100.00% |
| 225% | Counter · local | 0.429 | 0.583 | 0.94% |
| 225% | CheckBox · full | 8.547 | 11.742 | 100.00% |
| 225% | CheckBox · local | 0.668 | 0.773 | 3.62% |
| 225% | Corners · full | 6.839 | 11.539 | 100.00% |
| 225% | Corners · two | 0.199 | 0.320 | 1.43% |

At 150% scaling, the counter updated 0.94% of the client and replayed the existing scene in 0.339 ms at the median. A whole-window redraw took 3.434 ms. Scrolling changes most of the visible pane and has a much smaller relative benefit. The corresponding pixel checks compare the counter and checkbox against a full render.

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
| Dc | false | false | 1 | 1.672 | 2.132 | 1.672 | 0.000 |
| Dc | false | false | 2 | 1.125 | 1.986 | 1.125 | 0.000 |
| Dc | true | false | 1 | 1.731 | 2.503 | 1.731 | 0.000 |
| Dc | true | false | 2 | 1.163 | 2.233 | 1.163 | 0.000 |
| Composition | false | false | 1 | 6.934 | 7.151 | 0.139 | 6.764 |
| Composition | false | false | 2 | 6.899 | 7.177 | 0.183 | 6.673 |
| Composition | true | false | 1 | 6.947 | 7.182 | 0.237 | 6.671 |
| Composition | true | false | 2 | 6.864 | 7.074 | 0.203 | 6.635 |
| Composition | false | true | 1 | 6.910 | 7.244 | 0.166 | 6.712 |
| Composition | false | true | 2 | 6.909 | 7.074 | 0.186 | 6.658 |
| Composition | true | true | 1 | 6.945 | 7.118 | 0.200 | 6.678 |
| Composition | true | true | 2 | 6.893 | 7.075 | 0.214 | 6.622 |

- Peak cached bitmaps reached 10,240 bytes with caching enabled and zero with it disabled. The isolated native test process peaked at 132,116,480 bytes of working set, including readback fixtures.
- Both backends received zero WM_PAINT and WM_TIMER messages in a 500 ms idle observation. This does not measure process-wide wakeups or long-term memory stability.
- The GPU test alternated regions, changed DPI and injected EndDraw, Present and Commit failures. It reconstructed submitted dirty pixels from GPU readback for comparison with a full render. GPU execution time, final desktop pixels and the separate decorative visual were not captured.

## Correctness and coverage

The [shared coverage runner](../../scripts/coverage.ps1) measured instrumented production lines on Windows x64. Core and Fluent unit tests covered 14,064 of 18,080 lines (77.79%). Including integration and Gallery tests yielded the headless totals below. The script ran from outside the workspace. It excludes test modules, benchmarks, documentation examples and desktop-only probes from these counts.

| Library | Headless lines covered | Coverage |
|---|---:|---:|
| Mica Core | 9,426 / 12,262 | 76.87% |
| Mica Fluent | 5,533 / 5,818 | 95.10% |
| Both | 14,959 / 18,080 | 82.74% |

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
