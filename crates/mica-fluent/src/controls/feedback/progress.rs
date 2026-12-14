use crate::{Surface, WidgetContext, draw::*, uia::Kind};
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F as Rect, D2D1_COLOR_F as Color};

use std::{f32::consts::TAU, time::Instant};
use windows::Win32::Graphics::Direct2D::{
    Common::{D2D_SIZE_F, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN},
    D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL, D2D1_SWEEP_DIRECTION_CLOCKWISE,
    ID2D1RenderTarget,
};
use windows_numerics::Vector2;

#[derive(Clone, Copy, Debug)]
pub enum Progress {
    /// Percent complete. Out-of-range values saturate at 100.
    Percent(u8),
    /// Elapsed time from this instant controls a looping animation.
    Busy(Instant),
}

impl Progress {
    pub(crate) fn kind(self) -> Kind {
        match self {
            Self::Percent(n) => Kind::Progress(0, 100, n.min(100) as i32),
            // Indeterminate progress has no known range value.
            Self::Busy(_) => Kind::Indeterminate,
        }
    }

    fn amount(self, animated: bool) -> (f32, f32) {
        match self {
            Self::Percent(n) => (0., n.min(100) as f32 / 100.),
            Self::Busy(t) if animated => {
                let elapsed = t.elapsed().as_secs_f32();
                let sweep = 0.36 - 0.24 * (elapsed * TAU / 1.8).cos();
                ((elapsed / 1.5).fract(), sweep)
            }
            Self::Busy(_) => (0.25, 0.5),
        }
    }
}

pub(crate) trait ProgressControls<A, P>: Sized {
    fn visible_progress(
        &mut self,
        r: Rect,
        label: &str,
        id: A,
        progress: Progress,
    ) -> Option<Progress>;
    fn progress_bar(&mut self, r: Rect, label: &str, id: A, progress: Progress);
    fn progress_ring(&mut self, r: Rect, label: &str, id: A, progress: Progress);
}
impl<A: Copy + PartialEq, P: Copy + PartialEq> ProgressControls<A, P> for WidgetContext<'_, A, P> {
    // A scrolled-out animation retains its UIA role without requesting frames.
    fn visible_progress(
        &mut self,
        r: Rect,
        label: &str,
        id: A,
        progress: Progress,
    ) -> Option<Progress> {
        self.input
            .passive(r, id, || (label.to_owned(), progress.kind()));
        if matches!(progress, Progress::Busy(_)) {
            let bounds = rect_f(0., 0., self.width, self.height);
            self.input.visible_bounds(r, bounds)?;
            self.input.animate_region(r);
        }
        self.input.needs_paint(r).then_some(progress)
    }

    fn progress_bar(&mut self, r: Rect, label: &str, id: A, progress: Progress) {
        if let Some(progress) = self.visible_progress(r, label, id, progress) {
            self.surface()
                .paint_progress_bar(r, progress, self.input.motion.enabled);
        }
    }

    fn progress_ring(&mut self, r: Rect, label: &str, id: A, progress: Progress) {
        if let Some(progress) = self.visible_progress(r, label, id, progress) {
            self.surface()
                .paint_progress_ring(r, progress, self.input.motion.enabled);
        }
    }
}

pub trait ProgressPaint {
    fn paint_progress_bar(&self, r: Rect, progress: Progress, animated: bool);
    fn paint_progress_ring(&self, r: Rect, progress: Progress, animated: bool);
}
impl ProgressPaint for Surface<'_> {
    /// Draw progress without registering a node or scheduling another frame.
    /// The host supplies its animation preference and handles invalidation.
    fn paint_progress_bar(&self, r: Rect, progress: Progress, animated: bool) {
        let (start, amount) = progress.amount(animated);
        let busy = matches!(progress, Progress::Busy(_));
        let width = (r.right - r.left).max(0.);
        let mid = (r.top + r.bottom) * 0.5;
        fill_rect(
            self.rt,
            rect_f(r.left, mid - 0.5, width, 1.),
            self.pal.control_strong_border,
        );
        // The comet enters and exits fully outside the track before it repeats.
        let x = if busy && animated {
            start * (1. + amount) - amount
        } else {
            start
        };
        let a = x.clamp(0., 1.);
        let b = (x + amount).clamp(0., 1.);
        if b > a {
            fill_rounded_rect(
                self.rt,
                rect_f(r.left + a * width, mid - 1.5, (b - a) * width, 3.),
                1.5,
                self.pal.accent,
            );
        }
    }

    /// Draw a determinate or busy ring centered within the supplied bounds.
    fn paint_progress_ring(&self, r: Rect, progress: Progress, animated: bool) {
        let (start, amount) = progress.amount(animated);
        let d = (r.right - r.left).min(r.bottom - r.top);
        if d < 4. {
            return;
        }
        let stroke = (d * 0.1).clamp(2., 6.);
        let radius = (d - stroke) * 0.5;
        let x = (r.right + r.left) * 0.5;
        let y = (r.bottom + r.top) * 0.5;
        let bounds = rect_f(x - radius, y - radius, 2. * radius, 2. * radius);
        if amount >= 1. {
            stroke_rounded_rect(self.rt, bounds, radius, stroke, self.pal.accent);
        } else if amount > 0. {
            let _ = arc(
                self.rt,
                (x, y),
                radius,
                stroke,
                (start, amount),
                self.pal.accent,
            );
        }
    }
}

// Use a true arc with a single solid brush. A full circle is handled separately
// above as coincident endpoints would give an empty Direct2D arc.
fn arc(
    rt: &ID2D1RenderTarget,
    (cx, cy): (f32, f32),
    radius: f32,
    width: f32,
    (start, length): (f32, f32),
    color: Color,
) -> windows_core::Result<()> {
    let at = |t: f32| Vector2 {
        x: cx + radius * (TAU * t).sin(),
        y: cy - radius * (TAU * t).cos(),
    };
    let from = at(start);
    let to = at(start + length);
    let segment = D2D1_ARC_SEGMENT {
        point: to,
        size: D2D_SIZE_F {
            width: radius,
            height: radius,
        },
        rotationAngle: 0.,
        sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
        arcSize: if length > 0.5 {
            D2D1_ARC_SIZE_LARGE
        } else {
            D2D1_ARC_SIZE_SMALL
        },
    };
    unsafe {
        let path = rt.GetFactory()?.CreatePathGeometry()?;
        let sink = path.Open()?;
        sink.BeginFigure(from, D2D1_FIGURE_BEGIN_HOLLOW);
        sink.AddArc(&segment);
        sink.EndFigure(D2D1_FIGURE_END_OPEN);
        sink.Close()?;
        let brush = crate::draw::brush(rt, color)?;
        rt.DrawGeometry(&path, &brush, width, None);
        for point in [from, to] {
            let cap = windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                point,
                radiusX: width * 0.5,
                radiusY: width * 0.5,
            };
            rt.FillEllipse(&cap, &brush);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn busy_progress_only_animates_inside_the_viewport() -> windows_core::Result<()> {
        let canvas = D2dCanvas::new()?;
        let mut input = crate::WindowRuntime::<u8>::default();
        input.begin_pass(true);
        input.motion.enabled = true;
        let pal = crate::theme::current_palette(false);
        crate::Frame::new(
            crate::Surface {
                rt: &canvas.rt,
                dw: &canvas.dwrite,
                pal: &pal,
            },
            &mut input,
            200.,
            120.,
            1.,
        )
        .show(
            0.,
            |_| false,
            |_| {
                crate::Element::control(
                    (),
                    |_, _| Default::default(),
                    move |_, ui, _| {
                        let busy = Progress::Busy(Instant::now());
                        // scroll_body below a 50 DIP header, scrolled down 30 DIPs. The
                        // height reported inside the callback excludes the pinned header.
                        ui.input.push_viewport(0., 20., rect_f(0., 50., 200., 120.));
                        for (x, y, visible) in [
                            (20., 130., true),
                            (10., 145., true),
                            (10., 150., false),
                            (0., 10., false),
                            (-60., 50., false),
                        ] {
                            ui.input.motion.active = false;
                            assert_eq!(
                                ui.visible_progress(rect_f(x, y, 40., 10.), "Busy", 1, busy)
                                    .is_some(),
                                visible
                            );
                            assert_eq!(ui.input.motion.active, visible);
                        }
                        ui.input.pop_viewport();
                        assert!(
                            ui.visible_progress(rect_f(20., 130., 40., 10.), "Busy", 1, busy)
                                .is_none()
                        );
                    },
                )
            },
        );

        assert_eq!(
            input
                .semantic_nodes(|a| a.to_string(), |_| false, |_| None)
                .len(),
            6
        );
        Ok(())
    }
    #[test]
    fn progress_and_uia_saturate_together() {
        for n in [0, 25, 100, 255] {
            let p = Progress::Percent(n);
            assert_eq!(p.kind(), Kind::Progress(0, 100, n.min(100) as i32));
            assert_eq!(p.amount(true).1, n.min(100) as f32 / 100.);
        }
        let busy = Progress::Busy(Instant::now());
        assert_eq!(busy.kind(), Kind::Indeterminate);
        assert_eq!(busy.amount(false), (0.25, 0.5));
    }
}
