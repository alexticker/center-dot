use crate::{WidgetContext, controls::flag, draw::*, uia::Kind};
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F as Rect, D2D1_COLOR_F as Color};

/// For closable tabs and chips the secondary action owns a distinct UIA name.
#[derive(Clone, Copy)]
pub struct Tab<'a, A> {
    pub id: A,
    pub title: &'a str,
    pub close: Option<(A, &'a str)>,
}

fn split_close(r: Rect, width: f32) -> (Rect, Option<Rect>) {
    let width = width.min((r.right - r.left) * 0.5);
    if width < 16. {
        return (r, None);
    }
    let split = r.right - width;
    let h = (r.bottom - r.top).min(24.);
    (
        Rect { right: split, ..r },
        Some(rect_f(split, (r.top + r.bottom - h) * 0.5, width, h)),
    )
}

pub(crate) trait TabsControls<A, P>: Sized {
    fn close_glyph(&mut self, r: Rect, id: A, label: &str, ink: Color);
    fn tab_strip(&mut self, r: Rect, tabs: &[Tab<'_, A>], selected: A);
    fn chip(&mut self, r: Rect, chip: Tab<'_, A>, selected: bool);
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> TabsControls<A, P> for WidgetContext<'_, A, P> {
    fn close_glyph(&mut self, r: Rect, id: A, label: &str, ink: Color) {
        let (hover, down) = self
            .input
            .register(r, id, || (label.to_owned(), Kind::Button));
        let mut bg = self.pal.subtle_hover;
        bg.a *= hover.max(flag(down));
        if bg.a > 0. {
            fill_rounded_rect(self.rt, r, 4., bg);
        }
        draw_fluent_icon(self.rt, self.dw, "\u{E711}", r, 12., ink);
    }

    /// Render a tab header strip. The host switches content and owns the
    /// open-tab list. Supply a viewport slice for a horizontally scrolling strip.
    fn tab_strip(&mut self, r: Rect, tabs: &[Tab<'_, A>], selected: A) {
        if tabs.is_empty() {
            return;
        }
        let width = ((r.right - r.left) / tabs.len() as f32).min(240.);
        if width <= 2. {
            return;
        }
        self.input
            .begin_region("tabs".into(), "", crate::uia::Container::Tab);
        for (i, tab) in tabs.iter().enumerate() {
            let slot = rect_f(
                r.left + width * i as f32,
                r.top,
                width - 2.,
                r.bottom - r.top,
            );
            let (body, close) = if tab.close.is_some() {
                split_close(slot, 32.)
            } else {
                (slot, None)
            };
            let active = selected == tab.id;
            let (over, down) = self.input.register(body, tab.id, || {
                (tab.title.to_owned(), Kind::TabItem(active))
            });
            self.input.set_paint_bounds(slot);
            let mut bg = if active {
                self.pal.control_fill
            } else {
                self.pal.subtle_hover
            };
            if !active {
                bg.a *= over.max(flag(down));
            }
            if bg.a > 0. {
                fill_rounded_rect(self.rt, slot, 6., bg);
            }
            if active {
                stroke_rounded_rect(self.rt, slot, 6., 1., self.pal.control_border);
            }
            let text = Rect {
                left: body.left + 9.,
                right: body.right - 4.,
                ..body
            };
            if text.right > text.left {
                self.label(
                    tab.title,
                    text,
                    12.,
                    if active {
                        self.pal.text_primary
                    } else {
                        self.pal.text_secondary
                    },
                );
            }
            if let (Some(close), Some((id, label))) = (close, tab.close) {
                self.close_glyph(close, id, label, self.pal.text_primary);
            }
        }
        self.input.end_region();
    }

    /// Selectable token with an independent optional remove action.
    fn chip(&mut self, r: Rect, chip: Tab<'_, A>, selected: bool) {
        let (body, close) = if chip.close.is_some() {
            split_close(r, 28.)
        } else {
            (r, None)
        };
        let (over, down) = self.input.register(body, chip.id, || {
            (chip.title.to_owned(), Kind::ToggleButton(selected))
        });
        self.input.set_paint_bounds(r);
        let p = self.pal;
        let bg = if selected {
            lerp_color(p.accent, p.accent_hover, over)
        } else if down {
            p.control_pressed
        } else {
            lerp_color(p.control_fill, p.control_hover, over)
        };
        let radius = (r.bottom - r.top) * 0.5;
        fill_rounded_rect(self.rt, r, radius, bg);
        stroke_rounded_rect(self.rt, r, radius, 1., p.control_border);
        self.centered(
            chip.title,
            body,
            12.,
            if selected {
                p.accent_text
            } else {
                p.text_primary
            },
        );
        if let (Some(close), Some((id, label))) = (close, chip.close) {
            self.close_glyph(
                close,
                id,
                label,
                if selected {
                    p.accent_text
                } else {
                    p.text_primary
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn close_does_not_overlap_tab() {
        let (body, close) = split_close(rect_f(4., 8., 100., 32.), 32.);
        let close = close.unwrap();
        assert_eq!(body.right, close.left);
        assert_eq!(close.bottom - close.top, 24.);
        assert!(split_close(rect_f(0., 0., 10., 32.), 32.).1.is_none());
    }
}
