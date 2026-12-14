//! Switches use the same bounds for drawing, keyboard input and automation.
use crate::paint::FluentPaint;
use crate::{
    Element, Surface, WindowRuntime,
    draw::*,
    input::ToggleState,
    layout::Size,
    tokens::{BODY, TOGGLE_HEIGHT, TOGGLE_LABEL_GAP, TOGGLE_WIDTH},
    uia::Kind,
};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

pub(crate) const TRACK_SIZE: Size = Size {
    width: TOGGLE_WIDTH,
    height: TOGGLE_HEIGHT,
};

#[derive(Clone, Copy)]
pub struct ToggleLabels<'a> {
    pub on: &'a str,
    pub off: &'a str,
}

fn toggle_track(right: f32, cy: f32) -> D2D_RECT_F {
    rect_f(
        right - TOGGLE_WIDTH,
        cy - TOGGLE_HEIGHT * 0.5,
        TOGGLE_WIDTH,
        TOGGLE_HEIGHT,
    )
}

/// Standalone switches use their name for automation. Only the short
/// localized state label appears next to the track.
pub(crate) fn paint_switch(
    surface: Surface<'_>,
    area: D2D_RECT_F,
    label: &str,
    state: ToggleState,
) {
    let width = area.right - area.left;
    let track = toggle_track(area.right, (area.top + area.bottom) * 0.5);
    let label = if width >= crate::style::toggle_width() {
        label
    } else {
        ""
    };
    surface.paint_toggle(track, label, state);
}

// Match the existing toggle's 4 DIP trailing hit margin and its state label.
fn row_parts(area: D2D_RECT_F, has_value: bool) -> (D2D_RECT_F, D2D_RECT_F, bool) {
    let right = (area.right - 4.).max(area.left + TOGGLE_WIDTH);
    let track = toggle_track(right, (area.top + area.bottom) * 0.5);
    let value_width = TOGGLE_LABEL_GAP + crate::style::toggle_label_width();
    let show_value = has_value && track.left - area.left >= value_width;
    let text_right = track.left - TOGGLE_LABEL_GAP - if show_value { value_width } else { 0. };
    (
        D2D_RECT_F {
            right: text_right.max(area.left),
            ..area
        },
        track,
        show_value,
    )
}

pub trait TogglePaint {
    fn paint_toggle_row(&self, area: D2D_RECT_F, name: &str, value: &str, state: ToggleState);
    fn toggle<A: Copy + PartialEq, P: Copy + PartialEq>(
        &self,
        input: &mut WindowRuntime<A, P>,
        right: (f32, f32),
        action: A,
        checked: bool,
        name: (&str, Kind),
        labels: ToggleLabels<'_>,
    );
}
impl TogglePaint for Surface<'_> {
    /// Paint a label and a trailing switch with a short localized state label.
    /// The entire row belongs to one input target. On narrow rows the switch
    /// takes priority over the optional state label.
    fn paint_toggle_row(&self, area: D2D_RECT_F, name: &str, value: &str, state: ToggleState) {
        if !TRACK_SIZE.fits_in(area) {
            return;
        }
        let (text, track, show_value) = row_parts(area, !value.is_empty());
        if text.right > text.left && !name.is_empty() {
            draw_ellipsized_text(
                self.rt,
                self.dw,
                name,
                text,
                BODY,
                WEIGHT_NORMAL,
                self.pal.text_primary,
            );
        }
        self.paint_toggle(track, if show_value { value } else { "" }, state);
    }

    fn toggle<A: Copy + PartialEq, P: Copy + PartialEq>(
        &self,
        input: &mut WindowRuntime<A, P>,
        (right, cy): (f32, f32),
        action: A,
        checked: bool,
        (name, kind): (&str, Kind),
        labels: ToggleLabels<'_>,
    ) {
        let state = input.toggle_base(toggle_hit(right, cy), action, checked, || {
            (name.to_owned(), kind)
        });
        if !input.needs_paint(toggle_hit(right, cy)) {
            return;
        }
        self.paint_toggle(
            toggle_track(right, cy),
            if checked { labels.on } else { labels.off },
            state,
        );
    }
}
fn toggle_hit(right: f32, cy: f32) -> D2D_RECT_F {
    let width = crate::style::toggle_width();
    let height = crate::style::control_height().max(38.);
    rect_f(right - width, cy - height * 0.5, width + 4., height)
}

pub(crate) enum SwitchTarget {
    Compact,
    Command,
}

/// Resolve a single slot for hit testing, automation, focus and paint. A
/// compact switch accepts only its trailing content, even in a wide row.
pub(crate) fn switch<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    target: SwitchTarget,
    action: A,
    (name, checked): (&'a str, bool),
    labels: ToggleLabels<'a>,
) -> Element<'a, A, P> {
    Element::control(
        target,
        |_, _| Size::new(crate::style::toggle_width(), crate::style::control_height()),
        move |target, ui, mut area| {
            if !TRACK_SIZE.fits_in(area) {
                return;
            }
            let hit = toggle_hit(area.right, (area.top + area.bottom) * 0.5);
            area.left = area.left.max(hit.left);
            area.top = area.top.max(hit.top);
            area.bottom = area.bottom.min(hit.bottom);
            let state = ui.input.toggle_base(area, action, checked, || {
                let kind = match target {
                    SwitchTarget::Command => Kind::ToggleButton(checked),
                    SwitchTarget::Compact => Kind::Toggle(checked),
                };
                (name.into(), kind)
            });
            if ui.input.needs_paint(area) {
                let label = if checked { labels.on } else { labels.off };
                paint_switch(ui.surface(), area, label, state);
            }
        },
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::SettingsCard;
    #[test]
    fn toggle_row_preserves_trailing_hit_margin_and_drops_value_when_narrow() {
        let area = rect_f(22., 20., 300., 38.);
        let (name, track, value) = row_parts(area, true);
        assert!(value);
        assert_eq!(track, toggle_track(area.right - 4., 39.));
        assert_eq!(
            name.right + TOGGLE_LABEL_GAP + 30. + TOGGLE_LABEL_GAP,
            track.left
        );
        assert_eq!(toggle_hit(track.right, 39.).right, area.right);
        for width in [40., 42., 46., 82., 85., 86., 92., 104.] {
            let r = rect_f(14., 0., width, 32.);
            let (name, track, value) = row_parts(r, true);
            assert_eq!(value, width >= 86.);
            assert!(name.left <= name.right && name.right <= track.left);
            assert!(track.left >= r.left && track.right <= r.right);
        }
        assert!(!row_parts(area, false).2);
    }
    #[test]
    fn toggle_layout_matches_focus_and_automation() {
        for (description, cy) in [(None, 94.), (Some("Details"), 94.)] {
            let mut card = SettingsCard::new("", "Startup");
            if let Some(d) = description {
                card = card.description(d);
            }
            let toggle = card.toggle(1, true);
            assert_eq!(toggle.semantics(), ("Startup", Kind::Toggle(true)));
            let (right, y) = toggle.anchor((192., 60., 544.));
            assert_eq!((right, y), (720., cy));
            let mut input = WindowRuntime::<u8, u8>::default();
            input.register(toggle_hit(right, y), 1, || {
                ("Startup".into(), Kind::Toggle(true))
            });
            input.advance(1);
            assert_eq!(input.focus, Some(1));
            assert_eq!(input.at(700., cy, |_| false).unwrap().action, 1);
            assert!(input.at(700., cy + 20., |_| false).is_none());
        }
    }
}
