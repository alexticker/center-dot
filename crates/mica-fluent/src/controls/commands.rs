//! Fluent command surfaces. The window host commits enabled actions and
//! restores focus after Escape, outside dismissal or menu invocation.
use super::combo::{Anchor, command_menu};
use crate::{
    Surface, WidgetContext, WindowRuntime,
    draw::*,
    tokens::{BODY, CAPTION, CONTROL_RADIUS},
    uia::{Container, Kind},
};
use windows::Win32::Graphics::{
    Direct2D::Common::{D2D_RECT_F as Rect, D2D1_COLOR_F as Color},
    DirectWrite::DWRITE_TEXT_ALIGNMENT_CENTER,
};

/// One command in a button, toolbar or menu. Labels also name icon-only
/// controls for assistive technology. Each menu requires distinct actions.
#[derive(Clone, Copy)]
pub struct CommandItem<'a, A> {
    pub label: &'a str,
    pub action: A,
    pub enabled: bool,
    pub icon: Option<&'a str>,
}
impl<'a, A> CommandItem<'a, A> {
    pub(crate) fn width(&self) -> f32 {
        let pad = if self.icon.is_some() { 40. } else { 24. };
        (label_width(self.label, BODY, WEIGHT_NORMAL).ceil() + pad).max(64.)
    }
    pub const fn new(label: &'a str, action: A) -> Self {
        Self {
            label,
            action,
            enabled: true,
            icon: None,
        }
    }
    pub const fn icon(mut self, glyph: &'a str) -> Self {
        self.icon = Some(glyph);
        self
    }
    pub const fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

type State = Option<(f32, bool)>;

pub(super) fn subtle(surface: Surface<'_>, r: Rect, state: State) -> Color {
    let p = surface.pal;
    let Some((hover, down)) = state else {
        return p.text_disabled;
    };
    if p.high_contrast && (down || hover > 0.5) {
        fill_rounded_rect(surface.rt, r, CONTROL_RADIUS, p.accent);
        return p.accent_text;
    }
    if !p.high_contrast {
        let mut fill = p.subtle_hover;
        fill.a *= if down { 0.65 } else { hover };
        if fill.a > 0. {
            fill_rounded_rect(surface.rt, r, CONTROL_RADIUS, fill);
        }
    }
    if down {
        p.text_secondary
    } else {
        p.text_primary
    }
}

fn background(s: Surface<'_>, r: Rect, state: State, checked: bool) -> Color {
    let p = s.pal;
    if let Some((hover, down)) = state {
        draw_fluent_button(s.rt, s.dw, r, "", checked, hover, down, p);
        if checked || (p.high_contrast && (down || hover > 0.5)) {
            if down {
                p.accent_text_pressed
            } else {
                p.accent_text
            }
        } else if down {
            p.text_secondary
        } else {
            p.text_primary
        }
    } else {
        draw_fluent_disabled_button(s.rt, s.dw, r, "", checked, p);
        if checked {
            p.accent_text_disabled
        } else {
            p.text_disabled
        }
    }
}

fn caption(s: Surface<'_>, r: Rect, text: &str, size: f32, color: Color) {
    if r.right <= r.left || r.bottom <= r.top {
        return;
    }
    if measure_text(s.dw, text, size, WEIGHT_NORMAL).0 > r.right - r.left {
        draw_ellipsized_text(s.rt, s.dw, text, r, size, WEIGHT_NORMAL, color);
    } else {
        draw_text(
            s.rt,
            s.dw,
            text,
            r,
            size,
            WEIGHT_NORMAL,
            color,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        );
    }
}

fn content<A>(s: Surface<'_>, r: Rect, item: CommandItem<'_, A>, color: Color) {
    let width = r.right - r.left;
    if width <= 0. {
        return;
    }
    if let Some(icon) = item.icon {
        if width < 58. {
            draw_fluent_icon(s.rt, s.dw, icon, r, 16., color);
            return;
        }
        let label_w = measure_text(s.dw, item.label, BODY, WEIGHT_NORMAL)
            .0
            .ceil()
            .min(width - 40.);
        let x = r.left + (width - 24. - label_w) / 2.;
        draw_fluent_icon(
            s.rt,
            s.dw,
            icon,
            Rect {
                left: x,
                right: x + 16.,
                ..r
            },
            16.,
            color,
        );
        caption(
            s,
            Rect {
                left: x + 24.,
                right: x + 24. + label_w,
                ..r
            },
            item.label,
            BODY,
            color,
        );
    } else {
        caption(
            s,
            Rect {
                left: r.left + 6.,
                right: r.right - 6.,
                ..r
            },
            item.label,
            BODY,
            color,
        );
    }
}

// WinUI's SplitButton uses a 23 DIP secondary column. Preserve separate hit
// targets even when the available width is narrower than two columns.
fn split(r: Rect) -> [Rect; 2] {
    let x = r.right - 23_f32.min((r.right - r.left).max(0.) * 0.5);
    [Rect { right: x, ..r }, Rect { left: x, ..r }]
}

const BUTTON: f32 = 68.;
const OVERFLOW: f32 = 44.;
pub(crate) fn bar_width(count: usize, secondary: bool) -> f32 {
    count as f32 * BUTTON + if secondary { OVERFLOW } else { 0. }
}

fn visible_commands(width: f32, count: usize, secondary: bool) -> usize {
    if !secondary && width >= count as f32 * BUTTON {
        return count;
    }
    (((width - OVERFLOW).max(0.) / BUTTON).floor() as usize).min(count)
}

pub(super) fn command_state<A: Copy + PartialEq, P: Copy + PartialEq>(
    input: &mut WindowRuntime<A, P>,
    r: Rect,
    item: CommandItem<'_, A>,
    kind: Kind,
) -> State {
    if item.enabled {
        Some(input.register(r, item.action, || (item.label.to_owned(), kind)))
    } else {
        input.passive(r, item.action, || {
            (item.label.to_owned(), Kind::DisabledButton)
        });
        None
    }
}

pub(crate) trait CommandsControls<A, P>: Sized {
    fn command_toggle(&mut self, r: Rect, item: CommandItem<'_, A>, checked: bool);
    fn drop_down_button(
        &mut self,
        r: Rect,
        trigger: CommandItem<'_, A>,
        items: &[CommandItem<'_, A>],
    );
    fn split_button(
        &mut self,
        r: Rect,
        primary: CommandItem<'_, A>,
        more: CommandItem<'_, A>,
        items: &[CommandItem<'_, A>],
    );
    fn command_bar(
        &mut self,
        r: Rect,
        name: &str,
        primary: &[CommandItem<'_, A>],
        more: CommandItem<'_, A>,
        secondary: &[CommandItem<'_, A>],
    ) -> usize;
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> CommandsControls<A, P> for WidgetContext<'_, A, P> {
    /// Use the current checked value and toggle it in the action handler.
    fn command_toggle(&mut self, r: Rect, item: CommandItem<'_, A>, checked: bool) {
        if r.right <= r.left || r.bottom <= r.top {
            return;
        }
        let state = command_state(self.input, r, item, Kind::ToggleButton(checked));
        let ink = background(self.surface(), r, state, checked);
        content(self.surface(), r, item, ink);
    }

    /// Open an action menu using a pointer, Enter, Space, F4 or an arrow.
    /// Empty menus and menus without an enabled command disable the trigger.
    fn drop_down_button(
        &mut self,
        r: Rect,
        trigger: CommandItem<'_, A>,
        items: &[CommandItem<'_, A>],
    ) {
        if r.right <= r.left || r.bottom <= r.top {
            return;
        }
        let state = command_menu(self.input, r, trigger, items, Anchor::Start);
        let ink = background(self.surface(), r, state, false);
        let width = r.right - r.left;
        let start = if width < 56. { r.left } else { r.right - 32. };
        content(self.surface(), Rect { right: start, ..r }, trigger, ink);
        draw_fluent_icon(
            self.rt,
            self.dw,
            "\u{E70D}",
            Rect { left: start, ..r },
            12.,
            ink,
        );
    }

    /// Primary activation executes immediately. The arrow opens the other
    /// commands. Alt+Down and F4 also open the menu from the primary action.
    fn split_button(
        &mut self,
        r: Rect,
        primary: CommandItem<'_, A>,
        more: CommandItem<'_, A>,
        items: &[CommandItem<'_, A>],
    ) {
        if r.right <= r.left || r.bottom <= r.top {
            return;
        }
        self.group_scope("split", primary.label, Container::Group, |ui| {
            let [main, arrow] = split(r);
            let start = ui.input.cursor();
            let state = command_state(ui.input, main, primary, Kind::Button);
            let id = ui.input.node_at(start).expect("registered primary action");
            let secondary = command_menu(ui.input, arrow, more, items, Anchor::Split(id));
            ui.input.finish_commands(start);
            ui.viewport(0., 0., main, |ui| {
                let ink = background(ui.surface(), r, state, false);
                content(ui.surface(), main, primary, ink);
            });
            ui.viewport(0., 0., arrow, |ui| {
                let ink = background(ui.surface(), r, secondary, false);
                draw_fluent_icon(
                    ui.rt,
                    ui.dw,
                    more.icon.unwrap_or("\u{E70D}"),
                    arrow,
                    10.,
                    ink,
                );
            });
            if r.bottom - r.top > 12. {
                fill_rect(
                    ui.rt,
                    rect_f(arrow.left, r.top + 6., 1., r.bottom - r.top - 12.),
                    ui.pal.control_strong_border,
                );
            }
        });
    }

    /// Place the primary actions in a toolbar. Items that do not fit precede
    /// the secondary commands in the overflow menu. Returns the visible count.
    /// Left/Right and Home/End move focus without invoking an action.
    fn command_bar(
        &mut self,
        r: Rect,
        name: &str,
        primary: &[CommandItem<'_, A>],
        more: CommandItem<'_, A>,
        secondary: &[CommandItem<'_, A>],
    ) -> usize {
        let width = r.right - r.left;
        let height = r.bottom - r.top;
        if width <= 0. || height <= 0. || (primary.is_empty() && secondary.is_empty()) {
            return 0;
        }
        let count = visible_commands(width, primary.len(), !secondary.is_empty());
        self.group_scope("commands", name, Container::Group, |ui| {
            let start = ui.input.cursor();
            for (i, &item) in primary[..count].iter().enumerate() {
                let cell = rect_f(r.left + i as f32 * BUTTON, r.top, BUTTON - 2., height);
                let state = command_state(ui.input, cell, item, Kind::Button);
                let ink = subtle(ui.surface(), cell, state);
                let text = Rect {
                    left: cell.left + 4.,
                    right: cell.right - 4.,
                    ..cell
                };
                if let Some(glyph) = item.icon {
                    let icon = if height >= 48. {
                        caption(
                            ui.surface(),
                            Rect {
                                top: r.bottom - 22.,
                                ..text
                            },
                            item.label,
                            CAPTION,
                            ink,
                        );
                        Rect {
                            bottom: r.bottom - 16.,
                            ..cell
                        }
                    } else {
                        cell
                    };
                    draw_fluent_icon(ui.rt, ui.dw, glyph, icon, 18., ink);
                } else {
                    caption(ui.surface(), text, item.label, BODY, ink);
                }
            }
            if count < primary.len() || !secondary.is_empty() {
                let items: Vec<_> = primary[count..].iter().chain(secondary).copied().collect();
                let area = Rect {
                    left: (r.right - OVERFLOW).max(r.left),
                    ..r
                };
                let state = command_menu(ui.input, area, more, &items, Anchor::End);
                let ink = subtle(ui.surface(), area, state);
                draw_fluent_icon(
                    ui.rt,
                    ui.dw,
                    more.icon.unwrap_or("\u{E712}"),
                    area,
                    16.,
                    ink,
                );
            }
            ui.input.finish_commands(start);
        });
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Pointer,
        input::{Navigation, Phase},
    };

    #[test]
    fn split_buttons_assign_the_divider_to_the_arrow_even_when_narrow() {
        for width in [1., 24., 46., 100., 160.] {
            let r = rect_f(80., 32., width, 32.);
            let [a, b] = split(r);
            assert_eq!(a.right, b.left);
            assert_eq!(b.right - b.left, 23_f32.min(width * 0.5));
            assert!(hit_test(b, a.right, 40.));
            assert!(!hit_test(a, a.right, 40.));
        }
    }

    #[test]
    fn command_bar_reserves_space_only_for_a_real_overflow() {
        assert_eq!(visible_commands(272., 4, false), 4);
        assert_eq!(visible_commands(271., 4, false), 3);
        assert_eq!(visible_commands(272., 4, true), 3);
        assert_eq!(visible_commands(316., 4, true), 4);
        assert_eq!(visible_commands(34., 4, true), 0);
        for width in 44..460 {
            let n = visible_commands(width as f32, 6, true);
            assert!(n <= 6 && (n as f32 * BUTTON + OVERFLOW) <= width as f32);
        }
    }

    #[test]
    fn commands_skip_disabled_items_and_arrows_move_focus_without_activation() {
        let mut input = WindowRuntime::<u8>::default();
        input.begin_pass(true);
        for (n, role) in [Kind::ToggleButton(true), Kind::Button, Kind::Button]
            .into_iter()
            .enumerate()
        {
            command_state(
                &mut input,
                rect_f(64. * n as f32, 0., 64., 32.),
                CommandItem::new("File", n as u8).enabled(n != 1),
                role,
            );
        }
        input.finish_commands(0);
        input.end_pass();
        let nodes = input.semantic_nodes(|a| a.to_string(), |_| false, |_| None);
        assert_eq!(nodes[0].kind(), &Kind::ToggleButton(true));
        assert_eq!(nodes[1].kind(), &Kind::DisabledButton);
        assert_eq!(input.navigate(9, false), Navigation::Focus(Some(0)));
        assert_eq!(input.navigate(32, false), Navigation::Activate(0));
        assert_eq!(input.navigate(39, false), Navigation::Focus(Some(2)));
        assert_eq!(input.navigate(39, false), Navigation::Focus(Some(0)));
        assert_eq!(input.navigate(37, false), Navigation::Focus(Some(2)));
        assert_eq!(input.navigate(36, false), Navigation::Focus(Some(0)));
        assert_eq!(input.navigate(35, false), Navigation::Focus(Some(2)));
        assert_eq!(
            input.pointer(Phase::Down, (72., 16.), None, |_| false),
            Pointer::Idle
        );
        assert!(!input.captured());
    }
}
