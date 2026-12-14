//! Checkboxes, including the mixed state, radio buttons and ratings.

use crate::{
    Input, Surface, Ui,
    controls::flag,
    draw::*,
    primitives::ToggleState,
    tokens::BODY,
    uia::{Container, Kind},
};
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F as Rect, D2D1_COLOR_F as Color};
pub(crate) trait SelectionControls<A, P>: Sized {
    fn checkbox_state(&mut self, area: Rect, label: &str, id: A, checked: Option<bool>);
    fn radio(&mut self, area: Rect, label: &str, id: A, selected: bool);
    fn rating(&mut self, r: Rect, label: &str, selected: usize, actions: &[A]);
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> SelectionControls<A, P> for Ui<'_, A, P> {
    /// A mixed state (None) is useful for a "select all" parent checkbox.
    fn checkbox_state(&mut self, area: Rect, label: &str, id: A, checked: Option<bool>) {
        let state = self
            .input
            .toggle_base(area, id, checked.unwrap_or(true), || {
                (label.to_owned(), checked.map_or(Kind::Mixed, Kind::Toggle))
            });
        if self.input.needs_paint(area) {
            self.surface().paint_checkbox(area, label, checked, state);
        }
    }
    fn radio(&mut self, area: Rect, label: &str, id: A, selected: bool) {
        let state = self.input.toggle_base(area, id, selected, || {
            (label.to_owned(), Kind::Choice(selected))
        });
        if self.input.needs_paint(area) {
            self.surface().paint_radio(area, label, state);
        }
    }

    /// Values and selection are one-based. Zero means no current rating.
    /// Each item can be focused and selected using UI Automation or arrow keys.
    fn rating(&mut self, r: Rect, label: &str, selected: usize, actions: &[A]) {
        let surface = self.surface();
        rating_stars(
            self.input,
            r,
            label,
            selected,
            actions,
            |star, size, filled| {
                let ink = if filled {
                    surface.pal.accent
                } else {
                    surface.pal.text_secondary
                };
                draw_fluent_icon(
                    surface.rt,
                    surface.dw,
                    if filled { "\u{E735}" } else { "\u{E734}" },
                    star,
                    size,
                    ink,
                );
            },
        );
    }
}

pub trait SelectionPaint {
    fn paint_checkbox(&self, area: Rect, label: &str, checked: Option<bool>, state: ToggleState);
    fn paint_radio(&self, area: Rect, label: &str, state: ToggleState);
    fn selection_area(
        &self,
        area: Rect,
        label: &str,
        radio: bool,
        state: ToggleState,
    ) -> (Rect, Color, f32);
}
impl SelectionPaint for Surface<'_> {
    /// Paint a complete checkbox row. For a mixed value use `None` and
    /// supply the active position to [crate::Input::toggle_base].
    fn paint_checkbox(&self, area: Rect, label: &str, checked: Option<bool>, state: ToggleState) {
        let (glyph, ink, amount) = self.selection_area(area, label, false, state);
        if amount > 0. {
            if checked.is_none() {
                fill_rounded_rect(
                    self.rt,
                    rect_f(glyph.left + 4., glyph.top + 9., 12., 2.),
                    1.,
                    ink,
                );
            } else {
                draw_fluent_icon(self.rt, self.dw, "\u{E73E}", glyph, 12. * amount, ink);
            }
        }
    }

    /// Paint one selectable row. The selection animation is driven by `state`.
    fn paint_radio(&self, area: Rect, label: &str, state: ToggleState) {
        let (glyph, ink, amount) = self.selection_area(area, label, true, state);
        if amount > 0. {
            let center_x = (glyph.left + glyph.right) * 0.5;
            let center_y = (glyph.top + glyph.bottom) * 0.5;
            let radius = amount * 0.5;
            fill_rounded_rect(
                self.rt,
                rect_f(center_x - radius, center_y - radius, amount, amount),
                radius,
                ink,
            );
        }
    }

    fn selection_area(
        &self,
        area: Rect,
        label: &str,
        radio: bool,
        state: ToggleState,
    ) -> (Rect, Color, f32) {
        let (over, press, t) = (state.button.hover, state.press, state.position);
        let p = self.pal;
        let glyph = rect_f(area.left, (area.top + area.bottom) * 0.5 - 10., 20., 20.);
        let radius = if radio { 10. } else { 4. };
        let base = lerp_color(
            lerp_color(p.control_alt, p.control_alt_hover, over),
            p.control_alt_pressed,
            press,
        );
        let accent = lerp_color(
            lerp_color(p.accent, p.accent_hover, over),
            p.accent_pressed,
            press,
        );
        let fill = lerp_color(base, accent, t);
        fill_rounded_rect(self.rt, glyph, radius, fill);
        let outline = lerp_color(p.control_strong_border, accent, t);
        stroke_rounded_rect(
            self.rt,
            rect_f(glyph.left + 0.5, glyph.top + 0.5, 19., 19.),
            radius - 0.5,
            1.,
            outline,
        );
        let text = rect_f(
            area.left + 32.,
            area.top,
            (area.right - area.left - 32.).max(0.),
            area.bottom - area.top,
        );
        draw_text(
            self.rt,
            self.dw,
            label,
            text,
            BODY,
            WEIGHT_NORMAL,
            p.text_primary,
            ALIGN_LEFT,
        );
        // Radio glyph diameters at rest, hovered and pressed are 12, 14 and 10.
        let amount = if radio {
            (12. + 2. * over) * (1. - press) + 10. * press
        } else {
            1.
        };
        (glyph, p.accent_text, amount * t)
    }
}

fn rating_stars<A: Copy + PartialEq, P: Copy + PartialEq>(
    input: &mut Input<A, P>,
    r: Rect,
    label: &str,
    selected: usize,
    actions: &[A],
    mut draw: impl FnMut(Rect, f32, bool),
) {
    if actions.is_empty() || r.right <= r.left || r.bottom <= r.top {
        return;
    }
    let width = ((r.right - r.left) / actions.len() as f32).min(32.);
    input.group("rating", label, Container::Selection, |input| {
        // Preview all stars up to the hovered one, but only in the rating
        // control owning that node. Another row can share the same commands.
        let preview = input
            .hovered_node()
            .filter(|node| input.tree().parent(*node) == input.parent_node())
            .and_then(|_| actions.iter().position(|a| Some(*a) == input.hover));
        let count = preview.map_or(selected, |i| i + 1);
        let start = input.cursor();
        for (i, &id) in actions.iter().enumerate() {
            let star = rect_f(r.left + width * i as f32, r.top, width, r.bottom - r.top);
            let (over, down) = input.register(star, id, || {
                (
                    format!("{label} {} / {}", i + 1, actions.len()),
                    Kind::Choice(selected == i + 1),
                )
            });
            // Hovering one star changes the fill of every preceding star.
            input.set_paint_bounds(r);
            let size = (16. + 4. * over - 3. * flag(down)).min(width);
            draw(star, size, i < count);
        }
        input.finish_group(start, false);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{Navigation, Phase};

    #[test]
    fn repeated_ratings_have_independent_hover_keyboard_and_selection() {
        let mut input = Input::<u8>::default();
        let row = |input: &mut Input<u8>, key: &'static str, y| {
            let mut count = 0;
            input.keyed(key, |input| {
                rating_stars(
                    input,
                    rect_f(0., y, 96., 32.),
                    key,
                    1,
                    &[1, 2, 3],
                    |_, _, filled| count += usize::from(filled),
                )
            });
            count
        };
        input.begin_pass(true);
        row(&mut input, "a", 0.);
        row(&mut input, "b", 40.);
        input.end_pass();
        let second = input.node_at(3).unwrap();
        input.pointer(Phase::Move, (72., 48.), None, |_| false);
        input.begin_pass(true);
        assert_eq!(row(&mut input, "b", 0.), 3);
        assert_eq!(row(&mut input, "a", 40.), 1);
        input.end_pass();
        input.focus_node(second);
        assert_eq!(input.navigate(39, false), Navigation::Select(2));
        assert_eq!(input.focused_node(), input.node_at(1));
        assert_eq!(input.navigate(35, false), Navigation::Select(3));
        assert_eq!(input.focused_node(), input.node_at(2));
        let nodes = input.semantic_nodes(|a| a.to_string(), |_| false, |_| None);
        assert_eq!(nodes[0].kind(), &Kind::Choice(true));
        assert_eq!(nodes[2].kind(), &Kind::Choice(false));
        assert_eq!(nodes[6].kind(), &Kind::Container(Container::Selection));
        assert_eq!((nodes[6].name(), nodes[7].name()), ("b", "a"));
    }
}
