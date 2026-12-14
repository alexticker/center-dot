//! Measure and arrange rows, columns and grids in logical pixels.
//!
//! Use [row()] and [column()] for known tracks, [uniform_row()] and [uniform_column()]
//! for a runtime number of equal slots, or [Grid::measure_with] to measure
//! children whose desired height depends on the width of one or more columns.
//! Layout uses plain rectangles and does not require a render target.
//!
//! ```
//! use mica_core::{draw::rect_f, layout::{row, Track}};
//! let [label, control] = row(rect_f(0., 0., 400., 32.), 8., [
//!     Track::flex(1.), Track::auto(120.).min(80.).max(160.)
//! ]);
//! assert_eq!(label.right, 272.);
//! assert_eq!(control.left, 280.);
//! ```
mod engine;
mod flow;
mod grid;
mod wrap;
pub(crate) use engine::arrange_taffy;
pub(crate) use flow::FlowLayout;
pub use flow::{Align, Justify};
pub use grid::{Constraints, Grid, GridCell, GridLayout, MeasuredGrid, Size};
/// Native styles for [crate::Element::taffy] and [crate::element::builders::Flow::item].
pub use taffy;
pub use wrap::wrap;

#[cfg(test)]
use crate::draw::rect_f;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F as Rect;

/// A fixed extent, intrinsic measurement or weighted share of the free space.
#[derive(Debug, Clone, Copy)]
pub struct Track {
    min: f32,
    basis: f32,
    max: f32,
    weight: f32,
    content: bool,
}
impl Track {
    pub fn fixed(size: f32) -> Self {
        Self::auto(size).min(size)
    }
    /// Use a measurement already supplied by the caller. For intrinsic child
    /// measurement inside [Grid::measure_with], use [Self::content].
    pub fn auto(measured: f32) -> Self {
        let size = measured.max(0.);
        Self {
            min: 0.,
            basis: size,
            max: size,
            weight: 0.,
            content: false,
        }
    }
    /// Derive this track's preferred size from its children in [Grid::measure_with].
    /// Without a child measurement pass the preferred size is the minimum.
    pub fn content() -> Self {
        Self {
            content: true,
            ..Self::flex(0.)
        }
    }
    pub fn flex(weight: f32) -> Self {
        Self {
            min: 0.,
            basis: 0.,
            max: f32::INFINITY,
            weight: weight.max(0.),
            content: false,
        }
    }
    pub fn min(mut self, size: f32) -> Self {
        self.min = size.max(0.);
        self.max = self.max.max(self.min);
        self.basis = self.basis.max(self.min);
        self
    }
    pub fn max(mut self, size: f32) -> Self {
        self.max = size.max(self.min);
        self.basis = self.basis.min(self.max);
        self
    }
}

fn distribute<const N: usize>(available: f32, mut tracks: [Track; N]) -> [f32; N] {
    let min: f32 = tracks.iter().map(|t| t.min).sum();
    let desired: f32 = tracks.iter().map(|t| t.basis).sum();
    if available < min {
        // Impossible constraints. Keep all tracks inside the parent.
        return tracks.map(|t| t.min * (available / min));
    }
    if available < desired {
        let fraction = (available - min) / (desired - min);
        return tracks.map(|t| t.min + (t.basis - t.min) * fraction);
    }
    grow(&mut tracks, available - desired, |t| t.weight);
    tracks.map(|t| t.basis)
}

/// Share extra space between uncapped tracks. Return any excess for another
/// priority class, e.g. a span covering both flexible and content tracks.
fn grow(tracks: &mut [Track], mut remaining: f32, weight: impl Fn(&Track) -> f32) -> f32 {
    // Every pass except the last exhausts at least one capped child.
    for _ in 0..tracks.len() {
        if remaining <= 0. {
            break;
        }
        let total: f32 = tracks.iter().filter(|t| t.basis < t.max).map(&weight).sum();
        if total <= 0. {
            break;
        }
        let share = remaining / total;
        let mut capped = false;
        for t in tracks.iter_mut() {
            let weight = weight(t);
            if t.basis >= t.max || weight == 0. {
                continue;
            }
            let wanted = weight * share;
            let add = wanted.min(t.max - t.basis);
            capped |= add < wanted;
            t.basis += add;
            remaining -= add;
        }
        if !capped {
            return 0.;
        }
    }
    remaining
}

struct Axis {
    area: Rect,
    vertical: bool,
    gap: f32,
    available: f32,
}

impl Axis {
    fn new(mut area: Rect, vertical: bool, count: usize, gap: f32) -> Self {
        area.right = area.right.max(area.left);
        area.bottom = area.bottom.max(area.top);
        let extent = if vertical {
            area.bottom - area.top
        } else {
            area.right - area.left
        };
        let gaps = count.saturating_sub(1) as f32;
        let gap = gap.max(0.).min(extent / gaps.max(1.));
        Self {
            area,
            vertical,
            gap,
            available: (extent - gap * gaps).max(0.),
        }
    }

    // Add the origin after computing offsets so adjacent edges round identically.
    fn slot(&self, start: f32, end: f32) -> Rect {
        let area = self.area;
        if self.vertical {
            Rect {
                top: (area.top + start).min(area.bottom),
                bottom: (area.top + end).min(area.bottom),
                ..area
            }
        } else {
            Rect {
                left: (area.left + start).min(area.right),
                right: (area.left + end).min(area.right),
                ..area
            }
        }
    }
}

fn arrange<const N: usize>(area: Rect, gap: f32, tracks: [Track; N], vertical: bool) -> [Rect; N] {
    let axis = Axis::new(area, vertical, N, gap);
    let mut cursor = 0.;
    distribute(axis.available, tracks).map(|size| {
        let slot = axis.slot(cursor, cursor + size);
        cursor += size;
        cursor += axis.gap;
        slot
    })
}

pub(crate) fn uniform(
    area: Rect,
    gap: f32,
    count: usize,
    vertical: bool,
) -> impl ExactSizeIterator<Item = Rect> {
    let axis = Axis::new(area, vertical, count, gap);
    // Compute each boundary independently. Skipping directly to an item is O(1).
    (0..count).map(move |i| {
        let edge = |n: usize| axis.available * (n as f32 / count as f32);
        let offset = i as f32 * axis.gap;
        let end = if i + 1 == count {
            f32::INFINITY
        } else {
            edge(i + 1) + offset
        };
        axis.slot(edge(i) + offset, end)
    })
}

/// Split a row into equal-width slots without allocating a track array.
/// Zero slots produce an empty iterator. Excess spacing shrinks to fit.
pub fn uniform_row(area: Rect, gap: f32, count: usize) -> impl ExactSizeIterator<Item = Rect> {
    uniform(area, gap, count, false)
}

/// Split a column into equal-height slots. See [uniform_row].
pub fn uniform_column(area: Rect, gap: f32, count: usize) -> impl ExactSizeIterator<Item = Rect> {
    uniform(area, gap, count, true)
}

/// Arrange columns left to right. Use [Grid] for shared column and row boundaries.
pub fn row<const N: usize>(area: Rect, gap: f32, tracks: [Track; N]) -> [Rect; N] {
    arrange(area, gap, tracks, false)
}
/// Arrange rows from top to bottom.
pub fn column<const N: usize>(area: Rect, gap: f32, tracks: [Track; N]) -> [Rect; N] {
    arrange(area, gap, tracks, true)
}

/// Vertical flow for a dynamic number of children. Can also be used without
/// a render target to calculate the scroll extent before painting.
#[derive(Clone, Copy)]
pub struct Stack {
    top: f32,
    bottom: f32,
    gap: f32,
}
impl Stack {
    pub fn new(top: f32, gap: f32) -> Self {
        Self {
            top,
            bottom: top,
            gap: gap.max(0.),
        }
    }
    /// Return the child's top. Zero-height children take no space.
    pub fn push(&mut self, height: f32) -> f32 {
        if height <= 0. {
            return self.bottom;
        }
        let y = if self.bottom == self.top {
            self.top
        } else {
            self.bottom + self.gap
        };
        self.bottom = y + height;
        y
    }
    /// Bottom of the final visible child without a trailing gap.
    pub fn bottom(&self) -> f32 {
        self.bottom
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distributes_extra_space_after_fixing_capped_columns() {
        let [first, second, third] = row(
            rect_f(12., 30., 232., 20.),
            6.,
            [Track::fixed(20.), Track::flex(1.).max(40.), Track::flex(2.)],
        );
        assert_eq!((first.left, first.right), (12., 32.));
        assert_eq!((second.left, second.right), (38., 78.));
        assert_eq!((third.left, third.right), (84., 244.));
    }
    #[test]
    fn measured_items_shrink_before_fixed_items() {
        let [first, second] = column(
            rect_f(0., 0., 80., 64.),
            4.,
            [Track::fixed(20.), Track::auto(120.).min(32.)],
        );
        assert_eq!((first.top, first.bottom), (0., 20.));
        assert_eq!((second.top, second.bottom), (24., 64.));
    }
    #[test]
    fn zero_children_and_impossible_bounds_are_safe() {
        let r = rect_f(12., 30., 8., 20.);
        assert_eq!(row(r, 2., []).len(), 0);
        for gap in [0., 4., 12.] {
            let [a, b] = row(r, gap, [Track::fixed(50.), Track::flex(1.).min(32.)]);
            assert!(a.right <= b.left && b.left <= b.right && b.right <= r.right);
        }
    }
    #[test]
    fn fractional_tracks_share_exact_edges_at_nonzero_origins() {
        for extent in [464., 466., 543.75, 712.] {
            let area = rect_f(192., 192., extent, extent);
            let tracks = [Track::flex(1.); 3];
            let cols = row(area, 0., tracks);
            let rows = column(area, 0., tracks);
            for i in 1..3 {
                assert_eq!(cols[i - 1].right, cols[i].left);
                assert_eq!(rows[i - 1].bottom, rows[i].top);
            }
            assert!(cols[2].right <= area.right && rows[2].bottom <= area.bottom);
        }
    }
    #[test]
    fn hidden_items_do_not_add_gaps() {
        let mut stack = Stack::new(60., 4.);
        assert_eq!(stack.push(0.), 60.);
        assert_eq!(stack.push(68.), 60.);
        assert_eq!(stack.push(0.), 128.);
        assert_eq!(stack.push(68.), 132.);
        assert_eq!(stack.bottom(), 200.);
    }
    #[test]
    fn runtime_slots_fill_the_parent_and_keep_common_edges() {
        let area = rect_f(192., 3., 543.75, 24.);
        assert_eq!(uniform_row(area, 0., 0).len(), 0);
        assert_eq!(uniform_column(area, 30., 1).next(), Some(area));
        let slots: Vec<_> = uniform_row(area, 0., 101).collect();
        assert_eq!(slots[0].left, area.left);
        assert_eq!(slots[100].right, area.right);
        assert!(slots.windows(2).all(|w| w[0].right == w[1].left));
        let slots: Vec<_> = uniform_column(area, 30., 3).collect();
        assert_eq!(slots[1].top, 15.);
        assert!(slots.iter().all(|r| r.top == r.bottom));
        let slots: Vec<_> = uniform_column(area, 3., 3).collect();
        assert_eq!(slots[1], rect_f(192., 12., 543.75, 6.));
    }
}
