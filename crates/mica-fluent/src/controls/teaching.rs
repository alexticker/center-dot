//! An anchored TeachingTip, sharing dismissal and focus restoration with flyouts.
use crate::controls::buttons::ButtonsControls;
use crate::{
    Element, NodeId, WidgetContext, WindowRuntime,
    draw::*,
    element::Rect,
    input::{Behavior, ControlEvent, Navigation},
    layers::Policy,
    tooltip,
    uia::Kind,
};
use std::ops::Range;

/// The trigger owns the tip. Activating either footer button also closes it.
/// Supply different actions for the trigger and the footer buttons.
pub struct TeachingTip<'a, A> {
    pub trigger: (&'a str, A),
    pub title: &'a str,
    pub message: &'a str,
    pub action: Option<(&'a str, A)>,
    pub close: (&'a str, A),
}

#[derive(Default)]
struct Tip {
    anchor: Option<Rect>,
    title: String,
    message: String,
    close: String,
    action: String,
    actions: Range<usize>,
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> Behavior<A, P> for Tip {
    fn event(
        input: &mut WindowRuntime<A, P>,
        owner: NodeId,
        event: ControlEvent<A>,
    ) -> Navigation<A> {
        match event {
            ControlEvent::Activate(_, _) if input.active_trigger() == Some(owner) => {
                input.close_layer();
                Navigation::Pass
            }
            ControlEvent::Activate(_, _) => {
                input.open_control_layer(owner, Policy::FLYOUT);
                Navigation::Handled
            }
            ControlEvent::Closed => {
                *input.behavior_mut::<Self>(owner) = Self::default();
                Navigation::Handled
            }
            _ => Navigation::Pass,
        }
    }

    fn paint_layer(ui: &mut WidgetContext<'_, A, P>, owner: NodeId) {
        let tip = std::mem::take(ui.input.behavior_mut::<Self>(owner));
        let width = (ui.width - 8.).clamp(0., 336.);
        let text_width = (width - 32.).max(0.);
        let title = measure_wrapped_text(ui.dw, &tip.title, 15., WEIGHT_SEMIBOLD, text_width)
            .1
            .ceil();
        let body = text_size(&tip.message, 14., text_width).height;
        let height = 16. + title + 6. + body + 12. + 32. + 16.;
        let Some(r) = tip
            .anchor
            .filter(|_| width >= 120.)
            .and_then(|anchor| tooltip::place(anchor, ui.width, ui.height, width, height))
        else {
            if ui.input.top_layer() == Some(owner) {
                ui.input.close_layer();
            }
            return;
        };
        if !ui.input.begin_layer(owner) {
            return;
        }
        let actions = ui.input.actions(tip.actions.clone());
        let (close, action) = (actions[0], actions.get(1).copied());
        let p = ui.pal;
        let mut bg = p.window_bg;
        bg.a = 1.;
        ui.input.set_layer_panel(r);
        fill_rounded_rect(ui.rt, r, 8., bg);
        stroke_rounded_rect(ui.rt, r, 8., 1., p.control_border);
        let x = r.left + 16.;
        let y = r.top + 16.;
        draw_wrapped_text(
            ui.rt,
            ui.dw,
            &tip.title,
            rect_f(x, y, text_width, title),
            15.,
            WEIGHT_SEMIBOLD,
            p.text_primary,
        );
        draw_wrapped_text(
            ui.rt,
            ui.dw,
            &tip.message,
            rect_f(x, y + title + 6., text_width, body),
            14.,
            WEIGHT_NORMAL,
            p.text_primary,
        );
        ui.input
            .passive(rect_f(x, y, text_width, title + 6. + body), close, || {
                (format!("{}. {}", tip.title, tip.message), Kind::Label)
            });
        let first = ui.input.cursor();
        let footer = r.bottom - 48.;
        let button_width = if let Some(action) = action {
            let w = (text_width - 8.) / 2.;
            ui.button(rect_f(x, footer, w, 32.), &tip.action, action, true);
            w
        } else {
            text_width
        };
        ui.button(
            rect_f(r.right - 16. - button_width, footer, button_width, 32.),
            &tip.close,
            close,
            false,
        );
        if ui.input.focused_node().is_none() && ui.input.top_layer() == Some(owner) {
            ui.input.focus_node(ui.input.node_at(first).unwrap());
        }
        ui.input.end_layer();
        *ui.input.behavior_mut::<Self>(owner) = tip;
    }
}

/// The tip is placed against the clipped, translated trigger rectangle.
/// It closes when the trigger disappears or when no side fits.
pub fn teaching_tip<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    tip: TeachingTip<'a, A>,
) -> Element<'a, A, P> {
    Element::control(
        tip,
        |tip, _| {
            let width = (label_width(tip.trigger.0, 14., WEIGHT_NORMAL) + 24.).max(64.);
            crate::layout::Size::new(width, crate::style::control_height())
        },
        move |tip, ui, r| {
            let label = tip.trigger.0;
            let index = ui.input.cursor();
            ui.button(r, label, tip.trigger.1, false);
            let owner = ui.input.node_at(index).expect("teaching tip trigger");
            let showing = ui.input.pending_trigger::<Tip>() == Some(owner);
            let anchor = ui
                .input
                .visible_bounds(r, rect_f(0., 0., ui.width, ui.height));
            let actions = ui
                .input
                .record_actions(std::iter::once(tip.close.1).chain(tip.action.map(|(_, a)| a)));
            let state = ui.input.bind_behavior::<Tip>(owner, None);
            if showing {
                state.anchor = anchor;
                state.actions = actions;
                tip.title.clone_into(&mut state.title);
                tip.message.clone_into(&mut state.message);
                tip.close.0.clone_into(&mut state.close);
                if let Some((caption, _)) = tip.action {
                    caption.clone_into(&mut state.action);
                }
            }
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn escape_and_explicit_actions_restore_the_exact_trigger() {
        let mut input = WindowRuntime::<u8>::default();
        input.begin_pass(false);
        input.register_keyed("first", Rect::default(), 1, || unreachable!());
        input.register_keyed("second", Rect::default(), 1, || unreachable!());
        let owner = input.node_at(1).unwrap();
        input.bind_behavior::<Tip>(owner, None);
        input.focus_node(owner);
        assert!(input.activate_control(1));
        assert_eq!(input.top_layer(), Some(owner));
        assert_eq!(input.navigate(27, false), Navigation::Handled);
        assert_eq!(input.focused_node(), Some(owner));
        assert!(input.activate_control(1));
        input.layer(owner, |input| {
            input.register(Rect::default(), 2, || unreachable!());
        });
        assert!(!input.activate_control(2));
        assert_eq!(input.focused_node(), Some(owner));
        assert_eq!(input.top_layer(), None);
        input.end_pass();
    }
}
