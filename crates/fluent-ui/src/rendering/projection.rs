//! Projection registers each interaction and accessible description once.
//! The native host paints the resulting state, while tests exercise it directly.
use super::{Command, Kind};
use crate::{
    Surface, WindowRuntime,
    accessibility::Kind as Role,
    draw::{ALIGN_LEFT, WEIGHT_NORMAL, draw_fluent_disabled_button, draw_text, fill_rect},
    feedback::Progress,
    input::Drag,
    primitives::{ButtonState, SliderState, ToggleState},
};

pub(crate) enum Projection {
    Button(ButtonState),
    DisabledButton,
    Hyperlink(ButtonState),
    CheckBox(Option<bool>, ToggleState),
    Radio(ToggleState),
    Toggle(&'static str, ToggleState),
    Slider(SliderState),
    Progress(Progress),
    ProgressRing(Progress),
    Text,
    Divider,
}

impl<A: Copy + PartialEq> Command<A> {
    pub(crate) fn project<P: Copy + PartialEq>(
        &self,
        input: &mut WindowRuntime<A, P>,
        leaf: u64,
    ) -> Option<Projection> {
        let area = self.area;
        if area.right <= area.left || area.bottom <= area.top {
            return None;
        }
        let action = || self.action.expect("control action");
        let mut register = |drag, role| {
            input.register_leaf(leaf, area, action(), drag, || {
                (self.accessible_name(), role)
            })
        };
        let click = Some(Drag::Click);
        Some(match self.kind {
            Kind::Button => Projection::Button(register(click, Role::Button)),
            Kind::DisabledButton => {
                register(None, Role::DisabledButton);
                Projection::DisabledButton
            }
            Kind::Hyperlink => Projection::Hyperlink(register(click, Role::Link)),
            Kind::CheckBox(value) => {
                let button = register(click, value.map_or(Role::Mixed, Role::Toggle));
                let state = input.toggle_state(button, action(), value.unwrap_or(true));
                Projection::CheckBox(value, state)
            }
            Kind::Radio(checked) => {
                let button = register(click, Role::Choice(checked));
                Projection::Radio(input.toggle_state(button, action(), checked))
            }
            Kind::Toggle(checked, on, off) => {
                let button = register(click, Role::Toggle(checked));
                let state = input.toggle_state(button, action(), checked);
                Projection::Toggle(if checked { on } else { off }, state)
            }
            Kind::Slider(lo, hi, value) => {
                let button = register(
                    Some(Drag::Slider(lo, hi, value)),
                    Role::Slider(lo, hi, value),
                );
                Projection::Slider(input.slider_state(button, action(), value, (lo, hi)))
            }
            Kind::Progress(percent) | Kind::ProgressRing(percent) => {
                let progress = Progress::Percent(percent as u8);
                register(None, progress.kind());
                if matches!(self.kind, Kind::ProgressRing(_)) {
                    Projection::ProgressRing(progress)
                } else {
                    Projection::Progress(progress)
                }
            }
            Kind::Text => {
                if self.action.is_some() {
                    register(None, Role::Label);
                }
                Projection::Text
            }
            Kind::Divider => Projection::Divider,
        })
    }
}

impl Projection {
    pub(super) fn paint<A>(self, surface: Surface<'_>, cmd: &Command<A>) {
        let r = cmd.area;
        match self {
            Self::Button(state) => surface.paint_button(r, &cmd.label, cmd.accent, state),
            Self::DisabledButton => draw_fluent_disabled_button(
                surface.rt,
                surface.dw,
                r,
                &cmd.label,
                cmd.accent,
                surface.pal,
            ),
            Self::Hyperlink(state) => surface.paint_hyperlink(r, &cmd.label, state),
            Self::CheckBox(value, state) => surface.paint_checkbox(r, &cmd.label, value, state),
            Self::Radio(state) => surface.paint_radio(r, &cmd.label, state),
            Self::Toggle(value, state) => surface.paint_toggle_row(r, &cmd.label, value, state),
            Self::Slider(state) => surface.paint_slider_area(r, state),
            Self::Progress(progress) => surface.paint_progress_bar(r, progress, false),
            Self::ProgressRing(progress) => surface.paint_progress_ring(r, progress, false),
            Self::Text => {
                let ink = if cmd.secondary {
                    surface.pal.text_secondary
                } else {
                    surface.pal.text_primary
                };
                draw_text(
                    surface.rt,
                    surface.dw,
                    &cmd.label,
                    r,
                    cmd.size,
                    WEIGHT_NORMAL,
                    ink,
                    ALIGN_LEFT,
                );
            }
            Self::Divider => fill_rect(surface.rt, r, surface.pal.card_border),
        }
    }
}
