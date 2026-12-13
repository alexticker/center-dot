//! Single-selection and command flyouts share the window's modal input path.
//! A command list never selects a value on a closed trigger's arrow key.
mod menu;
use crate::{Input, NodeId, Ui, draw::*, rgb, tokens::*, uia::Kind};
pub(super) use menu::Anchor;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F as Rect;

struct Entry<A> {
    trigger: NodeId,
    selected: usize,
    actions: Vec<A>,
    menu: Option<menu::Menu>,
}
pub(crate) struct Combos<A> {
    entries: Vec<Entry<A>>,
    owner: Option<NodeId>,
    labels: Vec<String>,
    first: usize,
    rows: usize,
    panel: Option<Rect>,
    command_groups: Vec<Vec<NodeId>>,
}
impl<A> Default for Combos<A> {
    fn default() -> Self {
        Self {
            entries: vec![],
            owner: None,
            labels: vec![],
            first: 0,
            rows: 0,
            panel: None,
            command_groups: vec![],
        }
    }
}
impl<A: Copy + PartialEq> Combos<A> {
    pub fn begin(&mut self) {
        self.entries.clear();
        self.labels.clear();
        self.command_groups.clear();
        self.panel = None;
    }
    fn entry(&self, trigger: NodeId) -> Option<&Entry<A>> {
        self.entries.iter().find(|e| e.trigger == trigger)
    }
    pub(crate) fn closed(&mut self, trigger: NodeId) {
        if self.owner == Some(trigger) {
            self.owner = None;
            self.labels.clear();
            self.rows = 0;
            self.panel = None;
        }
    }
    pub(crate) fn valid_owner(&self, trigger: NodeId) -> bool {
        self.owner != Some(trigger) || self.entry(trigger).is_some()
    }
}
pub(crate) enum Key<A> {
    Pass,
    Handled,
    Select(A),
    Focus(A),
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> Input<A, P> {
    fn register_combo(
        &mut self,
        r: Rect,
        name: &str,
        action: A,
        items: &[(&str, A)],
        selected: usize,
    ) -> (f32, bool) {
        let owner = self.combos.owner;
        let index = self.cursor();
        let state = self.register_node(r, action, |trigger| {
            (
                format!("{name}, {}", items[selected].0),
                Kind::Combo(owner == Some(trigger)),
            )
        });
        let trigger = self.node_at(index).expect("registered combo trigger");
        if owner == Some(trigger) {
            self.combos
                .labels
                .extend(items.iter().map(|item| item.0.to_owned()));
        }
        self.combos.entries.push(Entry {
            trigger,
            selected,
            actions: items.iter().map(|item| item.1).collect(),
            menu: None,
        });
        state
    }
    // A dialog above a combo owns its own keyboard navigation.
    pub(crate) fn active_combo(&self) -> Option<NodeId> {
        self.combos
            .owner
            .filter(|owner| self.top_layer() == Some(*owner))
    }
    pub(crate) fn in_flyout(&self, x: f32, y: f32) -> bool {
        self.active_combo().is_some() && self.combos.panel.is_some_and(|area| hit_test(area, x, y))
    }
    fn focused_combo(&self) -> Option<NodeId> {
        self.active_combo().or_else(|| {
            self.focused_node()
                .filter(|id| self.can_open(*id) && self.combos.entry(*id).is_some())
        })
    }
    pub fn combo_focused(&self) -> bool {
        self.focused_combo().is_some()
    }
    /// Handle an Alt-modified virtual key. Keep Alt+F4 and unrelated system
    /// shortcuts with the window manager. A repeated Down must not toggle.
    pub fn combo_alt_key(&mut self, code: u32) -> bool {
        match code {
            40 => {
                self.active_combo().is_some()
                    || self
                        .focused_combo()
                        .or_else(|| self.split_menu())
                        .is_some_and(|id| self.open_combo(id))
            }
            38 if self.active_combo().is_some() => self.close_layer(),
            _ => false,
        }
    }
    /// Consume ComboBox and command-menu triggers, forwarding committed actions.
    /// Commands can be reused by other controls. Resolve the originating node
    /// before closing a layer changes focus, hover and the active target list.
    pub fn activate_control(&mut self, action: A) -> bool {
        let trigger = self.targets_for(action);
        if let Some(owner) = self.active_combo() {
            let collapse = trigger == Some(owner)
                || (trigger.is_none() && self.command(owner) == Some(action));
            self.close_layer();
            return collapse;
        }
        trigger.is_some_and(|id| self.open_combo(id))
    }
    fn open_combo(&mut self, trigger: NodeId) -> bool {
        let Some(e) = self.combos.entry(trigger) else {
            return false;
        };
        let selected = e.selected;
        let choice = e.actions[selected];
        if self.combos.owner.is_some() || !self.open_layer(trigger, crate::layers::Policy::FLYOUT) {
            return false;
        }
        self.focus = Some(choice);
        self.combos.first = selected.saturating_sub(3);
        self.combos.owner = Some(trigger);
        true
    }
    pub(crate) fn combo_key(&mut self, code: u32) -> Key<A> {
        let open = self.active_combo().is_some();
        if !open && let Some(action) = self.command_arrow(code) {
            return Key::Focus(action);
        }
        let Some(id) = self.focused_combo().or_else(|| {
            if matches!(code, 38 | 40 | 115) {
                self.split_menu()
            } else {
                None
            }
        }) else {
            return Key::Pass;
        };
        let Some(e) = self.combos.entry(id) else {
            return Key::Pass;
        };
        if !open && let Some(menu) = &e.menu {
            if !matches!(code, 13 | 32 | 38 | 40 | 115) {
                return Key::Pass;
            }
            let last = e.actions[menu.last()];
            if self.open_combo(id) && code == 38 {
                self.focus = Some(last);
            }
            return Key::Handled;
        }
        let i = if open {
            e.actions
                .iter()
                .position(|&a| Some(a) == self.focus)
                .filter(|&i| e.menu.as_ref().is_none_or(|menu| menu.enabled[i]))
                .unwrap_or(e.selected)
        } else {
            e.selected
        };
        let end = e.actions.len() - 1;
        let next = match (code, &e.menu) {
            (9 | 27, _) if open => {
                self.close_layer();
                return if code == 9 { Key::Pass } else { Key::Handled };
            }
            (13 | 32, _) if open => {
                let a = e.actions[i];
                self.close_layer();
                return Key::Select(a);
            }
            (13 | 32 | 115, _) => {
                if open {
                    self.close_layer();
                } else {
                    self.open_combo(id);
                }
                return Key::Handled;
            }
            (_, Some(menu)) => match menu.navigate(i, code, self.combos.rows) {
                Some(next) => next,
                None => return Key::Handled,
            },
            (36, _) => 0,
            (35, _) => end,
            (38, _) => i.saturating_sub(1),
            (40, _) => (i + 1).min(end),
            (33, _) if open => i.saturating_sub(self.combos.rows.max(1)),
            (34, _) if open => (i + self.combos.rows.max(1)).min(end),
            _ => return if open { Key::Handled } else { Key::Pass },
        };
        let a = e.actions[next];
        if open {
            self.clear_focus();
            self.focus = Some(a);
            self.mouse_leave();
            Key::Handled
        } else {
            Key::Select(a)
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

impl<A: Copy + PartialEq, P: Copy + PartialEq> Ui<'_, A, P> {
    /// A window-hosted ComboBox. Give each option a distinct stable action.
    /// The host delivers Event::Activate(option) only after selection.
    pub fn combo_box(&mut self, r: Rect, name: &str, id: A, items: &[(&str, A)], selected: A) {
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
    pub(crate) fn combo_flyout(&mut self) {
        let Some(owner) = self.input.combos.owner else {
            return;
        };
        let Some(parent) = self.input.index_of(owner) else {
            return;
        };
        let Some(trigger) = self.input.get(parent) else {
            return;
        };
        let Some(e) = self.input.combos.entry(owner) else {
            return;
        };
        if e.menu.is_some() {
            self.command_flyout(owner, parent, trigger.area);
            return;
        }
        let at = e
            .actions
            .iter()
            .position(|&a| self.input.focus == Some(a))
            .unwrap_or(e.selected);
        let (r, first, rows) = position(
            trigger.area,
            self.width,
            self.height,
            e.actions.len(),
            at,
            self.input.combos.first,
            e.selected,
        );
        let selected = e.selected;
        if !self.input.begin_layer(owner) {
            return;
        }
        self.input.combos.first = first;
        self.input.combos.rows = rows;
        self.input.combos.panel = Some(r);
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
        let labels = std::mem::take(&mut self.input.combos.labels);
        for (i, label) in labels.iter().enumerate().skip(first).take(rows) {
            let item = self.input.combos.entry(owner).unwrap().actions[i];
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
        self.input.combos.labels = labels;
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
        let mut input = Input::<u8, ()>::default();
        input.register_combo(
            rect_f(0., 0., 120., 32.),
            "Style",
            1,
            &[("A", 2), ("B", 3), ("C", 4)],
            1,
        );
        assert!(input.activate_control(1));
        assert_eq!(input.focus, Some(3));
        input.combo_key(40);
        assert_eq!(input.focus, Some(4));
        assert!(matches!(input.combo_key(27), Key::Handled));
        assert_eq!(input.focus, Some(1));
        input.activate_control(1);
        input.combo_key(36);
        assert!(matches!(input.combo_key(13), Key::Select(2)));
        assert_eq!(input.focus, Some(1));
        assert!(input.combos.owner.is_none());
    }

    fn project(input: &mut Input<u8>, keys: &[&'static str]) {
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
        let mut input = Input::default();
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
        assert_eq!(input.combos.labels, ["Small", "Large"]);
        assert!(input.close_layer());
        assert_eq!(input.focused_node(), Some(second));
        assert_eq!(input.combos.owner, None);
        assert!(input.combos.labels.is_empty());
        assert!(matches!(input.combo_key(38), Key::Select(4)));
    }
    #[test]
    fn keyboard_uses_focused_trigger_even_when_another_is_hovered() {
        use crate::input::{Navigation, Phase};
        let mut input = Input::default();
        project(&mut input, &["a", "b", "button"]);
        let second = input.node_at(1).unwrap();
        input.pointer(Phase::Move, (10., 12.), None, |_| false);
        input.focus_node(second);
        assert_eq!(input.navigate(13, false), Navigation::Handled);
        assert_eq!(input.top_layer(), Some(second));
        assert_eq!(input.focus, Some(5));
        assert_eq!(input.navigate(9, false), Navigation::Focus(Some(1)));
        assert_eq!(input.focused_node(), input.node_at(2));
        assert!(input.combos.owner.is_none());
        assert!(!input.combo_focused());
        input.pointer(Phase::Move, (10., 12.), None, |_| false);
        assert_eq!(input.navigate(13, false), Navigation::Activate(1));
        assert!(!input.activate_control(1));
        assert_eq!(input.top_layer(), None);
    }
    #[test]
    fn a_programmatic_trigger_can_collapse_its_own_flyout() {
        let mut input = Input::default();
        project(&mut input, &["a"]);
        assert!(input.activate_control(1));
        assert!(input.activate_control(1));
        assert_eq!(input.top_layer(), None);
    }
    #[test]
    fn alt_arrows_open_and_close_without_stealing_system_shortcuts() {
        use crate::input::Navigation;
        let mut input = Input::default();
        project(&mut input, &["button", "b"]);
        input.advance(1);
        assert!(!input.combo_alt_key(40));
        input.advance(1);
        let trigger = input.focused_node();
        for _ in 0..2 {
            assert!(input.combo_alt_key(40));
            assert_eq!(input.top_layer(), trigger);
        }
        assert!(!input.combo_alt_key(115));
        assert_eq!(input.navigate(38, false), Navigation::Handled);
        assert_eq!(input.focus, Some(4));
        assert!(input.combo_alt_key(38));
        assert_eq!(input.top_layer(), None);
        assert_eq!(input.focused_node(), trigger);
        assert!(!input.combo_alt_key(38));
        assert_eq!(input.navigate(115, false), Navigation::Handled);
        assert_eq!(input.focus, Some(5));
        assert_eq!(input.navigate(115, false), Navigation::Handled);
        assert_eq!(input.top_layer(), None);
    }
    #[test]
    fn committed_option_is_not_rerouted_to_a_same_command_trigger() {
        use crate::input::{Navigation, Phase};
        let mut input = Input::<u8>::default();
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
        let mut input = Input::<u8>::default();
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
        let mut input = Input::default();
        project(&mut input, &["a", "b"]);
        assert!(input.activate_control(1));
        project(&mut input, &["b"]);
        assert!(input.top_layer().is_none());
        assert!(input.combos.owner.is_none());
        assert!(input.focused_node().is_none());
        assert!(input.activate_control(1));
        input.begin_pass(false);
        input.keyed("b", |input| {
            input.register(Default::default(), 1, || unreachable!());
        });
        // A keyed slot may persist while its control stops being a combo.
        assert_eq!(input.node_at(0), input.combos.owner);
        input.end_pass();
        assert!(input.combos.owner.is_none());
        assert!(!input.combo_focused());
        assert!(input.top_layer().is_none());
    }
    #[test]
    fn closing_a_nested_combo_leaves_the_dialog_modal() {
        use crate::layers::Policy;
        let mut input = Input::<u8>::default();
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
        assert!(matches!(input.combo_key(13), Key::Handled));
        input.layer(trigger, |input| {
            input.register(Default::default(), 5, || unreachable!());
        });
        input.end_pass();
        assert_eq!(input.top_layer(), Some(trigger));
        input.outside_press();
        assert_eq!(input.top_layer(), Some(dialog));
        assert_eq!(input.focused_node(), Some(trigger));
        assert!(input.combos.owner.is_none());
        input.outside_press();
        assert_eq!(input.top_layer(), Some(dialog));
        assert!(input.layer_escape());
        assert_eq!(input.focused_node(), Some(dialog));
        assert_eq!(input.top_layer(), None);
    }
}
