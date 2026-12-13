//! Command menus use the same layer, dismissal and capture behavior as ComboBox.
//! Their children invoke actions without exposing a selection pattern.
use super::{Combos, Entry, Input, Kind, NodeId, Rect, Ui};
use crate::{CommandItem, draw::*, tokens::*};

#[derive(Clone, Copy)]
pub(crate) enum Anchor {
    Start,
    End,
    Split(NodeId),
}

pub(super) struct Menu {
    anchor: Anchor,
    pub(super) enabled: Vec<bool>,
    icons: Vec<Option<String>>,
}

impl Menu {
    pub(super) fn last(&self) -> usize {
        self.enabled
            .iter()
            .rposition(|&v| v)
            .expect("active command")
    }
    pub(super) fn navigate(&self, at: usize, key: u32, rows: usize) -> Option<usize> {
        let len = self.enabled.len();
        let mut active = (0..len).filter(|&i| self.enabled[i]);
        match key {
            36 => active.next(),
            35 => active.next_back(),
            38 => Some(
                active
                    .rev()
                    .find(|&i| i < at)
                    .unwrap_or_else(|| self.last()),
            ),
            40 => active
                .find(|&i| i > at)
                .or_else(|| (0..len).find(|&i| self.enabled[i])),
            33 => {
                let target = at.saturating_sub(rows.max(1));
                active
                    .rev()
                    .find(|&i| i <= target)
                    .or_else(|| (0..len).find(|&i| self.enabled[i]))
            }
            34 => {
                let target = at + rows.max(1);
                Some(active.find(|&i| i >= target).unwrap_or_else(|| self.last()))
            }
            _ => None,
        }
    }
}

impl<A: Copy + PartialEq> Combos<A> {
    fn menu(&self, owner: NodeId) -> &Menu {
        self.entry(owner)
            .and_then(|e| e.menu.as_ref())
            .expect("command flyout")
    }
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> Input<A, P> {
    pub(crate) fn command_menu(
        &mut self,
        r: Rect,
        trigger: CommandItem<'_, A>,
        items: &[CommandItem<'_, A>],
        anchor: Anchor,
    ) -> Option<(f32, bool)> {
        let name = trigger.label;
        let Some(selected) = items
            .iter()
            .position(|v| v.enabled)
            .filter(|_| trigger.enabled)
        else {
            self.passive(r, trigger.action, || {
                (name.to_owned(), Kind::DisabledButton)
            });
            return None;
        };
        let index = self.cursor();
        let owner = self.combos.owner;
        let state = self.register_node(r, trigger.action, |node| {
            (name.to_owned(), Kind::Expander(owner == Some(node)))
        });
        let trigger = self.node_at(index).expect("registered flyout trigger");
        let mut icons = vec![];
        if owner == Some(trigger) {
            self.combos
                .labels
                .extend(items.iter().map(|item| item.label.to_owned()));
            icons.extend(items.iter().map(|item| item.icon.map(str::to_owned)));
        }
        self.combos.entries.push(Entry {
            trigger,
            selected,
            actions: items.iter().map(|v| v.action).collect(),
            menu: Some(Menu {
                anchor,
                icons,
                enabled: items.iter().map(|v| v.enabled).collect(),
            }),
        });
        Some(state)
    }
    pub(crate) fn finish_commands(&mut self, start: usize) {
        let group: Vec<_> = (start..self.cursor())
            .filter_map(|i| self.node_at(i))
            .filter(|&id| self.can_open(id))
            .collect();
        if !group.is_empty() {
            self.combos.command_groups.push(group);
        }
    }

    fn menu_item(
        &mut self,
        owner: NodeId,
        parent: usize,
        area: Rect,
        label: &str,
        i: usize,
        focused: bool,
    ) -> Option<(f32, bool)> {
        let index = self.cursor();
        let entry = self.combos.entry(owner).expect("open command flyout");
        let item =
            CommandItem::new(label, entry.actions[i]).enabled(self.combos.menu(owner).enabled[i]);
        let state = self.command_state(area, item, Kind::Menu);
        self.set_semantic_parent(index, parent);
        if state.is_some() && focused && self.top_layer() == Some(owner) {
            self.focus_node(self.node_at(index).expect("registered command"));
        }
        state
    }

    pub(super) fn split_menu(&self) -> Option<NodeId> {
        let focused = self.focused_node()?;
        self.combos.entries.iter().find_map(|entry| {
            matches!(entry.menu.as_ref()?.anchor, Anchor::Split(main) if main==focused)
                .then_some(entry.trigger)
        })
    }

    pub(super) fn command_arrow(&mut self, code: u32) -> Option<A> {
        if !matches!(code, 35 | 36 | 37 | 39) {
            return None;
        }
        let focused = self.focused_node()?;
        let (group, i) = self
            .combos
            .command_groups
            .iter()
            .find_map(|g| g.iter().position(|&node| node == focused).map(|i| (g, i)))?;
        let next = match code {
            35 => group.len() - 1,
            36 => 0,
            37 => (i + group.len() - 1) % group.len(),
            _ => (i + 1) % group.len(),
        };
        let id = group[next];
        if !self.focus_node(id) {
            return None;
        }
        self.command(id)
    }
}

struct Placement {
    area: Rect,
    first: usize,
    rows: usize,
}

fn place(
    anchor: Rect,
    end: bool,
    available: (f32, f32),
    desired: f32,
    count: usize,
    at: usize,
    first: usize,
) -> Placement {
    let (width, height) = available;
    let margin = 8_f32.min(width.max(0.) * 0.25).min(height.max(0.) * 0.25);
    let max_w = (width - 2. * margin).max(0.);
    let max_h = (height - 2. * margin).max(0.);
    let w = desired.clamp(160., 480.).min(max_w);
    let below = (height - margin - anchor.bottom - 4.).clamp(0., max_h);
    let above = (anchor.top - margin - 4.).clamp(0., max_h);
    let down = below >= above || below >= count.min(6) as f32 * CONTROL_HEIGHT + 8.;
    let fit = ((below.max(above) - 8.) / CONTROL_HEIGHT).floor() as usize;
    let rows = fit.clamp(1, 6).min(count);
    let h = (8. + rows as f32 * CONTROL_HEIGHT).min(max_h);
    let x = if end { anchor.right - w } else { anchor.left };
    let y = if down {
        anchor.bottom + 4.
    } else {
        anchor.top - h - 4.
    };
    let first = first
        .min(count - rows)
        .min(at)
        .max((at + 1).saturating_sub(rows));
    Placement {
        area: rect_f(
            x.clamp(margin, (width - margin - w).max(margin)),
            y.clamp(margin, (height - margin - h).max(margin)),
            w,
            h,
        ),
        first,
        rows,
    }
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> Ui<'_, A, P> {
    pub(super) fn command_flyout(&mut self, owner: NodeId, parent: usize, mut anchor: Rect) {
        let e = self.input.combos.entry(owner).expect("open command flyout");
        let menu = self.input.combos.menu(owner);
        if let Anchor::Split(id) = menu.anchor
            && let Some(primary) = self.input.index_of(id).and_then(|i| self.input.get(i))
        {
            anchor.left = primary.area.left;
        }
        let at = e
            .actions
            .iter()
            .position(|a| Some(*a) == self.input.focus)
            .filter(|&i| menu.enabled[i])
            .unwrap_or(e.selected);
        let icons = menu.icons.iter().any(|icon| icon.is_some());
        let inset = if icons { 40. } else { 12. };
        let width = self
            .input
            .combos
            .labels
            .iter()
            .map(|s| measure_text(self.dw, s, BODY, WEIGHT_NORMAL).0.ceil() + inset + 24.)
            .fold(anchor.right - anchor.left, f32::max);
        let Placement { area, first, rows } = place(
            anchor,
            matches!(menu.anchor, Anchor::End),
            (self.width, self.height),
            width,
            e.actions.len(),
            at,
            self.input.combos.first,
        );
        if !self.input.begin_layer(owner) {
            return;
        }
        self.input.combos.first = first;
        self.input.combos.rows = rows;
        self.input.combos.panel = Some(area);
        let p = self.pal;
        let mut fill = p.window_bg;
        fill.a = 1.;
        if !p.high_contrast {
            fill_rounded_rect(
                self.rt,
                Rect {
                    top: area.top + 2.,
                    bottom: area.bottom + 3.,
                    ..area
                },
                8.,
                crate::theme::rgba(0, 0, 0, 0.10),
            );
        }
        fill_rounded_rect(self.rt, area, 8., fill);
        stroke_rounded_rect(self.rt, area, 8., 1., p.control_border);
        let labels = std::mem::take(&mut self.input.combos.labels);
        let row_height = ((area.bottom - area.top - 8.) / rows as f32).max(0.);
        for (i, label) in labels.iter().enumerate().skip(first).take(rows) {
            let r = rect_f(
                area.left + 4.,
                area.top + 4. + (i - first) as f32 * row_height,
                (area.right - area.left - 8.).max(0.),
                row_height,
            );
            let state = self.input.menu_item(owner, parent, r, label, i, i == at);
            let color = super::super::commands::subtle(self.surface(), r, state);
            if let Some(icon) = &self.input.combos.menu(owner).icons[i]
                && r.right - r.left >= 32.
            {
                draw_fluent_icon(
                    self.rt,
                    self.dw,
                    icon,
                    rect_f(r.left + 8., r.top, 24., row_height),
                    16.,
                    color,
                );
            }
            if r.right - r.left > inset + 10. {
                draw_ellipsized_text(
                    self.rt,
                    self.dw,
                    label,
                    Rect {
                        left: r.left + inset,
                        right: r.right - 10.,
                        ..r
                    },
                    BODY,
                    WEIGHT_NORMAL,
                    color,
                );
            }
        }
        self.input.end_layer();
        self.input.combos.labels = labels;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Pointer,
        input::{Navigation, Phase},
    };
    const ITEMS: [CommandItem<'static, u8>; 4] = [
        CommandItem::new("Paste", 3).enabled(false),
        CommandItem::new("Save", 4),
        CommandItem::new("Share", 5).enabled(false),
        CommandItem::new("Print", 6),
    ];
    fn frame(input: &mut Input<u8>, items: &[CommandItem<'_, u8>]) {
        input.begin_pass(true);
        input.push_viewport(20., -120., rect_f(0., 0., 400., 300.));
        input.register(rect_f(20., 140., 120., 32.), 1, || {
            ("Apply".into(), Kind::Button)
        });
        let main = input.node_at(0).unwrap();
        input.command_menu(
            rect_f(140., 140., 24., 32.),
            CommandItem::new("Other", 2),
            items,
            Anchor::Split(main),
        );
        input.finish_commands(0);
        input.pop_viewport();
        if let Some(owner) = input.active_combo()
            && input.combos.entry(owner).is_some()
        {
            let anchor = input.get(1).unwrap().area;
            let panel = rect_f(anchor.left, anchor.bottom + 4., 160., 136.);
            input.combos.panel = Some(panel);
            assert!(input.begin_layer(owner));
            for (i, item) in items.iter().enumerate() {
                let area = rect_f(panel.left + 4., panel.top + 4. + 32. * i as f32, 152., 32.);
                input.menu_item(
                    owner,
                    1,
                    area,
                    item.label,
                    i,
                    input.focus == Some(item.action),
                );
            }
            input.end_layer();
        }
        input.end_pass();
    }

    #[test]
    fn split_keyboard_separates_primary_activation_from_command_navigation() {
        let mut input = Input::default();
        frame(&mut input, &ITEMS);
        input.focus_action(1);
        assert_eq!(input.navigate(13, false), Navigation::Activate(1));
        assert!(!input.activate_control(1));
        assert!(input.combo_alt_key(40));
        assert_eq!(input.focus, Some(4));
        frame(&mut input, &ITEMS);
        let nodes = input.semantic_nodes(|a| a.to_string(), |_| false, |_| None);
        assert_eq!(nodes[1].kind(), &Kind::Expander(true));
        assert_eq!(nodes[2].kind(), &Kind::DisabledButton);
        assert_eq!(nodes[3].kind(), &Kind::Menu);
        assert!(nodes[3].focused());
        assert_eq!(input.navigate(40, false), Navigation::Handled);
        assert_eq!(input.focus, Some(6));
        assert_eq!(input.navigate(40, false), Navigation::Handled);
        assert_eq!(input.focus, Some(4));
        assert_eq!(input.navigate(35, false), Navigation::Handled);
        assert_eq!(input.navigate(13, false), Navigation::Activate(6));
        assert!(!input.activate_control(6));
        assert_eq!(input.focused_node(), input.node_at(1));
        assert!(input.top_layer().is_none());
        assert_eq!(input.navigate(38, false), Navigation::Handled);
        assert_eq!(input.focus, Some(6));
        assert_eq!(input.navigate(27, false), Navigation::Handled);
        assert_eq!(input.focus, Some(2));
    }

    #[test]
    fn menu_ignores_disabled_rows_and_padding_after_scrolling_but_dismisses_outside() {
        let mut input = Input::default();
        frame(&mut input, &ITEMS);
        assert!(input.activate_control(2));
        frame(&mut input, &ITEMS);
        for xy in [(161., 57.), (180., 72.), (180., 138.)] {
            assert_eq!(
                input.pointer(Phase::Down, xy, None, |_| false),
                Pointer::Idle
            );
            assert_eq!(input.pointer(Phase::Up, xy, None, |_| false), Pointer::Idle);
            assert_eq!(input.active_combo(), input.node_at(1));
            assert_eq!(input.focus, Some(4));
        }
        let point = (180., 170.);
        input.pointer(Phase::Down, point, None, |_| false);
        assert_eq!(
            input.pointer(Phase::Up, point, None, |_| false),
            Pointer::Activate(6)
        );
        assert!(!input.activate_control(6));
        assert!(input.top_layer().is_none());
        assert!(!input.in_flyout(180., 170.));
        assert!(input.activate_control(2));
        frame(&mut input, &ITEMS);
        input.pointer(Phase::Down, (2., 4.), None, |_| false);
        assert!(input.top_layer().is_none());
        assert_eq!(input.focus, Some(2));
    }

    #[test]
    fn empty_or_disabled_actions_cannot_keep_a_menu_open() {
        let mut input = Input::default();
        frame(&mut input, &ITEMS);
        assert!(input.activate_control(2));
        for items in [&ITEMS[..1], &ITEMS[..0]] {
            frame(&mut input, items);
            assert!(input.top_layer().is_none());
            assert!(!input.activate_control(2));
            assert!(!input.focus_node(input.node_at(1).unwrap()));
            let nodes = input.semantic_nodes(|a| a.to_string(), |_| false, |_| None);
            assert_eq!(nodes[1].kind(), &Kind::DisabledButton);
        }
    }

    #[test]
    fn long_menus_flip_at_the_bottom_and_keep_the_keyboard_item_in_view() {
        let anchor = rect_f(504., 350., 48., 32.);
        for i in 0..19 {
            let info = place(anchor, true, (600., 410.), 240., 19, i, 8);
            assert_eq!(info.area.right, anchor.right);
            assert!(info.area.bottom <= anchor.top);
            assert!(info.first <= i && i < info.first + info.rows);
            assert!(info.rows <= 6 && info.first + info.rows <= 19);
        }
        let info = place(anchor, false, (90., 55.), 400., 19, 18, 0);
        assert!(info.area.left >= 0. && info.area.top >= 0.);
        assert!(info.area.right <= 90. && info.area.bottom <= 55.);
        assert_eq!(info.first, 18);
    }
}
