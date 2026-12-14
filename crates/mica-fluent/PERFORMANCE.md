# Performance and validation

Measured on 2026-12-14, Windows x64, Rust 1.93.1, NVIDIA GeForce RTX 4070 SUPER. The reference checkout was `75679f5`. These results describe this machine and workloads. They are unsuitable as fixed time limits for CI.

## What to enable

Keep `PresentMode::Auto` on DC. DC uses a hardware target where available and supports a software fallback. DXGI with DirectComposition substantially reduced CPU submission times in the native probe. The explicit presentation wait dominated wall time. The DC submission ends before desktop composition, so these two timings cannot predict end-to-end input latency. Use Gallery's Performance page to compare the paths on a target device. The CSV separates the requested and actual backend and reports the adapter and scaling.

The navigation indicator exercises compositor motion. A 16 MiB per-window budget bounds independent raster layers. Size, DPI, content revision and device changes affect reuse. Translation can reuse cached pixels. Callers of `cached_layer` must change the revision when their resources or paint content change. The simple native probe shows no consistent advantage to caching its small decoration.

## Work per update

A keyed single selection among 1,000 bindings recomputes two rows when the selected key changes. Repeated equal writes do no work. Multi-selection computes the set difference. The [selector tests](../mica-core/src/reactive/selector.rs) also check synchronous reads from a memo inside a batch.

In the [bound column test](src/widget/bindings/tests.rs), one update performs zero element builds, zero sibling measurements, zero arrangements and one input projection for both 100 and 1,000 rows. Replay visits at most three rows to include antialiasing bleed. The CPU probe below includes the signal update, projection and software painting in a 140 × 320 DIP viewport. It omits reference snapshots and profiler instrumentation. Each of 101 samples averages 100 updates after 16 warm-up batches.

| Mounted buttons | P50, µs | P95, µs |
|---:|---:|---:|
| 100 | 298.398 | 333.715 |
| 1,000 | 297.530 | 328.371 |

The [projection cache](../mica-core/src/element/live/scene.rs) indexes final paint bounds in declaration order. A property change in a padded column, styled grid, or scroll viewport can reuse the layout. A changed paragraph height, active capture, environment change or damage overlapping a one-shot callback can require full declaration and input projection. Panel measurements can be reused within a presentation. The repeater caches row heights and instantiates the viewport plus overscan. It can still rebuild visible templates. The [integration tests](tests/custom_elements.rs) exercise a million-item jump and public custom controls.

### Nested layout regression

The [windowless probe](tests/runtime_perf.rs) also measures a 1,000-row column with 1 DIP of padding. One release run on this host measured 262.019 µs median and 289.912 µs P95 without padding, and 268.705 µs median and 296.017 µs P95 with padding. These values describe one run. The [regression tests](tests/composition.rs) use work counts and pixel comparisons instead of timing thresholds. In both cases the update builds, measures and arranges zero elements, and projects one target.

### Mica migration

The [release probe](tests/runtime_perf.rs) was run three times per checkout, alternating the pre-split `88ea753` build and Mica on this host. Each entry is the median of the three reported percentiles. The comparison used the final Fluent test palette and software Direct2D. The change in median time at 1,000 rows was less than one percent. The later software and native sections describe historical fixtures.

| Mounted buttons | 88ea753 P50 / P95, µs | Mica P50 / P95, µs |
|---:|---:|---:|
| 100 | 282.748 / 310.775 | 282.289 / 300.517 |
| 1,000 | 296.647 / 349.433 | 295.342 / 346.213 |

The useful regression check is the work count. A single change still projects one target in a 1,000-row column. The [engine-only test](../mica-core/src/rendering/tests.rs) exercises a custom retained control through the same path.

### Layout and repaint regression tests

The [nested row fixture](../mica-core/src/element/builders.rs) and [adaptive card fixture](tests/builders.rs) each reached 1,024 leaf measurements at ten levels before the width probe fix. The tests now allow at most 11 and 2 measurements respectively, while checking the final wrapped height. These are work limits for the fixtures, not timing estimates.

The [intrinsic grid test](../mica-core/src/rendering/tests.rs) checks two different invalidations. A change to a meter's fill must repaint less than the 320 × 180 client area. An increase in its preferred height must move the next row, and the result must match a fresh frame. Partial painting in a grid can still involve a new declaration and input projection.

A [bound leaf](../mica-core/src/element/live/mod.rs) keeps one measurement inline. Repeated queries with the same constraints and text scale reuse the same slot. A second distinct query starts a short list. More than four distinct queries in one declaration trigger full layout on the next value change. This bounds the cost of recording measurements for custom panels that try many widths.

The same release probe ran three times per build in alternating order during the architecture review. The table shows the median of each reported percentile. Single-button median times increased by 0.7% and 0.5% respectively, within the observed run-to-run variation.

| Mounted buttons | Before review `4588c25` P50 / P95, µs | After review `ac0da03` P50 / P95, µs |
|---:|---:|---:|
| 100 | 268.030 / 290.599 | 269.935 / 290.571 |
| 1,000 | 284.205 / 325.134 | 285.709 / 323.317 |

One separate Gallery run at 150% scaling on a private desktop measured a counter repaint at 0.387 ms for 0.94% of the client area versus 3.906 ms for a full repaint. The checkbox took 0.469 ms for 3.61% versus 3.911 ms for a full repaint. These are software offscreen measurements within the same build. They do not quantify an improvement over the previous commit.

## Software offscreen

The Gallery fixture uses 960 × 600 DIPs, eight warm-up frames and 101 samples for each case. Each pair is P50 / P95 in milliseconds. The percentage change compares median elapsed time with the earlier checkout. A positive change means slower. Area is the new physical damage area divided by the client area. The new corners cases have no baseline.

| Scale | Scenario | Reference, ms | Updated, ms | P50 change | Area |
|---|---|---:|---:|---:|---:|
| 100% | Scroll · full | 2.187 / 2.575 | 2.213 / 2.513 | +1.2% | 100.00% |
| 100% | Scroll · pane | 1.489 / 1.687 | 1.494 / 1.713 | +0.3% | 70.52% |
| 100% | Settings · full | 2.046 / 2.252 | 2.006 / 2.365 | -2.0% | 100.00% |
| 100% | Counter · full | 1.833 / 2.026 | 1.844 / 2.103 | +0.6% | 100.00% |
| 100% | Counter · local | 0.301 / 0.335 | 0.329 / 0.389 | +9.3% | 0.94% |
| 100% | CheckBox · full | 1.856 / 2.152 | 1.973 / 2.299 | +6.3% | 100.00% |
| 100% | CheckBox · local | 0.486 / 0.543 | 0.304 / 0.386 | -37.4% | 3.60% |
| 100% | Corners · full | — | 1.225 / 1.533 | — | 100.00% |
| 100% | Corners · two | — | 0.147 / 0.188 | — | 1.41% |
| 150% | Scroll · full | 4.796 / 5.376 | 4.907 / 6.813 | +2.3% | 100.00% |
| 150% | Scroll · pane | 3.479 / 4.077 | 3.561 / 4.337 | +2.4% | 70.52% |
| 150% | Settings · full | 3.753 / 4.362 | 4.086 / 4.809 | +8.9% | 100.00% |
| 150% | Counter · full | 3.522 / 4.079 | 3.748 / 4.341 | +6.4% | 100.00% |
| 150% | Counter · local | 0.368 / 0.439 | 0.381 / 0.461 | +3.5% | 0.94% |
| 150% | CheckBox · full | 3.641 / 4.235 | 3.763 / 4.628 | +3.4% | 100.00% |
| 150% | CheckBox · local | 0.676 / 0.774 | 0.447 / 0.540 | -33.9% | 3.61% |
| 150% | Corners · full | — | 2.557 / 3.236 | — | 100.00% |
| 150% | Corners · two | — | 0.221 / 0.275 | — | 1.41% |
| 225% | Scroll · full | 8.743 / 9.797 | 9.113 / 10.224 | +4.2% | 100.00% |
| 225% | Scroll · pane | 7.248 / 8.018 | 7.331 / 8.270 | +1.1% | 70.55% |
| 225% | Settings · full | 8.388 / 9.344 | 8.175 / 9.289 | -2.5% | 100.00% |
| 225% | Counter · full | 7.584 / 8.225 | 7.402 / 8.268 | -2.4% | 100.00% |
| 225% | Counter · local | 0.430 / 0.490 | 0.449 / 0.508 | +4.4% | 0.94% |
| 225% | CheckBox · full | 7.536 / 8.368 | 7.488 / 8.528 | -0.6% | 100.00% |
| 225% | CheckBox · local | 1.254 / 1.533 | 0.843 / 1.085 | -32.8% | 3.62% |
| 225% | Corners · full | — | 6.142 / 6.908 | — | 100.00% |
| 225% | Corners · two | — | 0.196 / 0.233 | — | 1.43% |

At 150%, local CheckBox work fell from 0.676 to 0.447 ms as the dirty fraction went from 9.44% to 3.61%. The counter remained local at 0.94% but rose from 0.368 to 0.381 ms. Some full-frame and scroll samples regressed too. One run per revision is insufficient to separate small changes from machine load.

For distant updates, the software path can share a memory section between WIC and the DIB. This avoids copying the entire bounding box at EndDraw. The Gallery corners represent 1.41% at 150%. The smaller native fixture below uses two 80 × 32 buttons with 6 px bleed at 96 DPI. Their combined damage is 8,096 px², compared with a 350,064 px² enclosing rectangle and 384,000 px² client.

## CenterDot and accessibility probes

The [CenterDot settings fixture](../../src/ui/tests.rs) renders 760 × 612 DIPs offscreen with software Direct2D. Each cell shows P50 / P95 in milliseconds after 12 warm-ups and 101 measured frames. The overlay uses a separate rendering path.

| DPI | Mark | Presets | Display | General |
|---:|---:|---:|---:|---:|
| 96 | 1.778 / 2.062 | 1.791 / 1.992 | 1.330 / 1.522 | 1.434 / 1.595 |
| 144 | 3.939 / 4.407 | 3.328 / 3.838 | 2.664 / 3.214 | 2.886 / 3.436 |
| 216 | 6.886 / 7.523 | 6.386 / 7.056 | 5.919 / 6.433 | 6.512 / 7.084 |

The full UIA publication probe moves focus in an otherwise stable snapshot. For 128, 1,024 and 4,096 nodes its medians were 0.0020, 0.0127 and 0.1158 ms. It excludes constructing the tree and calling COM. Off-client bound changes also have a separate regression test. It writes to row 1,000 repeatedly, checks that only one target is projected, and verifies both the new accessible name and identical visible pixels.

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

The [shared coverage runner](../../scripts/coverage.ps1) measured production lines on Windows x64 at `ac0da03`. Library unit tests covered 13,082 of 16,872 lines (77.54%). Adding integration tests and the Gallery brought combined headless coverage to 81.28%, up from 80.94% immediately after the split.

| Library | Headless lines covered | Coverage |
|---|---:|---:|
| Mica Core | 8,550 / 11,468 | 74.56% |
| Mica Fluent | 5,164 / 5,404 | 95.56% |
| Both | 13,714 / 16,872 | 81.28% |

The native and Gallery checks ran separately on a private desktop without coverage instrumentation. Release Gallery verified all 32 samples and exercised the performance page at 150% scaling. The DC and composition probes both ran on hardware. The composition test compared full and dirty frames, changed DPI and exercised three recovery paths.

### Historical coverage before the split

The [coverage script](../../scripts/coverage.ps1) counts instrumented production lines. The instrumented desktop run adds Gallery and native window paths. That changes the set of linked lines. Run the same suite when comparing checkouts.

| Suite | Reference | Updated |
|---|---:|---:|
| Library unit | 9,594 / 12,049 (79.62%) | 12,363 / 15,816 (78.17%) |
| Headless, including examples and integration | 9,754 / 12,049 (80.95%) | 12,678 / 15,816 (80.16%) |
| Headless and isolated desktop | No matching run | 14,738 / 15,816 (93.18%) |

Coverage was measured on `b01e2ab` and the reference checkout. Headless coverage fell by 0.79 percentage points while the codebase gained new native paths. Remaining gaps include real IME candidate windows, clipboard integration, native window messages, and UIA text ranges and virtual providers. Synthetic composition and COM provider tests cannot confirm a real input method or screen reader session.

The isolated driver checked all 32 control pages, code display, Back, keyboard focus, drag capture and release, and performance export. A separate Rust compilation checked all 32 displayed functions. No sampled test PID received foreground, keyboard focus or pointer capture on the input desktop. The monitor did record unrelated changes on that desktop.

## Reproduce

Run from the workspace root in PowerShell. Run timing commands separately from coverage and other build jobs.

```powershell
cargo test --workspace --locked --all-targets
cargo test --workspace --locked --doc
cargo test --release -p mica-fluent --locked --test runtime_perf -- --ignored --nocapture
cargo test --release -p mica-gallery --locked gallery_frame_cost -- --ignored --nocapture
cargo test --release -p mica-core --locked --lib stable_snapshot_cost -- --ignored --nocapture
cargo test --release -p center-dot --locked --bin center-dot settings_frame_cost -- --ignored --nocapture
pwsh -NoProfile -File scripts/coverage.ps1 -IncludeDesktop
```

The native timing test is ignored by default. Use the private-desktop launcher to run the release binary there.

```powershell
$test = cargo test -p mica-core --locked --release --lib --no-run --message-format=json |
    ConvertFrom-Json | Where-Object { $_.executable -and $_.target.name -eq 'mica_core' }
pwsh -NoProfile -File crates/mica-gallery/tests/gallery-isolated.ps1 -NativeTests -Binary $test.executable
```
