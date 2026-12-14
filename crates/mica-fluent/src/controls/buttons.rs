//! Buttons, hyperlinks and shortcut actions.
use crate::paint::FluentPaint;
use crate::{
    Surface, WidgetContext, controls::flag, draw::*, input::ButtonState, tokens::BODY, uia::Kind,
};
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D1_COLOR_F};
use windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT_CENTER;
#[derive(Clone, Copy)]
pub enum ButtonContent<'a> {
    Icon(&'a str),
    Text(&'a str),
}
pub struct ShortcutButtons<'a, A> {
    pub recording: bool,
    pub record: (A, &'a str, &'a str),
    pub clear: (A, &'a str, &'a str),
    pub reset: (A, &'a str, &'a str),
}
pub(crate) trait ButtonsControls<A, P>: Sized {
    fn button(&mut self, r: D2D_RECT_F, label: &str, action: A, accent: bool);
    fn named_button(
        &mut self,
        r: D2D_RECT_F,
        label: &str,
        action: A,
        accent: bool,
        describe: impl FnOnce() -> (String, Kind),
    );
    fn disabled_button(&self, r: D2D_RECT_F, label: &str);
    fn disabled_action(&mut self, r: D2D_RECT_F, label: &str, action: A);
    fn hyperlink(&mut self, area: D2D_RECT_F, label: &str, id: A);
    fn shortcut_buttons_in(&mut self, r: D2D_RECT_F, buttons: ShortcutButtons<'_, A>);
    fn overlay_button(
        &mut self,
        r: D2D_RECT_F,
        action: A,
        name: &str,
        kind: Kind,
        content: ButtonContent<'_>,
        fg: D2D1_COLOR_F,
    );
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> ButtonsControls<A, P> for WidgetContext<'_, A, P> {
    fn button(&mut self, r: D2D_RECT_F, label: &str, action: A, accent: bool) {
        self.named_button(r, label, action, accent, || {
            (label.to_owned(), Kind::Button)
        });
    }
    fn named_button(
        &mut self,
        r: D2D_RECT_F,
        label: &str,
        action: A,
        accent: bool,
        describe: impl FnOnce() -> (String, Kind),
    ) {
        let state = self.input.button_base(r, action, describe);
        if self.input.needs_paint(r) {
            self.surface().paint_button(r, label, accent, state);
        }
    }
    fn disabled_button(&self, r: D2D_RECT_F, label: &str) {
        draw_fluent_disabled_button(self.rt, self.dw, r, label, false, self.pal);
    }
    /// A disabled control remains visible to assistive technology.
    fn disabled_action(&mut self, r: D2D_RECT_F, label: &str, action: A) {
        self.input
            .passive(r, action, || (label.to_owned(), Kind::DisabledButton));
        if self.input.needs_paint(r) {
            self.disabled_button(r, label);
        }
    }
    /// A host-routed HyperlinkButton. The label is never executed or interpreted as a URI.
    fn hyperlink(&mut self, area: D2D_RECT_F, label: &str, id: A) {
        let state = self
            .input
            .button_base(area, id, || (label.to_owned(), Kind::Link));
        if self.input.needs_paint(area) {
            self.surface().paint_hyperlink(area, label, state);
        }
    }

    fn shortcut_buttons_in(&mut self, r: D2D_RECT_F, buttons: ShortcutButtons<'_, A>) {
        use crate::layout::{Track, row};
        let measured = |text: &str| {
            Track::auto(measure_text(self.dw, text, 14., WEIGHT_NORMAL).0.ceil() + 24.)
        };
        let [record, clear, reset] = row(
            r,
            8.,
            [
                Track::flex(1.).min(80.),
                measured(buttons.clear.1).min(58.),
                measured(buttons.reset.1).min(80.),
            ],
        );
        for ((action, text, name), area, accent) in [
            (buttons.record, record, buttons.recording),
            (buttons.clear, clear, false),
            (buttons.reset, reset, false),
        ] {
            self.named_button(area, text, action, accent, || {
                (name.to_owned(), Kind::Button)
            });
        }
    }
    fn overlay_button(
        &mut self,
        r: D2D_RECT_F,
        action: A,
        name: &str,
        kind: Kind,
        content: ButtonContent<'_>,
        fg: D2D1_COLOR_F,
    ) {
        let over = self
            .input
            .button_base(r, action, || (name.to_owned(), kind))
            .hover;
        if !self.input.needs_paint(r) {
            return;
        }
        fill_rounded_rect(
            self.rt,
            r,
            5.,
            D2D1_COLOR_F {
                a: 0.19 + over * 0.16,
                ..lerp_color(fg, self.pal.accent, 0.55)
            },
        );
        match content {
            ButtonContent::Icon(icon) => draw_fluent_icon(self.rt, self.dw, icon, r, 16., fg),
            ButtonContent::Text(text) => self.centered(text, r, 13., fg),
        }
    }
}
pub trait ButtonsPaint {
    fn paint_hyperlink(&self, area: D2D_RECT_F, label: &str, state: ButtonState);
}
impl ButtonsPaint for Surface<'_> {
    /// Draw a HyperlinkButton within its complete hit area.
    fn paint_hyperlink(&self, area: D2D_RECT_F, label: &str, state: ButtonState) {
        let (over, down) = (state.hover, state.pressed);
        let mut bg = self.pal.subtle_hover;
        bg.a *= over.max(flag(down));
        let mut text = if down {
            self.pal.accent_pressed
        } else {
            self.pal.accent
        };
        if self.pal.high_contrast && (down || over > 0.5) {
            text = self.pal.accent_text;
            bg = self.pal.accent;
        }
        if bg.a > 0. {
            fill_rounded_rect(self.rt, area, 4., bg);
        }
        draw_text(
            self.rt,
            self.dw,
            label,
            area,
            BODY,
            WEIGHT_MEDIUM,
            text,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        );
    }
}
