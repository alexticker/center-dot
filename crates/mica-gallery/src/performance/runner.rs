//! The UI and the opt-in benchmark use exactly the same Gallery paint path.
//! Keep all native drawing resources on the measuring thread.
use super::super::{
    Action, Gallery, Page,
    samples::{Command, SAMPLES},
};
use mica_core::{
    WindowRuntime, draw::D2dCanvas, draw::DamageSet, draw::rect_f, rgb, theme::ThemePalette,
    window::Application, window::Event,
};
use mica_fluent::prelude::button;
use std::{
    cell::Cell,
    rc::Rc,
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};
use windows::Win32::{
    Foundation::RECT,
    Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
        DeleteDC, DeleteObject, GdiFlush, HBITMAP, HDC, HGDIOBJ, SelectObject,
    },
};

pub(super) const SAMPLES_PER_CASE: usize = 101;
pub(super) const WARMUP: usize = 8;
pub(super) const SCALES: [u32; 3] = [100, 150, 225];
pub(super) const DIPS: (i32, i32) = (960, 600);
pub(super) type Outcome<T> = Result<T, &'static str>;

#[derive(Clone, Copy, Debug)]
pub(super) enum Case {
    Directory { partial: bool },
    Settings,
    Clicks { partial: bool },
    Selection { partial: bool },
    Corners { partial: bool },
}

pub(super) const CASES: [Case; 9] = [
    Case::Directory { partial: false },
    Case::Directory { partial: true },
    Case::Settings,
    Case::Clicks { partial: false },
    Case::Clicks { partial: true },
    Case::Selection { partial: false },
    Case::Selection { partial: true },
    Case::Corners { partial: false },
    Case::Corners { partial: true },
];

impl Case {
    pub(super) fn title(self) -> &'static str {
        match self {
            Self::Directory { partial: false } => "Scroll · full",
            Self::Directory { partial: true } => "Scroll · pane",
            Self::Settings => "Settings · full",
            Self::Clicks { partial: false } => "Counter · full",
            Self::Clicks { partial: true } => "Counter · local",
            Self::Selection { partial: false } => "CheckBox · full",
            Self::Selection { partial: true } => "CheckBox · local",
            Self::Corners { partial: false } => "Corners · full",
            Self::Corners { partial: true } => "Corners · two",
        }
    }
    fn page(self) -> Outcome<Page> {
        let title = match self {
            Self::Directory { .. } => return Ok(Page::All),
            Self::Settings | Self::Corners { .. } => return Ok(Page::Settings),
            Self::Clicks { .. } => "Button",
            Self::Selection { .. } => "CheckBox",
        };
        SAMPLES
            .iter()
            .position(|s| s.title == title)
            .map(Page::Details)
            .ok_or("Sample missing from catalog")
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Measurement {
    pub median_ms: f64,
    pub p95_ms: f64,
    pub area_pct: f64,
}

fn summarize(times: &mut [f64], area_pct: f64) -> Measurement {
    times.sort_unstable_by(f64::total_cmp);
    let percentile = |p: usize| times[(times.len() * p).div_ceil(100) - 1];
    Measurement {
        median_ms: percentile(50),
        p95_ms: percentile(95),
        area_pct,
    }
}

/// A top-down 32-bit DIB. No user window, profile, desktop DC or clipboard.
struct Target {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    #[cfg(test)]
    pixels: *mut std::ffi::c_void,
}

impl Target {
    fn new(size: (i32, i32)) -> Outcome<Self> {
        let mut pixels = std::ptr::null_mut();
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size.0,
                biHeight: -size.1,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() {
                return Err("Memory DC unavailable");
            }
            let Ok(bitmap) =
                CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut pixels, None, 0)
            else {
                let _ = DeleteDC(dc);
                return Err("Bitmap allocation failed");
            };
            let old = SelectObject(dc, bitmap.into());
            if old.is_invalid() {
                let _ = DeleteObject(bitmap.into());
                let _ = DeleteDC(dc);
                return Err("Bitmap selection failed");
            }
            Ok(Self {
                dc,
                bitmap,
                old,
                #[cfg(test)]
                pixels,
            })
        }
    }
}

impl Drop for Target {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

struct Fixture {
    canvas: D2dCanvas,
    target: Target,
    input: WindowRuntime<Action, Page>,
    gallery: Gallery,
    palette: ThemePalette,
    dpi: u32,
    client: RECT,
    pending: Rc<Cell<Option<DamageSet>>>,
    corners: Option<bool>,
}

impl Fixture {
    fn new(case: Case, scale: u32) -> Outcome<Self> {
        let mut fixture = Self::scene(case.page()?, DIPS, scale, false)?;
        if matches!(case, Case::Corners { .. }) {
            fixture.corners = Some(false);
            fixture.draw(fixture.client, 0.)?;
        }
        Ok(fixture)
    }

    fn scene(page: Page, dimensions: (i32, i32), scale: u32, dark: bool) -> Outcome<Self> {
        let size = (
            dimensions.0 * scale as i32 / 100,
            dimensions.1 * scale as i32 / 100,
        );
        let client = RECT {
            right: size.0,
            bottom: size.1,
            ..Default::default()
        };
        let input = WindowRuntime::default();
        let pending = Rc::new(Cell::new(None::<DamageSet>));
        input.set_damage_waker({
            let pending = pending.clone();
            move |areas| {
                let mut next = pending.take().unwrap_or_default();
                next.extend(areas.unwrap_or_else(|| client.into()));
                pending.set(Some(next))
            }
        });
        let mut gallery = Gallery {
            page,
            ..Default::default()
        };
        gallery.refresh();
        let mut f = Self {
            canvas: D2dCanvas::new().map_err(|_| "Direct2D unavailable")?,
            target: Target::new(size)?,
            input,
            gallery,
            palette: mica_fluent::theme::standard(
                dark,
                rgb(if dark { 0x60cdff } else { 0x005fb8 }),
            ),
            dpi: 96 * scale / 100,
            client,
            pending,
            corners: None,
        };
        // Mount the actual demo, create bindings and establish their paint bounds.
        f.draw(client, 0.)?;
        Ok(f)
    }

    fn draw(&mut self, dirty: impl Into<DamageSet>, scroll: f32) -> Outcome<()> {
        let dirty = dirty.into();
        let presented = self.canvas.render_regions(
            self.target.dc,
            (self.client.right, self.client.bottom),
            self.dpi,
            Some(self.palette.window_bg),
            dirty,
            |rt, dw, _, width, height| {
                self.input.begin_offscreen_regions(false, self.dpi, dirty);
                mica_core::Frame::new(
                    mica_core::Surface {
                        rt,
                        dw,
                        pal: &self.palette,
                    },
                    &mut self.input,
                    width,
                    height,
                    self.dpi as f32 / 96.,
                )
                .show(scroll, Gallery::fixed, |env| {
                    use super::View;
                    if let Some(value) = self.corners {
                        let [a, b] = corners();
                        View::overlay([
                            button("Top").accent_if(value).on_click(Action::Add).at(a),
                            button("Bottom")
                                .accent_if(!value)
                                .on_click(Action::Clear)
                                .at(b),
                        ])
                    } else {
                        self.gallery.view(env)
                    }
                });
            },
        );
        if !presented || !unsafe { GdiFlush() }.as_bool() {
            return Err("Frame presentation failed");
        }
        Ok(())
    }

    fn frame(&mut self, case: Case, index: usize) -> Outcome<f64> {
        let even = index.is_multiple_of(2);
        let mut scroll = 0.;
        let region = match case {
            Case::Directory { partial } => {
                if even {
                    scroll = 48.;
                }
                let pane = self
                    .gallery
                    .scroll_bounds(DIPS.0 as f32, DIPS.1 as f32)
                    .ok_or("Missing scroll area")?;
                self.pending.take();
                self.input.invalidate(pane);
                let region = self.pending.take().ok_or("Missing scroll invalidation")?;
                if partial { region } else { self.client.into() }
            }
            Case::Settings => self.client.into(),
            Case::Corners { partial } => {
                self.corners = Some(even);
                self.pending.take();
                for area in corners() {
                    self.input.invalidate(area);
                }
                let regions = self.pending.take().ok_or("Both buttons must invalidate")?;
                if regions.rects().len() != 2 {
                    return Err("Distant button invalidations merged");
                }
                if partial { regions } else { self.client.into() }
            }
            Case::Clicks { partial } | Case::Selection { partial } => {
                let command = if matches!(case, Case::Selection { .. }) {
                    Command::Part(0)
                } else if even {
                    Command::Add
                } else {
                    Command::Reset
                };
                self.pending.take();
                let graph = self.input.reactive().clone();
                graph.batch(|| {
                    self.gallery
                        .demo
                        .event(Event::Activate(Action::Demo(command)))
                });
                // Both paths perform the same mutation. Only the paint region varies.
                let r = self
                    .pending
                    .take()
                    .ok_or("Binding did not invalidate the sample")?;
                if partial {
                    if r.rects() == [self.client] {
                        return Err("Expected a local update");
                    }
                    r
                } else {
                    self.client.into()
                }
            }
        };
        self.draw(region, scroll)?;
        let area: u64 = region
            .rects()
            .iter()
            .map(|r| {
                let width = (r.right.min(self.client.right) - r.left.max(0)).max(0);
                let height = (r.bottom.min(self.client.bottom) - r.top.max(0)).max(0);
                width as u64 * height as u64
            })
            .sum();
        Ok(100. * area as f64 / (self.client.right * self.client.bottom) as f64)
    }

    #[cfg(test)]
    fn snapshot(&self) -> Vec<u32> {
        // draw flushed GDI. Copy exactly this top-down DIB's initialized pixels.
        let len = (self.client.right * self.client.bottom) as usize;
        unsafe { std::slice::from_raw_parts(self.target.pixels.cast::<u32>(), len).to_vec() }
    }
}

fn corners() -> [mica_core::element::Rect; 2] {
    [
        rect_f(20., 20., 80., 32.),
        rect_f(DIPS.0 as f32 - 100., DIPS.1 as f32 - 52., 80., 32.),
    ]
}

pub(super) fn measure(case: Case, scale: u32, stop: &AtomicBool) -> Outcome<Measurement> {
    let mut fixture = Fixture::new(case, scale)?;
    let mut times = [0.; SAMPLES_PER_CASE];
    let mut area = 0.;
    for i in 0..WARMUP + SAMPLES_PER_CASE {
        if stop.load(Ordering::Relaxed) {
            return Err("Cancelled");
        }
        let start = Instant::now();
        let coverage = fixture.frame(case, i)?;
        let ms = start.elapsed().as_secs_f64() * 1000.;
        if i >= WARMUP {
            times[i - WARMUP] = ms;
            area += coverage;
        }
    }
    Ok(summarize(&mut times, area / SAMPLES_PER_CASE as f64))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "write offscreen BMP fixtures to GALLERY_PREVIEWS"]
    fn gallery_previews() {
        let folder =
            std::path::PathBuf::from(std::env::var_os("GALLERY_PREVIEWS").unwrap_or_else(|| {
                std::env::temp_dir()
                    .join("mica-gallery-previews")
                    .into_os_string()
            }));
        std::fs::create_dir_all(&folder).unwrap();
        for (name, page, size, dark) in [
            ("home", Page::Home, (1220, 780), false),
            ("compact", Page::Home, (780, 518), true),
            ("all", Page::All, (1220, 780), false),
            ("list", Page::All, (960, 600), true),
            ("night", Page::Home, (1220, 780), true),
            ("narrow", Page::Home, (780, 518), false),
            ("commands", Page::Details(27), (960, 600), true),
            ("detail", Page::Details(0), (1220, 780), false),
            ("perf", Page::Performance, (1220, 780), false),
        ] {
            let mut f = Fixture::scene(page, size, 100, dark).unwrap();
            match name {
                "list" => f.gallery.list_mode = true,
                "narrow" => f.gallery.expanded = Some(true),
                "perf" if !cfg!(debug_assertions) => {
                    let reports = &mut f.gallery.performance.reports;
                    for case in CASES {
                        reports[0]
                            .rows
                            .push(measure(case, 100, &AtomicBool::new(false)).unwrap());
                    }
                }
                _ => (),
            }
            f.draw(f.client, 0.).unwrap();
            // A top-down 32-bit BI_RGB bitmap has the same layout as the
            // memory DC. The inactive desktop and the user's profile are untouched.
            let (width, height) = size;
            let mut bytes = Vec::with_capacity((width * height * 4) as usize + 54);
            bytes.extend_from_slice(b"BM");
            for field in [
                54 + width * height * 4,
                0,
                54,
                40,
                width,
                -height,
                1 | (32 << 16),
                0,
                0,
                0,
                0,
                0,
                0,
            ] {
                bytes.extend_from_slice(&field.to_le_bytes());
            }
            for pixel in f.snapshot() {
                bytes.extend_from_slice(&(pixel | 0xff000000).to_le_bytes());
            }
            std::fs::write(folder.join(format!("{name}.bmp")), bytes).unwrap();
        }
    }

    #[test]
    fn home_tabs_and_layout_choices_have_independent_arrow_navigation() {
        use mica_core::Pointer;
        let mut f = Fixture::scene(Page::Home, (780, 518), 100, true).unwrap();
        f.input.focus_action(Action::Featured);
        assert_eq!(
            f.input.navigation_key(39),
            Some(Pointer::Activate(Action::HomeTab(false)))
        );
        assert_eq!(
            f.input.navigation_key(37),
            Some(Pointer::Activate(Action::HomeTab(true)))
        );
        f.input.focus_action(Action::ListMode(false));
        assert_eq!(
            f.input.navigation_key(39),
            Some(Pointer::Activate(Action::ListMode(true)))
        );
        let grid = f.snapshot();
        f.gallery.list_mode = true;
        f.draw(f.client, 0.).unwrap();
        assert!(grid != f.snapshot());
        assert_eq!(f.input.focus, Some(Action::ListMode(false)));
    }

    #[test]
    fn narrow_and_dark_directories_repaint_the_same_pixels_after_a_local_update() {
        for (scale, dark, list) in [(100, true, false), (150, false, true), (225, false, false)] {
            let mut f = Fixture::scene(Page::Home, (780, 518), scale, dark).unwrap();
            f.gallery.list_mode = list;
            f.gallery.expanded = Some(true);
            f.draw(f.client, 0.).unwrap();
            let expected = f.snapshot();
            // The tile cuts through the illustration, tabs, title and card text.
            let dirty = RECT {
                left: 276 * scale as i32 / 100,
                top: 120 * scale as i32 / 100,
                right: 730 * scale as i32 / 100,
                bottom: 458 * scale as i32 / 100,
            };
            f.draw(dirty, 0.).unwrap();
            let actual = f.snapshot();
            assert!(
                actual == expected,
                "scale {scale} list {list}, first difference at pixel {:?}",
                actual.iter().zip(&expected).position(|(a, b)| a != b)
            );
        }
    }

    #[test]
    fn every_example_fits_between_the_heading_and_its_source_disclosure() {
        // Force the navigation pane open at the minimum supported width.
        let mut f = Fixture::scene(Page::Details(0), (780, 800), 100, false).unwrap();
        f.gallery.expanded = Some(true);
        for (index, sample) in SAMPLES.iter().enumerate() {
            f.gallery.page = Page::Details(index);
            f.draw(f.client, 0.).unwrap();
            // A virtualized row can be realized beyond the viewport. Validate
            // its clipped hit target, the same one the user can interact with.
            let hits: Vec<_> = (0..)
                .map_while(|i| f.input.node_at(i))
                .filter_map(|node| f.input.node_anchor(node))
                .collect();
            let source = hits
                .iter()
                .find(|h| h.action == Action::Demo(Command::Source))
                .unwrap()
                .area;
            assert!(
                source.left >= 258. && source.right <= 760. && source.bottom < 800.,
                "{} source: {source:?}",
                sample.title
            );
            let mut controls = 0;
            for h in hits {
                match h.action {
                    Action::Demo(Command::Source | Command::Description) => continue,
                    Action::Demo(_) => controls += 1,
                    _ => continue,
                }
                let r = h.area;
                assert!(
                    r.left >= 258.
                        && r.right <= 760.
                        && r.top >= 184.
                        && r.bottom <= source.top
                        && r.left < r.right
                        && r.top < r.bottom,
                    "{} {:?}: {r:?}, source {source:?}",
                    sample.title,
                    h.action
                );
            }
            assert!(controls > 0, "{}", sample.title);
        }
    }

    #[test]
    fn virtual_collections_follow_the_measured_tree_when_navigating_to_end() {
        use crate::components::Command::{OpenFolder, OpenGrid, OpenList, Row, Tile};
        let mut f = Fixture::scene(Page::More, (780, 518), 100, false).unwrap();
        let height = 518. - crate::shell::TOP;
        for (open, first, last) in [(OpenList, Row(0), Row(999)), (OpenGrid, Tile(0), Tile(999))] {
            f.gallery.components.handle(open);
            let mut expanded_top = f32::INFINITY;
            for collapsed in [false, true] {
                if collapsed {
                    f.gallery.components.handle(OpenFolder);
                }
                f.draw(f.client, 0.).unwrap();
                let slot = f.gallery.components.viewport.get();
                assert!(slot.0 < expanded_top);
                expanded_top = slot.0;
                let (next, offset) = first.move_focus(35, 0., height, slot).unwrap();
                assert_eq!(next, last);
                f.draw(f.client, offset).unwrap();
                let hit = (0..)
                    .map_while(|i| f.input.get(i))
                    .find(|h| h.action == Action::Extra(last))
                    .expect("End realizes the final item");
                assert!(
                    hit.area.top >= crate::shell::TOP && hit.area.bottom <= 518.,
                    "{last:?} {:?}",
                    hit.area
                );
                let (next, offset) = last.move_focus(36, offset, height, slot).unwrap();
                assert_eq!(next, first);
                assert_eq!(offset, slot.0);
            }
            f.gallery.components.handle(OpenFolder);
        }
    }

    #[test]
    fn percentiles_use_nearest_rank() {
        let mut times: Vec<_> = (1..=101).rev().map(f64::from).collect();
        let report = summarize(&mut times, 10.);
        assert_eq!((report.median_ms, report.p95_ms), (51., 96.));
    }

    #[test]
    fn gallery_updates_match_full_rendering_in_both_directions() {
        for case in [
            Case::Directory { partial: true },
            Case::Clicks { partial: true },
            Case::Selection { partial: true },
            Case::Corners { partial: true },
        ] {
            let mut f = Fixture::new(case, 150).unwrap();
            for i in 0..2 {
                let before = f.snapshot();
                let area = f.frame(case, i).unwrap();
                assert!((0.01..80.).contains(&area));
                if matches!(case, Case::Clicks { .. } | Case::Selection { .. }) {
                    let stats = f.input.frame_stats();
                    assert_eq!(
                        stats.path,
                        mica_core::runtime::FramePath::Replay,
                        "{case:?} {stats:?}"
                    );
                    assert_eq!((stats.built, stats.arranged), (0, 0));
                    assert!(stats.cached_commands > 0);
                }
                let local = f.snapshot();
                assert_ne!(before.iter().zip(&local).filter(|(a, b)| a != b).count(), 0);
                let offset = if i == 0 && matches!(case, Case::Directory { .. }) {
                    48.
                } else {
                    0.
                };
                f.draw(f.client, offset).unwrap();
                let full = f.snapshot();
                assert!(
                    local == full,
                    "{case:?} differs at pixel {:?}",
                    local.iter().zip(full).position(|(a, b)| *a != b)
                );
            }
        }
    }

    #[test]
    #[ignore = "local Gallery performance measurement"]
    fn gallery_frame_cost() {
        println!(
            "Gallery {}x{} DIP, {} warm-up, {} measured, opaque software D2D",
            DIPS.0, DIPS.1, WARMUP, SAMPLES_PER_CASE
        );
        for scale in SCALES {
            for case in CASES {
                let m = measure(case, scale, &AtomicBool::new(false)).unwrap();
                println!(
                    "{scale:>3}%  {:<21} median {:8.3} ms   p95 {:8.3} ms   area {:6.2}%",
                    case.title(),
                    m.median_ms,
                    m.p95_ms,
                    m.area_pct
                );
            }
        }
    }
}
