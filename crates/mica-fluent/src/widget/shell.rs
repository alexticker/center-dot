use crate::{Element, ViewContext, controls::navigation::NavigationControls};
use crate::{
    draw::{fill_rounded_rect, rect_f},
    motion::Track,
};

/// Place a moving selection bar at the active navigation item's edge.
/// Sample motion even if the new item's rectangle misses the paint tile.
pub fn navigation_indicator<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>()
-> Element<'a, A, P> {
    Element::control(
        (),
        |_, _| crate::layout::Size::new(3., 16.),
        |_, ui, r| {
            let width = r.right - r.left;
            let ink = if ui.pal.high_contrast {
                ui.pal.accent_text
            } else {
                ui.pal.accent
            };
            if ui.input.top_layer().is_none()
                && crate::draw::compose_accent(ui.rt, r, ink, ui.input.motion.enabled)
            {
                return;
            }
            let top = ui.input.motion.sample(Track::Top, r.top);
            let bottom = ui.input.motion.sample(Track::Bottom, r.bottom);
            fill_rounded_rect(
                ui.rt,
                rect_f(r.left, top, width, (bottom - top).max(width)),
                width / 2.,
                ink,
            );
        },
    )
}

/// A scrollable page with Fluent navigation and a pinned header.
/// Body coordinates begin at zero below the header for both methods.
pub trait PageExt<'a, A, P>: Sized {
    fn scrolling(
        self,
        page: P,
        fixed: fn(A) -> bool,
        header_height: f32,
        offset: f32,
        chrome: Self,
    ) -> Self;
    fn page(
        self,
        page: P,
        fixed: fn(A) -> bool,
        ctx: &ViewContext<A>,
        title: &'a str,
        chrome: Self,
        header: Self,
    ) -> Self;
}
impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a> PageExt<'a, A, P>
    for Element<'a, A, P>
{
    fn scrolling(
        self,
        page: P,
        fixed: fn(A) -> bool,
        header_height: f32,
        offset: f32,
        chrome: Self,
    ) -> Self {
        self.scope(move |content, ui, r| {
            let animation = ui.input.motion.transition(page, fixed);
            chrome.present(ui, r);
            let height = content.height_for(ui.width);
            let body = rect_f(0., 0., ui.width, height);
            let (bar, offset) =
                ui.input
                    .measure_scrollbar(ui.height, header_height, height, offset, |key| {
                        content.section(key, body)
                    });
            ui.scroll_body(bar, offset, animation, |ui| content.present(ui, body));
        })
    }
    /// Standard settings window with a navigation rail and pinned preview.
    fn page(
        self,
        page: P,
        fixed: fn(A) -> bool,
        ctx: &ViewContext<A>,
        title: &'a str,
        chrome: Self,
        header: Self,
    ) -> Self {
        let scroll = ctx.scroll;
        self.scope(move |content, ui, r| {
            let animation = ui.input.motion.transition(page, fixed);
            chrome.present(ui, r);
            // Body, scroll extent and reveal rectangles share a local origin.
            header.prepare(ui);
            let top = header.height_for(ui.width);
            let height = content.height_for(ui.width);
            let body = rect_f(0., 0., ui.width, height);
            let (bar, scroll) = ui
                .input
                .measure_scrollbar(ui.height, top, height, scroll, |key| {
                    content.section(key, body)
                });
            ui.page(
                crate::PageLayout {
                    title,
                    bar,
                    scroll,
                    dragging: ui.input.scrolling(),
                    animation,
                },
                |ui| header.present(ui, r),
                |ui| content.present(ui, body),
            );
        })
    }
}
