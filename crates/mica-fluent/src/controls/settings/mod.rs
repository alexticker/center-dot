//! Adaptive settings cards, expanders and grouped rows.
//!
//! Local row metrics keep the header and trailing controls aligned.
//! Rows share their measured size with scroll layout.

use crate::paint::TogglePaint;
pub(crate) mod rows;
pub(crate) mod segments;
pub use rows::{DETAIL, ROW, SettingsGroup};

use crate::{
    Surface, ToggleLabels, WidgetContext, WindowRuntime, draw::*, layout::Size,
    motion::Track as MotionTrack, uia::Kind,
};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
pub const CARD_HEIGHT: f32 = 68.;
use crate::tokens::{BODY, CAPTION, CARD_PADDING as PADDING, CONTROL_HEIGHT};
const ICON_COLUMN: f32 = 42.;
const CONTENT_GAP: f32 = 24.;
const HEADER_MIN: f32 = 120.;
const STACK_GAP: f32 = 8.;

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
    description: D2D_RECT_F,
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
    fn header_min() -> f32 {
        HEADER_MIN * crate::style::text_scale().max(1.)
    }
    /// Preferred single-row size when the parent offers unbounded width.
    pub(crate) fn preferred_width(&self, trailing: f32) -> f32 {
        let mut header = label_width(self.title, BODY, WEIGHT_NORMAL);
        if let Some(description) = self.description {
            header = header.max(label_width(description, CAPTION, WEIGHT_NORMAL));
        }
        if trailing > 0. {
            header = header.max(Self::header_min()) + CONTENT_GAP + trailing;
        }
        (2. * PADDING + self.icon_width() + header).min(1_000_000.)
    }
    /// Includes the measured header and a second row if the content stacks.
    pub fn height_for(&self, width: f32, content_width: f32) -> f32 {
        self.parts((0., 0., width), content_width).bounds.bottom
    }
    pub(crate) fn measured_height(&self, width: f32, content: Size) -> f32 {
        self.layout((0., 0., width), content, false).bounds.bottom
    }
    pub(crate) fn content_bounds(&self, bounds: (f32, f32, f32), content: Size) -> D2D_RECT_F {
        self.layout(bounds, content, false).trailing
    }
    /// Child origin and width after the expander's header.
    pub(crate) fn expanded_body((left, bottom, width): (f32, f32, f32)) -> (f32, f32, f32) {
        let indent = (width - 148.).clamp(0., ICON_COLUMN);
        (left + indent, bottom + 1., width - indent)
    }
    pub(crate) fn link_height(&self, width: f32) -> f32 {
        self.layout((0., 0., width), Size::default(), true)
            .bounds
            .bottom
    }
    fn parts(&self, bounds: (f32, f32, f32), width: f32) -> Parts {
        self.layout(
            bounds,
            Size::new(width, crate::style::control_height()),
            false,
        )
    }

    /// Width is resolved first. The text and button can then grow independently.
    /// All consumers, including the expander's child offset, use these slots.
    fn layout(&self, (left, y, width): (f32, f32, f32), content: Size, link: bool) -> Parts {
        let width = width.clamp(0., 1_000_000.);
        let pad = PADDING.min(width * 0.5);
        let inside = width - 2. * pad;
        let nav = if link {
            CONTROL_HEIGHT.min(inside * 0.25)
        } else {
            0.
        };
        let icon_width = if inside - nav < ICON_COLUMN + 64. {
            0.
        } else {
            self.icon_width()
        };
        let available = inside - icon_width - nav;
        let stacked =
            content.width > 0. && available < Self::header_min() + CONTENT_GAP + content.width;
        let header_width = if stacked || content.width <= 0. {
            available
        } else {
            available - content.width - CONTENT_GAP
        };
        let text_height =
            |s: &str, size: f32, min: f32| text_size(s, size, header_width).height.max(min);
        let title_h = text_height(self.title, BODY, 20.);
        let desc_h = self
            .description
            .map_or(0., |text| text_height(text, CAPTION, 16.));
        let minimum = self.height().max(title_h + desc_h + 24.);
        let first = if stacked {
            minimum
        } else {
            minimum.max(content.height + 24.)
        };
        let title_x = left + pad + icon_width;
        let title_y = y + 0.5 * (first - title_h - desc_h);
        let height = if stacked {
            first + STACK_GAP + content.height
        } else {
            first
        };
        let trailing = if stacked {
            let start = if available >= content.width {
                title_x
            } else {
                left + pad
            };
            rect_f(
                start,
                y + height - PADDING - content.height,
                content.width.min(inside),
                content.height,
            )
        } else {
            rect_f(
                left + width - pad - content.width,
                y + 0.5 * (first - content.height),
                content.width,
                content.height,
            )
        };
        Parts {
            bounds: rect_f(left, y, width, height),
            icon: rect_f(left + pad, y, icon_width, first),
            header: rect_f(title_x, title_y, header_width, title_h),
            description: rect_f(title_x, title_y + title_h, header_width, desc_h),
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
                rect_f(
                    parts.icon.left + 2.,
                    parts.icon.top,
                    20.,
                    parts.icon.bottom - parts.icon.top,
                ),
                20.,
                pal.text_primary,
            );
        }
        if let Some(description) = self.description {
            draw_wrapped_text(
                rt,
                dw,
                description,
                parts.description,
                CAPTION,
                WEIGHT_NORMAL,
                pal.text_secondary,
            );
        }
        draw_wrapped_text(
            rt,
            dw,
            self.title,
            parts.header,
            BODY,
            WEIGHT_NORMAL,
            pal.text_primary,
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
        self.card.height_for(width, crate::style::toggle_width())
    }
    pub fn semantics(&self) -> (&'a str, Kind) {
        (self.card.title, Kind::Toggle(self.checked))
    }
    #[cfg(test)]
    pub(crate) fn anchor(&self, bounds: (f32, f32, f32)) -> (f32, f32) {
        let area = self
            .card
            .parts(bounds, crate::style::toggle_width())
            .trailing;
        (area.right, (area.top + area.bottom) / 2.)
    }
    pub fn draw<P: Copy + PartialEq>(
        &self,
        surface: Surface<'_>,
        input: &mut WindowRuntime<A, P>,
        bounds: (f32, f32, f32),
        labels: ToggleLabels<'_>,
    ) {
        let parts = self.card.parts(bounds, crate::style::toggle_width());
        if input.needs_paint(parts.bounds) {
            self.card.paint(surface, parts, 0., false);
        }
        surface.toggle(
            input,
            (
                parts.trailing.right,
                (parts.trailing.top + parts.trailing.bottom) * 0.5,
            ),
            self.action,
            self.checked,
            self.semantics(),
            labels,
        );
    }
}

pub(crate) trait SettingsControls<A, P>: Sized {
    fn card_bounds(&self, y: f32) -> (f32, f32, f32);
    #[cfg(test)]
    fn setting(
        &mut self,
        y: f32,
        card: SettingsCard<'_>,
        width: f32,
        content: impl FnOnce(&mut Self, D2D_RECT_F),
    ) -> f32;
    fn setting_content(
        &mut self,
        y: f32,
        card: SettingsCard<'_>,
        size: Size,
        content: impl FnOnce(&mut Self, D2D_RECT_F),
    ) -> f32;
    fn setting_link(&mut self, y: f32, card: SettingsCard<'_>, action: A) -> f32;
    fn setting_header(
        &mut self,
        y: f32,
        card: SettingsCard<'_>,
        action: A,
        expanded: Option<bool>,
    ) -> (f32, f32);
    fn settings_expander(
        &mut self,
        y: f32,
        card: SettingsCard<'_>,
        action: A,
        open: bool,
        children: impl FnOnce(&mut Self, f32) -> f32,
    ) -> f32;
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> SettingsControls<A, P> for WidgetContext<'_, A, P> {
    fn card_bounds(&self, y: f32) -> (f32, f32, f32) {
        (self.left, y, self.content_width())
    }

    /// Draw a card with an arbitrary trailing control. Returns the card bottom.
    /// Use the width of the complete control, including its padding.
    #[cfg(test)]
    fn setting(
        &mut self,
        y: f32,
        card: SettingsCard<'_>,
        width: f32,
        content: impl FnOnce(&mut Self, D2D_RECT_F),
    ) -> f32 {
        self.setting_content(
            y,
            card,
            Size::new(width, crate::style::control_height()),
            content,
        )
    }
    fn setting_content(
        &mut self,
        y: f32,
        card: SettingsCard<'_>,
        size: Size,
        content: impl FnOnce(&mut Self, D2D_RECT_F),
    ) -> f32 {
        let p = card.layout(self.card_bounds(y), size, false);
        if self.input.needs_paint(p.bounds) {
            card.paint(self.surface(), p, 0., false);
        }
        content(self, p.trailing);
        p.bounds.bottom
    }

    /// A navigable settings row with a full-row hit target.
    fn setting_link(&mut self, y: f32, card: SettingsCard<'_>, action: A) -> f32 {
        self.setting_header(y, card, action, None).0
    }
    fn setting_header(
        &mut self,
        y: f32,
        card: SettingsCard<'_>,
        action: A,
        expanded: Option<bool>,
    ) -> (f32, f32) {
        let p = card.layout(self.card_bounds(y), Size::default(), true);
        let button_width = (p.bounds.right - PADDING - p.header.right).max(0.);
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
            let area = rect_f(p.header.right, y, button_width, p.bounds.bottom - y);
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
    fn settings_expander(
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
        let (child_left, top, _) = SettingsCard::expanded_body(self.card_bounds(bottom));
        let left = std::mem::replace(&mut self.left, child_left);
        // Animate only the child presentation. The measured extent and action
        // IDs are stable throughout the transition, including rapid reversals.
        let rt = self.rt;
        let end = crate::draw::with_opacity(rt, opacity, || children(self, top));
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
    fn scaled_headers_and_trailing_buttons_use_the_same_layout_for_uia_and_clicks() {
        use crate::{Element, style::with_text_scale, testing::TestApp};
        const TITLE: &str = "应用程序的显示语言和区域 Language";
        const DETAILS: &str =
            "Choose how dates and times are shown in the application. 更改将在下次启动后生效。";
        let mut app = TestApp::new(320., 740., |_| {
            Element::stack(
                8.,
                [
                    crate::widget::described_setting(
                        "i",
                        TITLE,
                        DETAILS,
                        120.,
                        crate::widget::button("Edit", 1, false),
                    ),
                    crate::widget::button("Save", 2, false),
                ],
            )
        });
        let mut previous = 0.;
        for scale in [1., 1.5, 2.] {
            let p = with_text_scale(scale, || {
                SettingsCard::new("i", TITLE)
                    .description(DETAILS)
                    .parts((0., 0., 320.), 120.)
            });
            assert!(p.bounds.bottom > previous);
            previous = p.bounds.bottom;
            assert!(p.header.bottom <= p.description.top && p.description.bottom <= p.trailing.top);
            for dpi in [96, 144, 192] {
                let mut palette = crate::theme::standard(dpi == 144, crate::rgb(0x005fb8));
                palette.high_contrast = dpi == 192;
                palette.text_scale = scale;
                app.theme(palette, dpi);
                let nodes = app.semantics(|id| id.to_string());
                assert_eq!(nodes[0].bounds(), p.trailing);
                assert_eq!(nodes[1].bounds().top, p.bounds.bottom + 8.);
                assert_eq!(
                    app.click(p.trailing.left + 4., p.trailing.top + 4.),
                    Some(1)
                );
            }
        }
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
