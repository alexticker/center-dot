//! Benchmarks are opt-in. The measured Gallery has its own palette, model,
//! signal graph and memory DC. The visible window only receives completed rows.
mod runner;

use super::{Action, Gallery, View};
use fluent_ui::{draw::*, feedback::Progress, uia::Kind, window::Context};
use runner::{CASES, DIPS, Measurement, Outcome, SAMPLES_PER_CASE, SCALES};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT_TRAILING;

struct Job {
    receiver: mpsc::Receiver<Outcome<Measurement>>,
    stop: Arc<AtomicBool>,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[derive(Default)]
struct Report {
    rows: Vec<Measurement>,
    error: Option<&'static str>,
}

#[derive(Default)]
pub(super) struct Performance {
    selected: usize,
    reports: [Report; SCALES.len()],
    job: Option<Job>,
}

impl Performance {
    pub(super) const HEIGHT: f32 = 568.;

    pub(super) fn scale(&mut self, i: usize) {
        if self.job.is_none() && i < SCALES.len() {
            self.selected = i;
        }
    }

    pub(super) fn run_or_cancel(&mut self, ctx: &Context<Gallery>) {
        if let Some(job) = &self.job {
            job.stop.store(true, Ordering::Relaxed);
            return;
        }
        let report = &mut self.reports[self.selected];
        *report = Report::default();
        let Some(wake) = ctx.input.repaint_notifier() else {
            report.error = Some("No window available for results");
            return;
        };
        let scale = SCALES[self.selected];
        let (sender, receiver) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let cancel = stop.clone();
        let spawn = std::thread::Builder::new()
            .name("gallery-benchmark".into())
            .spawn(move || {
                for case in CASES {
                    let result = runner::measure(case, scale, &cancel);
                    if sender.send(result).is_err() {
                        break;
                    }
                    wake();
                    if result.is_err() {
                        break;
                    }
                }
            });
        if spawn.is_ok() {
            self.job = Some(Job { receiver, stop });
        } else {
            report.error = Some("Could not start benchmark thread");
        }
    }

    pub(super) fn poll(&mut self) {
        let Some(job) = &self.job else { return };
        let report = &mut self.reports[self.selected];
        loop {
            match job.receiver.try_recv() {
                Ok(Ok(value)) => {
                    report.rows.push(value);
                    if report.rows.len() == CASES.len() {
                        break;
                    }
                }
                Ok(Err(message)) => {
                    report.error = Some(message);
                    break;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    report.error = Some("Benchmark stopped unexpectedly");
                    break;
                }
                Err(mpsc::TryRecvError::Empty) => return,
            }
        }
        self.job = None;
    }

    fn status(&self) -> String {
        let report = &self.reports[self.selected];
        let done = report.rows.len();
        if let Some(error) = report.error {
            return error.to_owned();
        }
        if let Some(job) = &self.job {
            if job.stop.load(Ordering::Relaxed) {
                return "Cancelling…".into();
            }
            return format!(
                "Running {} of {}   ·   {}",
                done + 1,
                CASES.len(),
                CASES[done].title()
            );
        }
        if done == CASES.len() {
            return format!(
                "Completed   ·   {} cases at {}%",
                done, SCALES[self.selected]
            );
        }
        "Ready   ·   Run the tests to compare full and local updates".into()
    }

    pub(super) fn show(&self, ui: &mut View<'_>) {
        let pal = ui.pal;
        let x = ui.left;
        let width = ui.card_width();
        let right = ui.right();
        let active = self.job.is_some();
        let rows = &self.reports[self.selected].rows;
        let profile = if cfg!(debug_assertions) {
            "Debug"
        } else {
            "Release"
        };
        let caption = format!(
            "{} × {} DIP   ·   {} frames per case   ·   {} build",
            DIPS.0, DIPS.1, SAMPLES_PER_CASE, profile
        );
        ui.label(
            &caption,
            rect_f(x, 58., width, 24.),
            14.,
            pal.text_secondary,
        );
        let config = rect_f(x, 96., width, 64.);
        draw_fluent_card(ui.rt, config, 0., false, pal);
        ui.label(
            "Scale",
            rect_f(x + 16., 112., 60., 32.),
            14.,
            pal.text_primary,
        );
        let segments = rect_f(x + 80., 112., (width - 242.).clamp(195., 246.), 32.);
        if active {
            ui.label(
                &format!("{}%", SCALES[self.selected]),
                segments,
                14.,
                pal.text_secondary,
            );
        } else {
            ui.segments(
                segments,
                &[
                    ("100%", Action::BenchScale(0)),
                    ("150%", Action::BenchScale(1)),
                    ("225%", Action::BenchScale(2)),
                ],
                Action::BenchScale(self.selected),
            );
        }
        ui.button(
            rect_f(right - 142., 112., 126., 32.),
            if active { "Cancel" } else { "Run tests" },
            Action::Benchmark,
            !active,
        );
        let status = self.status();
        let status_area = rect_f(x, 169., width, 30.);
        ui.label(&status, status_area, 14., pal.text_secondary);
        ui.input
            .passive(status_area, Action::BenchStatus, || (status, Kind::Label));
        if active {
            ui.progress_bar(
                rect_f(x, 201., width, 4.),
                "Tests completed",
                Action::BenchProgress,
                Progress::Percent((rows.len() * 100 / CASES.len()) as u8),
            );
        }
        let top = 218.;
        let row_h = 36.;
        let panel = rect_f(x, top, width, row_h * (CASES.len() + 1) as f32);
        draw_fluent_card(ui.rt, panel, 0., false, pal);
        let col = ((width - 207.) / 3.).clamp(80., 142.);
        let number = |y: f32, i: usize, text: &str, header: bool| {
            let r = rect_f(right - 16. - col * (3 - i) as f32, y, col, row_h);
            draw_text(
                ui.rt,
                ui.dw,
                text,
                r,
                if header { 12. } else { 14. },
                if header {
                    WEIGHT_SEMIBOLD
                } else {
                    WEIGHT_NORMAL
                },
                if header {
                    pal.text_secondary
                } else {
                    pal.text_primary
                },
                DWRITE_TEXT_ALIGNMENT_TRAILING,
            );
        };
        let name = |y| rect_f(x + 16., y, width - 38. - 3. * col, row_h);
        draw_text(
            ui.rt,
            ui.dw,
            "Scenario",
            name(top),
            12.,
            WEIGHT_SEMIBOLD,
            pal.text_secondary,
            ALIGN_LEFT,
        );
        for (i, heading) in ["Median (ms)", "P95 (ms)", "Area"].iter().enumerate() {
            number(top, i, heading, true);
        }
        for (index, case) in CASES.iter().enumerate() {
            let y = top + (index + 1) as f32 * row_h;
            fill_rect(ui.rt, rect_f(x + 16., y, width - 32., 1.), pal.card_border);
            ui.label(case.title(), name(y), 14., pal.text_primary);
            let values = rows.get(index).map(|m| {
                [
                    format!("{:.3}", m.median_ms),
                    format!("{:.3}", m.p95_ms),
                    format!("{:.2}%", m.area_pct),
                ]
            });
            for i in 0..3 {
                number(y, i, values.as_ref().map_or("—", |v| v[i].as_str()), false);
            }
            let area = rect_f(x, y, width, row_h);
            ui.input.passive(area, Action::BenchRow(index), || {
                let name = match values {
                    Some([median, p95, area]) => format!(
                        "{}, median {median} ms, P95 {p95} ms, repainted {area}",
                        case.title()
                    ),
                    None => format!("{}, no result", case.title()),
                };
                (name, Kind::Label)
            });
        }
        for (index, line) in [
            "Area is the percentage of the frame repainted.",
            "Offscreen Direct2D timing excludes desktop composition and UI Automation.",
        ]
        .iter()
        .enumerate()
        {
            ui.label(
                line,
                rect_f(x, panel.bottom + 8. + index as f32 * 21., width, 21.),
                12.,
                pal.text_secondary,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reports_are_isolated_and_a_cancelled_run_can_be_retried() {
        let mut p = Performance::default();
        let (tx, rx) = mpsc::channel();
        p.job = Some(Job {
            receiver: rx,
            stop: Default::default(),
        });
        p.scale(1);
        assert_eq!(p.selected, 0);
        tx.send(Ok(Measurement {
            median_ms: 1.,
            p95_ms: 2.,
            area_pct: 100.,
        }))
        .unwrap();
        p.poll();
        assert!(p.status().contains("2 of 7"));
        tx.send(Err("Cancelled")).unwrap();
        p.poll();
        assert_eq!(p.status(), "Cancelled");
        assert!(p.job.is_none());
        p.scale(1);
        assert!(p.status().starts_with("Ready"));
        assert!(p.reports[1].rows.is_empty());
    }
}
