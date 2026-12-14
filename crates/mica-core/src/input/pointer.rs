//! Windowless pointer state machine. Native capture is owned by the host.
use super::{Activation, Control, Drag, Pointer, WindowRuntime};
use crate::{NodeId, ScrollBar};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Move,
    Down,
    Up,
}
impl<A: Copy + PartialEq> Control<A> {
    pub(super) fn continues(&self, held: Self) -> bool {
        self.id == held.id
            && self.hit.action == held.hit.action
            && self.drag.role() == held.drag.role()
    }

    fn drag(self, x: f32, y: f32) -> Pointer<A> {
        match self.drag {
            Drag::Slider(a, b, _, geometry) => {
                Pointer::Set(self.hit.action, geometry.value(self.hit.area, x, (a, b)))
            }
            Drag::Plane => {
                let r = self.hit.area;
                Pointer::Point(
                    self.hit.action,
                    ((x - r.left) / (r.right - r.left).max(1.)).clamp(0., 1.),
                    ((y - r.top) / (r.bottom - r.top).max(1.)).clamp(0., 1.),
                )
            }
            Drag::Click => Pointer::Idle,
        }
    }
    fn release(self, x: f32, y: f32, over: Option<NodeId>) -> Pointer<A> {
        if matches!(self.drag, Drag::Click) && over == Some(self.id) {
            Pointer::Activate(self.hit.action)
        } else {
            self.drag(x, y)
        }
    }
}

impl<A: Copy + PartialEq, P: Copy + PartialEq> WindowRuntime<A, P> {
    pub(crate) fn pressed_node(&self) -> Option<NodeId> {
        self.down.map(|c| c.id)
    }

    pub fn scrolling(&self) -> bool {
        self.scroll_grab.is_some()
    }
    pub fn mouse_leave(&mut self) {
        self.hover_id = None;
        self.hover = None;
        self.scroll_hover = false;
    }
    pub fn captured(&self) -> bool {
        self.down.is_some() || self.scrolling() || self.scrolls.captured()
    }
    pub fn cancel_capture(&mut self) {
        self.events.gesture = None;
        self.down = None;
        self.scroll_grab = None;
        self.scrolls.cancel();
        self.thumb_start = None;
        self.release_native_capture();
    }

    pub fn pointer(
        &mut self,
        phase: Phase,
        (x, y): (f32, f32),
        scroll: Option<(ScrollBar, f32)>,
        fixed: impl Fn(A) -> bool,
    ) -> Pointer<A> {
        if phase != Phase::Move {
            self.activation = None;
        }
        let open = self.top_layer().is_some();
        if !open && self.scroll_pointer(phase, x, y) {
            self.mouse_leave();
            return Pointer::Idle;
        }
        let scroll = scroll.filter(|_| !open);
        self.scroll_hover = scroll.is_some_and(|(bar, w)| bar.hit(w, x, y) && x <= w);
        if let Some((bar, _)) = scroll {
            if phase == Phase::Down && self.scroll_hover {
                self.scroll_grab = Some(bar.grab(y));
            }
            if let Some(grab) = self.scroll_grab {
                self.hover_id = None;
                self.hover = None;
                if phase == Phase::Up {
                    self.scroll_grab = None;
                }
                return Pointer::Scroll(bar.offset(y, grab));
            }
        } else {
            self.scroll_grab = None;
        }
        let hit = if self.scroll_hover {
            None
        } else {
            self.control_at(x, y, fixed)
        };
        self.hover_id = hit.map(|h| h.id);
        self.hover = hit.map(|h| h.hit.action);
        match phase {
            Phase::Move => {
                if self.thumb_start == Some(x) {
                    return Pointer::Idle;
                }
                self.thumb_start = None;
                self.down
                    .map_or(Pointer::Idle, |c| c.drag(x - self.thumb_offset, y))
            }
            Phase::Down => {
                if open && hit.is_none() {
                    // Disabled commands and menu padding do not own targets.
                    if !self.in_layer_panel(x, y) {
                        self.outside_press();
                    }
                    return Pointer::Idle;
                }
                self.clear_focus();
                self.down = hit;
                self.thumb_offset = 0.;
                self.thumb_start = None;
                let Some(c) = hit else { return Pointer::Idle };
                if open {
                    self.focus_node(c.id);
                }
                if let Drag::Slider(lo, hi, v, geometry) = c.drag {
                    let r = geometry.track(c.hit.area);
                    let center = r.left + super::fraction(v, (lo, hi)) * (r.right - r.left);
                    if (x - center).abs() <= geometry.grip_radius {
                        self.thumb_offset = x - center;
                        // A clamped thumb can represent an out-of-track value.
                        // Pressing and releasing it without moving is a no-op.
                        self.thumb_start = Some(x);
                        return Pointer::Idle;
                    }
                }
                c.drag(x, y)
            }
            Phase::Up => {
                let held = self.down.take();
                if self.thumb_start.take() == Some(x) {
                    return Pointer::Idle;
                }
                let result = held.map_or(Pointer::Idle, |c| {
                    c.release(x - self.thumb_offset, y, self.hover_id)
                });
                if matches!(result, Pointer::Activate(_)) {
                    self.activation = self.hover_id.map(Activation::Node);
                }
                result
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::rect_f;
    const GEOMETRY: crate::input::SliderGeometry = crate::input::SliderGeometry {
        inset: 9.,
        grip_radius: 11.,
    };

    #[test]
    fn the_scrollbar_wins_over_an_underlying_button() {
        let mut input = WindowRuntime::<u8>::default();
        input.register(rect_f(0., 0., 200., 32.), 1, || unreachable!());
        let scroll = Some((ScrollBar::new(100., 400., 0.), 200.));
        input.pointer(Phase::Down, (100., 20.), scroll, |_| false);
        assert_eq!(
            input.pointer(Phase::Up, (195., 20.), scroll, |_| false),
            Pointer::Idle
        );
        assert!(input.hovered_node().is_none());
        input.pointer(Phase::Move, (100., 20.), scroll, |_| false);
        assert!(input.hovered_node().is_some());
        input.pointer(Phase::Down, (195., 20.), scroll, |_| false);
        assert!(input.hovered_node().is_none());
    }
    #[test]
    fn a_removed_scrollbar_never_leaves_the_pointer_captured() {
        let mut input = WindowRuntime::<u8>::default();
        let scroll = (ScrollBar::new(100., 400., 0.), 200.);
        input.pointer(Phase::Down, (190., 20.), Some(scroll), |_| false);
        assert!(input.scrolling());
        input.pointer(Phase::Up, (190., 10.), None, |_| false);
        assert!(!input.captured());
        assert_eq!(
            input.pointer(Phase::Move, (190., 20.), Some(scroll), |_| false),
            Pointer::Idle
        );
    }
    #[test]
    fn scrolled_slider_clamps_drags_even_after_leaving_the_track() {
        let mut input = WindowRuntime::<u8, u8>::default();
        input.register(rect_f(0., 0., 120., 30.), 1, || unreachable!());
        input.push_viewport(0., -40., rect_f(0., 40., 120., 100.));
        input.register_control(
            rect_f(0., 70., 120., 30.),
            2,
            Drag::Slider(-256, 256, 0, GEOMETRY),
            || unreachable!(),
        );
        input.pop_viewport();
        assert_eq!(input.at(10., 10., |_| false).unwrap().action, 1);
        assert!(input.at(10., 35., |_| false).is_none());
        let slider = input.control_at(60., 50., |_| false).unwrap();
        assert_eq!(slider.drag(60., 0.), Pointer::Set(2, 0));
        assert_eq!(slider.release(-4., 0., None), Pointer::Set(2, -256));
        assert_eq!(slider.release(144., 0., None), Pointer::Set(2, 256));
    }
    #[test]
    fn a_captured_slider_uses_its_new_track_and_range_without_losing_thumb_offset() {
        let mut input = WindowRuntime::<u8>::default();
        let project = |input: &mut WindowRuntime<u8>, x, width, bound: i32| {
            input.begin_pass(false);
            input.register_control(
                rect_f(x, 0., width + 2. * GEOMETRY.inset, 32.),
                1,
                Drag::Slider(-bound, bound, 0, GEOMETRY),
                || unreachable!(),
            );
            input.end_pass();
        };
        project(&mut input, 0., 100., 50);
        let drag = |input: &mut WindowRuntime<u8>, phase, x| {
            input.pointer(phase, (x + GEOMETRY.inset + 5., 16.), None, |_| false)
        };
        assert_eq!(drag(&mut input, Phase::Down, 50.), Pointer::Idle);
        let held = input.pressed_node().unwrap();
        project(&mut input, 20., 200., 200);
        assert_eq!(input.pressed_node(), Some(held));
        assert_eq!(drag(&mut input, Phase::Move, 70.), Pointer::Set(1, -100));
        assert_eq!(drag(&mut input, Phase::Up, 170.), Pointer::Set(1, 100));
        assert!(!input.captured());
        assert_eq!(drag(&mut input, Phase::Move, 190.), Pointer::Idle);
    }

    #[test]
    fn a_stationary_clamped_thumb_does_not_commit_the_track_limit() {
        let mut input = WindowRuntime::<u8>::default();
        input.register_control(
            rect_f(0., 0., 120., 32.),
            1,
            Drag::Slider(-256, 256, 256, GEOMETRY),
            || unreachable!(),
        );
        for phase in [Phase::Down, Phase::Move, Phase::Up] {
            assert_eq!(
                input.pointer(phase, (120. - GEOMETRY.inset, 15.), None, |_| false),
                Pointer::Idle
            );
        }
    }
    #[test]
    fn releasing_on_another_button_with_the_same_command_does_not_activate() {
        let mut input = WindowRuntime::<u8>::default();
        for x in [0., 100.] {
            input.register(rect_f(x, 0., 80., 32.), 1, || unreachable!());
        }
        input.pointer(Phase::Down, (5., 5.), None, |_| false);
        assert_eq!(
            input.pointer(Phase::Up, (105., 5.), None, |_| false),
            Pointer::Idle
        );
        input.pointer(Phase::Down, (105., 5.), None, |_| false);
        assert_eq!(
            input.pointer(Phase::Up, (105., 5.), None, |_| false),
            Pointer::Activate(1)
        );
    }
}
