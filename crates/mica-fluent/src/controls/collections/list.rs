use crate::{
    Key, WidgetContext,
    accessibility::{Container, Kind},
    controls::flag,
    draw::*,
};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F as Rect;

use std::ops::Range;

/// Uniform-height virtualization in page coordinates with one overscan row.
#[derive(Clone, Copy, Debug)]
pub struct ListViewport {
    top: f32,
    count: usize,
    pitch: f32,
}

impl ListViewport {
    pub fn new(top: f32, count: usize, pitch: f32) -> Self {
        Self {
            top,
            count,
            pitch: pitch.max(1.),
        }
    }
    pub fn bottom(self) -> f32 {
        self.y(self.count)
    }
    pub fn y(self, index: usize) -> f32 {
        self.top + index as f32 * self.pitch
    }
    pub fn visible(self, scroll: f32, height: f32) -> Range<usize> {
        if height <= 0.
            || scroll + height <= self.top - self.pitch
            || scroll >= self.bottom() + self.pitch
        {
            return 0..0;
        }
        // The first row must be focusable when Tab follows a nearby expand
        // button, even if that row starts immediately below the viewport.
        let first = ((scroll - self.top) / self.pitch).floor() as usize;
        let end = ((scroll + height - self.top) / self.pitch).ceil() as usize;
        first.saturating_sub(1).min(self.count)..end.saturating_add(1).min(self.count)
    }
    /// Map Up/Down, Home/End and Page Up/Down to a row and the minimal scroll offset.
    pub fn navigate(self, at: usize, key: u32, scroll: f32, height: f32) -> Option<(usize, f32)> {
        let last = self.count.checked_sub(1)?;
        let page = (height / self.pitch).floor().max(1.) as usize;
        let index = match key {
            38 => at.saturating_sub(1),
            40 => at.saturating_add(1),
            36 => 0,
            35 => last,
            33 => at.saturating_sub(page),
            34 => at.saturating_add(page),
            _ => return None,
        }
        .min(last);
        let top = self.y(index);
        let min = (top + self.pitch - height).min(top);
        Some((index, scroll.clamp(min, top).max(0.)))
    }
}

/// Indentation is relative to the row. Omit expand on leaves and render
/// only the expanded descendants. Selection and expansion have separate IDs.
pub struct TreeItem<'a, A> {
    pub name: &'a str,
    pub depth: usize,
    pub id: A,
    pub selected: bool,
    pub expand: Option<(A, bool)>,
}

pub(crate) fn paint_row(
    surface: crate::Surface<'_>,
    r: Rect,
    label: &str,
    selected: bool,
    over: f32,
    down: bool,
) {
    let p = surface.pal;
    let mut bg = if selected {
        p.selected_bg
    } else {
        p.subtle_hover
    };
    let mut ink = p.text_primary;
    if !selected {
        bg.a *= over.max(flag(down));
    }
    if down {
        bg = p.control_pressed;
    }
    if p.high_contrast && selected {
        bg = p.accent;
        ink = p.accent_text;
    }
    if bg.a > 0. {
        fill_rounded_rect(surface.rt, r, 4., bg);
    }
    let h = r.bottom - r.top;
    if selected {
        let mark_height = (h - 12.).clamp(0., 16.);
        fill_rounded_rect(
            surface.rt,
            rect_f(r.left, r.top + (h - mark_height) * 0.5, 3., mark_height),
            1.5,
            p.accent,
        );
    }
    draw_ellipsized_text(
        surface.rt,
        surface.dw,
        label,
        rect_f(r.left + 12., r.top, (r.right - r.left - 20.).max(0.), h),
        14.,
        WEIGHT_NORMAL,
        ink,
    );
}

pub(crate) trait ListControls<A, P>: Sized {
    fn list_row(&mut self, r: Rect, label: &str, id: A, selected: bool);
    fn selectable_row(
        &mut self,
        r: Rect,
        label: &str,
        id: A,
        selected: bool,
        role: fn(bool) -> Kind,
    );
    fn virtual_list(
        &mut self,
        area: Rect,
        count: usize,
        pitch: f32,
        scroll: f32,
        row: impl FnMut(&mut Self, usize, Rect),
    );
    fn tree_view<'a>(
        &mut self,
        key: impl Into<Key>,
        name: &str,
        rows: impl IntoIterator<Item = (Rect, TreeItem<'a, A>)>,
    );
    fn tree_item(&mut self, area: Rect, item: TreeItem<'_, A>);
    fn tree_row(&mut self, area: Rect, item: TreeItem<'_, A>) -> Option<usize>;
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> ListControls<A, P> for WidgetContext<'_, A, P> {
    fn list_row(&mut self, r: Rect, label: &str, id: A, selected: bool) {
        self.selectable_row(r, label, id, selected, Kind::ListItem);
    }

    fn selectable_row(
        &mut self,
        r: Rect,
        label: &str,
        id: A,
        selected: bool,
        role: fn(bool) -> Kind,
    ) {
        let (over, down) = self
            .input
            .register(r, id, || (label.to_owned(), role(selected)));
        if !self.input.needs_paint(r) {
            return;
        }
        paint_row(self.surface(), r, label, selected, over, down);
    }

    /// Only materialized rows allocate actions, labels or UIA nodes.
    fn virtual_list(
        &mut self,
        area: Rect,
        count: usize,
        pitch: f32,
        scroll: f32,
        mut row: impl FnMut(&mut Self, usize, Rect),
    ) {
        let view = ListViewport::new(area.top, count, pitch);
        self.group_scope("list", "", Container::List, |ui| {
            for index in view.visible(scroll, ui.height) {
                let top = view.y(index);
                if top >= area.bottom {
                    break;
                }
                let h = (view.pitch - 2.).max(1.).min(area.bottom - top);
                row(
                    ui,
                    index,
                    rect_f(area.left, top, (area.right - area.left).max(0.), h),
                );
            }
        });
    }

    /// Draw a visible, depth-first sequence of tree rows. The tree retains
    /// neither the data source nor collapsed descendants. The nearest previous
    /// row of smaller depth becomes the accessible parent. An expander remains
    /// independently addressable and precedes its row in keyboard order.
    fn tree_view<'a>(
        &mut self,
        key: impl Into<Key>,
        name: &str,
        rows: impl IntoIterator<Item = (Rect, TreeItem<'a, A>)>,
    ) {
        self.group_scope(key, name, Container::Tree, |ui| {
            let mut branch = Branch::default();
            for (area, item) in rows {
                let depth = item.depth;
                if let Some(index) = ui.tree_row(area, item)
                    && let Some(parent) = branch.attach(depth, index)
                {
                    ui.input.set_semantic_parent(index, parent);
                }
            }
        });
    }

    /// Draw an individual row. Use [Self::tree_view] for a hierarchy.
    fn tree_item(&mut self, area: Rect, item: TreeItem<'_, A>) {
        self.tree_row(area, item);
    }

    fn tree_row(&mut self, area: Rect, item: TreeItem<'_, A>) -> Option<usize> {
        let x = area.left + 16. * item.depth as f32;
        if x + 32. >= area.right || area.top >= area.bottom {
            return None;
        }
        let first = self.input.cursor();
        if let Some((id, expanded)) = item.expand {
            let icon = rect_f(x, area.top, 32., area.bottom - area.top);
            let (hover, down) = self.input.register(icon, id, || {
                (item.name.to_owned(), Kind::Expander(expanded))
            });
            let mut bg = self.pal.subtle_hover;
            bg.a *= hover.max(flag(down));
            if bg.a > 0. {
                fill_rounded_rect(self.rt, icon, 4., bg);
            }
            let glyph = if expanded { "\u{E70D}" } else { "\u{E76C}" };
            draw_fluent_icon(self.rt, self.dw, glyph, icon, 12., self.pal.text_primary);
        }
        let index = self.input.cursor();
        self.selectable_row(
            Rect {
                left: x + 32.,
                ..area
            },
            item.name,
            item.id,
            item.selected,
            Kind::TreeItem,
        );
        if first != index {
            self.input.set_semantic_parent(first, index);
        }
        Some(index)
    }
}

// Keep only the current branch. A large depth jump never allocates
// space for ancestors which are not part of this projection.
#[derive(Default)]
struct Branch(Vec<(usize, usize)>);
impl Branch {
    fn attach(&mut self, depth: usize, index: usize) -> Option<usize> {
        while self.0.last().is_some_and(|&(d, _)| d >= depth) {
            self.0.pop();
        }
        let parent = self.0.last().map(|&(_, row)| row);
        self.0.push((depth, index));
        parent
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tree_projection_tracks_ancestors_across_collapsed_branches() {
        let mut branch = Branch::default();
        // Rows with an expander use two input slots, so the row indices
        // need not be consecutive.
        assert_eq!(branch.attach(0, 1), None);
        assert_eq!(branch.attach(1, 3), Some(1));
        assert_eq!(branch.attach(2, 4), Some(3));
        assert_eq!(branch.attach(1, 5), Some(1));
        assert_eq!(branch.attach(0, 6), None);
        assert_eq!(branch.attach(usize::MAX, 7), Some(6));
        assert_eq!(branch.0.len(), 2);
    }
    #[test]
    fn list_work_is_bounded_by_viewport_and_overscan() {
        let v = ListViewport::new(120., 100_000, 40.);
        assert!(v.visible(0., 80.).is_empty());
        assert_eq!(v.visible(0., 120.), 0..1);
        assert_eq!(v.visible(120., 120.), 0..4);
        assert_eq!(v.visible(40_120., 120.), 999..1004);
        assert_eq!(v.visible(v.bottom() - 60., 120.), 99_997..100_000);
        assert!(v.visible(v.bottom() + 40., 120.).is_empty());
        assert!(ListViewport::new(12., 0, 40.).visible(0., 200.).is_empty());
    }
    #[test]
    fn tab_can_reach_first_row_immediately_after_expanding() {
        let list = ListViewport::new(768., 1000, 36.);
        // A focused disclosure ending at 740 has a six-DIP reveal margin.
        assert_eq!(list.visible(206., 540.), 0..1);
    }

    #[test]
    fn jumped_row_is_always_materialized_at_the_next_frame() {
        let v = ListViewport::new(768., 1_000, 36.);
        for size in [24., 36., 301.5, 649., 900.] {
            let (mut index, mut scroll) = (0, 0.);
            for key in [35, 33, 38, 36, 34, 40, 35, 40, 36, 38] {
                (index, scroll) = v.navigate(index, key, scroll, size).unwrap();
                assert!(v.visible(scroll, size).contains(&index));
                assert!(scroll <= v.y(index));
                if size >= 36. {
                    assert!(v.y(index) + 36. <= scroll + size);
                }
            }
            assert_eq!(index, 0);
        }
    }

    #[test]
    fn keyboard_reveals_offscreen_rows() {
        let v = ListViewport::new(40., 10, 40.);
        assert_eq!(v.navigate(1, 40, 0., 120.), Some((2, 40.)));
        assert_eq!(v.navigate(2, 35, 40., 120.), Some((9, 320.)));
        assert_eq!(v.navigate(9, 36, 320., 120.), Some((0, 40.)));
        assert_eq!(v.navigate(8, 34, 200., 120.), Some((9, 320.)));
        assert_eq!(v.navigate(0, 33, 40., 120.), Some((0, 40.)));
        assert_eq!(v.navigate(2, 13, 20., 120.), None);
        assert_eq!(ListViewport::new(0., 0, 32.).navigate(0, 40, 0., 80.), None);
    }
}
