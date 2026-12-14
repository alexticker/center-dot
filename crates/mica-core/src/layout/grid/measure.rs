//! Width-first child measurement. The span rules follow the structure of
//! CGrid::MeasureCellsGroup and CGrid::MeasureCell in Microsoft's
//! microsoft-ui-xaml/dxaml/xcp/core/core/elements/Grid.cpp. The callback can
//! express height-for-width layouts. Width-for-height cycles are unsupported.
use std::ops::Range;

use super::{Constraints, Grid, GridLayout, Rect, Size, Track, column, extent, rect_f, row};
use crate::layout::grow;

/// A zero-based child position and its row and column spans.
/// As in WinUI, a start beyond the grid selects the final track and the
/// span stops at the edge. A zero span occupies one track.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridCell {
    row: usize,
    column: usize,
    rows: usize,
    columns: usize,
}
impl GridCell {
    pub fn new(row: usize, column: usize) -> Self {
        Self {
            row,
            column,
            rows: 1,
            columns: 1,
        }
    }
    pub fn span(mut self, rows: usize, columns: usize) -> Self {
        self.rows = rows.max(1);
        self.columns = columns.max(1);
        self
    }
    fn ranges<const C: usize, const R: usize>(self) -> (Range<usize>, Range<usize>) {
        let col = self.column.min(C.saturating_sub(1));
        let row = self.row.min(R.saturating_sub(1));
        (
            col..col.saturating_add(self.columns).min(C),
            row..row.saturating_add(self.rows).min(R),
        )
    }
}

impl<const C: usize, const R: usize> GridLayout<C, R> {
    /// Union of the covered slots including their internal gaps. An empty
    /// grid has no slots and returns None.
    pub fn bounds(&self, cell: GridCell) -> Option<Rect> {
        let (cols, rows) = cell.ranges::<C, R>();
        let x = &self.columns[cols];
        let y = &self.rows[rows];
        Some(Rect {
            left: x.first()?.left,
            top: y.first()?.top,
            right: x.last()?.right,
            bottom: y.last()?.bottom,
        })
    }
}

/// A grid resolved for a specific set of constraints. Moving it does not
/// remeasure any children. Measure again when the available width changes.
pub struct MeasuredGrid<const C: usize, const R: usize> {
    size: Size,
    columns: [Rect; C],
    rows: [Rect; R],
}
impl<const C: usize, const R: usize> MeasuredGrid<C, R> {
    pub fn size(&self) -> Size {
        self.size
    }
    pub fn arrange_at(&self, x: f32, y: f32) -> GridLayout<C, R> {
        let translate = |r: Rect| Rect {
            left: x + r.left,
            top: y + r.top,
            right: x + r.right,
            bottom: y + r.bottom,
        };
        GridLayout {
            columns: self.columns.map(translate),
            rows: self.rows.map(translate),
        }
    }
}

impl<const C: usize, const R: usize> Grid<C, R> {
    /// Shared by the declarative and retained trees. Only ask descendants
    /// for widths on the first pass. Otherwise nested content tracks would
    /// measure heights recursively before their final widths are known.
    pub(crate) fn panel(
        &self,
        limits: Constraints,
        cells: &[GridCell],
        mut measure: impl FnMut(usize, Constraints) -> Size,
    ) -> (Size, GridLayout<C, R>) {
        if limits.min == limits.max && !self.measures_content() {
            return (limits.max, self.arrange(limits.max.at(0., 0.)));
        }
        let layout = self.measure_with(limits, cells, |i, mut child| {
            if child.min.width != child.max.width {
                child.max.height = 0.;
            }
            measure(i, child)
        });
        (layout.size(), layout.arrange_at(0., 0.))
    }

    /// Measure content tracks from child requests. The callback receives the
    /// index in `cells` and the available space in DIPs. It should return a
    /// finite desired size and be safe to call up to twice per child.
    ///
    /// First, measure natural widths where needed. Then measure heights at
    /// the assigned widths, including spacing inside each span. Fixed and
    /// premeasured tracks do not request content. Flexible tracks share a
    /// tightly constrained axis by weight and contribute their intrinsic
    /// sizes on a loose or scrolling axis. The pass is width-first and does
    /// not iterate if a child's width depends on its final height.
    ///
    /// ```
    /// use mica_core::layout::{Constraints, Grid, GridCell, Size, Track};
    /// let grid = Grid::new(
    ///     [Track::content().max(96.), Track::flex(1.)],
    ///     [Track::content(), Track::content()],
    /// ).gap(8., 4.);
    /// let cells = [GridCell::new(0, 0), GridCell::new(0, 1),
    ///              GridCell::new(1, 0).span(1, 2)];
    /// let sizes = [Size::new(80., 20.), Size::new(100., 32.), Size::new(140., 18.)];
    /// let measured = grid.measure_with(Constraints::for_width(240.), &cells,
    ///     |i, limits| limits.constrain(sizes[i]));
    /// assert_eq!(measured.size(), Size::new(240., 54.));
    /// let layout = measured.arrange_at(16., 0.);
    /// assert_eq!(layout.cell(0, 1).left, 104.);
    /// assert_eq!(layout.bounds(cells[2]).unwrap().right, 256.);
    /// ```
    pub fn measure_with(
        &self,
        constraints: Constraints,
        cells: &[GridCell],
        mut measure: impl FnMut(usize, Constraints) -> Size,
    ) -> MeasuredGrid<C, R> {
        let (mut cols, mut rows) = (self.columns, self.rows);
        let gap = self.gap;
        let cells = if C == 0 || R == 0 { &[] } else { cells };
        let positions = cells.iter().map(|c| c.ranges::<C, R>());
        let width = resolve(
            &mut cols,
            gap.width,
            (constraints.min.width, constraints.max.width),
            positions.clone(),
            |i, rows, max_width| {
                let height = capacity(&self.rows[rows], gap.height);
                measure(
                    i,
                    Constraints::new(Size::default(), Size::new(max_width, height)),
                )
                .width
            },
        );
        let mut columns = row(rect_f(0., 0., width, 0.), gap.width, cols);
        let height = resolve(
            &mut rows,
            gap.height,
            (constraints.min.height, constraints.max.height),
            positions.map(|(cols, rows)| (rows, cols)),
            |i, cols, max_height| {
                let width = columns[cols.end - 1].right - columns[cols.start].left;
                measure(
                    i,
                    Constraints::new(Size::new(width, 0.), Size::new(width, max_height)),
                )
                .height
            },
        );
        for col in &mut columns {
            col.bottom = height;
        }
        let size = Size::new(width, height);
        MeasuredGrid {
            size,
            columns,
            rows: column(size.at(0., 0.), gap.height, rows),
        }
    }
}

fn capacity(tracks: &[Track], gap: f32) -> f32 {
    tracks
        .iter()
        .map(|t| {
            if t.content || t.weight > 0. {
                t.max
            } else {
                t.basis
            }
        })
        .sum::<f32>()
        + gap * tracks.len().saturating_sub(1) as f32
}

// Resolve single-track requests first. Only spans need temporary storage.
// Sorting by length then start makes overlapping spans independent of child
// declaration order. The largest request for a given range wins.
fn resolve(
    tracks: &mut [Track],
    gap: f32,
    (min, max): (f32, f32),
    positions: impl Iterator<Item = (Range<usize>, Range<usize>)>,
    mut measure: impl FnMut(usize, Range<usize>, f32) -> f32,
) -> f32 {
    if max == 0. {
        return 0.;
    }
    let tight = min == max;
    let mut spans = Vec::new();
    for (i, (range, cross_axis)) in positions.enumerate() {
        let slice = &mut tracks[range.clone()];
        let content = slice.iter().any(|t| t.content);
        let needs_content = if tight {
            content && !slice.iter().any(|t| t.weight > 0. && t.max.is_infinite())
        } else {
            content || slice.iter().any(|t| t.weight > 0.)
        };
        if !needs_content {
            continue;
        }
        let max = capacity(slice, gap);
        let desired = measure(i, cross_axis, max);
        if !desired.is_finite() || desired <= 0. {
            continue;
        }
        let desired = desired.min(max);
        if slice.len() == 1 {
            slice[0].basis = slice[0].basis.max(desired);
        } else {
            spans.push((range, desired));
        }
    }
    spans.sort_unstable_by_key(|(range, _)| (range.len(), range.start));
    for group in spans.chunk_by(|a, b| a.0 == b.0) {
        let slice = &mut tracks[group[0].0.clone()];
        let desired = group.iter().map(|(_, size)| *size).fold(0., f32::max);
        // On a tight axis, capped flexible slots can already absorb up to
        // their limit. Only the excess needs to enlarge a content track.
        let present = slice
            .iter()
            .map(|t| {
                if tight && t.weight > 0. {
                    t.max
                } else {
                    t.basis
                }
            })
            .sum::<f32>()
            + gap * (slice.len() - 1) as f32;
        let mut remaining = desired - present;
        if !tight {
            remaining = grow(slice, remaining, |t| t.weight);
        }
        grow(slice, remaining, |t| if t.content { 1. } else { 0. });
    }
    let preferred = extent(tracks, gap);
    if preferred > max {
        // Preserve the content columns before shrinking them for long text
        // in a flexible column. Arrange will reallocate the remaining space.
        for t in tracks {
            if t.weight > 0. {
                t.basis = t.min;
            }
        }
    }
    preferred.clamp(min, max)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn free() -> Constraints {
        Constraints::new(Size::default(), Size::new(f32::INFINITY, f32::INFINITY))
    }

    #[test]
    fn premeasured_slots_use_the_same_boundaries_at_each_origin() {
        let grid = Grid::new(
            [Track::fixed(20.), Track::auto(50.), Track::flex(1.)],
            [Track::fixed(20.), Track::auto(40.)],
        )
        .gap(8., 4.);
        let measured = grid.measure_with(
            Constraints::for_width(200.),
            &[GridCell::new(0, 0), GridCell::new(1, 2)],
            |_, _| unreachable!("these tracks already have all required measurements"),
        );
        for (x, y) in [(0., 0.), (8., -36.), (24., 120.)] {
            let layout = measured.arrange_at(x, y);
            let expected = grid.arrange(measured.size().at(x, y));
            assert_eq!(layout.columns, expected.columns);
            assert_eq!(layout.rows, expected.rows);
        }
    }

    #[test]
    fn reflow_uses_the_assigned_width_and_does_not_retain_previous_measurements() {
        let grid = Grid::new(
            [Track::content().max(80.), Track::flex(1.)],
            [Track::content(), Track::content()],
        )
        .gap(8., 4.);
        let cells = [
            GridCell::new(0, 0),
            GridCell::new(0, 1),
            GridCell::new(1, 0).span(1, 2),
        ];
        let layout = |constraints| {
            grid.measure_with(constraints, &cells, |i, limits| {
                let width = limits.max_size().width;
                match i {
                    0 => Size::new(120., 20.),
                    1 => Size::new(200., if width < 200. { 44. } else { 24. }),
                    _ => Size::new(100., 16.),
                }
            })
        };
        let narrow = layout(Constraints::for_width(240.));
        assert_eq!(narrow.size(), Size::new(240., 64.));
        let placed = narrow.arrange_at(7., 12.);
        assert_eq!(placed.cell(0, 1), rect_f(95., 12., 152., 44.));
        assert_eq!(placed.bounds(cells[2]), Some(rect_f(7., 60., 240., 16.)));
        assert_eq!(
            layout(Constraints::for_width(320.)).size(),
            Size::new(320., 44.)
        );
        let loose = layout(Constraints::new(
            Size::default(),
            Size::new(240., f32::INFINITY),
        ));
        assert_eq!(loose.arrange_at(0., 0.).cell(0, 0).right, 80.);
        assert_eq!(loose.size(), narrow.size());
        assert_eq!(grid.measure(free()), Size::new(8., 4.));
    }

    #[test]
    fn single_track_requests_precede_spans_and_duplicate_spans_use_the_maximum() {
        let grid = Grid::new(
            [
                Track::content().max(60.),
                Track::content(),
                Track::fixed(20.),
            ],
            [Track::fixed(12.), Track::content()],
        )
        .gap(5., 4.);
        let both = GridCell::new(0, 0).span(2, 2);
        let mut requests = [
            (both, Size::new(145., 56.)),
            (GridCell::new(0, 0), Size::new(50., 12.)),
            (both, Size::new(85., 40.)),
            (GridCell::new(0, 1), Size::new(20., 12.)),
        ];
        for _ in 0..2 {
            let cells = requests.map(|(cell, _)| cell);
            let measured = grid.measure_with(free(), &cells, |i, _| requests[i].1);
            assert_eq!(measured.size(), Size::new(170., 56.));
            let layout = measured.arrange_at(0., 0.);
            assert_eq!(layout.bounds(both), Some(rect_f(0., 0., 145., 56.)));
            assert_eq!(layout.cell(1, 1), rect_f(65., 16., 80., 40.));
            requests.reverse();
        }
    }

    #[test]
    fn scrolling_tracks_take_natural_height_and_bounded_tracks_share_free_space() {
        let grid = Grid::new(
            [Track::fixed(60.), Track::flex(1.), Track::flex(2.)],
            [Track::flex(1.), Track::flex(1.)],
        );
        let cells = [GridCell::new(0, 1), GridCell::new(1, 1).span(1, 2)];
        let mut widths = Vec::new();
        let measured = grid.measure_with(Constraints::for_width(240.), &cells, |i, limits| {
            assert_eq!(limits.min_size().width, limits.max_size().width);
            widths.push(limits.max_size().width);
            Size::new(300., [28., 40.][i])
        });
        assert_eq!(widths, [60., 180.]);
        assert_eq!(measured.size(), Size::new(240., 68.));
        assert_eq!(
            measured.arrange_at(0., 0.).cell(1, 2),
            rect_f(120., 28., 120., 40.)
        );
    }

    #[test]
    fn capped_flexible_track_leaves_residual_span_width_for_content() {
        let grid = Grid::new(
            [Track::flex(1.).max(40.), Track::content()],
            [Track::fixed(20.)],
        );
        let cell = GridCell::new(0, 0).span(1, 2);
        let measured = grid.measure_with(Constraints::for_width(200.), &[cell], |_, _| {
            Size::new(180., 20.)
        });
        let layout = measured.arrange_at(0., 0.);
        assert_eq!(layout.cell(0, 1), rect_f(40., 0., 140., 20.));
    }

    #[test]
    fn clipped_spans_and_empty_grids_cannot_overflow_or_produce_negative_cells() {
        let child = GridCell::new(usize::MAX, 0).span(0, usize::MAX);
        let empty = Grid::new([], [Track::content()]);
        let result = empty.measure_with(free(), &[child], |_, _| unreachable!());
        assert_eq!(result.arrange_at(0., 0.).bounds(child), None);
        let grid =
            Grid::new([Track::content(); 2], [Track::fixed(30.), Track::content()]).gap(16., 6.);
        let measured = grid.measure_with(Constraints::for_width(4.), &[child], |_, limits| {
            limits.constrain(Size::new(100., 22.))
        });
        let slots = measured.arrange_at(16., 0.);
        assert_eq!(slots.bounds(child), Some(rect_f(16., 36., 4., 22.)));
        assert_eq!(slots.bounds(GridCell::new(99, 99)), Some(slots.cell(1, 1)));
    }
}
