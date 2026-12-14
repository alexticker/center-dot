//! Window-local hint timing and keyboard/pointer arbitration. The control
//! library supplies the renderer and owns any cached text layouts.
use crate::{NodeId, Surface, WidgetContext, WindowRuntime, element::Rect as D2D_RECT_F};
use std::time::{Duration, Instant};
use windows_core::HSTRING;
pub trait HintPainter {
    fn reset(&mut self);
    fn show(
        &mut self,
        surface: Surface<'_>,
        client: (f32, f32),
        anchor: D2D_RECT_F,
        text: &str,
        locale: &HSTRING,
    ) -> bool;
}

#[derive(Clone, Copy, PartialEq)]
enum Source<A> {
    Hover(A),
    Focus(A),
}

/// Keep one instance per window. The tooltip never becomes a hit target
/// or steals keyboard focus from its associated control.
pub struct ToolTip<A> {
    pub delay: Duration,
    hover: Option<(NodeId, A)>,
    focus: Option<(NodeId, A)>,
    source: Option<Source<(NodeId, A)>>,
    pending: Option<Instant>,
    visible: bool,
    locale: HSTRING,
    painter: Option<Box<dyn HintPainter>>,
}

impl<A> Default for ToolTip<A> {
    fn default() -> Self {
        Self {
            delay: Duration::from_millis(400),
            hover: None,
            focus: None,
            source: None,
            pending: None,
            visible: false,
            locale: HSTRING::from("en-US"),
            painter: None,
        }
    }
}

impl<A: Copy + PartialEq> ToolTip<A> {
    pub fn with_painter(painter: Box<dyn HintPainter>) -> Self {
        Self {
            painter: Some(painter),
            ..Default::default()
        }
    }
    pub fn visible(&self) -> bool {
        self.visible
    }

    pub fn set_locale(&mut self, locale: &str) {
        if self.locale != locale {
            self.locale = locale.into();
            if let Some(painter) = &mut self.painter {
                painter.reset();
            }
        }
    }

    /// Consume Escape for a visible or pending tooltip. Keep the last input
    /// identities so the dismissed hint cannot reappear until a new interaction.
    pub fn dismiss(&mut self) -> bool {
        let handled = self.visible || self.pending.is_some();
        self.source = None;
        self.hide();
        handled
    }

    /// Drop all state, including focus/hover history, on page or window change.
    pub fn reset(&mut self) {
        self.dismiss();
        self.hover = None;
        self.focus = None;
    }

    fn hide(&mut self) {
        self.pending = None;
        self.visible = false;
        if let Some(painter) = &mut self.painter {
            painter.reset();
        }
    }

    fn update(
        &mut self,
        hover: Option<(NodeId, A)>,
        focus: Option<(NodeId, A)>,
        captured: bool,
    ) -> Option<(NodeId, A)> {
        // A stationary pointer should not override newly stepped keyboard focus.
        let next = if captured {
            None
        } else if focus.is_some() && focus != self.focus {
            focus.map(Source::Focus)
        } else if hover != self.hover {
            hover.map(Source::Hover)
        } else if focus != self.focus && matches!(self.source, Some(Source::Focus(_))) {
            None
        } else {
            self.source
        };
        self.hover = hover;
        self.focus = focus;
        if next != self.source {
            self.hide();
            self.source = next;
        }
        match self.source? {
            Source::Hover(a) | Source::Focus(a) => Some(a),
        }
    }

    fn wait(&mut self, now: Instant) -> Option<u32> {
        if !self.visible && matches!(self.source, Some(Source::Hover(_))) {
            let start = *self.pending.get_or_insert(now);
            let remaining = self
                .delay
                .saturating_sub(now.saturating_duration_since(start));
            if !remaining.is_zero() {
                return Some(remaining.as_millis().clamp(1, u32::MAX as u128) as u32);
            }
        }
        self.pending = None;
        self.visible = true;
        None
    }

    /// Returns milliseconds until a delayed pointer hint is due. Keyboard
    /// focus shows the hint immediately. Stop the timer on None.
    pub fn paint<'a, P: Copy + PartialEq>(
        &mut self,
        ui: &WidgetContext<'_, A, P>,
        fixed: impl Fn(A) -> bool,
        hint: impl FnOnce(A) -> Option<&'a str>,
    ) -> Option<u32> {
        let input = &*ui.input;
        let (node, a) = self.update(
            input.hovered_node().zip(input.hover),
            input.focused_node().zip(input.focus),
            input.captured(),
        )?;
        let Some(text) = hint(a).filter(|s| !s.trim().is_empty()) else {
            self.hide();
            return None;
        };
        let Some(anchor) = anchor(input, node, fixed(a), ui.width, ui.height) else {
            self.hide();
            return None;
        };
        if let Some(ms) = self.wait(Instant::now()) {
            return Some(ms);
        }
        if let Some(painter) = &mut self.painter {
            if !painter.show(
                ui.surface(),
                (ui.width, ui.height),
                anchor,
                text,
                &self.locale,
            ) {
                self.dismiss();
            }
        } else {
            self.dismiss();
        }
        None
    }
}

// Use the final hit area after scrolling and nested viewport transforms.
fn anchor<A: Copy + PartialEq, P: Copy + PartialEq>(
    input: &WindowRuntime<A, P>,
    node: NodeId,
    fixed: bool,
    width: f32,
    height: f32,
) -> Option<D2D_RECT_F> {
    let mut r = input.node_anchor(node)?.area;
    r.left = r.left.max(0.);
    r.right = r.right.min(width);
    r.top = r.top.max(if fixed { 0. } else { input.clip_top });
    r.bottom = r.bottom.min(height);
    (r.left < r.right && r.top < r.bottom).then_some(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::rect_f;

    fn targets() -> [(NodeId, u8); 4] {
        let mut input = WindowRuntime::<u8>::default();
        std::array::from_fn(|i| {
            let action = i as u8 + 1;
            input.register(Default::default(), action, || unreachable!());
            (input.node_at(i).unwrap(), action)
        })
    }
    #[test]
    fn hover_deadline_does_not_restart_on_paint() {
        let targets = targets();
        let mut tip = ToolTip::default();
        let start = Instant::now();
        assert_eq!(tip.update(Some(targets[0]), None, false), Some(targets[0]));
        assert_eq!(tip.wait(start), Some(400));
        assert_eq!(tip.update(Some(targets[0]), None, false), Some(targets[0]));
        assert_eq!(tip.wait(start + Duration::from_millis(250)), Some(150));
        assert_eq!(tip.wait(start + Duration::from_millis(400)), None);
        assert!(tip.visible);
        assert_eq!(tip.update(None, None, false), None);
        assert!(!tip.visible);
    }
    #[test]
    fn keyboard_takes_precedence_and_escape_suppresses_redisplay() {
        let targets = targets();
        let mut tip = ToolTip::default();
        let now = Instant::now();
        tip.update(Some(targets[0]), None, false);
        assert!(tip.wait(now).is_some());
        assert_eq!(
            tip.update(Some(targets[0]), Some(targets[1]), false),
            Some(targets[1])
        );
        assert_eq!(tip.wait(now), None);
        assert!(tip.visible && tip.dismiss());
        assert_eq!(tip.update(Some(targets[0]), Some(targets[1]), false), None);
        assert!(!tip.dismiss());
        assert_eq!(
            tip.update(Some(targets[0]), Some(targets[2]), false),
            Some(targets[2])
        );
        assert_eq!(
            tip.update(Some(targets[3]), Some(targets[2]), false),
            Some(targets[3])
        );
        assert!(tip.wait(now).is_some());
        assert!(tip.dismiss());
        assert_eq!(tip.update(Some(targets[3]), Some(targets[2]), false), None);
    }
    #[test]
    fn capture_and_missing_targets_clear_pending_hints() {
        let targets = targets();
        let mut tip = ToolTip::default();
        let now = Instant::now();
        tip.update(Some(targets[0]), None, false);
        tip.wait(now);
        assert_eq!(tip.update(Some(targets[0]), None, true), None);
        assert!(!tip.dismiss());
        let mut input = WindowRuntime::<u8, u8>::default();
        input.clip_top = 32.;
        input.push_viewport(0., -10., rect_f(0., 0., 100., 70.));
        input.register(rect_f(1., 35., 40., 20.), 5, || unreachable!());
        input.pop_viewport();
        assert_eq!(
            anchor(&input, input.node_at(0).unwrap(), false, 100., 70.)
                .unwrap()
                .top,
            32.
        );
        assert_eq!(
            anchor(&input, input.node_at(0).unwrap(), true, 100., 70.)
                .unwrap()
                .top,
            25.
        );
        input.begin_pass(false);
        input.clip_top = 32.;
        input.push_viewport(0., -25., rect_f(0., 0., 100., 70.));
        input.register(rect_f(1., 35., 40., 20.), 5, || unreachable!());
        input.pop_viewport();
        assert!(anchor(&input, input.node_at(0).unwrap(), false, 100., 70.).is_none());
        assert!(anchor(&input, targets[0].0, false, 100., 70.).is_none());
    }

    #[test]
    fn repeated_commands_follow_the_originating_node() {
        use crate::input::Phase;
        let mut input = WindowRuntime::<u8>::default();
        for x in [10., 100.] {
            input.register(rect_f(x, 20., 70., 30.), 1, || unreachable!());
        }
        let first = input.node_at(0).unwrap();
        let second = input.node_at(1).unwrap();
        input.pointer(Phase::Move, (15., 30.), None, |_| false);
        let mut tip = ToolTip::default();
        let mut update = |input: &WindowRuntime<u8>| {
            tip.update(
                input.hovered_node().zip(input.hover),
                input.focused_node().zip(input.focus),
                false,
            )
        };
        assert_eq!(update(&input), Some((first, 1)));
        input.focus_node(second);
        let (node, _) = update(&input).unwrap();
        assert_eq!(anchor(&input, node, false, 200., 100.).unwrap().left, 100.);
        input.focus_node(first);
        assert_eq!(update(&input), Some((first, 1)));
        input.pointer(Phase::Move, (125., 30.), None, |_| false);
        assert_eq!(update(&input), Some((second, 1)));
        assert!(tip.wait(Instant::now()).is_some());
    }
}
