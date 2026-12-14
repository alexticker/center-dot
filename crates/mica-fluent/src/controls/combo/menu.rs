//! Command menus use the same layer, dismissal and capture behavior as ComboBox.
//! Their children invoke actions without exposing a selection pattern.
use super::{ComboInput, Kind, NodeId, Options, Rect, WidgetContext, WindowRuntime};
use crate::{
    CommandItem,
    commands::{command_state, subtle},
    draw::*,
    tokens::*,
};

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

fn menu<A: Copy + PartialEq, P: Copy + PartialEq>(
    input: &WindowRuntime<A, P>,
    owner: NodeId,
) -> &Menu {
    input.options(owner).menu.as_ref().expect("command flyout")
}
pub(in crate::controls) fn command_menu<A: Copy + PartialEq, P: Copy + PartialEq>(
    input: &mut WindowRuntime<A, P>,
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
        input.passive(r, trigger.action, || {
            (name.to_owned(), Kind::DisabledButton)
        });
        return None;
    };
    let index = input.cursor();
    let owner = input.pending_trigger::<Options>();
    let state = input.register_node(r, trigger.action, |node| {
        (name.to_owned(), Kind::Expander(owner == Some(node)))
    });
    let trigger = input.node_at(index).expect("registered flyout trigger");
    let proxy = match anchor {
        Anchor::Split(main) => Some(main),
        _ => None,
    };
    let actions = input.record_actions(items.iter().map(|item| item.action));
    let options = input.bind_behavior::<Options>(trigger, proxy);
    options.actions = actions;
    options.selected = selected;
    options.labels.clear();
    let menu = options.menu.get_or_insert_with(|| Menu {
        anchor,
        icons: Vec::new(),
        enabled: Vec::new(),
    });
    menu.anchor = anchor;
    menu.enabled.clear();
    menu.enabled.extend(items.iter().map(|item| item.enabled));
    menu.icons.clear();
    if owner == Some(trigger) {
        options
            .labels
            .extend(items.iter().map(|item| item.label.to_owned()));
        menu.icons
            .extend(items.iter().map(|item| item.icon.map(str::to_owned)));
    }
    Some(state)
}
fn menu_item<A: Copy + PartialEq, P: Copy + PartialEq>(
    input: &mut WindowRuntime<A, P>,
    owner: NodeId,
    parent: usize,
    area: Rect,
    label: &str,
    i: usize,
    focused: bool,
) -> Option<(f32, bool)> {
    let index = input.cursor();
    let item = CommandItem::new(label, input.option_actions(owner)[i])
        .enabled(menu(input, owner).enabled[i]);
    let state = command_state(input, area, item, Kind::Menu);
    input.set_semantic_parent(index, parent);
    if state.is_some() && focused && input.top_layer() == Some(owner) {
        input.focus_node(input.node_at(index).expect("registered command"));
    }
    state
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

pub(crate) trait ComboMenuControls<A, P>: Sized {
    fn command_flyout(&mut self, owner: NodeId, parent: usize, anchor: Rect);
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> ComboMenuControls<A, P> for WidgetContext<'_, A, P> {
    fn command_flyout(&mut self, owner: NodeId, parent: usize, mut anchor: Rect) {
        let e = self.input.options(owner);
        let details = menu(self.input, owner);
        if let Anchor::Split(id) = details.anchor
            && let Some(primary) = self.input.index_of(id).and_then(|i| self.input.get(i))
        {
            anchor.left = primary.area.left;
        }
        let at = self
            .input
            .option_actions(owner)
            .iter()
            .position(|a| Some(*a) == self.input.focus)
            .filter(|&i| details.enabled[i])
            .unwrap_or(e.selected);
        let icons = details.icons.iter().any(|icon| icon.is_some());
        let inset = if icons { 40. } else { 12. };
        let width = e
            .labels
            .iter()
            .map(|s| measure_text(self.dw, s, BODY, WEIGHT_NORMAL).0.ceil() + inset + 24.)
            .fold(anchor.right - anchor.left, f32::max);
        let Placement { area, first, rows } = place(
            anchor,
            matches!(details.anchor, Anchor::End),
            (self.width, self.height),
            width,
            e.actions.len(),
            at,
            e.first,
        );
        if !self.input.begin_layer(owner) {
            return;
        }
        let state = self.input.behavior_mut::<Options>(owner);
        state.first = first;
        state.rows = rows;
        self.input.set_layer_panel(area);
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
        let labels = std::mem::take(&mut self.input.behavior_mut::<Options>(owner).labels);
        let row_height = ((area.bottom - area.top - 8.) / rows as f32).max(0.);
        for (i, label) in labels.iter().enumerate().skip(first).take(rows) {
            let r = rect_f(
                area.left + 4.,
                area.top + 4. + (i - first) as f32 * row_height,
                (area.right - area.left - 8.).max(0.),
                row_height,
            );
            let state = menu_item(self.input, owner, parent, r, label, i, i == at);
            let color = subtle(self.surface(), r, state);
            if let Some(icon) = &menu(self.input, owner).icons[i]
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
        self.input.behavior_mut::<Options>(owner).labels = labels;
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
    fn frame(input: &mut WindowRuntime<u8>, items: &[CommandItem<'_, u8>]) {
        input.begin_pass(true);
        input.push_viewport(20., -120., rect_f(0., 0., 400., 300.));
        input.register(rect_f(20., 140., 120., 32.), 1, || {
            ("Apply".into(), Kind::Button)
        });
        let main = input.node_at(0).unwrap();
        command_menu(
            input,
            rect_f(140., 140., 24., 32.),
            CommandItem::new("Other", 2),
            items,
            Anchor::Split(main),
        );
        input.finish_commands(0);
        input.pop_viewport();
        if let Some(owner) = input.active_trigger()
            && input.route_kind(owner).is_some()
        {
            let anchor = input.get(1).unwrap().area;
            let panel = rect_f(anchor.left, anchor.bottom + 4., 160., 136.);
            assert!(input.begin_layer(owner));
            input.set_layer_panel(panel);
            for (i, item) in items.iter().enumerate() {
                let area = rect_f(panel.left + 4., panel.top + 4. + 32. * i as f32, 152., 32.);
                menu_item(
                    input,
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
        let mut input = WindowRuntime::default();
        frame(&mut input, &ITEMS);
        input.focus_action(1);
        assert_eq!(input.navigate(13, false), Navigation::Activate(1));
        assert!(!input.activate_control(1));
        assert!(input.alt_key(40));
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
        let mut input = WindowRuntime::default();
        frame(&mut input, &ITEMS);
        assert!(input.activate_control(2));
        frame(&mut input, &ITEMS);
        for xy in [(161., 57.), (180., 72.), (180., 138.)] {
            assert_eq!(
                input.pointer(Phase::Down, xy, None, |_| false),
                Pointer::Idle
            );
            assert_eq!(input.pointer(Phase::Up, xy, None, |_| false), Pointer::Idle);
            assert_eq!(input.active_trigger(), input.node_at(1));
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
        assert!(!input.in_layer_panel(180., 170.));
        assert!(input.activate_control(2));
        frame(&mut input, &ITEMS);
        input.pointer(Phase::Down, (2., 4.), None, |_| false);
        assert!(input.top_layer().is_none());
        assert_eq!(input.focus, Some(2));
    }

    #[test]
    fn empty_or_disabled_actions_cannot_keep_a_menu_open() {
        let mut input = WindowRuntime::default();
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
