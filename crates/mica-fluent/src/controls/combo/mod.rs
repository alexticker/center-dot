//! Single-selection and command flyouts share the window's modal input path.
//! A command list never selects a value on a closed trigger's arrow key.
pub(crate) mod menu;
use super::{
    buttons::ButtonsControls, collections::list::ListControls, combo::menu::ComboMenuControls,
};
use crate::{
    NodeId, WidgetContext, WindowRuntime,
    draw::*,
    input::{Behavior, ControlEvent, Navigation},
    rgb,
    tokens::*,
    uia::Kind,
};
pub(super) use menu::{Anchor, command_menu};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F as Rect;

// Each trigger retains its own scroll position and reuses its label buffer.
// Only the current frame's actions are borrowed from the projection.
#[derive(Default)]
struct Options {
    selected: usize,
    actions: std::ops::Range<usize>,
    menu: Option<menu::Menu>,
    labels: Vec<String>,
    first: usize,
    rows: usize,
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> Behavior<A, P> for Options {
    fn event(
        input: &mut WindowRuntime<A, P>,
        owner: NodeId,
        event: ControlEvent<A>,
    ) -> Navigation<A> {
        let open = input.active_trigger() == Some(owner);
        match event {
            ControlEvent::Key(code) => input.combo_key(owner, open, code),
            ControlEvent::Alt(40) if open || input.open_combo(owner) => Navigation::Handled,
            ControlEvent::Alt(38) if open => {
                input.close_layer();
                Navigation::Handled
            }
            ControlEvent::Alt(_) => Navigation::Pass,
            ControlEvent::Wheel(delta) => {
                input.combo_key(owner, open, if delta > 0 { 38 } else { 40 })
            }
            ControlEvent::Activate(origin, action) => {
                let consumed = if open {
                    let collapse = origin == Some(owner)
                        || (origin.is_none() && input.command(owner) == Some(action));
                    input.close_layer();
                    collapse
                } else {
                    input.open_combo(owner)
                };
                if consumed {
                    Navigation::Handled
                } else {
                    Navigation::Pass
                }
            }
            ControlEvent::Closed => {
                let state = input.behavior_mut::<Self>(owner);
                state.labels.clear();
                state.rows = 0;
                Navigation::Handled
            }
        }
    }
    fn paint_layer(ui: &mut WidgetContext<'_, A, P>, owner: NodeId) {
        ui.combo_flyout(owner);
    }
}

// Keep combo-specific operations local to this control. The engine routes
// keys and pointer events through Behavior without knowing the flyout type.
trait ComboInput<A> {
    fn options(&self, owner: NodeId) -> &Options;
    fn option_actions(&self, owner: NodeId) -> &[A];
    fn register_combo(
        &mut self,
        r: Rect,
        name: &str,
        action: A,
        items: &[(&str, A)],
        selected: usize,
    ) -> (f32, bool);
    fn open_combo(&mut self, trigger: NodeId) -> bool;
    fn combo_key(&mut self, id: NodeId, open: bool, code: u32) -> Navigation<A>;
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> ComboInput<A> for WindowRuntime<A, P> {
    fn options(&self, owner: NodeId) -> &Options {
        self.tree().state(owner).expect("registered flyout")
    }
    fn option_actions(&self, owner: NodeId) -> &[A] {
        self.actions(self.options(owner).actions.clone())
    }
    fn register_combo(
        &mut self,
        r: Rect,
        name: &str,
        action: A,
        items: &[(&str, A)],
        selected: usize,
    ) -> (f32, bool) {
        let owner = self.pending_trigger::<Options>();
        let index = self.cursor();
        let state = self.register_node(r, action, |trigger| {
            (
                format!("{name}, {}", items[selected].0),
                Kind::Combo(owner == Some(trigger)),
            )
        });
        let trigger = self.node_at(index).expect("registered combo trigger");
        let actions = self.record_actions(items.iter().map(|item| item.1));
        let options = self.bind_behavior::<Options>(trigger, None);
        options.actions = actions;
        options.selected = selected;
        options.menu = None;
        options.labels.clear();
        if owner == Some(trigger) {
            options
                .labels
                .extend(items.iter().map(|item| item.0.to_owned()));
        }
        state
    }
    fn open_combo(&mut self, trigger: NodeId) -> bool {
        let selected = self.options(trigger).selected;
        let choice = self.option_actions(trigger)[selected];
        if !self.open_control_layer(trigger, crate::layers::Policy::FLYOUT) {
            return false;
        }
        self.focus = Some(choice);
        self.behavior_mut::<Options>(trigger).first = selected.saturating_sub(3);
        true
    }
    fn combo_key(&mut self, id: NodeId, open: bool, code: u32) -> Navigation<A> {
        // Split buttons forward only opening gestures from the primary half.
        if !open && self.focused_node() != Some(id) && !matches!(code, 38 | 40 | 115) {
            return Navigation::Pass;
        }
        let e = self.options(id);
        let actions = self.option_actions(id);
        if !open && let Some(menu) = &e.menu {
            if !matches!(code, 13 | 32 | 38 | 40 | 115) {
                return Navigation::Pass;
            }
            let last = actions[menu.last()];
            if self.open_combo(id) && code == 38 {
                self.focus = Some(last);
            }
            return Navigation::Handled;
        }
        let i = if open {
            actions
                .iter()
                .position(|&a| Some(a) == self.focus)
                .filter(|&i| e.menu.as_ref().is_none_or(|menu| menu.enabled[i]))
                .unwrap_or(e.selected)
        } else {
            e.selected
        };
        let end = actions.len() - 1;
        let next = match (code, &e.menu) {
            (9 | 27, _) if open => {
                self.close_layer();
                return if code == 9 {
                    Navigation::Pass
                } else {
                    Navigation::Handled
                };
            }
            (13 | 32, _) if open => {
                let a = actions[i];
                self.close_layer();
                return Navigation::Activate(a);
            }
            (13 | 32 | 115, _) => {
                if open {
                    self.close_layer();
                } else {
                    self.open_combo(id);
                }
                return Navigation::Handled;
            }
            (_, Some(menu)) => match menu.navigate(i, code, e.rows) {
                Some(next) => next,
                None => return Navigation::Handled,
            },
            (36, _) => 0,
            (35, _) => end,
            (38, _) => i.saturating_sub(1),
            (40, _) => (i + 1).min(end),
            (33, _) if open => i.saturating_sub(e.rows.max(1)),
            (34, _) if open => (i + e.rows.max(1)).min(end),
            _ => {
                return if open {
                    Navigation::Handled
                } else {
                    Navigation::Pass
                };
            }
        };
        let a = actions[next];
        if open {
            self.clear_focus();
            self.focus = Some(a);
            self.mouse_leave();
            Navigation::Handled
        } else {
            Navigation::Activate(a)
        }
    }
}

// The selected row lines up with the field unless the work area clips it.
fn position(
    anchor: Rect,
    width: f32,
    height: f32,
    len: usize,
    at: usize,
    first: usize,
    selected: usize,
) -> (Rect, usize, usize) {
    let rows = (((height - 24.) / CONTROL_HEIGHT).floor() as usize)
        .clamp(1, 8)
        .min(len);
    let first = first
        .min(len - rows)
        .min(at)
        .max((at + 1).saturating_sub(rows));
    let w = (anchor.right - anchor.left)
        .max(120.)
        .min((width - 16.).max(0.));
    let h = rows as f32 * CONTROL_HEIGHT + 8.;
    let x = anchor.left.clamp(8., (width - w - 8.).max(8.));
    let y = (anchor.top - 4. - selected.min(rows - 1).min(3) as f32 * CONTROL_HEIGHT)
        .clamp(8., (height - h - 8.).max(8.));
    (rect_f(x, y, w, h), first, rows)
}

pub(crate) trait ComboControls<A, P>: Sized {
    fn combo_box(&mut self, r: Rect, name: &str, id: A, items: &[(&str, A)], selected: A);
    fn combo_flyout(&mut self, owner: NodeId);
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> ComboControls<A, P> for WidgetContext<'_, A, P> {
    /// A window-hosted ComboBox. Give each option a distinct stable action.
    /// The host delivers Event::Activate(option) only after selection.
    fn combo_box(&mut self, r: Rect, name: &str, id: A, items: &[(&str, A)], selected: A) {
        if items.is_empty() {
            self.disabled_action(r, name, id);
            return;
        }
        let i = items
            .iter()
            .position(|item| item.1 == selected)
            .unwrap_or(0);
        let value = items[i].0;
        let (hover, down) = self.input.register_combo(r, name, id, items, i);
        draw_fluent_button(self.rt, self.dw, r, "", false, hover, down, self.pal);
        let h = r.bottom - r.top;
        let fg = if down {
            self.pal.text_secondary
        } else {
            self.pal.text_primary
        };
        draw_ellipsized_text(
            self.rt,
            self.dw,
            value,
            rect_f(r.left + 12., r.top, (r.right - r.left - 44.).max(0.), h),
            BODY,
            WEIGHT_NORMAL,
            fg,
        );
        draw_fluent_icon(
            self.rt,
            self.dw,
            "\u{E70D}",
            rect_f(r.right - 34., r.top + if down { 1. } else { 0. }, 32., h),
            12.,
            fg,
        );
    }
    fn combo_flyout(&mut self, owner: NodeId) {
        let Some(parent) = self.input.index_of(owner) else {
            return;
        };
        let Some(trigger) = self.input.get(parent) else {
            return;
        };
        let e = self.input.options(owner);
        if e.menu.is_some() {
            self.command_flyout(owner, parent, trigger.area);
            return;
        }
        let at = self
            .input
            .option_actions(owner)
            .iter()
            .position(|&a| self.input.focus == Some(a))
            .unwrap_or(e.selected);
        let (r, first, rows) = position(
            trigger.area,
            self.width,
            self.height,
            e.actions.len(),
            at,
            e.first,
            e.selected,
        );
        let selected = e.selected;
        if !self.input.begin_layer(owner) {
            return;
        }
        let state = self.input.behavior_mut::<Options>(owner);
        state.first = first;
        state.rows = rows;
        self.input.set_layer_panel(r);
        let p = self.pal;
        if !p.high_contrast {
            let mut shadow = rgb(0);
            shadow.a = 0.1;
            fill_rounded_rect(
                self.rt,
                rect_f(
                    r.left - 1.,
                    r.top + 2.,
                    r.right - r.left + 2.,
                    r.bottom - r.top + 2.,
                ),
                9.,
                shadow,
            );
        }
        let mut surface = p.window_bg;
        surface.a = 1.;
        fill_rounded_rect(self.rt, r, 8., surface);
        stroke_rounded_rect(self.rt, r, 8., 1., p.control_border);
        let labels = std::mem::take(&mut self.input.behavior_mut::<Options>(owner).labels);
        for (i, label) in labels.iter().enumerate().skip(first).take(rows) {
            let item = self.input.option_actions(owner)[i];
            let area = rect_f(
                r.left + 4.,
                r.top + 4. + (i - first) as f32 * CONTROL_HEIGHT,
                r.right - r.left - 8.,
                CONTROL_HEIGHT,
            );
            self.list_row(area, label, item, selected == i);
            let index = self.input.cursor() - 1;
            self.input.set_semantic_parent(index, parent);
            if at == i && self.input.top_layer() == Some(owner) {
                self.input
                    .focus_node(self.input.node_at(index).expect("registered option"));
            }
        }
        self.input.end_layer();
        self.input.behavior_mut::<Options>(owner).labels = labels;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn flyout_keeps_highlight_visible_and_inside_window() {
        for at in 0..20 {
            let (r, first, count) =
                position(rect_f(520., 395., 140., 32.), 600., 410., 20, at, 4, 4);
            assert!(first <= at && at < first + count && first + count <= 20);
            assert!(r.top >= 8. && r.bottom <= 402. && r.left >= 8. && r.right <= 592.);
        }
    }
    #[test]
    fn commit_and_cancel_restore_trigger_focus() {
        let mut input = WindowRuntime::<u8, ()>::default();
        input.register_combo(
            rect_f(0., 0., 120., 32.),
            "Style",
            1,
            &[("A", 2), ("B", 3), ("C", 4)],
            1,
        );
        assert!(input.activate_control(1));
        assert_eq!(input.focus, Some(3));
        input.navigate(40, false);
        assert_eq!(input.focus, Some(4));
        assert!(matches!(input.navigate(27, false), Navigation::Handled));
        assert_eq!(input.focus, Some(1));
        input.activate_control(1);
        input.navigate(36, false);
        assert!(matches!(input.navigate(13, false), Navigation::Activate(2)));
        assert_eq!(input.focus, Some(1));
        assert!(input.active_trigger().is_none());
    }

    fn project(input: &mut WindowRuntime<u8>, keys: &[&'static str]) {
        input.begin_pass(true);
        for (i, &key) in keys.iter().enumerate() {
            input.keyed(key, |input| {
                let r = rect_f(i as f32 * 160., 0., 140., 32.);
                match key {
                    "a" => {
                        input.register_combo(r, "Mode", 1, &[("Low", 2), ("High", 3)], 0);
                    }
                    "b" => {
                        input.register_combo(r, "Size", 1, &[("Small", 4), ("Large", 5)], 1);
                    }
                    _ => {
                        input.register(r, 1, || ("Reset".into(), Kind::Button));
                    }
                }
            });
        }
        input.end_pass();
    }
    #[test]
    fn shared_command_tracks_pointer_origin_across_reorder() {
        use crate::{Pointer, input::Phase};
        let mut input = WindowRuntime::default();
        project(&mut input, &["a", "b"]);
        let second = input.node_at(1).unwrap();
        input.pointer(Phase::Down, (180., 12.), None, |_| false);
        assert_eq!(
            input.pointer(Phase::Up, (180., 12.), None, |_| false),
            Pointer::Activate(1)
        );
        // The pointer can move before the host routes the resulting action.
        input.pointer(Phase::Move, (10., 12.), None, |_| false);
        input.mouse_leave();
        assert!(input.activate_control(1));
        assert_eq!(input.top_layer(), Some(second));
        assert_eq!(input.focus, Some(5));
        project(&mut input, &["b", "a"]);
        let nodes = input.semantic_nodes(|a| a.to_string(), |_| false, |_| None);
        assert_eq!(nodes[0].kind(), &Kind::Combo(true));
        assert_eq!(nodes[1].kind(), &Kind::Combo(false));
        assert_eq!(input.options(second).labels, ["Small", "Large"]);
        assert!(input.close_layer());
        assert_eq!(input.focused_node(), Some(second));
        assert_eq!(input.active_trigger(), None);
        assert!(input.options(second).labels.is_empty());
        assert!(matches!(input.navigate(38, false), Navigation::Activate(4)));
    }
    #[test]
    fn keyboard_uses_focused_trigger_even_when_another_is_hovered() {
        use crate::input::{Navigation, Phase};
        let mut input = WindowRuntime::default();
        project(&mut input, &["a", "b", "button"]);
        let second = input.node_at(1).unwrap();
        input.pointer(Phase::Move, (10., 12.), None, |_| false);
        input.focus_node(second);
        assert_eq!(input.navigate(13, false), Navigation::Handled);
        assert_eq!(input.top_layer(), Some(second));
        assert_eq!(input.focus, Some(5));
        assert_eq!(input.navigate(9, false), Navigation::Focus(Some(1)));
        assert_eq!(input.focused_node(), input.node_at(2));
        assert!(input.active_trigger().is_none());
        assert!(!input.alt_key(40));
        input.pointer(Phase::Move, (10., 12.), None, |_| false);
        assert_eq!(input.navigate(13, false), Navigation::Activate(1));
        assert!(!input.activate_control(1));
        assert_eq!(input.top_layer(), None);
    }
    #[test]
    fn a_programmatic_trigger_can_collapse_its_own_flyout() {
        let mut input = WindowRuntime::default();
        project(&mut input, &["a"]);
        assert!(input.activate_control(1));
        assert!(input.activate_control(1));
        assert_eq!(input.top_layer(), None);
    }
    #[test]
    fn alt_arrows_open_and_close_without_stealing_system_shortcuts() {
        use crate::input::Navigation;
        let mut input = WindowRuntime::default();
        project(&mut input, &["button", "b"]);
        input.advance(1);
        assert!(!input.alt_key(40));
        input.advance(1);
        let trigger = input.focused_node();
        for _ in 0..2 {
            assert!(input.alt_key(40));
            assert_eq!(input.top_layer(), trigger);
        }
        assert!(!input.alt_key(115));
        assert_eq!(input.navigate(38, false), Navigation::Handled);
        assert_eq!(input.focus, Some(4));
        assert!(input.alt_key(38));
        assert_eq!(input.top_layer(), None);
        assert_eq!(input.focused_node(), trigger);
        assert!(!input.alt_key(38));
        assert_eq!(input.navigate(115, false), Navigation::Handled);
        assert_eq!(input.focus, Some(5));
        assert_eq!(input.navigate(115, false), Navigation::Handled);
        assert_eq!(input.top_layer(), None);
    }
    #[test]
    fn committed_option_is_not_rerouted_to_a_same_command_trigger() {
        use crate::input::{Navigation, Phase};
        let mut input = WindowRuntime::<u8>::default();
        input.register_combo(
            rect_f(0., 0., 120., 32.),
            "Size",
            1,
            &[("Small", 2), ("Large", 3)],
            0,
        );
        input.register_combo(
            rect_f(140., 0., 120., 32.),
            "Mode",
            3,
            &[("Low", 4), ("High", 5)],
            0,
        );
        let size = input.node_at(0);
        input.focus_action(1);
        for open in [true, false] {
            input.pointer(Phase::Move, (150., 10.), None, |_| false);
            if open {
                assert_eq!(input.navigate(115, false), Navigation::Handled);
                assert_eq!(input.navigate(40, false), Navigation::Handled);
                assert_eq!(input.navigate(13, false), Navigation::Activate(3));
            } else {
                assert_eq!(input.navigate(40, false), Navigation::Activate(3));
            }
            assert!(!input.activate_control(3));
            assert_eq!(input.top_layer(), None);
            assert_eq!(input.focused_node(), size);
        }
    }
    #[test]
    fn closed_combo_navigates_from_selected_even_when_trigger_matches_an_option() {
        use crate::input::Navigation;
        let mut input = WindowRuntime::<u8>::default();
        input.register_combo(
            Default::default(),
            "Size",
            2,
            &[("Small", 2), ("Medium", 3), ("Large", 4)],
            2,
        );
        input.focus_action(2);
        assert_eq!(input.navigate(38, false), Navigation::Activate(3));
    }
    #[test]
    fn a_removed_or_replaced_combo_cannot_keep_a_modal_layer() {
        let mut input = WindowRuntime::default();
        project(&mut input, &["a", "b"]);
        assert!(input.activate_control(1));
        project(&mut input, &["b"]);
        assert!(input.top_layer().is_none());
        assert!(input.active_trigger().is_none());
        assert!(input.focused_node().is_none());
        assert!(input.activate_control(1));
        let trigger = input.active_trigger().unwrap();
        input.begin_pass(false);
        input.keyed("b", |input| {
            input.register(Default::default(), 1, || unreachable!());
        });
        // A new button cannot inherit the old combo's layer or restored focus.
        assert_ne!(input.node_at(0), Some(trigger));
        input.end_pass();
        assert!(!input.tree().contains(trigger));
        assert!(input.focused_node().is_none());
        assert!(input.top_layer().is_none());

        // Keeping the trigger but dropping its behavior also retires the layer.
        project(&mut input, &["b"]);
        assert!(input.activate_control(1));
        input.begin_pass(false);
        input.keyed("b", |input| {
            input.register_node(Default::default(), 1, |_| unreachable!());
        });
        assert_eq!(input.node_at(0), input.active_trigger());
        input.end_pass();
        assert_eq!(input.focused_node(), input.node_at(0));
        assert!(input.active_trigger().is_none());
        assert!(!input.alt_key(40));
        assert!(input.top_layer().is_none());
    }
    #[test]
    fn dialog_above_a_flyout_isolates_wheel_and_alt_until_closed() {
        use crate::layers::Policy;
        let mut input = WindowRuntime::<u8>::default();
        let draw = |input: &mut WindowRuntime<u8>| {
            input.begin_pass(true);
            input.register_combo(Default::default(), "Size", 1, &[("S", 2), ("L", 3)], 0);
            let trigger = input.node_at(0).unwrap();
            input.layer(trigger, |input| {
                input.register(Default::default(), 2, || ("S".into(), Kind::Button));
                input.register(Default::default(), 3, || ("L".into(), Kind::Button));
            });
            input.end_pass();
        };
        draw(&mut input);
        assert!(!input.layer_wheel(-120));
        assert!(input.activate_control(1));
        draw(&mut input);
        let option = input.node_at(1).unwrap();
        assert!(input.open_layer(option, Policy::DIALOG));
        draw(&mut input);
        let nodes = input.semantic_nodes(|a| a.to_string(), |_| false, |_| None);
        assert_eq!(nodes[0].kind(), &Kind::Combo(true));
        assert!(!input.layer_wheel(-120));
        assert!(!input.alt_key(38));
        assert_eq!(input.top_layer(), Some(option));
        assert!(input.close_layer());
        assert!(input.layer_wheel(-120));
        assert_eq!(input.focus, Some(3));
        assert!(input.layer_wheel(120));
        assert_eq!(input.focus, Some(2));
        assert!(input.alt_key(38));
        assert_eq!(input.focused_node(), input.node_at(0));
    }
    #[test]
    fn closing_a_nested_combo_leaves_the_dialog_modal() {
        use crate::layers::Policy;
        let mut input = WindowRuntime::<u8>::default();
        input.begin_pass(false);
        input.register(Default::default(), 1, || unreachable!());
        let dialog = input.node_at(0).unwrap();
        assert!(input.open_layer(dialog, Policy::DIALOG));
        input.layer(dialog, |input| {
            input.register_combo(
                Default::default(),
                "Size",
                1,
                &[("Small", 4), ("Large", 5)],
                1,
            );
        });
        let trigger = input.node_at(1).unwrap();
        input.focus_node(trigger);
        assert!(matches!(input.navigate(13, false), Navigation::Handled));
        input.layer(trigger, |input| {
            input.register(Default::default(), 5, || unreachable!());
        });
        input.end_pass();
        assert_eq!(input.top_layer(), Some(trigger));
        input.outside_press();
        assert_eq!(input.top_layer(), Some(dialog));
        assert_eq!(input.focused_node(), Some(trigger));
        assert!(input.active_trigger().is_none());
        input.outside_press();
        assert_eq!(input.top_layer(), Some(dialog));
        assert!(input.layer_escape());
        assert_eq!(input.focused_node(), Some(dialog));
        assert_eq!(input.top_layer(), None);
    }
}
