//! Benchmarks are opt-in. The measured Gallery has its own palette, model,
//! signal graph and memory DC. The visible window only receives completed rows.
mod native;
mod runner;
mod table;
pub(super) use native::Tool;

use super::{Action, Gallery, View};
use mica_fluent::{
    draw::*,
    feedback::Progress,
    layout::{Align, Track},
    prelude::button,
    uia::Kind,
    widget,
    window::Context,
};
use runner::{CASES, DIPS, Measurement, Outcome, SAMPLES_PER_CASE, SCALES};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};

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
    native: native::WindowSamples,
    selected: usize,
    reports: [Report; SCALES.len()],
    job: Option<Job>,
}

impl Performance {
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

    pub(super) fn show(&self, env: &crate::Env) -> View<'_> {
        let pal = env.pal;
        let active = self.job.is_some();
        let rows = &self.reports[self.selected].rows;
        let profile = if cfg!(debug_assertions) {
            "Debug"
        } else {
            "Release"
        };
        let caption = format!(
            "Software DC   ·   {} × {} DIP   ·   {} frames   ·   {}",
            DIPS.0, DIPS.1, SAMPLES_PER_CASE, profile
        );
        let scale = if active {
            widget::caption(
                format!("{}%", SCALES[self.selected]),
                14.,
                pal.text_secondary,
            )
        } else {
            widget::segments(
                [
                    ("100%", Action::BenchScale(0)),
                    ("150%", Action::BenchScale(1)),
                    ("225%", Action::BenchScale(2)),
                ],
                Action::BenchScale(self.selected),
            )
        };
        let status = self.status();
        let actions = View::row(
            4.,
            [
                (
                    Track::fixed(60.),
                    widget::caption("Scale", 14., pal.text_primary),
                ),
                (
                    Track::flex(1.),
                    scale.sized(246., 32.).align(Align::Start, Align::Stretch),
                ),
                (
                    Track::fixed(126.),
                    button(if active { "Cancel" } else { "Run tests" })
                        .accent_if(!active)
                        .on_click(Action::Benchmark),
                ),
            ],
        )
        .inset([16.; 4]);
        let card = View::overlay([
            View::visual(|s, r| draw_fluent_card(s.rt, r, 0., false, s.pal)),
            actions,
        ])
        .sized(0., 64.);
        let progress = if active {
            widget::progress_bar(
                "Tests completed",
                Action::BenchProgress,
                Progress::Percent((rows.len() * 100 / CASES.len()) as u8),
            )
        } else {
            View::empty()
        };
        View::stack(
            0.,
            [
                widget::caption(caption, 14., pal.text_secondary).sized(0., 24.),
                card.inset([0., 8., 0., 9.]),
                widget::caption(status.clone(), 14., pal.text_secondary)
                    .passive(Action::BenchStatus, status, Kind::Label)
                    .sized(0., 30.),
                progress.sized(0., 4.).inset([0., 2., 0., 13.]),
                table::show(env, rows, active),
                self.native.panel(env).inset([0., 12., 0., 0.]),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completed_reports_keep_their_scale_and_status_after_switching() {
        let mut p = Performance::default();
        p.scale(1);
        let (tx, rx) = mpsc::channel();
        p.job = Some(Job {
            receiver: rx,
            stop: Default::default(),
        });
        for _ in CASES {
            tx.send(Ok(Measurement {
                median_ms: 1.,
                p95_ms: 2.,
                area_pct: 100.,
            }))
            .unwrap();
        }
        p.poll();
        assert!(p.job.is_none());
        let completed = p.status();
        assert!(completed.starts_with("Completed") && completed.ends_with("150%"));
        p.scale(0);
        assert!(p.status().starts_with("Ready"));
        p.scale(1);
        assert_eq!(p.status(), completed);
        assert_eq!(p.reports[p.selected].rows.len(), CASES.len());
    }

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
        assert!(p.status().contains(&format!("2 of {}", CASES.len())));
        tx.send(Err("Cancelled")).unwrap();
        p.poll();
        assert_eq!(p.status(), "Cancelled");
        assert!(p.job.is_none());
        p.scale(1);
        assert!(p.status().starts_with("Ready"));
        assert!(p.reports[1].rows.is_empty());
    }
}
