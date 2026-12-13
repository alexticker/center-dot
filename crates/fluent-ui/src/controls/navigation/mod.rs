//! Sidebar navigation, pages, scrolling, tabs and breadcrumbs.
mod breadcrumb;
mod selector;
mod tabs;
use crate::{Surface, Ui, draw::*, motion::Track, uia::Kind};
pub use tabs::Tab;
use windows::Win32::Graphics::{
    Direct2D::{Common::*, *},
    DirectWrite::DWRITE_TEXT_ALIGNMENT_TRAILING,
};
use windows_numerics::Matrix3x2;

pub enum Icon<'a> {
    Glyph(&'a str),
    Custom(fn(Surface<'_>, D2D_RECT_F)),
}
pub struct NavItem<'a, A> {
    pub action: A,
    pub title: &'a str,
    pub icon: Icon<'a>,
    pub badge: bool,
}

/// Geometry of a vertical viewport in DIPs. The height excludes pinned content.
#[derive(Clone, Copy)]
pub struct ScrollBar {
    pub limit: f32,
    viewport_top: f32,
    height: f32,
    pub top: f32,
    length: f32,
    travel: f32,
}

impl ScrollBar {
    const INSET: f32 = 8.;

    pub fn new(height: f32, content: f32, offset: f32) -> Self {
        let height = height.max(0.);
        let limit = (content - height).max(0.);
        let track = (height - 2. * Self::INSET).max(0.);
        let length = if limit > 0. {
            (track * height / content)
                .max(crate::tokens::SCROLL_THUMB_MIN_LENGTH)
                .min(track)
        } else {
            track
        };
        let travel = track - length;
        let top = Self::INSET + travel * offset.clamp(0., limit) / limit.max(f32::EPSILON);
        Self {
            viewport_top: 0.,
            height,
            limit,
            top,
            length,
            travel,
        }
    }

    pub fn below(mut self, header: f32) -> Self {
        let header = header.max(0.);
        self.viewport_top += header;
        self.top += header;
        self
    }
    /// Keep a 48 DIP overlap between pages, or half of a short viewport.
    pub fn page_step(self) -> f32 {
        (self.height - 48.).max(self.height / 2.)
    }
    pub fn hit(self, width: f32, x: f32, y: f32) -> bool {
        self.limit > 0.
            && (width - 18. ..=width).contains(&x)
            && (self.viewport_top..self.viewport_top + self.height).contains(&y)
    }
    pub fn reveal(self, offset: f32, height: f32, r: D2D_RECT_F) -> f32 {
        let top = self.viewport_top + 6.;
        let bottom = height.min(self.viewport_top + self.height) - 6.;
        let delta = if r.top < top {
            r.top - top
        } else {
            (r.bottom - bottom).max(0.)
        };
        (offset + delta).clamp(0., self.limit)
    }
    pub fn grab(self, y: f32) -> f32 {
        let dy = y - self.top;
        if (0. ..=self.length).contains(&dy) {
            dy
        } else {
            self.length / 2.
        }
    }

    pub fn offset(self, y: f32, grab: f32) -> f32 {
        ((y - grab - self.viewport_top - Self::INSET) / self.travel.max(f32::EPSILON)).clamp(0., 1.)
            * self.limit
    }
}

pub struct PageLayout<'a> {
    pub title: &'a str,
    pub bar: ScrollBar,
    pub scroll: f32,
    pub dragging: bool,
    pub animation: (f32, f32),
}

// Restore both stacks on every exit, including unwinding out of a custom control.
struct Viewport<'s, 'a, A: Copy + PartialEq, P: Copy + PartialEq> {
    ui: &'s mut Ui<'a, A, P>,
    parent: Matrix3x2,
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> Drop for Viewport<'_, '_, A, P> {
    fn drop(&mut self) {
        unsafe {
            self.ui.rt.SetTransform(&self.parent);
            self.ui.rt.PopAxisAlignedClip();
        }
        self.ui.input.pop_viewport();
    }
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> Ui<'_, A, P> {
    /// Clip in the parent's coordinates, then translate the child origin.
    /// Drawing, input and automation share these nested scopes. Controls keep
    /// using local coordinates, and the host's dimensions stay unchanged.
    pub fn viewport<R>(
        &mut self,
        dx: f32,
        dy: f32,
        clip: D2D_RECT_F,
        paint: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let mut parent = Matrix3x2::identity();
        self.input.push_viewport(dx, dy, clip);
        unsafe {
            self.rt.GetTransform(&mut parent);
            self.rt
                .PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_ALIASED);
            self.rt
                .SetTransform(&(Matrix3x2::translation(dx, dy) * parent));
        }
        let scope = Viewport { ui: self, parent };
        paint(scope.ui)
    }

    /// Arrow keys select the next item in this group. Register only selectable
    /// items in the closure, in the order in which they should receive focus.
    pub fn selection_group(&mut self, vertical: bool, draw: impl FnOnce(&mut Self)) {
        self.input
            .begin_region("selection".into(), "", crate::uia::Container::Selection);
        let start = self.input.cursor();
        draw(self);
        self.input.finish_group(start, vertical);
        self.input.end_region();
    }
    pub fn navigation<'t>(&mut self, nav: &[NavItem<'t, A>], active: A) -> Option<&'t str> {
        let selected_index = nav.iter().position(|item| active == item.action)?;
        self.input
            .begin_region("navigation".into(), "", crate::uia::Container::Selection);
        let start = self.input.cursor();
        for (i, item) in nav.iter().enumerate() {
            let title = item.title;
            let page = item.action;
            let y = 17. + i as f32 * 42.;
            let r = rect_f(10., y, self.left - 34., 38.);
            let (hover, _) = self
                .input
                .register(r, page, || (title.to_owned(), Kind::Choice(active == page)));
            if active == page {
                fill_rounded_rect(self.rt, r, 5., self.pal.nav_selected_bg);
            } else if hover > 0. {
                let mut ink = self.pal.subtle_hover;
                ink.a *= hover;
                fill_rounded_rect(self.rt, r, 5., ink);
            }
            let icon = rect_f(23., y, 22., 38.);
            match item.icon {
                Icon::Custom(paint) => paint(self.surface(), icon),
                Icon::Glyph(glyph) => {
                    draw_fluent_icon(self.rt, self.dw, glyph, icon, 16., self.pal.text_primary)
                }
            }
            draw_text(
                self.rt,
                self.dw,
                title,
                rect_f(55., y, self.left - 84., 38.),
                14.,
                if active == page {
                    WEIGHT_MEDIUM
                } else {
                    WEIGHT_NORMAL
                },
                self.pal.text_primary,
                ALIGN_LEFT,
            );
            if item.badge {
                fill_rounded_rect(
                    self.rt,
                    rect_f(self.left - 46., y + 15., 8., 8.),
                    4.,
                    self.pal.accent,
                );
            }
        }
        self.input.finish_group(start, true);
        self.input.end_region();
        let target = 28. + selected_index as f32 * 42.;
        let top = self.input.motion.sample(Track::Top, target);
        let bottom = self.input.motion.sample(Track::Bottom, target + 16.);
        fill_rounded_rect(
            self.rt,
            rect_f(11., top, 3., (bottom - top).max(3.)),
            1.5,
            self.pal.accent,
        );

        Some(nav[selected_index].title)
    }

    pub fn navigation_footer(&self, status: &str, color: D2D1_COLOR_F, hint: Option<&str>) {
        fill_rounded_rect(self.rt, rect_f(24., self.height - 59., 8., 8.), 4., color);
        self.label(
            status,
            rect_f(40., self.height - 70., 142., 30.),
            13.,
            self.pal.text_primary,
        );
        if let Some(key) = hint {
            self.label(
                key,
                rect_f(24., self.height - 44., 156., 25.),
                12.,
                self.pal.text_secondary,
            );
        }
    }

    /// Apply the same page and scroll transforms to drawing and to hit testing.
    pub fn page(
        &mut self,
        layout: PageLayout<'_>,
        header: impl FnOnce(&mut Self),
        body: impl FnOnce(&mut Self),
    ) {
        let PageLayout {
            title,
            bar,
            scroll,
            dragging,
            animation: (slide, opacity),
        } = layout;
        let scroll = scroll.clamp(0., bar.limit);
        let clip_top = bar.viewport_top;
        self.input.clip_top = clip_top;
        let pinned = clip_top > 0.;
        let slide = if pinned { slide } else { slide - scroll };
        let bounds = rect_f(0., 0., self.width, self.height);
        with_opacity(self.rt, opacity, || {
            self.viewport(0., slide, bounds, |ui| {
                draw_text(
                    ui.rt,
                    ui.dw,
                    title,
                    rect_f(ui.left, 8., 300., 50.),
                    28.,
                    WEIGHT_SEMIBOLD,
                    ui.pal.text_primary,
                    ALIGN_LEFT,
                );
                if pinned {
                    header(ui);
                    let clip = rect_f(
                        ui.left - 4.,
                        clip_top,
                        (ui.card_width() + 8.).max(0.),
                        bar.height,
                    );
                    ui.viewport(0., -scroll, clip, body);
                } else {
                    body(ui);
                }
            });
        });
        self.scroll_thumb(bar, dragging);
    }

    /// Scroll an arbitrary body below fixed window chrome. The header origin
    /// comes from ScrollBar::below. The callback draws in local coordinates.
    pub fn scroll_body(
        &mut self,
        bar: ScrollBar,
        offset: f32,
        animation: (f32, f32),
        paint: impl FnOnce(&mut Self),
    ) {
        let top = bar.viewport_top;
        let (slide, opacity) = animation;
        self.input.clip_top = top;
        let dy = top + slide - offset.clamp(0., bar.limit);
        let left = (self.left - self.padding).max(0.);
        let clip = rect_f(left, top, (self.width - left).max(0.), bar.height);
        self.viewport(0., dy, clip, |ui| {
            let height = std::mem::replace(&mut ui.height, bar.height);
            with_opacity(ui.rt, opacity, || paint(ui));
            ui.height = height;
        });
        self.scroll_thumb(bar, self.input.scrolling());
    }

    fn scroll_thumb(&mut self, bar: ScrollBar, dragging: bool) {
        if bar.limit > 0. {
            let active = dragging || self.input.scroll_hover;
            let t = self
                .input
                .motion
                .sample(Track::Scrollbar, u8::from(active) as f32);
            let width = 3. + (crate::tokens::SCROLL_THUMB_WIDTH - 3.) * t;
            fill_rounded_rect(
                self.rt,
                rect_f(self.width - 9. - width / 2., bar.top, width, bar.length),
                width / 2.,
                self.pal.text_muted,
            );
        }
    }

    pub fn stepper(&mut self, y: f32, info: &str, actions: Option<[(A, &str); 2]>) {
        let right = self.right() - if actions.is_some() { 62. } else { 16. };
        draw_text(
            self.rt,
            self.dw,
            info,
            rect_f(right - 210., y, 210., 56.),
            13.,
            WEIGHT_MEDIUM,
            self.pal.text_primary,
            DWRITE_TEXT_ALIGNMENT_TRAILING,
        );
        if let Some([prev, next]) = actions {
            for ((action, name), glyph, offset) in [(prev, "‹", 313.), (next, "›", 50.)] {
                self.named_button(
                    rect_f(self.right() - offset, y + 12., 34., 32.),
                    glyph,
                    action,
                    false,
                    || (name.to_owned(), Kind::Button),
                );
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_clips_and_translations_keep_hits_in_painted_coordinates() -> windows_core::Result<()>
    {
        use windows::Win32::Graphics::Gdi::{
            CreateBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetPixel, SelectObject,
        };

        let mut canvas = D2dCanvas::new()?;
        let mut input = crate::Input::<u8, ()>::default();
        input.begin_pass(false);
        let pal = crate::theme::current_palette(false);
        let dc = unsafe { CreateCompatibleDC(None) };
        // A fresh memory DC otherwise creates monochrome compatible bitmaps.
        let bitmap = unsafe { CreateBitmap(300, 200, 1, 32, None) };
        let previous = unsafe { SelectObject(dc, bitmap.into()) };
        canvas.render(dc, 300, 200, 144, |rt, dw, _, width, height| {
            let mut ui = Ui {
                rt,
                dw,
                width,
                height,
                scale: 1.5,
                input: &mut input,
                pal: &pal,
                left: 0.,
                padding: 0.,
            };
            let translation = || {
                let mut t = Matrix3x2::identity();
                unsafe { rt.GetTransform(&mut t) };
                (t.m31, t.m32)
            };
            ui.viewport(20., 12., rect_f(20., 12., 60., 70.), |ui| {
                ui.viewport(-4., -24., rect_f(8., 16., 80., 40.), |ui| {
                    assert_eq!(translation(), (16., -12.));
                    let tile = rect_f(0., 0., 100., 100.);
                    fill_rect(rt, tile, crate::rgb(0xffffff));
                    ui.input.register(tile, 1, || unreachable!());
                });
                assert_eq!(translation(), (20., 12.));
            });
            assert_eq!(translation(), (0., 0.));
            ui.input
                .register(rect_f(1., 1., 4., 4.), 2, || unreachable!());
        });
        // Sample both sides of each clip in physical pixels at 150% scaling.
        let samples = [(29, 29), (27, 29), (29, 27), (81, 29), (29, 69)];
        let painted =
            samples.map(|(x, y)| unsafe { GetPixel(dc, x * 3 / 2, y * 3 / 2).0 == 0xffffff });
        input.end_pass();
        unsafe {
            SelectObject(dc, previous);
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(dc);
        }
        let hit = |x, y| input.at(x, y, |_| false).map(|h| h.action);
        assert_eq!(hit(2., 2.), Some(2));
        assert_eq!(painted, [true, false, false, false, false]);
        assert_eq!(
            painted,
            samples.map(|(x, y)| hit(x as f32, y as f32) == Some(1))
        );
        Ok(())
    }

    #[test]
    fn paging_uses_only_the_visible_body() {
        let bar = ScrollBar::new(340. - 192., 800., 0.).below(192.);
        assert_eq!(bar.page_step(), 100.);
        assert!(!bar.hit(760., 750., 341.));
        let tiny = ScrollBar::new(32., 800., 0.);
        assert_eq!(tiny.page_step(), 16.);
        assert_eq!(ScrollBar::new(0., 800., 0.).page_step(), 0.);
    }

    #[test]
    fn scroll_drag_preserves_grip_and_stops_at_both_ends() {
        let bar = ScrollBar::new(340., 540., 90.);
        let grab = bar.grab(bar.top + 35.);
        assert!((bar.offset(bar.top + 35., grab) - 90.).abs() < 0.001);
        assert_eq!(bar.offset(-100., grab), 0.);
        assert_eq!(bar.offset(500., grab), 200.);
        assert_eq!(bar.grab(0.), bar.length / 2.);
    }

    #[test]
    fn long_collections_have_a_grabbable_thumb_even_at_the_end() {
        let bar = ScrollBar::new(410., 40000., 39590.);
        assert_eq!(bar.length, 30.);
        assert_eq!(bar.top + bar.length, 402.);
        assert_eq!(bar.offset(387., bar.grab(387.)), bar.limit);
        let tiny = ScrollBar::new(32., 40000., 0.);
        assert_eq!(tiny.length, 16.);
        assert_eq!(tiny.travel, 0.);
    }

    #[test]
    fn taller_window_clamps_scroll_and_hides_thumb_when_content_fits() {
        let bar = ScrollBar::new(500., 540., 200.);
        assert_eq!(bar.limit, 40.);
        assert!((bar.top + bar.length - 492.).abs() < 0.001);
        for height in [540., 700.] {
            let bar = ScrollBar::new(height, 540., 200.);
            assert_eq!(bar.limit, 0.);
            assert_eq!(bar.offset(100., 0.), 0.);
        }
    }

    #[test]
    fn pinned_header_is_excluded_from_scrolling() {
        let bar = ScrollBar::new(300., 600., 0.).below(180.);
        assert!(!bar.hit(760., 755., 170.));
        assert!(bar.hit(760., 755., 190.));
        assert_eq!(bar.reveal(100., 480., rect_f(0., 156., 30., 20.)), 70.);
        assert_eq!(bar.offset(bar.top, 0.), 0.);
    }
}
