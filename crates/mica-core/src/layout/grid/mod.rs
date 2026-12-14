//! Two-dimensional layout with a separate intrinsic measurement pass.
use super::{Rect, Track, column, row};
use crate::draw::rect_f;

mod measure;
pub use measure::{GridCell, MeasuredGrid};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}
impl Size {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width: width.max(0.),
            height: height.max(0.),
        }
    }
    pub fn at(self, x: f32, y: f32) -> Rect {
        rect_f(x, y, self.width, self.height)
    }

    /// A projection requires a nonempty slot large enough for both axes.
    pub fn fits_in(self, area: Rect) -> bool {
        let width = area.right - area.left;
        let height = area.bottom - area.top;
        width > 0. && height > 0. && width >= self.width && height >= self.height
    }
}

/// Inclusive bounds supplied by a parent. Infinite maxima allow intrinsic
/// measurement on a scrolling axis. An impossible minimum yields to the maximum.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Constraints {
    min: Size,
    max: Size,
}
impl Constraints {
    pub fn new(min: Size, max: Size) -> Self {
        let max = Size::new(max.width, max.height);
        Self {
            min: Size::new(min.width.min(max.width), min.height.min(max.height)),
            max,
        }
    }
    /// A vertical flow fills the available width and chooses its own height.
    pub fn for_width(width: f32) -> Self {
        Self::new(Size::new(width, 0.), Size::new(width, f32::INFINITY))
    }
    /// Allocate an exact rectangle, e.g. when arranging an already measured child.
    pub fn tight(size: Size) -> Self {
        Self::new(size, size)
    }
    /// Inclusive lower bounds, clamped to the upper bounds.
    pub fn min_size(self) -> Size {
        self.min
    }
    /// An infinite dimension allows an intrinsic measurement on that axis.
    pub fn max_size(self) -> Size {
        self.max
    }
    pub fn constrain(self, desired: Size) -> Size {
        Size {
            width: desired.width.max(self.min.width).min(self.max.width),
            height: desired.height.max(self.min.height).min(self.max.height),
        }
    }
}

/// Shared column and row tracks. Measurement is independent of screen origin
/// and does not require a render target. A parent may allocate a different
/// final size when arranging. Flexible tracks start at their minimum.
/// Use [Self::measure_with] to derive content tracks from child measurements.
///
/// ```
/// use mica_core::layout::{Constraints, Grid, Track};
/// let grid = Grid::new(
///     [Track::flex(1.), Track::fixed(72.)],
///     [Track::auto(24.), Track::fixed(32.)],
/// ).gap(12., 4.);
/// let size = grid.measure(Constraints::for_width(240.));
/// let layout = grid.arrange(size.at(16., 8.));
/// assert_eq!(size.height, 60.);
/// let button = layout.cell(1, 1);
/// assert_eq!((button.left, button.top), (184., 36.));
/// ```
pub struct Grid<const C: usize, const R: usize> {
    columns: [Track; C],
    rows: [Track; R],
    gap: Size,
}

fn extent(tracks: &[Track], gap: f32) -> f32 {
    tracks.iter().map(|t| t.basis).sum::<f32>() + tracks.len().saturating_sub(1) as f32 * gap
}

impl<const C: usize, const R: usize> Grid<C, R> {
    pub fn new(columns: [Track; C], rows: [Track; R]) -> Self {
        Self {
            columns,
            rows,
            gap: Size::default(),
        }
    }
    pub fn gap(mut self, horizontal: f32, vertical: f32) -> Self {
        self.gap = Size::new(horizontal, vertical);
        self
    }
    pub(crate) fn measures_content(&self) -> bool {
        self.columns
            .iter()
            .chain(&self.rows)
            .any(|track| track.content)
    }
    /// Measure the supplied track sizes, without visiting any children.
    pub fn measure(&self, constraints: Constraints) -> Size {
        constraints.constrain(Size::new(
            extent(&self.columns, self.gap.width),
            extent(&self.rows, self.gap.height),
        ))
    }
    pub fn arrange(&self, area: Rect) -> GridLayout<C, R> {
        GridLayout {
            columns: row(area, self.gap.width, self.columns),
            rows: column(area, self.gap.height, self.rows),
        }
    }
}

/// Full-width rows and full-height columns. A cell is their intersection.
pub struct GridLayout<const C: usize, const R: usize> {
    pub columns: [Rect; C],
    pub rows: [Rect; R],
}
impl<const C: usize, const R: usize> GridLayout<C, R> {
    pub fn cell(&self, row: usize, column: usize) -> Rect {
        let (x, y) = (self.columns[column], self.rows[row]);
        Rect {
            left: x.left,
            top: y.top,
            right: x.right,
            bottom: y.bottom,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intrinsic_measurement_and_final_allocation_are_independent() {
        let grid = Grid::new(
            [Track::auto(120.).min(60.), Track::flex(1.).min(24.)],
            [Track::fixed(32.), Track::flex(1.).min(12.)],
        )
        .gap(8., 4.);
        let size = grid.measure(Constraints::for_width(240.));
        assert_eq!(size, Size::new(240., 48.));
        let small = grid.arrange(rect_f(4., 8., 112., 96.));
        let cell = small.cell(1, 1);
        assert_eq!(
            (cell.left, cell.top, cell.right, cell.bottom),
            (92., 44., 116., 104.)
        );
        let large = grid.arrange(size.at(4., 8.));
        assert_eq!(large.cell(0, 1).left, 132.);
        assert_eq!(large.cell(1, 1).left, 132.);
        assert_eq!(large.rows[1].bottom, 56.);
    }

    #[test]
    fn empty_grid_and_conflicting_constraints_do_not_create_negative_space() {
        let grid = Grid::new([], []).gap(16., 8.);
        assert_eq!(grid.measure(Constraints::for_width(-1.)), Size::default());
        let bounds = Constraints::new(Size::new(120., 0.), Size::new(50., 18.));
        assert_eq!(bounds.constrain(Size::new(30., 24.)), Size::new(50., 18.));
    }
}
