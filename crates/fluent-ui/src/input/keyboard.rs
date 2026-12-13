//! Tab traversal, arrow-key groups and numeric range navigation.
use super::{Activation, Drag, Input, Pointer};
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

impl<A: Copy + PartialEq, P: Copy + PartialEq> Input<A, P> {
    pub fn advance(&mut self, delta: isize) {
        let current = self.focused_index();
        let len = self.targets.len();
        let eligible = |&i: &usize| {
            let t = &self.targets[i];
            !t.passive && self.layers.admits(t.control.layer)
        };
        // A Tab needs only the nearest eligible sibling. Count the stops
        // only for a larger jump that might wrap more than once.
        let steps = delta.unsigned_abs();
        let skip = if current.is_some() && steps > 1 {
            (steps - 1) % (0..len).filter(eligible).count()
        } else {
            0
        };
        let next = match (delta, current) {
            (0, Some(i)) => Some(i),
            (1.., _) => {
                let start = current.map_or(0, |i| i + 1);
                (start..len).chain(0..start).filter(eligible).nth(skip)
            }
            _ => {
                let start = current.unwrap_or(len);
                (0..start)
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
        use crate::controls::combo::Key;
        self.activation = None;
        match self.combo_key(code) {
            Key::Handled => return Navigation::Handled,
            Key::Focus(action) => return Navigation::Focus(Some(action)),
            Key::Select(a) => {
                self.activation = Some(Activation::Choice(a));
                return Navigation::Activate(a);
            }
            Key::Pass => {}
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
    pub(crate) fn finish_group(&mut self, start: usize, vertical: bool) {
        self.groups.push((start..self.cursor(), vertical));
    }
    /// Translate arrows, Page Up/Down, Home and End using the focused
    /// control's own range or group. The host applies the returned action.
    pub fn navigation_key(&self, code: u32) -> Option<Pointer<A>> {
        self.navigation_target(code).map(|(_, result)| result)
    }
    fn navigation_target(&self, code: u32) -> Option<(super::NodeId, Pointer<A>)> {
        let i = self.focused_index()?;
        let control = self.targets[i].control;
        if let Drag::Slider(lo, hi, v) = control.drag {
            let step = crate::primitives::range_step(lo, hi);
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
        let (range, vertical) = self.groups.iter().find(|(range, _)| range.contains(&i))?;
        let next = match code {
            35 => range.end - 1,
            36 => range.start,
            37 if !vertical => {
                if i == range.start {
                    range.end - 1
                } else {
                    i - 1
                }
            }
            38 if *vertical => {
                if i == range.start {
                    range.end - 1
                } else {
                    i - 1
                }
            }
            39 if !vertical => {
                if i + 1 >= range.end {
                    range.start
                } else {
                    i + 1
                }
            }
            40 if *vertical => {
                if i + 1 >= range.end {
                    range.start
                } else {
                    i + 1
                }
            }
            _ => return None,
        };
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
        let mut input = Input::<u8>::default();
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
        let mut input = Input::<u8, u8>::default();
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
        input.register_control(Default::default(), 4, Drag::Slider(0, 100, 97), || {
            ("Volume".into(), Kind::Slider(0, 100, 97))
        });
        input.advance(-1);
        assert_eq!(input.navigation_key(33), Some(Pointer::Set(4, 100)));
        assert_eq!(input.navigation_key(36), Some(Pointer::Set(4, 0)));
    }
    #[test]
    fn another_control_with_the_same_command_cannot_suppress_the_focus_ring() {
        let mut input = Input::<u8>::default();
        input.register(Default::default(), 1, || unreachable!());
        input.focus_action(1);
        input.register(Default::default(), 1, || unreachable!());
        assert!(!input.custom_focus(1));
        assert!(input.focus_ring_target().is_some());
    }
    #[test]
    fn custom_focus_still_supports_keyboard_navigation() {
        let mut input = Input::<u8, u8>::default();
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
}
