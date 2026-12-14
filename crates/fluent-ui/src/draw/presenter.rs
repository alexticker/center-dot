//! Window presentation policy, statistics and bounded recovery.
use super::{
    D2dCanvas, DamageSet, RenderBackend, canvas::Recovery, composition::Composition,
    layers::LayerStats,
};
use std::time::{Duration, Instant};
use windows::Win32::{
    Foundation::HWND,
    Graphics::{
        Direct2D::{Common::D2D1_COLOR_F, ID2D1RenderTarget, ID2D1StrokeStyle},
        DirectWrite::IDWriteFactory,
        Gdi::HDC,
    },
};
#[cfg(test)]
mod tests;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum PresentMode {
    /// Keep DC as the baseline until a target has demonstrated a repeatable win.
    #[default]
    Auto,
    Dc,
    Composition,
}

/// A per-window choice. A zero byte budget bypasses raster caching, and
/// composition animation can be disabled independently of the device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Presentation {
    pub mode: PresentMode,
    pub layer_budget: usize,
    pub compose_motion: bool,
}
impl Default for Presentation {
    fn default() -> Self {
        Self {
            mode: PresentMode::Auto,
            layer_budget: 16 * 1024 * 1024,
            compose_motion: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct FrameReport {
    pub requested: PresentMode,
    pub actual: PresentMode,
    pub backend: RenderBackend,
    pub adapter: String,
    pub fallback: Option<String>,
    pub dirty: DamageSet,
    /// Wall-clock duration of Present1 and Commit, not GPU execution time.
    pub present_wait: Duration,
    /// CPU elapsed time including any wait for presentation.
    pub frame_time: Duration,
    pub layers: LayerStats,
    pub work: crate::FrameStats,
    pub dpi: u32,
    pub size: (i32, i32),
}

impl FrameReport {
    fn new(backend: RenderBackend) -> Self {
        Self {
            requested: PresentMode::Auto,
            actual: PresentMode::Dc,
            backend,
            adapter: String::new(),
            fallback: None,
            dirty: Default::default(),
            present_wait: Duration::ZERO,
            frame_time: Duration::ZERO,
            layers: Default::default(),
            work: Default::default(),
            dpi: 96,
            size: (0, 0),
        }
    }
}

/// The HDC must come from BeginPaint for the same client. A None HWND pins
/// an auxiliary surface (e.g. a tray popup) to DC without disturbing the
/// main window's composition target.
#[derive(Clone, Copy)]
pub struct WindowTarget {
    pub hwnd: Option<HWND>,
    pub dc: HDC,
    pub size: (i32, i32),
    pub dpi: u32,
    pub background: Option<D2D1_COLOR_F>,
}

pub(super) struct Presenter {
    composition: Option<Composition>,
    report: FrameReport,
}

impl Presenter {
    pub fn new(backend: RenderBackend) -> Self {
        Self {
            composition: None,
            report: FrameReport::new(backend),
        }
    }
    pub(super) fn detach(&mut self) {
        self.composition = None;
    }
}

impl D2dCanvas {
    pub fn report(&self) -> &FrameReport {
        &self.presenter.report
    }
    pub fn record_work(&mut self, work: crate::FrameStats) {
        self.presenter.report.work = work;
    }

    pub fn configure(&mut self, options: Presentation) {
        if options.mode != self.report().requested || self.report().fallback.is_some() {
            self.set_present_mode(options.mode);
        }
        self.set_layer_budget(options.layer_budget);
        self.cache.layers.compose_motion = options.compose_motion;
    }

    /// Choose a path for subsequent native frames. On failure the report
    /// retains the reason and the canvas stays on DC until explicitly reset.
    pub fn set_present_mode(&mut self, mode: PresentMode) {
        self.presenter.detach();
        self.cache.clear_target();
        let report = &mut self.presenter.report;
        report.requested = mode;
        report.actual = PresentMode::Dc;
        report.fallback = None;
        report.adapter.clear();
    }

    pub fn set_layer_budget(&mut self, bytes: usize) {
        self.cache.layers.set_budget(bytes);
    }

    pub fn render_window<F>(&mut self, mut target: WindowTarget, dirty: DamageSet, draw: F) -> bool
    where
        F: FnOnce(&ID2D1RenderTarget, &IDWriteFactory, &ID2D1StrokeStyle, f32, f32, DamageSet),
    {
        let start = Instant::now();
        target.dpi = target.dpi.max(1);
        let dirty = dirty.clipped(target.size);
        if dirty.rects().is_empty() || target.dc.is_invalid() {
            return false;
        }
        self.take_recovery_redraw();
        let report = &mut self.presenter.report;
        report.present_wait = Duration::ZERO;
        report.dirty = dirty;
        report.dpi = target.dpi;
        report.size = target.size;
        report.work = Default::default();
        let mut draw = Some(draw);
        if let Some(hwnd) = target.hwnd
            && report.requested == PresentMode::Composition
            && report.fallback.is_none()
        {
            let active = &mut self.presenter.composition;
            if active.as_ref().is_some_and(|c| c.hwnd != hwnd) {
                *active = None;
                self.cache.clear_target();
            }
            if active.is_none() {
                match Composition::new(&self.factory, hwnd, target.size) {
                    Ok(c) => {
                        report.adapter.clone_from(&c.name);
                        *active = Some(c);
                    }
                    Err(error) => report.fallback = Some(format!("Composition setup: {error}")),
                }
            }
            if let Some(c) = active {
                report.actual = PresentMode::Composition;
                report.backend = RenderBackend::Hardware;
                let result = c.present(
                    target,
                    report,
                    &mut self.cache,
                    &self.dwrite,
                    &self.round_stroke,
                    draw.take().unwrap(),
                );
                report.layers = self.cache.layers.stats;
                report.frame_time = start.elapsed();
                if let Err(error) = result {
                    self.cache.layers.capture = false;
                    report.fallback = Some(format!("Composition frame: {error}"));
                    *active = None;
                    self.cache.clear_target();
                    // The application may already have executed its view.
                    // Request one new WM_PAINT rather than entering it twice.
                    if matches!(self.recovery, Recovery::Ready) {
                        self.recovery = Recovery::Redraw;
                    }
                    return false;
                }
                self.recovery = Recovery::Ready;
                return true;
            }
        }
        let presented = self.render_regions(
            target.dc,
            target.size,
            target.dpi,
            target.background,
            dirty,
            |rt, dw, stroke, w, h| draw.unwrap()(rt, dw, stroke, w, h, dirty),
        );
        if target.hwnd.is_some() {
            let backend = self.backend();
            let report = &mut self.presenter.report;
            report.actual = PresentMode::Dc;
            report.backend = backend;
            report.frame_time = start.elapsed();
            report.layers = self.cache.layers.stats;
        }
        presented
    }
}
