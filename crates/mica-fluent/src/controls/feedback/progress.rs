use crate::{Surface, draw::*, uia::Kind};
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

    fn amount(self, clock: Option<Instant>) -> (f32, f32) {
        match (self, clock) {
            (Self::Percent(n), _) => (0., n.min(100) as f32 / 100.),
            (Self::Busy(t), Some(now)) => {
                let elapsed = now.saturating_duration_since(t).as_secs_f32();
                let sweep = 0.36 - 0.24 * (elapsed * TAU / 1.8).cos();
                ((elapsed / 1.5).fract(), sweep)
            }
            (Self::Busy(_), None) => (0.25, 0.5),
        }
    }
}

pub trait ProgressPaint {
    fn paint_progress_bar(&self, r: Rect, progress: Progress, clock: Option<Instant>);
    fn paint_progress_ring(&self, r: Rect, progress: Progress, clock: Option<Instant>);
}
impl ProgressPaint for Surface<'_> {
    /// Draw progress without registering a node or scheduling another frame.
    /// The host supplies its frame timestamp, or None for a resting visual.
    fn paint_progress_bar(&self, r: Rect, progress: Progress, clock: Option<Instant>) {
        let (start, amount) = progress.amount(clock);
        let busy = matches!(progress, Progress::Busy(_));
        let width = (r.right - r.left).max(0.);
        let mid = (r.top + r.bottom) * 0.5;
        fill_rect(
            self.rt,
            rect_f(r.left, mid - 0.5, width, 1.),
            self.pal.control_strong_border,
        );
        // The comet enters and exits fully outside the track before it repeats.
        let x = if busy && clock.is_some() {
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
    fn paint_progress_ring(&self, r: Rect, progress: Progress, clock: Option<Instant>) {
        let (start, amount) = progress.amount(clock);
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
    use crate::{testing::TestApp, widget};
    use mica_core::FramePath;
    use std::time::Duration;

    #[test]
    fn busy_progress_only_animates_inside_the_viewport() {
        let busy = Progress::Busy(Instant::now());
        // A scrolled area below a pinned header. Even clipped samples keep
        // their indeterminate UIA role without consuming clock ticks.
        for (x, y, visible) in [
            (20., 130., true),
            (10., 145., true),
            (10., 150., false),
            (0., 10., false),
            (-60., 50., false),
        ] {
            let mut app = TestApp::<u8>::new(200., 200., move |_| {
                widget::progress_bar("Busy", 1, busy)
                    .at(rect_f(x, y, 40., 10.))
                    .scope(|child, ui, area| {
                        ui.input.push_viewport(0., 20., rect_f(0., 50., 200., 120.));
                        child.present(ui, area);
                        ui.input.pop_viewport();
                    })
            });
            app.advance(Duration::ZERO);
            assert_eq!(app.tick(Duration::from_millis(20)), visible, "at {x},{y}");
            let nodes = app.semantics(|id| id.to_string());
            assert_eq!(nodes.len(), 1);
            assert_eq!(nodes[0].kind(), &Kind::Indeterminate);
        }
        let mut app = TestApp::<u8>::new(200., 120., move |_| {
            widget::progress_ring("Busy", 1, busy).at(rect_f(20., 130., 40., 40.))
        });
        app.advance(Duration::ZERO);
        assert!(!app.tick(Duration::from_millis(20)));
    }

    #[test]
    fn simulated_ticks_repaint_busy_indicators_without_rebuilding_or_changing_semantics() {
        for ring in [false, true] {
            let busy = Progress::Busy(Instant::now());
            let mut app = TestApp::<u8>::new(240., 120., move |_| {
                if ring {
                    widget::progress_ring("Transfer", 1, busy).at(rect_f(8., 8., 48., 48.))
                } else {
                    widget::progress_bar("Transfer", 1, busy).at(rect_f(8., 8., 200., 12.))
                }
            });
            app.advance(Duration::ZERO);
            let before = app.snapshot(|id| id.to_string());
            assert!(app.tick(Duration::from_millis(640)));
            let stats = app.stats();
            assert_eq!(stats.path, FramePath::Replay);
            assert_eq!((stats.built, stats.measured, stats.projected), (0, 0, 0));
            let after = app.snapshot(|id| id.to_string());
            assert!(after.pixels != before.pixels);
            assert_eq!(after.nodes[0].kind(), &Kind::Indeterminate);
            app.redraw();
            after.assert_matches(&app.snapshot(|id| id.to_string()));
        }
    }

    #[test]
    fn progress_and_uia_saturate_together() {
        for n in [0, 25, 100, 255] {
            let p = Progress::Percent(n);
            assert_eq!(p.kind(), Kind::Progress(0, 100, n.min(100) as i32));
            assert_eq!(p.amount(None).1, n.min(100) as f32 / 100.);
        }
        let start = Instant::now();
        let busy = Progress::Busy(start);
        assert_eq!(busy.kind(), Kind::Indeterminate);
        assert_eq!(busy.amount(None), (0.25, 0.5));
        assert_eq!(busy.amount(Some(start + Duration::from_millis(750))).0, 0.5);
    }
}
