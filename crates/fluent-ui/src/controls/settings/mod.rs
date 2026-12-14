//! Adaptive settings cards, expanders and grouped rows.
//!
//! Local row metrics keep the header and trailing controls aligned.
//! Rows share their measured size with scroll layout.

mod rows;
mod segments;
pub use rows::{DETAIL, ROW, SettingsGroup};

use crate::{
    Input, Surface, ToggleLabels, Ui,
    draw::*,
    layout::{Track, row},
    motion::Track as MotionTrack,
    uia::Kind,
};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
pub const CARD_HEIGHT: f32 = 68.;
use crate::tokens::{BODY, CAPTION, CARD_PADDING as PADDING, CONTROL_HEIGHT};
const ICON_COLUMN: f32 = 42.;
const CONTENT_GAP: f32 = 24.;
const HEADER_MIN: f32 = 120.;
const STACK_GAP: f32 = 8.;
const SWITCH_WIDTH: f32 = 82.;

#[derive(Clone, Copy)]
pub struct SettingsCard<'a> {
    icon: &'a str,
    title: &'a str,
    description: Option<&'a str>,
    compact: bool,
}

#[derive(Clone, Copy)]
struct Parts {
    bounds: D2D_RECT_F,
    icon: D2D_RECT_F,
    header: D2D_RECT_F,
    trailing: D2D_RECT_F,
}

impl<'a> SettingsCard<'a> {
    pub fn new(icon: &'a str, title: &'a str) -> Self {
        Self {
            icon,
            title,
            description: None,
            compact: false,
        }
    }
    pub fn description(mut self, description: &'a str) -> Self {
        self.description = Some(description);
        self
    }
    /// Match the compact single-line rows in a dense settings group.
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }
    pub fn height(&self) -> f32 {
        if self.compact && self.description.is_none() {
            crate::ROW
        } else {
            CARD_HEIGHT
        }
    }
    fn icon_width(&self) -> f32 {
        if self.icon.is_empty() {
            0.
        } else {
            ICON_COLUMN
        }
    }
    /// Measure before drawing, including the second row for narrow layouts.
    pub fn height_for(&self, width: f32, content_width: f32) -> f32 {
        let header = HEADER_MIN + self.icon_width() + PADDING * 2.;
        if content_width > 0. && width < header + CONTENT_GAP + content_width {
            self.height() + STACK_GAP + CONTROL_HEIGHT
        } else {
            self.height()
        }
    }
    fn parts(&self, (left, y, width): (f32, f32, f32), content_width: f32) -> Parts {
        let width = width.max(0.);
        let height = self.height_for(width, content_width);
        let pad = (width * 0.5).min(PADDING);
        let inside = rect_f(left + pad, y, width - 2. * pad, self.height());
        let stacked = height > self.height();
        let [icon, rest] = row(
            inside,
            0.,
            [Track::fixed(self.icon_width()), Track::flex(1.)],
        );
        let [header, trailing] = if stacked {
            let start = if rest.right - rest.left >= content_width {
                rest.left
            } else {
                inside.left
            };
            [
                rest,
                rect_f(
                    start,
                    y + height - PADDING - CONTROL_HEIGHT,
                    (inside.right - start).min(content_width),
                    CONTROL_HEIGHT,
                ),
            ]
        } else {
            let gap = if content_width > 0. { CONTENT_GAP } else { 0. };
            let [header, mut trailing] =
                row(rest, gap, [Track::flex(1.), Track::fixed(content_width)]);
            trailing.top = y + (self.height() - CONTROL_HEIGHT) * 0.5;
            trailing.bottom = trailing.top + CONTROL_HEIGHT;
            [header, trailing]
        };
        Parts {
            bounds: rect_f(left, y, width, height),
            icon,
            header,
            trailing,
        }
    }
    fn paint(&self, surface: Surface<'_>, parts: Parts, hover: f32, down: bool) {
        let Surface { rt, dw, pal } = surface;
        draw_fluent_card(rt, parts.bounds, hover, down, pal);
        if !self.icon.is_empty() && parts.icon.right - parts.icon.left >= 22. {
            draw_fluent_icon(
                rt,
                dw,
                self.icon,
                rect_f(parts.icon.left + 2., parts.icon.top, 20., self.height()),
                20.,
                pal.text_primary,
            );
        }
        let mut header = parts.header;
        if let Some(description) = self.description {
            header.top += (self.height() - 36.) / 2.;
            header.bottom = header.top + 20.;
            let desc = D2D_RECT_F {
                top: header.bottom,
                bottom: header.bottom + 16.,
                ..header
            };
            draw_text(
                rt,
                dw,
                description,
                desc,
                CAPTION,
                WEIGHT_NORMAL,
                pal.text_secondary,
                ALIGN_LEFT,
            );
        }
        draw_text(
            rt,
            dw,
            self.title,
            header,
            BODY,
            WEIGHT_NORMAL,
            pal.text_primary,
            ALIGN_LEFT,
        );
    }
    pub fn draw(&self, surface: Surface<'_>, bounds: (f32, f32, f32)) {
        self.paint(surface, self.parts(bounds, 0.), 0., false);
    }
    pub fn toggle<A>(self, action: A, checked: bool) -> ToggleCard<'a, A> {
        ToggleCard {
            card: self,
            action,
            checked,
        }
    }
}

/// One source for the visible title, switch state, hit target and UIA metadata.
pub struct ToggleCard<'a, A> {
    card: SettingsCard<'a>,
    action: A,
    checked: bool,
}
impl<'a, A: Copy + PartialEq> ToggleCard<'a, A> {
    pub fn height_for(&self, width: f32) -> f32 {
        self.card.height_for(width, SWITCH_WIDTH)
    }
    pub fn semantics(&self) -> (&'a str, Kind) {
        (self.card.title, Kind::Toggle(self.checked))
    }
    pub(crate) fn anchor(&self, bounds: (f32, f32, f32)) -> (f32, f32) {
        let area = self.card.parts(bounds, SWITCH_WIDTH).trailing;
        (area.right, (area.top + area.bottom) / 2.)
    }
    pub fn draw<P: Copy + PartialEq>(
        &self,
        surface: Surface<'_>,
        input: &mut Input<A, P>,
        bounds: (f32, f32, f32),
        labels: ToggleLabels<'_>,
    ) {
        let parts = self.card.parts(bounds, SWITCH_WIDTH);
        if input.needs_paint(parts.bounds) {
            self.card.paint(surface, parts, 0., false);
        }
        surface.toggle(
            input,
            self.anchor(bounds),
            self.action,
            self.checked,
            self.semantics(),
            labels,
        );
    }
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> Ui<'_, A, P> {
    /// Draw a card with an arbitrary trailing control. Returns the card bottom.
    /// Use the width of the complete control, including its padding.
    pub fn setting(
        &mut self,
        y: f32,
        card: SettingsCard<'_>,
        width: f32,
        content: impl FnOnce(&mut Self, D2D_RECT_F),
    ) -> f32 {
        let p = card.parts(self.card_bounds(y), width.max(0.));
        if self.input.needs_paint(p.bounds) {
            card.paint(self.surface(), p, 0., false);
        }
        content(self, p.trailing);
        p.bounds.bottom
    }

    /// A navigable settings row with a full-row hit target.
    pub fn setting_link(&mut self, y: f32, card: SettingsCard<'_>, action: A) -> f32 {
        self.setting_header(y, card, action, None).0
    }
    fn setting_header(
        &mut self,
        y: f32,
        card: SettingsCard<'_>,
        action: A,
        expanded: Option<bool>,
    ) -> (f32, f32) {
        let mut p = card.parts(self.card_bounds(y), 0.);
        let button_width = CONTROL_HEIGHT.min((p.header.right - p.header.left).max(0.));
        p.header.right -= button_width;
        let button = self.input.button_base(p.bounds, action, || {
            (
                card.title.to_owned(),
                expanded.map_or(Kind::Button, Kind::Expander),
            )
        });
        card.paint(self.surface(), p, button.hover, button.pressed);
        let reveal = expanded.map_or(1., |open| {
            self.input.motion.sample_node(
                button.node,
                MotionTrack::Reveal(action),
                u8::from(open) as f32,
            )
        });
        if button_width >= 16. {
            let area = rect_f(p.header.right, y, button_width, card.height());
            if expanded.is_some() {
                let t = reveal;
                for (glyph, alpha) in [("\u{E70D}", 1. - t), ("\u{E70E}", t)] {
                    if alpha > 0. {
                        let mut ink = self.pal.text_secondary;
                        ink.a *= alpha;
                        draw_fluent_icon(self.rt, self.dw, glyph, area, 13., ink);
                    }
                }
            } else {
                draw_fluent_icon(
                    self.rt,
                    self.dw,
                    "\u{E76C}",
                    area,
                    13.,
                    self.pal.text_secondary,
                );
            }
        }
        (p.bounds.bottom, reveal)
    }
    /// A collapsible group. Children only register hit targets and UIA nodes
    /// while visible. The closure receives the first child top and returns
    /// the final child bottom, allowing nested groups.
    pub fn settings_expander(
        &mut self,
        y: f32,
        card: SettingsCard<'_>,
        action: A,
        open: bool,
        children: impl FnOnce(&mut Self, f32) -> f32,
    ) -> f32 {
        let (bottom, opacity) = self.setting_header(y, card, action, Some(open));
        if !open {
            return bottom;
        }
        let left = self.left;
        self.left += (self.card_width() - 148.).clamp(0., ICON_COLUMN);
        // Animate only the child presentation. The measured extent and action
        // IDs are stable throughout the transition, including rapid reversals.
        let rt = self.rt;
        let end = crate::draw::with_opacity(rt, opacity, || children(self, bottom + 1.));
        self.left = left;
        end.max(bottom)
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_and_content_keep_the_card_insets() {
        let card = SettingsCard::new("i", "Appearance");
        let p = card.parts((12., 60., 544.), 160.);
        assert_eq!(
            (p.bounds.bottom, p.header.left, p.header.right),
            (128., 70., 356.)
        );
        assert_eq!(
            (
                p.trailing.left,
                p.trailing.top,
                p.trailing.bottom,
                p.trailing.right
            ),
            (380., 78., 110., 540.)
        );
        assert_eq!(card.compact().height(), 56.);
        assert_eq!(card.compact().description("Details").height(), 68.);
    }

    #[test]
    fn content_stacks_on_narrow_cards_and_stays_inside() {
        let card = SettingsCard::new("i", "Keyboard");
        for width in [0., 100., 148., 320., 400., 464., 537., 538., 544., 800.] {
            let p = card.parts((10., 0., width), 320.);
            assert!(p.trailing.left >= p.bounds.left && p.trailing.right <= p.bounds.right);
            assert!(p.header.left <= p.header.right && p.trailing.left <= p.trailing.right);
            assert_eq!(p.bounds.bottom, card.height_for(width, 320.));
            if width < 538. {
                assert_eq!(p.bounds.bottom, 108.);
                assert_eq!(p.bounds.bottom - p.trailing.bottom, 16.);
            } else {
                assert_eq!(p.bounds.bottom, 68.);
                assert_eq!(p.trailing.left - p.header.right, 24.);
            }
        }
    }
}
