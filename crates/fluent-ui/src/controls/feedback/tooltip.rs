//! Non-interactive in-window ToolTip. Paint after all controls, outside any
//! page transforms. Schedule a one-shot repaint for the returned delay only.
use crate::{
    Input, NodeId, Ui,
    draw::{WEIGHT_NORMAL, brush, fill_rounded_rect, rect_f, stroke_rounded_rect},
    theme::rgba,
    tokens::{CAPTION, CONTROL_RADIUS},
};
use std::time::{Duration, Instant};
use windows::Win32::Graphics::{
    Direct2D::{Common::D2D_RECT_F, D2D1_DRAW_TEXT_OPTIONS_CLIP},
    DirectWrite::{
        DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_TEXT_METRICS, IDWriteFactory,
        IDWriteTextLayout,
    },
};
use windows_core::{HSTRING, w};
use windows_numerics::Vector2;

// ToolTip_themeresources.xaml: 9,6,9,8 padding plus a one DIP stroke.
const MAX_WIDTH: f32 = 320.;
const PAD_X: f32 = 10.;
const TOP: f32 = 7.;
const BOTTOM: f32 = 9.;
const MARGIN: f32 = 4.;
const GAP: f32 = 6.;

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
    caption: Option<Caption>,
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
            caption: None,
        }
    }
}

impl<A: Copy + PartialEq> ToolTip<A> {
    pub(crate) fn visible(&self) -> bool {
        self.visible
    }

    pub fn set_locale(&mut self, locale: &str) {
        if self.locale != locale {
            self.locale = locale.into();
            self.caption = None;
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
        self.caption = None;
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
    pub(crate) fn paint<'a, P: Copy + PartialEq>(
        &mut self,
        ui: &Ui<'_, A, P>,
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
        let width = (ui.width - 2. * MARGIN).min(MAX_WIDTH) - 2. * PAD_X;
        if width < CAPTION {
            self.hide();
            return None;
        }
        if self
            .caption
            .as_ref()
            .is_none_or(|c| c.text != text || c.max_width != width)
        {
            self.caption = Caption::new(ui.dw, &self.locale, text, width);
        }
        let Some(c) = self.caption.as_ref() else {
            self.dismiss();
            return None;
        };
        let (w, h) = (c.width + 2. * PAD_X, c.height + TOP + BOTTOM);
        let Some(r) = place(anchor, ui.width, ui.height, w, h) else {
            self.dismiss();
            return None;
        };
        let p = ui.pal;
        let (fill, edge) = if p.high_contrast {
            (p.window_bg, p.text_primary)
        } else if p.is_dark {
            (rgba(44, 44, 44, 1.), rgba(0, 0, 0, 0.36))
        } else {
            (rgba(249, 249, 249, 1.), rgba(0, 0, 0, 0.12))
        };
        if !p.high_contrast {
            let shadow = rect_f(r.left, r.top + 2., w, h);
            fill_rounded_rect(ui.rt, shadow, CONTROL_RADIUS, rgba(0, 0, 0, 0.10));
        }
        fill_rounded_rect(ui.rt, r, CONTROL_RADIUS, fill);
        stroke_rounded_rect(
            ui.rt,
            rect_f(r.left + 0.5, r.top + 0.5, w - 1., h - 1.),
            CONTROL_RADIUS - 0.5,
            1.,
            edge,
        );
        if let Ok(ink) = brush(ui.rt, p.text_primary) {
            unsafe {
                ui.rt.DrawTextLayout(
                    Vector2 {
                        x: r.left + PAD_X,
                        y: r.top + TOP,
                    },
                    &c.layout,
                    &ink,
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                );
            }
        }
        None
    }
}

// Track the final hit area after Ui::page translates scrolled content.
fn anchor<A: Copy + PartialEq, P: Copy + PartialEq>(
    input: &Input<A, P>,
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

pub(crate) fn place(a: D2D_RECT_F, vw: f32, vh: f32, w: f32, h: f32) -> Option<D2D_RECT_F> {
    let xmax = vw - MARGIN - w;
    let ymax = vh - MARGIN - h;
    if xmax < MARGIN || ymax < MARGIN {
        return None;
    }
    let x = ((a.left + a.right - w) / 2.).clamp(MARGIN, xmax);
    let y = ((a.top + a.bottom - h) / 2.).clamp(MARGIN, ymax);
    // Prefer centered above the target. Side placement remains useful for
    // tall targets. If none fits, never obscure the trigger or clip text.
    [
        (x, a.top - GAP - h),
        (x, a.bottom + GAP),
        (a.right + GAP, y),
        (a.left - GAP - w, y),
    ]
    .into_iter()
    .find(|(x, y)| (MARGIN..=xmax).contains(x) && (MARGIN..=ymax).contains(y))
    .map(|(x, y)| rect_f(x, y, w, h))
}

// DirectWrite owns line breaks and cluster shaping. Keep only the current
// wrapped layout, separate from the shared single-line control text cache.
struct Caption {
    text: String,
    max_width: f32,
    width: f32,
    height: f32,
    layout: IDWriteTextLayout,
}
impl Caption {
    fn new(dw: &IDWriteFactory, locale: &HSTRING, text: &str, max_width: f32) -> Option<Self> {
        let mut metrics = DWRITE_TEXT_METRICS::default();
        let utf16: Vec<_> = text.encode_utf16().collect();
        let layout = unsafe {
            let format = dw
                .CreateTextFormat(
                    w!("Segoe UI Variable Text"),
                    None,
                    WEIGHT_NORMAL,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    CAPTION,
                    locale,
                )
                .ok()?;
            let layout = dw
                .CreateTextLayout(&utf16, &format, max_width, 4096.)
                .ok()?;
            layout.GetMetrics(&mut metrics).ok()?;
            layout
        };
        Some(Self {
            text: text.to_owned(),
            max_width,
            width: metrics.width.ceil().min(max_width),
            height: metrics.height.ceil(),
            layout,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::D2dCanvas;

    fn targets() -> [(NodeId, u8); 4] {
        let mut input = Input::<u8>::default();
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
        let mut input = Input::<u8, u8>::default();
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
        let mut input = Input::<u8>::default();
        for x in [10., 100.] {
            input.register(rect_f(x, 20., 70., 30.), 1, || unreachable!());
        }
        let first = input.node_at(0).unwrap();
        let second = input.node_at(1).unwrap();
        input.pointer(Phase::Move, (15., 30.), None, |_| false);
        let mut tip = ToolTip::default();
        let mut update = |input: &Input<u8>| {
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
    #[test]
    fn placement_clamps_to_edges_and_avoids_trigger() {
        for x in [0., 140., 279.] {
            for y in [0., 60., 119.] {
                let a = rect_f(x, y, 21., 21.);
                let r = place(a, 300., 140., 124., 38.).unwrap();
                assert!(
                    r.left >= MARGIN
                        && r.top >= MARGIN
                        && r.right <= 300. - MARGIN
                        && r.bottom <= 140. - MARGIN
                );
                assert!(r.bottom <= a.top - GAP || r.top >= a.bottom + GAP);
            }
        }
        let tall = rect_f(0., 0., 20., 120.);
        assert_eq!(place(tall, 240., 120., 110., 36.).unwrap().left, 26.);
        assert!(place(tall, 110., 120., 110., 36.).is_none());
        assert!(place(tall, 120., 120., 110., 36.).is_none());
    }
    #[test]
    fn directwrite_wraps_chinese_without_opening_a_window() -> windows_core::Result<()> {
        let canvas = D2dCanvas::new()?;
        let text = "显示和隐藏当前预设的快捷键";
        let locale = HSTRING::from("zh-CN");
        let full = Caption::new(&canvas.dwrite, &locale, text, 300.).unwrap();
        let wrapped = Caption::new(&canvas.dwrite, &locale, text, 64.).unwrap();
        assert!(wrapped.width <= 64. && wrapped.height > full.height);
        Ok(())
    }
}
