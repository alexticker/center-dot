//! Status, progress, inline notices and tooltips.
//!
//! Give every control a stable action, including read-only controls. Only
//! interactive elements participate in tab traversal and pointer dispatch.
//! Dimensions follow WinUI's default density, in device-independent pixels.
//! See Microsoft.UI.Xaml's CommonStyles, InfoBar and InfoBadge theme resources.

pub(crate) mod progress;
pub mod tooltip;
use crate::{
    WidgetContext,
    controls::flag,
    draw::*,
    layout::{Constraints, Size},
    theme::ThemePalette,
    uia::Kind,
};
pub use progress::Progress;
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F as Rect, D2D1_COLOR_F as Color};

/// The four WinUI InfoBar status palettes.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Severity {
    #[default]
    Info,
    Success,
    Caution,
    Error,
}

impl Severity {
    fn visuals(self, p: &ThemePalette) -> (Color, Color, &'static str) {
        match self {
            Self::Info => (p.info, p.info_bg, "\u{E946}"),
            Self::Success => (p.success, p.success_bg, "\u{E930}"),
            Self::Caution => (p.caution, p.caution_bg, "\u{E7BA}"),
            Self::Error => (p.critical, p.critical_bg, "\u{EA39}"),
        }
    }
}

pub struct InfoBar<'a, A> {
    pub id: A,
    pub severity: Severity,
    pub title: &'a str,
    pub message: &'a str,
    /// Omit this for a persistent notice. Hosts own dismissal and restoration.
    pub dismiss: Option<(A, &'a str)>,
}

impl<A> InfoBar<'_, A> {
    fn trailing(&self) -> f32 {
        if self.dismiss.is_some() { 48. } else { 16. }
    }
    fn content_size(&self, width: f32) -> (Size, Size) {
        let measure = |text: &str, weight| {
            if text.is_empty() {
                Size::default()
            } else {
                text_size_with_weight(text, 14., weight, width.max(1.))
            }
        };
        (
            measure(self.title, WEIGHT_SEMIBOLD),
            measure(self.message, WEIGHT_NORMAL),
        )
    }
    pub(crate) fn desired_size(&self, limits: Constraints) -> Size {
        let chrome = 46. + self.trailing();
        let available = limits.max_size().width;
        let width = if available.is_finite() {
            available
        } else {
            label_width(self.title, 14., WEIGHT_SEMIBOLD).max(label_width(
                self.message,
                14.,
                WEIGHT_NORMAL,
            )) + chrome
        };
        let (title, message) = self.content_size(width - chrome);
        let gap = if self.title.is_empty() || self.message.is_empty() {
            0.
        } else {
            4.
        };
        Size::new(
            width,
            (title.height + gap + message.height + 20.).max(if gap == 0. { 48. } else { 68. }),
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Badge<'a> {
    Dot,
    Icon(&'a str),
    Count(u32),
}
impl Badge<'_> {
    pub fn size(self) -> (f32, f32) {
        match self {
            Self::Dot => (4., 4.),
            Self::Icon(_) => (16., 16.),
            Self::Count(n) => ((8. + 7. * decimal_width(n)).max(16.), 16.),
        }
    }
}

fn decimal_width(n: u32) -> f32 {
    (n.max(1).ilog10() + 1) as f32
}

pub(crate) trait FeedbackControls<A, P>: Sized {
    fn info_badge(&mut self, center: (f32, f32), name: &str, id: A, badge: Badge<'_>);
    fn info_bar(&mut self, area: Rect, bar: InfoBar<'_, A>);
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> FeedbackControls<A, P> for WidgetContext<'_, A, P> {
    /// Place a badge at the given center. The accessible name supplies context, e.g. "Unread".
    fn info_badge(&mut self, center: (f32, f32), name: &str, id: A, badge: Badge<'_>) {
        let (w, h) = badge.size();
        let r = rect_f(center.0 - w * 0.5, center.1 - h * 0.5, w, h);
        self.input.passive(r, id, || {
            let text = match badge {
                Badge::Count(n) => format!("{name} {n}"),
                _ => name.to_owned(),
            };
            (text, Kind::Label)
        });
        if !self.input.needs_paint(r) {
            return;
        }
        fill_rounded_rect(self.rt, r, h * 0.5, self.pal.accent);
        match badge {
            Badge::Dot => {}
            Badge::Icon(g) => draw_fluent_icon(self.rt, self.dw, g, r, 9., self.pal.accent_text),
            Badge::Count(n) => self.centered(&n.to_string(), r, 11., self.pal.accent_text),
        }
    }

    /// A compact 48-DIP single line notice, or a stacked title and message in a taller area.
    fn info_bar(&mut self, area: Rect, bar: InfoBar<'_, A>) {
        let (ink, bg, glyph) = bar.severity.visuals(self.pal);
        let h = area.bottom - area.top;
        fill_rounded_rect(self.rt, area, 4., bg);
        stroke_rounded_rect(self.rt, area, 4., 1., self.pal.control_border);
        draw_fluent_icon(
            self.rt,
            self.dw,
            glyph,
            rect_f(area.left + 16., area.top + 16., 16., 16.),
            16.,
            ink,
        );
        let left = area.left + 46.;
        let right = (area.right - bar.trailing()).max(area.left);
        let width = (right - left).max(0.);
        let stacked = h >= 64. && !bar.message.is_empty() && !bar.title.is_empty();
        let message = || {
            if bar.title.is_empty() {
                bar.message.to_owned()
            } else if bar.message.is_empty() {
                bar.title.to_owned()
            } else {
                format!("{}  {}", bar.title, bar.message)
            }
        };
        self.input.passive(
            rect_f(area.left, area.top, right - area.left, h),
            bar.id,
            || (message(), Kind::Label),
        );
        let draw = |text: &str, top: f32, height: f32, weight| {
            if width > 0. && height > 0. {
                draw_wrapped_text(
                    self.rt,
                    self.dw,
                    text,
                    rect_f(left, top, width, height),
                    14.,
                    weight,
                    self.pal.text_primary,
                );
            }
        };
        if stacked {
            let (title, _) = bar.content_size(width);
            let title_h = title.height.min((h - 24.).max(0.));
            draw(bar.title, area.top + 10., title_h, WEIGHT_SEMIBOLD);
            draw(
                bar.message,
                area.top + 14. + title_h,
                h - title_h - 24.,
                WEIGHT_NORMAL,
            );
        } else {
            let text = message();
            let weight = if bar.message.is_empty() {
                WEIGHT_SEMIBOLD
            } else {
                WEIGHT_NORMAL
            };
            let height = text_size_with_weight(&text, 14., weight, width.max(1.))
                .height
                .min(h);
            draw(&text, area.top + (h - height) * 0.5, height, weight);
        }
        if let Some((id, name)) = bar.dismiss {
            let close = rect_f(area.right - 43., area.top + 5., 38., 38.);
            let (over, down) = self
                .input
                .register(close, id, || (name.to_owned(), Kind::Button));
            let mut color = self.pal.subtle_hover;
            color.a *= over.max(flag(down));
            if color.a > 0. {
                fill_rounded_rect(self.rt, close, 4., color);
            }
            draw_fluent_icon(
                self.rt,
                self.dw,
                "\u{E711}",
                close,
                16.,
                self.pal.text_primary,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn info_badges_preserve_height_and_grow_left_and_right() {
        assert_eq!(Badge::Dot.size(), (4., 4.));
        assert_eq!(Badge::Icon("x").size(), (16., 16.));
        assert_eq!(Badge::Count(0).size(), (16., 16.));
        assert_eq!(Badge::Count(9).size(), (16., 16.));
        assert_eq!(Badge::Count(10).size(), (22., 16.));
        assert_eq!(Badge::Count(u32::MAX).size(), (78., 16.));
    }
}
