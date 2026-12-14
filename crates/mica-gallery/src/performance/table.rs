//! Compare measured frame times on one linear scale. A scenario without a
//! matching full redraw has no percentage comparison.
use super::{
    Action, View,
    runner::{CASES, Case, Measurement},
};
use mica_fluent::{
    draw::*,
    layout::{Track, row},
    uia::Kind,
    widget,
};
use windows::Win32::Graphics::{
    Direct2D::Common::D2D_RECT_F as Rect, DirectWrite::DWRITE_TEXT_ALIGNMENT_TRAILING,
};

const TOP: f32 = 218.;
const HEADER: f32 = 36.;
const ROW: f32 = 42.;
const TABLE_HEIGHT: f32 = HEADER + CASES.len() as f32 * ROW;
pub(super) const BOTTOM: f32 = TOP + TABLE_HEIGHT + 8. + 3. * 20.;

fn description(case: Case) -> &'static str {
    match case {
        Case::Directory { partial: false } => "Scroll the catalog and repaint the whole window.",
        Case::Directory { partial: true } => "Repaint only the scrolling pane.",
        Case::Settings => "Redraw the settings page without edits.",
        Case::Clicks { partial: false } => "Change the count and repaint the whole window.",
        Case::Clicks { partial: true } => "Repaint only the changed counter.",
        Case::Selection { partial: false } => "Toggle a box and repaint the whole window.",
        Case::Selection { partial: true } => "Repaint the checkboxes and selection count.",
        Case::Corners { partial: false } => "Change two distant buttons and repaint the window.",
        Case::Corners { partial: true } => "Present only the two changed rectangles.",
    }
}

fn baseline(index: usize) -> Option<usize> {
    let full = index.checked_sub(1)?;
    use Case::*;
    match (CASES[full], CASES[index]) {
        (Directory { partial: false }, Directory { partial: true })
        | (Clicks { partial: false }, Clicks { partial: true })
        | (Selection { partial: false }, Selection { partial: true })
        | (Corners { partial: false }, Corners { partial: true }) => Some(full),
        _ => None,
    }
}

fn change(rows: &[Measurement], index: usize) -> Option<String> {
    let local = rows.get(index)?.median_ms;
    let full = rows.get(baseline(index)?)?.median_ms;
    if full <= 0. || local <= 0. || !full.is_finite() || !local.is_finite() {
        return None;
    }
    let diff = 100. * (local - full) / full;
    Some(if diff.abs() < 0.05 {
        "≈ 0%".into()
    } else if diff > 9999. {
        ">+9999%".into()
    } else if diff <= -99.95 {
        "<−99.9%".into()
    } else {
        let sign = if diff < 0. { "−" } else { "+" };
        format!("{sign}{:.1}%", diff.abs())
    })
}

fn columns(area: Rect) -> [Rect; 5] {
    let inner = rect_f(
        area.left + 16.,
        area.top,
        area.right - area.left - 32.,
        area.bottom - area.top,
    );
    row(
        inner,
        10.,
        [
            Track::fixed(120.),
            Track::flex(1.),
            Track::fixed(64.),
            Track::fixed(74.),
            Track::fixed(78.),
        ],
    )
}

// At narrow widths the time bar sits below the median instead of consuming a
// separate column. Every completed measurement uses the same available length.
fn median_slots(cell: Rect) -> (Rect, Rect) {
    let width = cell.right - cell.left;
    if width < 148. {
        let number = Rect {
            bottom: cell.bottom - 10.,
            ..cell
        };
        (number, rect_f(cell.left, cell.bottom - 9., width, 4.))
    } else {
        let number = Rect {
            left: cell.right - 64.,
            ..cell
        };
        (
            number,
            rect_f(cell.left, cell.top + (ROW - 6.) / 2., width - 76., 6.),
        )
    }
}

fn bar_bounds(track: Rect, median: f64, longest: f64) -> Option<Rect> {
    if !(median > 0. && median <= longest && longest.is_finite()) {
        return None;
    }
    Some(Rect {
        right: track.left + (track.right - track.left) * (median / longest) as f32,
        ..track
    })
}

fn measurement_label(title: &str, values: &[String; 3], delta: Option<&str>) -> String {
    let [median, p95, area] = values;
    let mut label = format!("{title}, median {median} ms, P95 {p95} ms, repainted {area}");
    if let Some(delta) = delta {
        label.push_str(&format!(", median time change {delta} versus full redraw"));
    }
    label
}

pub(super) fn show(env: &crate::Env, rows: &[Measurement], active: bool) -> View<'static> {
    let pal = env.pal;
    let x = env.left;
    let width = env.content_width();
    let preview = !active && rows.is_empty();
    let longest = rows.iter().map(|m| m.median_ms).fold(0., f64::max);
    let mut table = vec![
        View::canvas(move |s, _| {
            draw_fluent_card(s.rt, rect_f(x, TOP, width, TABLE_HEIGHT), 0., false, s.pal);
            let [title, median, p95, area, relative] = columns(rect_f(x, TOP, width, HEADER));
            let header = |text, r, align| {
                draw_text(
                    s.rt,
                    s.dw,
                    text,
                    r,
                    12.,
                    WEIGHT_SEMIBOLD,
                    pal.text_secondary,
                    align,
                );
            };
            header("Scenario", title, ALIGN_LEFT);
            if preview {
                header(
                    "What runs",
                    Rect {
                        right: relative.right,
                        ..median
                    },
                    ALIGN_LEFT,
                );
            } else {
                header("Median (ms)", median, DWRITE_TEXT_ALIGNMENT_TRAILING);
                header("P95 (ms)", p95, DWRITE_TEXT_ALIGNMENT_TRAILING);
                header("Repainted", area, DWRITE_TEXT_ALIGNMENT_TRAILING);
                header("Time vs. full", relative, DWRITE_TEXT_ALIGNMENT_TRAILING);
            }
        })
        .at(rect_f(x, TOP, width, TABLE_HEIGHT)),
    ];
    for (index, case) in CASES.into_iter().enumerate() {
        let y = TOP + HEADER + index as f32 * ROW;
        let r = rect_f(x, y, width, ROW);
        let [title, median, p95, area, relative] = columns(r);
        table.push(
            View::canvas(move |s, _| {
                fill_rect(
                    s.rt,
                    rect_f(x + 16., y, width - 32., 1.),
                    pal.surface_border,
                )
            })
            .at(r),
        );
        let Some(result) = rows.get(index) else {
            let note = if preview {
                description(case)
            } else if active && index == rows.len() {
                "Running…"
            } else if active {
                "Waiting"
            } else {
                "No result"
            };
            table.push(
                View::overlay([
                    widget::caption(case.title(), 14., pal.text_primary).at(title),
                    widget::caption(note, 13., pal.text_secondary).at(Rect {
                        right: relative.right,
                        ..median
                    }),
                ])
                .passive(
                    Action::BenchRow(index),
                    format!("{}, {note}, no measurement", case.title()),
                    Kind::Label,
                )
                .at(r),
            );
            continue;
        };
        let (number, track) = median_slots(median);
        let delta = change(rows, index);
        let values = [
            format!("{:.3}", result.median_ms),
            format!("{:.3}", result.p95_ms),
            format!("{:.2}%", result.area_pct),
        ];
        let label = measurement_label(case.title(), &values, delta.as_deref());
        let ms = result.median_ms;
        table.push(
            View::canvas(move |s, _| {
                let aligned = |cell: Rect| Rect {
                    bottom: number.bottom,
                    ..cell
                };
                draw_text(
                    s.rt,
                    s.dw,
                    case.title(),
                    aligned(title),
                    14.,
                    WEIGHT_NORMAL,
                    pal.text_primary,
                    ALIGN_LEFT,
                );
                if let Some(bar) = bar_bounds(track, ms, longest) {
                    let color = if pal.high_contrast {
                        pal.text_primary
                    } else if baseline(index).is_some() {
                        pal.accent
                    } else {
                        pal.text_secondary
                    };
                    fill_rounded_rect(s.rt, track, 3., pal.control_recessed);
                    fill_rounded_rect(s.rt, bar, 3., color);
                }
                for (cell, text) in [
                    (number, values[0].as_str()),
                    (p95, values[1].as_str()),
                    (area, values[2].as_str()),
                    (relative, delta.as_deref().unwrap_or("—")),
                ] {
                    draw_text(
                        s.rt,
                        s.dw,
                        text,
                        aligned(cell),
                        14.,
                        WEIGHT_NORMAL,
                        pal.text_primary,
                        DWRITE_TEXT_ALIGNMENT_TRAILING,
                    );
                }
            })
            .passive(Action::BenchRow(index), label, Kind::Label)
            .at(r),
        );
    }
    let lines = [
        if preview {
            "Results show median and P95 frame times and the area repainted."
        } else {
            "Bars compare median frame times on one scale. Shorter is faster."
        },
        "Negative values mean a lower median time than the matching full redraw.",
        "Offscreen Direct2D timing excludes desktop composition and UI Automation.",
    ];

    table.extend(lines.into_iter().enumerate().map(|(i, text)| {
        widget::caption(text, 12., pal.text_secondary).at(rect_f(
            x,
            TOP + TABLE_HEIGHT + 8. + i as f32 * 20.,
            width,
            20.,
        ))
    }));
    View::overlay(table)
}
#[cfg(test)]
mod tests {
    use super::*;

    fn sample(ms: f64) -> Measurement {
        Measurement {
            median_ms: ms,
            p95_ms: ms * 1.5,
            area_pct: 100.,
        }
    }

    #[test]
    fn compares_only_completed_pairs_of_the_same_scenario() {
        let rows = [4., 3., 7., 8., 2., 5., 6.].map(sample);
        assert_eq!(change(&rows, 1).as_deref(), Some("−25.0%"));
        assert_eq!(change(&rows, 4).as_deref(), Some("−75.0%"));
        assert_eq!(change(&rows, 6).as_deref(), Some("+20.0%"));
        for index in [0, 2, 3, 5] {
            assert_eq!(change(&rows, index), None);
        }
        assert_eq!(change(&rows[..4], 4), None);
        assert_eq!(change(&[sample(0.), sample(1.)], 1), None);
        assert_eq!(change(&[sample(1.), sample(f64::NAN)], 1), None);
        assert_eq!(
            change(&[sample(1.), sample(0.99999)], 1).as_deref(),
            Some("≈ 0%")
        );
        assert_eq!(
            change(&[sample(10.), sample(0.001)], 1).as_deref(),
            Some("<−99.9%")
        );
    }

    #[test]
    fn time_bars_keep_one_scale_and_avoid_text_in_compact_and_wide_layouts() {
        for width in [486., 552., 556., 600., 902., 1148.] {
            let r = rect_f(80., 24., width, ROW);
            let cells = columns(r);
            assert!(cells.windows(2).all(|p| p[1].left >= p[0].right));
            assert!(cells[4].right <= r.right - 16.);
            let (value, track) = median_slots(cells[1]);
            assert!(value.right - value.left >= 64.);
            assert!(track.left >= cells[1].left && track.right <= cells[1].right);
            assert!(track.top >= r.top && track.bottom <= r.bottom);
            assert!(value.bottom <= track.top || track.right <= value.left);
            assert_eq!(bar_bounds(track, 0., 0.), None);
            assert_eq!(bar_bounds(track, 8., 8.), Some(track));
            let short = bar_bounds(track, 2., 8.).unwrap();
            assert_eq!(short.right - short.left, (track.right - track.left) / 4.);
        }
    }

    #[test]
    fn automation_retains_raw_metrics_and_includes_the_comparison() {
        let values = ["1.250", "1.500", "12.00%"].map(str::to_string);
        let expected = "Scroll · pane, median 1.250 ms, P95 1.500 ms, repainted 12.00%";
        assert_eq!(measurement_label(CASES[1].title(), &values, None), expected);
        let compared = measurement_label(CASES[1].title(), &values, Some("−50.0%"));
        assert!(compared.starts_with(expected));
        assert!(compared.ends_with("−50.0% versus full redraw"));
    }
}
