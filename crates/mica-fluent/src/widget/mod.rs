//! Fluent constructors. All controls produce the engine's single Element tree.
use crate::controls::extensions::NavigationControls;
pub mod bindings;
pub mod builders;
mod controls;
mod settings;
mod shell;
pub use crate::controls::{suggest::auto_suggest_box, teaching::teaching_tip};
use crate::{
    Element, Key, Surface, Ui, ViewContext,
    draw::rect_f,
    element::Rect,
    layout::{Constraints, Size},
};
pub use bindings::*;
pub use controls::*;
pub use settings::*;
pub use shell::*;

/// A scrollable page with Fluent navigation and a pinned header.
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
            // Settings body coordinates include the pinned header.
            header.prepare(ui);
            let top = header.height_for(ui.width);
            let height = content.height_for(ui.width);
            let body = rect_f(0., 0., ui.width, height);
            let (bar, scroll) =
                ui.input
                    .measure_scrollbar(ui.height, top, height - top, scroll, |key| {
                        let mut r = content.section(key, body)?;
                        r.top -= top;
                        r.bottom -= top;
                        Some(r)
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
