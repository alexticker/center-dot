//! Tab traversal, arrow-key groups and numeric range navigation.
use super::{Activation, Drag, Pointer, WindowRuntime};
pub(super) enum Group {
    Row,
    Column,
    Focus,
}
/// Commands emitted by the shared keyboard router after the active editor
/// has been given a chance to consume keys.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Navigation<A> {
    Pass,
    Handled,
    Focus(Option<A>),
    Activate(A),
    Set(A, i32),
    Select(A),
    Page(i32),
    Start,
    End,
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> WindowRuntime<A, P> {
    pub fn advance(&mut self, delta: isize) {
        let current = self.focused_index();
        let scope = self.events.traversal(current, self.targets.len());
        let first = scope.start;
        let len = scope.end;
        let eligible = |&i: &usize| {
            let t = &self.targets[i];
            !t.passive && self.layers.admits(t.control.layer)
        };
        // A Tab needs only the nearest eligible sibling. Count the stops
        // only for a larger jump that might wrap more than once.
        let steps = delta.unsigned_abs();
        let skip = if current.is_some() && steps > 1 {
            (steps - 1) % scope.filter(eligible).count()
        } else {
            0
        };
        let next = match (delta, current) {
            (0, Some(i)) => Some(i),
            (1.., _) => {
                let start = current.map_or(first, |i| i + 1);
                (start..len).chain(first..start).filter(eligible).nth(skip)
            }
            _ => {
                let start = current.unwrap_or(len);
                (first..start)
                    .rev()
                    .chain((start..len).rev())
                    .filter(eligible)
                    .nth(skip)
            }
        };
        if let Some(i) = next {
            let control = &self.targets[i].control;
            self.focus = Some(control.hit.action);
            self.focus_id = Some(control.id);
        } else {
            self.clear_focus();
        }
    }
    pub fn navigate(&mut self, code: u32, shift: bool) -> Navigation<A> {
        self.activation = None;
        if let Some(next) = self
            .focused_index()
            .and_then(|i| self.group_target(i, code, true))
        {
            self.focus_node(self.targets[next].control.id);
            return Navigation::Focus(self.focus);
        }
        match self.control_key(code) {
            Navigation::Pass => {}
            Navigation::Activate(a) => {
                self.activation = Some(Activation::Choice(a));
                return Navigation::Activate(a);
            }
            handled => return handled,
        }
        if code == 27 && self.layer_escape() {
            return Navigation::Handled;
        }
        match self.navigation_target(code) {
            Some((id, Pointer::Activate(a))) => {
                self.focus_node(id);
                self.activation = Some(Activation::Node(id));
                return Navigation::Select(a);
            }
            Some((_, Pointer::Set(a, v))) => return Navigation::Set(a, v),
            _ => {}
        }
        match code {
            9 => {
                self.advance(if shift { -1 } else { 1 });
                Navigation::Focus(self.focus)
            }
            13 | 32 => match self.focused_index() {
                Some(i) => {
                    let control = self.targets[i].control;
                    self.activation = Some(Activation::Node(control.id));
                    Navigation::Activate(control.hit.action)
                }
                None if self.top_layer().is_some() => Navigation::Handled,
                None => Navigation::Pass,
            },
            _ if self.top_layer().is_some() => Navigation::Handled,
            33 => Navigation::Page(-1),
            34 => Navigation::Page(1),
            35 => Navigation::End,
            36 => Navigation::Start,
            _ => Navigation::Pass,
        }
    }
    pub fn finish_group(&mut self, start: usize, vertical: bool) {
        self.groups.push((
            start..self.cursor(),
            if vertical { Group::Column } else { Group::Row },
        ));
    }
    /// A toolbar moves focus without activating its members.
    pub fn finish_commands(&mut self, start: usize) {
        self.groups.push((start..self.cursor(), Group::Focus));
    }
    fn group_target(&self, i: usize, code: u32, focus_only: bool) -> Option<usize> {
        let (range, mode) = self.groups.iter().find(|(range, mode)| {
            matches!(mode, Group::Focus) == focus_only && range.contains(&i)
        })?;
        let (previous, next) = if matches!(mode, Group::Column) {
            (38, 40)
        } else {
            (37, 39)
        };
        let scope = self.events.traversal(Some(i), self.targets.len());
        let eligible = |&n: &usize| {
            scope.contains(&n)
                && !self.targets[n].passive
                && self.layers.admits(self.targets[n].control.layer)
        };
        match code {
            35 => range.clone().rev().find(eligible),
            36 => range.clone().find(eligible),
            c if c == previous => (range.start..i)
                .rev()
                .chain((i..range.end).rev())
                .find(eligible),
            c if c == next => (i + 1..range.end).chain(range.start..=i).find(eligible),
            _ => None,
        }
    }
    /// Translate arrows, Page Up/Down, Home and End using the focused
    /// control's own range or group. The host applies the returned action.
    pub fn navigation_key(&self, code: u32) -> Option<Pointer<A>> {
        self.navigation_target(code).map(|(_, result)| result)
    }
    fn navigation_target(&self, code: u32) -> Option<(super::NodeId, Pointer<A>)> {
        let i = self.focused_index()?;
        let control = self.targets[i].control;
        if let Drag::Slider(lo, hi, v, _) = control.drag {
            let step = crate::input::range_step(lo, hi);
            let next = match code {
                33 => v.saturating_add(step),
                34 => v.saturating_sub(step),
                35 => hi,
                36 => lo,
                37 | 40 => v.saturating_sub(1),
                38 | 39 => v.saturating_add(1),
                _ => return None,
            };
            return Some((
                control.id,
                Pointer::Set(control.hit.action, next.clamp(lo, hi)),
            ));
        }
        let next = self.group_target(i, code, false)?;
        let target = self.targets[next].control;
        Some((target.id, Pointer::Activate(target.hit.action)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::uia::Kind;

    #[test]
    fn tab_steps_skip_passive_items_wrap_and_accept_large_jumps() {
        let mut input = WindowRuntime::<u8>::default();
        input.passive(Default::default(), 0, || unreachable!());
        input.advance(-1);
        assert_eq!(input.focused_node(), None);
        for _ in 0..3 {
            input.register(Default::default(), 1, || unreachable!());
            input.passive(Default::default(), 0, || unreachable!());
        }
        input.advance(-1);
        assert_eq!(input.focused_node(), input.node_at(5));
        let mut index = 2i128;
        for delta in [1isize, -1, 0, 1, 1, -2, 3, 4, isize::MAX, isize::MIN] {
            input.advance(delta);
            index = (index + delta as i128).rem_euclid(3);
            assert_eq!(input.focused_node(), input.node_at(index as usize * 2 + 1));
        }
    }

    #[test]
    fn keyboard_groups_ranges_and_passive_nodes() {
        let mut input = WindowRuntime::<u8, u8>::default();
        input.begin_pass(true);
        input.passive(Default::default(), 0, || {
            ("Loading".into(), Kind::Progress(0, 100, 32))
        });
        let start = input.cursor();
        for i in 1..4 {
            input.register(Default::default(), i, || {
                ("Option".into(), Kind::Choice(i == 1))
            });
        }
        input.finish_group(start, false);
        input.advance(1);
        assert_eq!(input.focus, Some(1));
        assert_eq!(input.navigation_key(37), Some(Pointer::Activate(3)));
        assert_eq!(input.navigation_key(39), Some(Pointer::Activate(2)));
        assert!(input.navigation_key(40).is_none());
        input.register_control(
            Default::default(),
            4,
            Drag::Slider(0, 100, 97, Default::default()),
            || ("Volume".into(), Kind::Slider(0, 100, 97)),
        );
        input.advance(-1);
        assert_eq!(input.navigation_key(33), Some(Pointer::Set(4, 100)));
        assert_eq!(input.navigation_key(36), Some(Pointer::Set(4, 0)));
    }
    #[test]
    fn another_control_with_the_same_command_cannot_suppress_the_focus_ring() {
        let mut input = WindowRuntime::<u8>::default();
        input.register(Default::default(), 1, || unreachable!());
        input.focus_action(1);
        input.register(Default::default(), 1, || unreachable!());
        assert!(!input.custom_focus(1));
        assert!(input.focus_ring_target().is_some());
    }
    #[test]
    fn custom_focus_still_supports_keyboard_navigation() {
        let mut input = WindowRuntime::<u8, u8>::default();
        for i in [1, 2] {
            input.register(Default::default(), i, || unreachable!());
        }
        input.advance(1);
        assert!(input.custom_focus(1));
        assert!(input.focus_ring_target().is_none());
        assert_eq!(input.focused().unwrap().action, 1);
        input.advance(1);
        assert_eq!(input.focus_ring_target().unwrap().action, 2);
    }

    #[test]
    fn slider_page_keys_saturate_at_integer_limits_before_clamping() {
        let mut input = WindowRuntime::<u8>::default();
        for (value, page, boundary, expected) in [
            (i32::MAX - 1, 33, 35, i32::MAX),
            (i32::MIN + 1, 34, 36, i32::MIN),
        ] {
            input.begin_pass(false);
            input.slider_base(
                Default::default(),
                1,
                "Offset",
                value,
                (i32::MIN, i32::MAX),
                Default::default(),
            );
            input.end_pass();
            input.focus_action(1);
            for code in [page, boundary] {
                assert_eq!(input.navigate(code, false), Navigation::Set(1, expected));
            }
        }
    }
}
