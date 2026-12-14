//! Row-major virtualized tiles. As in WinUI UniformGridLayout with Fill
//! stretch, columns share spare horizontal space. Heights and gaps stay fixed.
//! Keep the data and selection in the host, indexed by stable item identity.

use super::ListViewport;
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F as Rect, D2D1_COLOR_F as Color};

use crate::{WidgetContext, draw::*, uia::Kind};
use std::ops::Range;

/// Recompute this lightweight value on resize. Use the same measurement for
/// scroll extent, painting, keyboard navigation and hit targets.
#[derive(Clone, Copy, Debug)]
pub struct GridViewport {
    left: f32,
    width: f32,
    count: usize,
    columns: usize,
    tile_width: f32,
    tile_height: f32,
    column_gap: f32,
    rows: ListViewport,
}

impl GridViewport {
    /// All coordinates are DIPs. If the viewport is narrower than the minimum
    /// tile width, one column shrinks to fit. No trailing gap contributes to
    /// the scroll extent.
    pub fn new(
        (left, top, width): (f32, f32, f32),
        count: usize,
        (min_width, tile_height): (f32, f32),
        (column_gap, row_gap): (f32, f32),
    ) -> Self {
        let width = width.max(0.);
        let min_width = min_width.max(1.);
        let tile_height = tile_height.max(1.);
        let column_gap = column_gap.max(0.);
        let row_gap = row_gap.max(0.);
        let columns = (((width + column_gap) / (min_width + column_gap)).floor() as usize).max(1);
        let tile_width = (width - column_gap * (columns - 1) as f32) / columns as f32;
        let rows = ListViewport::new(top, count.div_ceil(columns), tile_height + row_gap);
        Self {
            left,
            width,
            count,
            columns,
            tile_width,
            tile_height,
            column_gap,
            rows,
        }
    }

    pub fn columns(self) -> usize {
        self.columns
    }

    pub fn tile_size(self) -> (f32, f32) {
        (self.tile_width, self.tile_height)
    }

    pub fn bottom(self) -> f32 {
        if self.count == 0 {
            self.rows.y(0)
        } else {
            self.rows.y((self.count - 1) / self.columns) + self.tile_height
        }
    }

    pub fn cell(self, index: usize) -> Option<Rect> {
        if index >= self.count {
            return None;
        }
        let col = index % self.columns;
        let left = self.left + col as f32 * (self.tile_width + self.column_gap);
        let top = self.rows.y(index / self.columns);
        let right = if col == self.columns - 1 {
            self.left + self.width
        } else {
            left + self.tile_width
        };
        Some(Rect {
            left,
            top,
            right,
            bottom: top + self.tile_height,
        })
    }

    /// Includes one extra row above and below the viewport. The final row
    /// never yields placeholder cells.
    pub fn visible(self, scroll: f32, height: f32) -> Range<usize> {
        if self.width <= 0. {
            return 0..0;
        }
        let rows = self.rows.visible(scroll, height);
        let index = |row: usize| row.saturating_mul(self.columns).min(self.count);
        index(rows.start)..index(rows.end)
    }

    /// Arrow keys move by item or row. Page keys preserve the column where
    /// possible. Home and End select the endpoints of the whole collection.
    pub fn navigate(self, at: usize, key: u32, scroll: f32, height: f32) -> Option<(usize, f32)> {
        let last = self.count.checked_sub(1)?;
        let at = at.min(last);
        let row = at / self.columns;
        let index = match key {
            37 => at.saturating_sub(1),
            39 => at.saturating_add(1).min(last),
            36 => 0,
            35 => last,
            _ => {
                let (new_row, _) = self.rows.navigate(row, key, scroll, height)?;
                new_row
                    .saturating_mul(self.columns)
                    .saturating_add(at % self.columns)
                    .min(last)
            }
        };
        let rect = self.cell(index)?;
        let min = (rect.bottom - height).min(rect.top);
        Some((index, scroll.clamp(min, rect.top).max(0.)))
    }
}

pub(crate) trait GridControls<A, P>: Sized {
    fn virtual_grid(
        &mut self,
        view: GridViewport,
        scroll: f32,
        build: impl FnMut(&mut Self, usize, Rect),
    );
    fn grid_tile(
        &mut self,
        r: Rect,
        label: &str,
        id: A,
        selected: bool,
        image: impl FnOnce(&Self, Rect, Color),
    );
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> GridControls<A, P> for WidgetContext<'_, A, P> {
    /// Build visible tiles only. A callback can compose arbitrary controls,
    /// or call [Self::grid_tile] for standard single-selection behavior.
    fn virtual_grid(
        &mut self,
        view: GridViewport,
        scroll: f32,
        mut build: impl FnMut(&mut Self, usize, Rect),
    ) {
        self.input
            .begin_region("grid".into(), "", crate::uia::Container::List);
        for index in view.visible(scroll, self.height) {
            if let Some(rect) = view.cell(index) {
                build(self, index, rect);
            }
        }
        self.input.end_region();
    }

    /// A selectable tile with an optional host-painted image slot. The tile's
    /// full bounds, including the image, form a single UIA selection item.
    /// The image callback receives a foreground color suitable for the active theme.
    fn grid_tile(
        &mut self,
        r: Rect,
        label: &str,
        id: A,
        selected: bool,
        image: impl FnOnce(&Self, Rect, Color),
    ) {
        let (over, down) = self
            .input
            .register(r, id, || (label.to_owned(), Kind::ListItem(selected)));
        if !self.input.needs_paint(r) {
            return;
        }
        let p = self.pal;
        let ink = if selected && p.high_contrast {
            fill_rounded_rect(self.rt, r, 4., p.accent);
            p.accent_text
        } else {
            draw_fluent_card(self.rt, r, over, down, p);
            p.text_primary
        };
        if selected {
            stroke_rounded_rect(self.rt, r, 4., 2., p.accent);
        }
        let w = r.right - r.left;
        let h = r.bottom - r.top;
        if w > 16. && h > 48. {
            image(self, rect_f(r.left + 8., r.top + 8., w - 16., h - 40.), ink);
        }
        let text_h = if h > 48. { 32. } else { h };
        self.centered(
            label,
            rect_f(r.left + 2., r.bottom - text_h, (w - 4.).max(0.), text_h),
            12.,
            ink,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(width: f32, count: usize) -> GridViewport {
        GridViewport::new((20., 60., width), count, (120., 80.), (8., 12.))
    }

    #[test]
    fn columns_reflow_and_distribute_only_horizontal_space() {
        let narrow = grid(74., 7);
        assert_eq!(narrow.columns(), 1);
        assert_eq!(narrow.tile_size(), (74., 80.));
        assert_eq!(grid(375.5, 7).columns(), 2);
        let g = grid(382., 7);
        assert_eq!(g.columns(), 3);
        assert_eq!(g.tile_size(), (122., 80.));
        let first = g.cell(0).unwrap();
        assert_eq!(g.cell(1).unwrap().left - first.right, 8.);
        assert_eq!(g.cell(2).unwrap().right, 402.);
        assert_eq!(g.cell(3).unwrap().top - first.bottom, 12.);
        assert_eq!(g.cell(6).unwrap().bottom, g.bottom());
        assert_eq!(g.bottom(), 324.);
        assert!(g.cell(7).is_none());
        assert_eq!(grid(300., 0).bottom(), 60.);
        assert_eq!(grid(0., 20).visible(0., 500.), 0..0);
    }

    #[test]
    fn visible_range_is_bounded_and_clips_the_partial_row() {
        let g = grid(376., 1_000_000);
        assert_eq!(g.visible(60., 184.), 0..9);
        assert_eq!(g.visible(9_260., 184.), 297..309);
        assert_eq!(g.visible(g.bottom() - 40., 400.), 999_996..1_000_000);
        assert!(g.visible(g.bottom() + 120., 32.).is_empty());
        assert!(grid(400., 0).visible(0., 600.).is_empty());
    }

    #[test]
    fn columns_and_selection_survive_jumps_and_partial_rows() {
        let g = grid(376., 8);
        assert_eq!(g.navigate(0, 39, 0., 180.), Some((1, 0.)));
        assert_eq!(g.navigate(1, 40, 0., 180.), Some((4, 52.)));
        assert_eq!(g.navigate(5, 40, 52., 180.), Some((7, 144.)));
        assert_eq!(g.navigate(7, 38, 144., 180.), Some((4, 144.)));
        assert_eq!(g.navigate(4, 36, 144., 180.), Some((0, 60.)));
        assert_eq!(g.navigate(4, 13, 0., 180.), None);
        assert_eq!(grid(380., 0).navigate(0, 35, 0., 400.), None);
        for width in [220., 376., 900., 540.] {
            let g = grid(width, 1_000);
            let (mut index, mut scroll) = (0, 0.);
            for key in [35, 33, 38, 34, 37, 40, 36, 39, 34] {
                (index, scroll) = g.navigate(index, key, scroll, 330.).unwrap();
                assert!(g.visible(scroll, 330.).contains(&index));
                let r = g.cell(index).unwrap();
                assert!(r.top >= scroll && r.bottom <= scroll + 330.);
            }
        }
    }
}
