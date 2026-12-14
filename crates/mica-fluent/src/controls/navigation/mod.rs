//! Sidebar navigation, pages, scrolling, tabs and breadcrumbs.
use crate::controls::buttons::ButtonsControls;
pub(crate) mod breadcrumb;
pub(crate) mod selector;
pub(crate) mod tabs;
use crate::{Surface, WidgetContext, draw::*, motion::Track, uia::Kind};
pub use tabs::Tab;
use windows::Win32::Graphics::{Direct2D::Common::*, DirectWrite::DWRITE_TEXT_ALIGNMENT_TRAILING};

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

pub(crate) use mica_core::ScrollBar;
pub struct PageLayout<'a> {
    pub title: &'a str,
    pub bar: ScrollBar,
    pub scroll: f32,
    pub dragging: bool,
    pub animation: (f32, f32),
}

pub(crate) trait NavigationControls<A, P>: Sized {
    fn navigation<'t>(&mut self, nav: &[NavItem<'t, A>], active: A) -> Option<&'t str>;
    fn navigation_footer(&self, status: &str, color: D2D1_COLOR_F, hint: Option<&str>);
    fn page(
        &mut self,
        layout: PageLayout<'_>,
        header: impl FnOnce(&mut Self),
        body: impl FnOnce(&mut Self),
    );
    fn scroll_body(
        &mut self,
        bar: ScrollBar,
        offset: f32,
        animation: (f32, f32),
        paint: impl FnOnce(&mut Self),
    );
    fn scroll_thumb(&mut self, bar: ScrollBar, dragging: bool);
    fn stepper(&mut self, y: f32, info: &str, actions: Option<[(A, &str); 2]>);
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> NavigationControls<A, P>
    for WidgetContext<'_, A, P>
{
    fn navigation<'t>(&mut self, nav: &[NavItem<'t, A>], active: A) -> Option<&'t str> {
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
                fill_rounded_rect(self.rt, r, 5., self.pal.selected_bg);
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

    fn navigation_footer(&self, status: &str, color: D2D1_COLOR_F, hint: Option<&str>) {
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
    fn page(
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
                let title_rect = rect_f(ui.left, 8., 300., 50.);
                ui.input.immediate_paint(title_rect);
                draw_text(
                    ui.rt,
                    ui.dw,
                    title,
                    title_rect,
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
                        (ui.content_width() + 8.).max(0.),
                        bar.height,
                    );
                    ui.viewport(0., clip_top - scroll, clip, |ui| {
                        let height = std::mem::replace(&mut ui.height, bar.height);
                        body(ui);
                        ui.height = height;
                    });
                } else {
                    body(ui);
                }
            });
        });
        self.scroll_thumb(bar, dragging);
    }

    /// Scroll an arbitrary body below fixed window chrome. The header origin
    /// comes from ScrollBar::below. The callback draws in local coordinates.
    fn scroll_body(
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
            let active = dragging || self.input.scrollbar_hovered();
            let t = self
                .input
                .motion
                .sample(Track::Scrollbar, u8::from(active) as f32);
            let width = 3. + (crate::tokens::SCROLL_THUMB_WIDTH - 3.) * t;
            self.retained_paint(
                rect_f(self.width - 9. - width / 2., bar.top, width, bar.length),
                move |s, r| fill_rounded_rect(s.rt, r, width / 2., s.pal.text_muted),
            );
        }
    }

    fn stepper(&mut self, y: f32, info: &str, actions: Option<[(A, &str); 2]>) {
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
