//! Observe real native presentations separately from the controlled,
//! deterministic offscreen benchmark. Reading a frame never requests one.
use super::{
    Action, Gallery, Performance, View,
    runner::{CASES, DIPS, SAMPLES_PER_CASE, SCALES, WARMUP},
};
use mica_fluent::{
    draw::*,
    layout::Track,
    prelude::{button, checkbox},
    uia::Kind,
    widget,
    window::Context,
};
use std::{collections::VecDeque, fmt::Write, path::PathBuf};

const PROFILE: &str = if cfg!(debug_assertions) {
    "debug"
} else {
    "release"
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tool {
    Renderer(PresentMode),
    Layers,
    Motion,
    Inspector,
    Export,
    Report(usize),
    Frame,
}

#[derive(Default)]
struct Samples {
    latest: Option<FrameReport>,
    times: VecDeque<(f64, f64)>,
}

impl Samples {
    fn push(&mut self, frame: &FrameReport) {
        if self.latest.as_ref().is_some_and(|f| {
            f.size != frame.size || f.dpi != frame.dpi || f.backend != frame.backend
        }) {
            self.times.clear();
        }
        if self.times.len() == SAMPLES_PER_CASE {
            self.times.pop_front();
        }
        self.times.push_back((
            frame.frame_time.as_secs_f64() * 1000.,
            frame.present_wait.as_secs_f64() * 1000.,
        ));
        self.latest = Some(frame.clone());
    }
    fn metrics(&self) -> [f64; 4] {
        let mut elapsed: Vec<_> = self.times.iter().map(|&(ms, _)| ms).collect();
        let mut waits: Vec<_> = self.times.iter().map(|&(_, wait)| wait).collect();
        let mut submits: Vec<_> = self.times.iter().map(|&(ms, wait)| ms - wait).collect();
        submits.sort_unstable_by(f64::total_cmp);
        elapsed.sort_unstable_by(f64::total_cmp);
        waits.sort_unstable_by(f64::total_cmp);
        let rank = |p: usize| (elapsed.len() * p).div_ceil(100usize) - 1;
        [
            elapsed[rank(50)],
            elapsed[rank(95)],
            waits[rank(50)],
            submits[rank(50)],
        ]
    }
    fn label(&self, name: &str) -> String {
        let Some(f) = &self.latest else {
            return format!("{name}    No window samples");
        };
        let [median, p95, wait, submit] = self.metrics();
        let wait = if f.actual == PresentMode::Composition {
            format!("  ·  CPU {submit:.2}  ·  Wait {wait:.2}")
        } else {
            String::new()
        };
        format!(
            "{name}    {} frames (ms)  ·  P50 {median:.2}  ·  P95 {p95:.2}{wait}",
            self.times.len()
        )
    }
}

#[derive(Default)]
pub(super) struct WindowSamples {
    options: Presentation,
    dc: Samples,
    composition: Samples,
    actual: PresentMode,
    status: String,
}

impl Performance {
    pub(crate) fn presented(&mut self, report: &FrameReport) {
        let w = &mut self.native;
        w.options.mode = report.requested;
        w.actual = report.actual;
        match report.actual {
            PresentMode::Composition => w.composition.push(report),
            _ => w.dc.push(report),
        }
    }

    pub(crate) fn configure(&mut self, c: &mut Context<Gallery>, tool: Tool) {
        if tool == Tool::Inspector {
            c.toggle_inspector();
            return;
        }
        if tool == Tool::Export {
            self.native.status = match self.export() {
                Ok(file) => format!("Saved {}", file.display()),
                Err(err) => format!("Export failed · {err}"),
            };
            return;
        }
        let native = &mut self.native;
        let options = &mut native.options;
        match tool {
            Tool::Renderer(mode) => options.mode = mode,
            Tool::Layers => {
                options.layer_budget = if options.layer_budget > 0 {
                    0
                } else {
                    Presentation::default().layer_budget
                }
            }
            Tool::Motion => options.compose_motion = !options.compose_motion,
            _ => return,
        }
        if !matches!(tool, Tool::Renderer(_)) {
            native.composition = Default::default();
            native.dc = Default::default();
        }
        native.status.clear();
        c.set_presentation(*options);
    }

    fn csv(&self) -> String {
        let mut output = String::from(
            "version,build,source,scenario,width_px,height_px,dpi,samples,p50_ms,p95_ms,present_wait_p50_ms,area_pct,rects,backend,adapter,layer_budget_bytes,compose_motion,layer_bytes,peak_layer_bytes,built,measured,arranged,projected,painted,visited,fallback,warmup,cpu_submit_p50_ms,gpu_ms,requested,frame_path,cached_commands\r\n",
        );
        let version = env!("CARGO_PKG_VERSION");
        for (scale, result) in SCALES.into_iter().zip(&self.reports) {
            for (case, m) in CASES.into_iter().zip(&result.rows) {
                let _ = writeln!(
                    output,
                    "{version},{PROFILE},offscreen,{},{},{},{},{SAMPLES_PER_CASE},{:.5},{:.5},,{:.3},,Software,,,,,,,,,,,,,{WARMUP},,,,,\r",
                    case.title(),
                    DIPS.0 * scale as i32 / 100,
                    DIPS.1 * scale as i32 / 100,
                    96 * scale / 100,
                    m.median_ms,
                    m.p95_ms,
                    m.area_pct
                );
            }
        }
        for sample in [&self.native.dc, &self.native.composition] {
            let Some(f) = &sample.latest else { continue };
            let [p50, p95, wait, submit] = sample.metrics();
            let wait = if f.actual == PresentMode::Composition {
                format!("{wait:.5}")
            } else {
                String::new()
            };
            let quote = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
            let area = 100. * f.dirty.area() as f64 / (f.size.0 as f64 * f.size.1 as f64);
            let w = f.work;
            let _ = writeln!(
                output,
                "{version},{PROFILE},window,{:?},{},{},{},{},{p50:.5},{p95:.5},{wait},{area:.3},{},{:?},{},{},{},{},{},{},{},{},{},{},{},{},0,{submit:.5},,{:?},{:?},{}\r",
                f.actual,
                f.size.0,
                f.size.1,
                f.dpi,
                sample.times.len(),
                f.dirty.rects().len(),
                f.backend,
                quote(&f.adapter),
                self.native.options.layer_budget,
                self.native.options.compose_motion,
                f.layers.bytes,
                f.layers.peak_bytes,
                w.built,
                w.measured,
                w.arranged,
                w.projected,
                w.painted,
                w.visited,
                quote(f.fallback.as_deref().unwrap_or("")),
                f.requested,
                w.path,
                w.cached_commands
            );
        }
        output
    }
    fn export(&self) -> std::io::Result<PathBuf> {
        use std::{fs, io::Write, time::SystemTime};
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let directory = base.join("FluentUiGallery");
        fs::create_dir_all(&directory)?;
        let stamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let path = directory.join(format!("performance-{stamp}.csv"));
        let mut out = fs::File::create_new(&path)?;
        out.write_all(self.csv().as_bytes())?;
        Ok(path)
    }
}

impl WindowSamples {
    pub(super) fn panel(&self, env: &crate::Env) -> View<'static> {
        let pal = env.pal;
        let text = pal.text_primary;
        let id = Action::BenchTool;
        let mode = |m| id(Tool::Renderer(m));
        let last = if self.actual == PresentMode::Composition {
            &self.composition
        } else {
            &self.dc
        };
        let heading = View::row(
            8.,
            [
                (
                    Track::flex(1.),
                    widget::caption("Window diagnostics", 18., text),
                ),
                (
                    Track::fixed(128.),
                    button("Inspector  F12").on_click(id(Tool::Inspector)),
                ),
                (
                    Track::fixed(120.),
                    button("Export CSV").on_click(id(Tool::Export)),
                ),
            ],
        )
        .sized(0., 32.);
        let background = View::visual(move |s, r| {
            let key = mica_fluent::Key("bench.card", 0);
            let mut version = 0u64;
            for c in [s.pal.surface_bg, s.pal.surface_border] {
                for channel in [c.r, c.g, c.b, c.a] {
                    version = version.rotate_left(7) ^ u64::from(channel.to_bits());
                }
            }
            let _ = cached_layer(s.rt, key, version, r, |rt, local| {
                draw_fluent_card(rt, local, 0., false, s.pal)
            });
        });
        let backend = View::row(
            6.,
            [
                (Track::flex(1.), widget::caption("Backend", 14., text)),
                (
                    Track::fixed(336.),
                    widget::segments(
                        [
                            ("Auto", mode(PresentMode::Auto)),
                            ("DC", mode(PresentMode::Dc)),
                            ("Composition", mode(PresentMode::Composition)),
                        ],
                        mode(self.options.mode),
                    ),
                ),
            ],
        )
        .sized(0., 32.);
        let options = View::row(
            4.,
            [
                (
                    Track::fixed(168.),
                    checkbox("Layer cache")
                        .checked(self.options.layer_budget > 0)
                        .on_change(id(Tool::Layers)),
                ),
                (
                    Track::flex(1.),
                    checkbox("Compositor animation")
                        .checked(self.options.compose_motion)
                        .on_change(id(Tool::Motion)),
                ),
            ],
        )
        .sized(0., 32.);
        let mut labels = vec![self.dc.label("DC"), self.composition.label("DXGI")];
        let frame = if let Some(f) = &last.latest {
            let s = f.work;
            labels.push(format!(
                "{:?} · {:?}   {} × {} px at {} DPI    {}",
                f.actual, f.backend, f.size.0, f.size.1, f.dpi, f.adapter
            ));
            labels.push(format!(
                "Built {}   Measured {}   Arranged {}   Visited {}",
                s.built, s.measured, s.arranged, s.visited
            ));
            labels.push(format!(
                "Projected {}   Painted {}   Dirty {} rects · {} px²",
                s.projected,
                s.painted,
                f.dirty.rects().len(),
                f.dirty.area()
            ));
            labels.push(format!(
                "Layers   {} hits   {} redraws   {} direct   {} budget / {} reset   {} KiB",
                f.layers.hits,
                f.layers.misses,
                f.layers.bypasses,
                f.layers.budget_evictions,
                f.layers.evictions - f.layers.budget_evictions,
                f.layers.bytes / 1024
            ));
            labels.push(f.fallback.clone().unwrap_or_else(|| {
                "Elapsed time includes presentation. GPU time unavailable.".into()
            }));
            let summary = format!(
                "Frame   {:?}   ·   {} cached commands",
                s.path, s.cached_commands
            );
            widget::caption(summary.clone(), 13., pal.text_secondary)
                .passive(id(Tool::Frame), summary, Kind::Label)
                .sized(0., 24.)
        } else {
            View::empty()
        };
        let metrics = labels.into_iter().enumerate().map(|(i, label)| {
            widget::caption(
                label.clone(),
                13.,
                if i < 2 { text } else { pal.text_secondary },
            )
            .passive(id(Tool::Report(i)), label, Kind::Label)
            .sized(0., 24.)
        });
        let status = if self.status.is_empty() {
            "Window data shows the latest 101 samples per backend."
        } else {
            &self.status
        };
        let body = View::stack(
            10.,
            [
                backend,
                options,
                View::stack(4., metrics.chain([frame])),
                widget::caption(status.to_owned(), 12., pal.text_secondary)
                    .passive(id(Tool::Report(7)), status, Kind::Label)
                    .sized(0., 28.),
            ],
        )
        .inset([16., 12., 16., 16.]);
        View::stack(12., [heading, View::overlay([background, body])])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn csv_separates_controlled_cases_from_real_window_timings() {
        let mut performance = Performance::default();
        performance.reports[0].rows.push(super::super::Measurement {
            median_ms: 1.,
            p95_ms: 2.,
            area_pct: 100.,
        });
        performance.presented(&FrameReport {
            requested: PresentMode::Auto,
            actual: PresentMode::Dc,
            backend: RenderBackend::Software,
            adapter: "Test adapter".into(),
            fallback: None,
            dirty: Default::default(),
            present_wait: Default::default(),
            frame_time: std::time::Duration::from_millis(2),
            layers: Default::default(),
            work: mica_fluent::FrameStats {
                path: mica_fluent::runtime::FramePath::Replay,
                cached_commands: 23,
                ..Default::default()
            },
            dpi: 96,
            size: (960, 600),
        });
        let csv = performance.csv();
        let mut rows = csv.lines();
        let header = rows.next().unwrap();
        assert!(header.ends_with("frame_path,cached_commands"));
        let headers = header.split(',').count();
        let row = rows.next().unwrap();
        assert!(row.contains("offscreen,Scroll · full,960,600,96,101"));
        assert_eq!(row.split(',').count(), headers);
        let row = rows.next().unwrap();
        assert!(row.contains("window,Dc,960,600,96,1"));
        assert!(row.ends_with("Auto,Replay,23"));
        assert_eq!(row.split(',').count(), headers);
        assert!(rows.next().is_none());
    }
}
