//! Nested wheel routing uses the same transforms and clips as hit testing.
use super::{Hit, Phase, Rect, WindowRuntime};
use crate::{
    Element, Key, ScrollBar, WidgetContext,
    draw::{fill_rounded_rect, hit_test, rect_f},
    layout::{Constraints, Size},
};
use std::{cell::Cell, ops::Range, rc::Rc};
use windows::Win32::{
    Foundation::{HWND, LPARAM, POINT},
    Graphics::Gdi::ScreenToClient,
};

/// A shared vertical offset in DIPs. Keep this in the view model to restore
/// scroll positions across navigation. Clones refer to the same position.
#[derive(Clone, Debug, Default)]
pub struct ScrollOffset(Rc<Cell<f64>>);

impl ScrollOffset {
    pub fn get(&self) -> f64 {
        self.0.get()
    }
    pub fn set(&self, offset: f64) {
        self.0.set(offset.max(0.));
    }
}

struct Region {
    bounds: Rect,
    visible: Rect,
    offset: ScrollOffset,
    projected_offset: f64,
    limit: f64,
    parent: Option<usize>,
    targets: Range<usize>,
    editor: Option<usize>,
}

impl Region {
    fn length(height: f32, limit: f64) -> f32 {
        (height * height / (height + limit as f32))
            .max(12.)
            .min(height)
    }

    fn travel(&self) -> f32 {
        let h = self.bounds.bottom - self.bounds.top;
        h - Self::length(h, self.limit)
    }
    fn shift(&self, delta: f32) -> f32 {
        let old = self.offset.get();
        self.offset
            .set((old + f64::from(delta)).clamp(0., self.limit));
        (self.offset.get() - old) as f32
    }
}

#[derive(Default)]
pub(super) struct Scrolls {
    regions: Vec<Region>,
    parent: Option<usize>,
    // The root viewport is projected once, by the same layout that paints it.
    root: Option<(f32, f32)>,
    offset: f32,
    reveal: Option<Key>,
    drag: Option<(ScrollOffset, f32)>,
}

impl Scrolls {
    pub(super) fn captured(&self) -> bool {
        self.drag.is_some()
    }

    pub(super) fn cancel(&mut self) {
        self.drag = None;
    }

    fn grabbed(&self) -> Option<(&Region, f32)> {
        let (offset, grip) = self.drag.as_ref()?;
        let region = self
            .regions
            .iter()
            .find(|r| Rc::ptr_eq(&r.offset.0, &offset.0) && r.limit > 0. && r.travel() > 0.)?;
        Some((region, *grip))
    }

    pub(super) fn begin(&mut self) {
        self.regions.clear();
        self.parent = None;
        self.root = None;
        self.offset = 0.;
    }
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> WindowRuntime<A, P> {
    pub(crate) fn scroll_unchanged(&self, scroll: f32) -> bool {
        self.scrolls.reveal.is_none()
            && self.scroll_position() == scroll
            && self
                .scrolls
                .regions
                .iter()
                .all(|region| region.projected_offset == region.offset.get())
    }

    pub(super) fn reconcile_scroll_drag(&mut self) {
        if self.scrolls.captured()
            && (self.scrolls.grabbed().is_none() || self.top_layer().is_some())
        {
            self.cancel_capture();
        }
    }

    pub(super) fn scroll_pointer(&mut self, phase: Phase, x: f32, y: f32) -> bool {
        if phase == Phase::Down
            && let Some(r) = self.scrolls.regions.iter().rev().find(|r| {
                r.limit > 0.
                    && r.travel() > 0.
                    && r.bounds.right - r.bounds.left > 6.
                    && x >= r.bounds.right - 8.
                    && hit_test(r.visible, x, y)
            })
        {
            let h = r.bounds.bottom - r.bounds.top;
            let length = Region::length(h, r.limit);
            let top = r.bounds.top + r.travel() * (r.offset.get() / r.limit) as f32;
            let in_thumb = (top..=top + length).contains(&y);
            let grip = if in_thumb { y - top } else { length / 2. };
            self.scrolls.drag = Some((r.offset.clone(), grip));
            if in_thumb {
                return true;
            }
        }
        let Some((r, grip)) = self.scrolls.grabbed() else {
            return false;
        };
        let t = ((y - r.bounds.top - grip) / r.travel()).clamp(0., 1.);
        let next = f64::from(t) * r.limit;
        if next != r.offset.get() {
            r.offset.set(next);
            self.invalidate(r.visible);
        }
        if phase == Phase::Up {
            self.scrolls.cancel();
        }
        true
    }

    /// Root geometry from the last presentation. Pointer, keyboard and UIA
    /// navigation all use this projection without rebuilding the view.
    pub fn scrollbar(&self, height: f32, offset: f32) -> ScrollBar {
        let (top, extent) = self.scrolls.root.unwrap_or_default();
        ScrollBar::new(height - top, extent, offset).below(top)
    }

    /// Reveal a keyed section of the root stack/grid at its next layout.
    /// This also works when a command has just expanded the section.
    pub fn request_reveal(&mut self, key: impl Into<Key>) {
        self.scrolls.reveal = Some(key.into());
    }

    /// The root offset actually used for painting, after layout and reveal.
    pub fn scroll_position(&self) -> f32 {
        self.scrolls.offset
    }

    pub fn measure_scrollbar(
        &mut self,
        height: f32,
        header: f32,
        extent: f32,
        offset: f32,
        locate: impl FnOnce(Key) -> Option<Rect>,
    ) -> (ScrollBar, f32) {
        let top = header.clamp(0., height.max(0.));
        self.scrolls.root = Some((top, extent.max(0.)));
        let mut bar = self.scrollbar(height, offset);
        let mut offset = offset.clamp(0., bar.limit);
        if let Some(target) = self.scrolls.reveal.take().and_then(locate) {
            let leading = target.top - 4.;
            let trailing = target.bottom + 4. - (height - top);
            offset = offset.max(trailing).min(leading).clamp(0., bar.limit);
            bar = self.scrollbar(height, offset);
        }
        self.scrolls.offset = offset;
        if let Some((width, _)) = self.frame.client_pixels {
            let viewport = rect_f(0., top, width as f32 / self.scale, height - top);
            self.track_scroll(None, offset.into(), viewport);
        }
        (bar, offset)
    }

    fn begin_scroll(&mut self, area: Rect, offset: &ScrollOffset, limit: f64) {
        let bounds = self.viewport().map(area);
        let cursor = self.cursor();
        let parent = self.scrolls.parent.replace(self.scrolls.regions.len());
        offset.set(offset.get().min(limit));
        self.track_scroll(Some(self.scrolls.regions.len()), offset.get(), area);
        self.scrolls.regions.push(Region {
            bounds,
            visible: self.viewport().intersect(bounds),
            offset: offset.clone(),
            projected_offset: offset.get(),
            parent,
            limit,
            targets: cursor..cursor,
            editor: None,
        });
    }

    fn end_scroll(&mut self) {
        let i = self.scrolls.parent.unwrap();
        self.scrolls.regions[i].targets.end = self.cursor();
        self.scrolls.parent = self.scrolls.regions[i].parent;
    }

    pub(super) fn scroll_editor(&self, index: usize, delta: f32) {
        if let Some(region) = self
            .scrolls
            .regions
            .iter()
            .find(|r| r.editor == Some(index))
            && region.shift(delta) != 0.
        {
            self.invalidate(region.visible);
        }
    }

    /// Route the wheel to the innermost visible viewport, then its ancestors.
    /// Return unused DIPs to the host's root scroller. Positive means down.
    pub fn wheel(&mut self, (x, y): (f32, f32), delta: f32) -> f32 {
        if self.top_layer().is_some() || self.captured() {
            return delta;
        }
        let mut at = self
            .scrolls
            .regions
            .iter()
            .rposition(|r| hit_test(r.visible, x, y));
        let mut remaining = delta;
        while let Some(i) = at {
            let r = &self.scrolls.regions[i];
            let used = r.shift(remaining);
            if used != 0. {
                self.invalidate(r.visible);
                remaining -= used;
            }
            if remaining == 0. {
                break;
            }
            at = r.parent;
        }
        if remaining != delta {
            self.mouse_leave();
        }
        remaining
    }

    /// Translate WM_MOUSEWHEEL screen coordinates to the window's raster DPI.
    pub fn wheel_message(&mut self, hwnd: HWND, l: LPARAM, dpi: u32, delta: f32) -> f32 {
        if self.scrolls.regions.is_empty() {
            return delta;
        }
        let mut p = POINT {
            x: l.0 as i16 as i32,
            y: (l.0 >> 16) as i16 as i32,
        };
        if !unsafe { ScreenToClient(hwnd, &mut p) }.as_bool() {
            return delta;
        }
        let scale = 96. / dpi.max(1) as f32;
        self.wheel((p.x as f32 * scale, p.y as f32 * scale), delta)
    }

    /// Reveal keyboard and accessibility targets from the inside out.
    /// The returned bounds are ready for the host's root scroller.
    pub fn reveal_nested(&self, hit: Hit<A>) -> Rect {
        if self.scrolls.regions.is_empty() {
            return hit.area;
        }
        let matching = |t: &super::Target<A>| {
            t.control.hit.action == hit.action && t.control.hit.area == hit.area
        };
        let Some(index) = self
            .focused_index()
            .filter(|&i| matching(&self.targets[i]))
            .or_else(|| self.targets.iter().position(matching))
        else {
            return hit.area;
        };
        self.reveal_nested_at(index)
    }

    /// Keyboard and automation already have an exact projection index.
    /// Different clipped viewports can share both an action and hit bounds.
    pub(crate) fn reveal_nested_at(&self, index: usize) -> Rect {
        let mut rect = self.targets[index].control.hit.area;
        for r in self
            .scrolls
            .regions
            .iter()
            .rev()
            .filter(|r| r.targets.contains(&index))
        {
            let delta = if rect.top < r.bounds.top
                || rect.bottom - rect.top > r.bounds.bottom - r.bounds.top
            {
                rect.top - r.bounds.top
            } else {
                (rect.bottom - r.bounds.bottom).max(0.)
            };
            let shift = r.shift(delta);
            if shift != 0. {
                rect.top -= shift;
                rect.bottom -= shift;
                self.invalidate(r.visible);
            }
        }
        rect
    }
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> WidgetContext<'_, A, P> {
    /// Register the text viewport without including the editor's own hit
    /// rectangle in the nested scroll targets.
    pub fn editor_scope(&mut self, area: Rect, offset: &ScrollOffset, limit: f64) {
        let index = self.input.cursor() - 1;
        self.scroll_scope(area, offset, limit, |ui| {
            let scrolls = &mut ui.input.scrolls;
            scrolls.regions[scrolls.parent.unwrap()].editor = Some(index);
        });
    }

    pub(crate) fn scroll_scope(
        &mut self,
        r: Rect,
        offset: &ScrollOffset,
        limit: f64,
        body: impl FnOnce(&mut Self),
    ) {
        self.input.begin_scroll(r, offset, limit);
        body(self);
        self.input.end_scroll();
        let h = r.bottom - r.top;
        if limit > 0. && h > 0. && r.right - r.left > 6. {
            let length = Region::length(h, limit);
            let y = r.top + (h - length) * (offset.get() / limit) as f32;
            self.retained_paint(rect_f(r.right - 5., y, 3., length), |s, r| {
                fill_rounded_rect(s.rt, r, 1.5, s.pal.text_muted)
            });
        }
    }
}

impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a> Element<'a, A, P> {
    /// Measure the child at the final viewport width and clip scrolling to
    /// its assigned slot. A nested viewport consumes only available movement.
    pub fn scroll_view(offset: &ScrollOffset, child: Self, viewport_height: f32) -> Self {
        let offset = offset.clone();
        let location = offset.clone();
        child.wrap_child(
            move |child, c| {
                let size = child.measure(Constraints::for_width(c.max_size().width));
                c.constrain(Size::new(
                    size.width,
                    size.height.min(viewport_height.max(0.)),
                ))
            },
            move |child, key, area| {
                let width = (area.right - area.left).max(0.);
                let height = child.height_for(width);
                let y = area.top - location.get() as f32;
                child.section(key, rect_f(area.left, y, width, height))
            },
            move |child, ui, area| {
                let width = (area.right - area.left).max(0.);
                let height = child.height_for(width);
                let limit = (height - (area.bottom - area.top)).max(0.);
                ui.scroll_scope(area, &offset, limit as f64, |ui| {
                    ui.viewport(area.left, area.top - offset.get() as f32, area, |ui| {
                        child.present(ui, rect_f(0., 0., width, height));
                    })
                });
            },
            false,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dragging_a_nested_thumb_survives_relayout_and_cancels_on_removal() {
        let mut input = WindowRuntime::<u8>::default();
        let scroll = ScrollOffset::default();
        let draw = |input: &mut WindowRuntime<u8>| {
            input.begin_pass(false);
            input.begin_scroll(rect_f(10., 40., 100., 100.), &scroll, 300.);
            input.register(rect_f(10., 40., 100., 100.), 1, || unreachable!());
            input.end_scroll();
            input.end_pass();
        };
        draw(&mut input);
        input.pointer(Phase::Down, (106., 53.), None, |_| false);
        assert!(input.captured());
        input.pointer(Phase::Move, (100., 103.), None, |_| false);
        assert!((scroll.get() - 200.).abs() < 0.001);
        draw(&mut input);
        let release = input.pointer(Phase::Up, (80., 200.), None, |_| false);
        assert_eq!(release, crate::Pointer::Idle);
        assert_eq!(scroll.get(), 300.);
        assert!(!input.captured());
        input.pointer(Phase::Down, (106., 120.), None, |_| false);
        assert!(input.captured());
        input.begin_pass(false);
        input.end_pass();
        assert!(!input.captured());
    }
    #[test]
    fn wheel_respects_clips_and_bubbles_only_to_ancestors() {
        let mut input = WindowRuntime::<u8>::default();
        let outer = ScrollOffset::default();
        let first = ScrollOffset::default();
        let inner = ScrollOffset::default();
        input.begin_pass(false);
        let area = rect_f(12., 20., 200., 100.);
        input.begin_scroll(area, &outer, 100.);
        input.push_viewport(12., 20., area);
        input.begin_scroll(rect_f(0., 0., 200., 200.), &first, 90.);
        input.end_scroll();
        input.begin_scroll(rect_f(0., 0., 200., 200.), &inner, 30.);
        input.end_scroll();
        input.pop_viewport();
        input.end_scroll();
        assert_eq!(input.wheel((30., 165.), 12.), 12.);
        assert_eq!(input.wheel((30., 35.), 48.), 0.);
        assert_eq!((first.get(), inner.get(), outer.get()), (0., 30., 18.));
        assert_eq!(input.wheel((30., 35.), -60.), -12.);
        assert_eq!(input.wheel((30., 35.), 160.), 30.);
        input.begin_pass(false);
        assert_eq!(input.wheel((30., 35.), -20.), -20.);
    }
    #[test]
    fn reveal_maps_the_target_back_for_the_outer_scroller() {
        let mut input = WindowRuntime::<u8>::default();
        let scroll = ScrollOffset::default();
        input.begin_pass(false);
        input.begin_scroll(rect_f(10., 100., 90., 90.), &scroll, 800.);
        input.register(rect_f(10., 270., 60., 24.), 1, || unreachable!());
        input.end_scroll();
        let area = input.reveal_nested(input.get(0).unwrap());
        assert_eq!(area.bottom, 190.);
        assert_eq!(scroll.get(), 104.);
    }
}
