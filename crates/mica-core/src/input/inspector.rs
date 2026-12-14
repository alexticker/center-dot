//! The inspector is a paint-only overlay. It uses exactly the same viewport
//! stack and hit test as the application, and never registers a focus stop.
use super::{Key, Kind, NodeId, Rect, WindowRuntime, hit_test};
use crate::{
    WidgetContext,
    draw::*,
    layout::{Constraints, Size},
};
use std::{cell::Cell, collections::HashMap, fmt::Debug};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_F7, VK_F8, VK_F9, VK_F12};

thread_local! {
    static TRACING: Cell<bool> = const { Cell::new(false) };
}

/// Retain only the final real measurement of each declaration. Re-measuring
/// from the inspector would call application code and distort work counters.
#[derive(Default)]
pub(crate) struct Measurement(Cell<Option<Box<(Constraints, Size)>>>);

impl Measurement {
    pub(crate) fn record(&self, limits: Constraints, desired: Size) {
        if TRACING.get() {
            self.0.set(Some(Box::new((limits, desired))));
        }
    }
}

struct Trace {
    key: Option<Key>,
    bounds: Rect,
    visible: Rect,
    measure: Option<(Constraints, Size)>,
    painted: bool,
}

#[derive(Default)]
pub(super) struct Inspector {
    elements: Vec<Trace>,
    pointer: Option<(f32, f32)>,
    frozen: bool,
    bounds: bool,
    damage: bool,
    frames: u64,
    repaint_counts: HashMap<NodeId, u64>,
    pending: bool,
    dirty: DamageSet,
    event: &'static str,
}

impl<A, P> WindowRuntime<A, P> {
    pub fn inspector_enabled(&self) -> bool {
        self.inspector.is_some()
    }

    /// Available in a standard window when Application::INSPECTOR is enabled.
    pub(crate) fn toggle_inspector(&mut self) {
        self.inspector = self
            .inspector
            .is_none()
            .then(|| Box::new(Inspector::default()));
    }

    pub(crate) fn inspector_key(&mut self, key: usize, repeat: bool) -> bool {
        if key == VK_F12.0 as usize {
            if !repeat {
                self.toggle_inspector()
            }
            return true;
        }
        let Some(debug) = &mut self.inspector else {
            return false;
        };
        let flag = match key {
            k if k == VK_F7.0 as usize => &mut debug.frozen,
            k if k == VK_F8.0 as usize => &mut debug.damage,
            k if k == VK_F9.0 as usize => &mut debug.bounds,
            _ => return false,
        };
        if !repeat {
            *flag = !*flag
        }
        true
    }

    pub(crate) fn inspector_pointer(&mut self, xy: Option<(f32, f32)>) -> bool {
        if let Some(debug) = &mut self.inspector
            && !debug.frozen
            && debug.pointer != xy
        {
            debug.pointer = xy;
            return true;
        }
        false
    }

    pub(crate) fn inspector_frame(&mut self, dirty: DamageSet, event: &'static str) {
        if let Some(debug) = &mut self.inspector {
            debug.elements.clear();
            debug.pending = !dirty.rects().is_empty();
            if debug.pending {
                debug.dirty = dirty;
                debug.event = event;
            }
            debug.frames += 1;
        }
    }

    fn count_repaints(&mut self) {
        let Some(debug) = &mut self.inspector else {
            return;
        };
        debug.repaint_counts.retain(|id, _| self.tree.contains(*id));
        if debug.pending {
            for t in &self.targets {
                let bounds = t.control.viewport.intersect(t.paint_bounds);
                if crate::damage::Damage::area(bounds, self.scale).intersects(debug.dirty) {
                    *debug.repaint_counts.entry(t.control.id).or_default() += 1;
                }
            }
        }
    }

    pub(crate) fn trace_element(
        &mut self,
        key: Option<Key>,
        area: Rect,
        trace: Measurement,
        painted: bool,
    ) {
        let vp = self.viewport();
        let bounds = vp.map(area);
        let visible = vp.intersect(bounds);
        if let Some(debug) = &mut self.inspector
            && visible.left < visible.right
            && visible.top < visible.bottom
        {
            debug.elements.push(Trace {
                key,
                bounds,
                visible,
                measure: trace.0.into_inner().map(|m| *m),
                painted,
            })
        }
    }
}

fn dims(r: Rect) -> String {
    format!(
        "{:.0}, {:.0}  ·  {:.0} × {:.0}",
        r.left,
        r.top,
        r.right - r.left,
        r.bottom - r.top
    )
}

fn size(s: Size) -> String {
    format!("{:.0} × {:.0}", s.width, s.height)
}

impl<A: Copy + PartialEq + Debug, P: Copy + PartialEq> WindowRuntime<A, P> {
    fn path(&self, id: NodeId) -> String {
        let mut path = std::iter::successors(Some(id), |id| self.tree.parent(*id))
            .map(|id| format!("#{:x}", id.bits()))
            .collect::<Vec<_>>();
        path.reverse();
        path.join(" / ")
    }
    fn inspector_lines(
        &self,
        debug: &Inspector,
        fixed: fn(A) -> bool,
    ) -> (Vec<String>, Option<Rect>) {
        let (x, y) = debug
            .pointer
            .unwrap_or((f32::NEG_INFINITY, f32::NEG_INFINITY));
        let hit = self.control_at(x, y, fixed);
        let target = hit
            .and_then(|c| self.index_of(c.id))
            .map(|i| &self.targets[i])
            .or_else(|| {
                self.targets.iter().rev().find(|t| {
                    t.passive
                        && self.layers.admits(t.control.layer)
                        && hit_test(t.control.viewport.intersect(t.control.hit.area), x, y)
                })
            });
        let hovered = debug
            .elements
            .iter()
            .rev()
            .filter(|e| hit_test(e.visible, x, y));
        let elem = hovered.clone().next();
        let key = target
            .and_then(|t| t.key)
            .or_else(|| hovered.clone().find_map(|e| e.key));
        let measured = hovered.clone().find_map(|e| e.measure);
        let mut lines = vec![format!(
            "Inspector   ·   F12 close    F7 {}    F8 damage    F9 bounds",
            if debug.frozen { "follow" } else { "pin" }
        )];
        if let Some(t) = target {
            let c = t.control;
            lines.push(format!(
                "{}   {:?}    ·    {}",
                if hit.is_some() { "Hit" } else { "Passive" },
                c.hit.action,
                self.path(c.id)
            ));
            if let Some((name, kind)) = &t.description {
                // Never dump edit values into diagnostic text or logs.
                lines.push(match kind {
                    Kind::Edit(..) | Kind::Text(_) | Kind::Search(_) => {
                        format!("Text input   ·   {name}")
                    }
                    _ => format!("{kind:?}   ·   {name}"),
                });
            }
        } else {
            lines.push(if debug.pointer.is_none() {
                "Move over a declaration to inspect it".into()
            } else {
                format!("No active target   ·   {x:.0}, {y:.0} DIP")
            });
        }
        let bounds = target
            .map(|t| t.control.hit.area)
            .or_else(|| elem.map(|e| e.bounds));
        let visible = target
            .map(|t| t.control.viewport.intersect(t.control.hit.area))
            .or_else(|| elem.map(|e| e.visible));
        if let (Some(b), Some(v)) = (bounds, visible) {
            let key = key
                .map(|k| format!("{} · {}", k.0, k.1))
                .unwrap_or_else(|| "unkeyed".into());
            lines.push(format!("Bounds   {}    ·   {key}", dims(b)));
            let requests = target
                .and_then(|t| debug.repaint_counts.get(&t.control.id))
                .map_or_else(String::new, |n| format!("   ·   Repaint requests {n}"));
            lines.push(format!("Clipped   {}{requests}", dims(v)));
        }
        if let Some((c, d)) = measured {
            lines.push(format!(
                "Measure   {} – {}   →   {}",
                size(c.min_size()),
                size(c.max_size()),
                size(d)
            ));
        } else if bounds.is_some() {
            lines.push("Direct placement   ·   no intrinsic measurement".into());
        }
        let s = self.frame_stats();
        lines.push(format!(
            "Build {}    Measure {}    Arrange {}    Project {}    Paint {}/{}",
            s.built, s.measured, s.arranged, s.projected, s.painted, s.visited
        ));
        lines.push(format!(
            "{}   ·   {} regions   ·   {} px²   ·   overlay frame {}",
            debug.event,
            debug.dirty.rects().len(),
            debug.dirty.area(),
            debug.frames
        ));
        (lines, visible)
    }
}

impl<A: Copy + PartialEq + Debug, P: Copy + PartialEq> WidgetContext<'_, A, P> {
    pub(crate) fn inspect_view(&mut self, fixed: fn(A) -> bool, view: impl FnOnce(&mut Self)) {
        struct Restore(bool);
        impl Drop for Restore {
            fn drop(&mut self) {
                TRACING.set(self.0)
            }
        }
        let trace = Restore(TRACING.replace(true));
        view(self);
        drop(trace);
        self.input.count_repaints();
        let Some(debug) = &self.input.inspector else {
            return;
        };
        let (lines, visible) = self.input.inspector_lines(debug, fixed);
        let pal = self.pal;
        if debug.bounds {
            for e in &debug.elements {
                let mut color = if e.painted { pal.info } else { pal.success };
                color.a = 0.58;
                stroke_rounded_rect(self.rt, e.visible, 0., 1., color);
            }
        }
        if debug.damage {
            let mut tint = pal.critical;
            tint.a = 0.14;
            for r in debug.dirty.rects() {
                let tile = rect_f(
                    r.left as f32 / self.scale,
                    r.top as f32 / self.scale,
                    (r.right - r.left) as f32 / self.scale,
                    (r.bottom - r.top) as f32 / self.scale,
                );
                fill_rect(self.rt, tile, tint);
                stroke_rounded_rect(self.rt, tile, 0., 1., pal.critical);
            }
        }
        if let Some(r) = visible {
            let mut tint = pal.accent;
            tint.a = 0.16;
            fill_rect(self.rt, r, tint);
            stroke_rounded_rect(self.rt, r, 0., 2., pal.accent)
        }
        let width = (self.width - 24.).clamp(1., 430.);
        let height = 20. + lines.len() as f32 * 21.;
        let (px, py) = debug.pointer.unwrap_or_default();
        let x = if px < self.width / 2. {
            self.width - width - 12.
        } else {
            12.
        };
        let y = if py < self.height / 2. {
            self.height - height - 12.
        } else {
            12.
        };
        let panel = rect_f(x, y, width, height);
        let mut bg = pal.window_bg;
        bg.a = 1.;
        fill_rounded_rect(self.rt, panel, 8., bg);
        stroke_rounded_rect(self.rt, panel, 8., 1., pal.control_strong_border);
        for (i, text) in lines.iter().enumerate() {
            draw_ellipsized_text(
                self.rt,
                self.dw,
                text,
                rect_f(x + 12., y + 10. + i as f32 * 21., width - 24., 21.),
                12.,
                if i == 0 {
                    WEIGHT_SEMIBOLD
                } else {
                    WEIGHT_NORMAL
                },
                pal.text_primary,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actual_arrangement_can_be_inspected_without_a_second_measure_or_projection() {
        use crate::{Element, layout::Track, theme::ThemePalette};
        use windows::Win32::Foundation::RECT;
        let pal = ThemePalette::standard(false, crate::rgb(0x225599));
        let mut input = WindowRuntime::<u8>::default();
        let mut canvas = D2dCanvas::new().unwrap();
        let mut target = D2dCanvas::new().unwrap();
        assert!(target.ensure_size(720, 480));
        let calls = Cell::new(0);
        let draw = |ui: &mut WidgetContext<'_, u8, ()>| {
            ui.show(
                0.,
                |_| false,
                |_| {
                    Element::row(
                        4.,
                        [
                            (
                                Track::content(),
                                Element::interactive(1, "Action", Kind::Button, |s, r, _, _| {
                                    s.label("Action", r, 14., s.pal.accent)
                                })
                                .measured(|c| {
                                    calls.set(calls.get() + 1);
                                    c.constrain(Size::new(98., 32.))
                                }),
                            ),
                            (Track::flex(1.), Element::empty()),
                        ],
                    )
                    .at(rect_f(0., 0., 480., 40.))
                },
            )
        };
        let mut baseline = 0;
        for inspected in [false, true] {
            if inspected {
                input.toggle_inspector();
                input.inspector_key(VK_F8.0 as usize, false);
                input.inspector_key(VK_F9.0 as usize, false);
                input.inspector_pointer(Some((10., 10.)));
                input.inspector_frame(
                    RECT {
                        right: 80,
                        bottom: 60,
                        ..Default::default()
                    }
                    .into(),
                    "Pointer",
                );
            }
            input.begin_offscreen(
                true,
                144,
                RECT {
                    right: 720,
                    bottom: 480,
                    ..Default::default()
                },
            );
            canvas.render(
                target.device_context(),
                720,
                480,
                144,
                |rt, dw, _, width, height| {
                    let mut ui = WidgetContext {
                        rt,
                        dw,
                        width,
                        height,
                        scale: 1.5,
                        pal: &pal,
                        input: &mut input,
                        left: 0.,
                        padding: 0.,
                    };
                    if inspected {
                        ui.inspect_view(|_| false, draw)
                    } else {
                        draw(&mut ui)
                    }
                },
            );
            assert_eq!(input.frame_stats().projected, 1);
            if inspected {
                assert_eq!(calls.get(), baseline);
            } else {
                baseline = calls.replace(0);
                assert!(baseline > 0);
            }
        }
        let debug = input.inspector.as_ref().unwrap();
        assert!(debug.bounds && debug.damage);
        let (lines, _) = input.inspector_lines(debug, |_| false);
        assert!(lines.iter().any(|s| s.contains("→   98 ×")), "{lines:?}");
        assert!(lines.iter().any(|s| s.contains("4800 px²")));
        assert!(lines.iter().any(|s| s.contains("Repaint requests 1")));
        assert_eq!(
            input
                .semantic_nodes(|a| a.to_string(), |_| false, |_| None)
                .len(),
            1
        );
        assert!(!TRACING.get());
    }

    #[test]
    fn inspected_targets_use_real_z_order_transform_and_clip_without_changing_focus() {
        let mut input = WindowRuntime::<u8>::default();
        assert!(!input.inspector_key(VK_F9.0 as usize, false));
        input.inspector_key(VK_F12.0 as usize, false);
        input.inspector_key(VK_F12.0 as usize, true);
        input.begin_pass(false);
        input.register(rect_f(0., 0., 200., 200.), 1, || {
            ("background".into(), Kind::Button)
        });
        input.push_viewport(20., 10., rect_f(24., 15., 50., 40.));
        input.register_keyed("child", rect_f(0., 0., 80., 60.), 2, || {
            ("front".into(), Kind::Button)
        });
        input.pop_viewport();
        input.end_pass();
        input.focus_action(1);
        let info = |input: &WindowRuntime<u8>| {
            input.inspector_lines(input.inspector.as_ref().unwrap(), |_| false)
        };
        input.inspector_pointer(Some((25., 16.)));
        let (lines, r) = info(&input);
        assert_eq!(r, Some(rect_f(24., 15., 50., 40.)));
        assert!(lines.iter().any(|s| s.contains("front")));
        assert!(lines.iter().any(|s| s.contains("child")));
        assert_eq!(input.at(25., 16., |_| false).unwrap().action, 2);
        input.inspector_key(VK_F7.0 as usize, false);
        assert!(!input.inspector_pointer(Some((21., 12.))));
        assert_eq!(r, info(&input).1);
        input.inspector_key(VK_F7.0 as usize, false);
        input.inspector_pointer(Some((21., 12.)));
        assert!(info(&input).0.iter().any(|s| s.contains("background")));
        assert_eq!(input.focus, Some(1));
        input.inspector_key(VK_F12.0 as usize, false);
        assert!(input.inspector.is_none());
    }
}
