use super::*;
use crate::{
    draw::{
        cached_layer, compose_accent, composition::Fault, fill_rect, fill_rounded_rect, rect_f,
    },
    rgb,
};
use std::{fs::OpenOptions, io::Write};
use windows::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::*,
};
use windows_core::{Result, w};

fn log(s: impl AsRef<str>) {
    if let Some(path) = std::env::var_os("FLUENT_UI_NATIVE_REPORT") {
        let mut report = OpenOptions::new().append(true).open(path).unwrap();
        writeln!(report, "{}", s.as_ref()).unwrap();
    } else {
        println!("{}", s.as_ref());
    }
}
const SIZE: (i32, i32) = (640, 600);
fn whole() -> DamageSet {
    RECT {
        right: SIZE.0,
        bottom: SIZE.1,
        ..Default::default()
    }
    .into()
}
fn corners() -> DamageSet {
    let mut areas = DamageSet::from(RECT {
        left: 14,
        top: 14,
        right: 106,
        bottom: 58,
    });
    areas.insert(RECT {
        left: 534,
        top: 542,
        right: 626,
        bottom: 586,
    });
    areas
}

struct Window(HWND);
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}
impl Window {
    fn new() -> Result<Self> {
        unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                w!("STATIC"),
                None,
                WS_POPUP | WS_VISIBLE,
                48,
                48,
                SIZE.0,
                SIZE.1,
                None,
                None,
                None,
                None,
            )?;
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            Ok(Self(hwnd))
        }
    }
    fn frame(&self, canvas: &mut D2dCanvas, areas: DamageSet, n: usize, dpi: u32) -> bool {
        let h = self.0;
        let mut paint = PAINTSTRUCT::default();
        let (dc, dirty) = unsafe {
            let _ = ValidateRect(Some(h), None);
            for rect in areas.rects() {
                let _ = InvalidateRect(Some(h), Some(rect), false);
            }
            let pending = DamageSet::pending(h);
            let dc = BeginPaint(h, &mut paint);
            (dc, pending.validated(paint.rcPaint))
        };
        let mut rect = RECT::default();
        unsafe {
            GetClientRect(h, &mut rect).unwrap();
        }
        let target = WindowTarget {
            hwnd: Some(h),
            dc,
            size: (rect.right, rect.bottom),
            dpi,
            background: Some(rgb(0x242731)),
        };
        let mut calls = 0;
        let result = canvas.render_window(target, dirty, |rt, _, _, _, _, _| {
            calls += 1;
            let color = if n.is_multiple_of(2) {
                rgb(0x347ac9)
            } else {
                rgb(0x7198aa)
            };
            fill_rect(rt, rect_f(20., 20., 80., 32.), color);
            let revision = (n & 2) as u64;
            cached_layer(
                rt,
                "native",
                revision,
                rect_f(540., 548., 80., 32.),
                |rt, area| {
                    fill_rounded_rect(
                        rt,
                        area,
                        4.,
                        if revision == 0 {
                            rgb(0x617fd2)
                        } else {
                            rgb(0x127789)
                        },
                    );
                },
            )
            .unwrap();
            let indicator = rect_f(16., 20. + (n % 2) as f32 * 12., 3., 16.);
            if !compose_accent(rt, indicator, rgb(0xffffff), true) {
                fill_rounded_rect(rt, indicator, 1.5, rgb(0xffffff));
            }
        });
        unsafe {
            let _ = EndPaint(h, &paint);
        }
        assert_eq!(
            calls,
            1,
            "dirty={dirty:?}, requested={areas:?}, dc={dc:?}, report={:?}",
            canvas.report()
        );
        result
    }
}

#[test]
#[ignore = "native present and fault injection, run on the isolated desktop"]
fn native_window_presentation_cost_and_recovery() -> Result<()> {
    if std::env::var_os("FLUENT_UI_NATIVE_REPORT").is_none() {
        return Ok(());
    }
    log(format!(
        "Native {} 640x600 96 dpi, warmup 4 + 31 samples; GPU timestamps unavailable",
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        }
    ));
    let window = Window::new()?;
    let mut canvas = D2dCanvas::for_window()?;
    for mode in [PresentMode::Dc, PresentMode::Composition] {
        log(format!("Attempting {mode:?}"));
        canvas.set_present_mode(mode);
        let ok = window.frame(&mut canvas, whole(), 0, 96);
        if let Some(error) = &canvas.report().fallback {
            log(format!("{mode:?} unavailable: {error}"));
            assert_eq!(mode, PresentMode::Composition);
            assert!(ok, "Composition initialized but the first frame failed");
            assert_eq!(canvas.report().actual, PresentMode::Dc);
            continue;
        }
        assert!(ok);
        assert_eq!(canvas.report().actual, mode);
        if mode == PresentMode::Composition {
            canvas.presenter.composition.as_mut().unwrap().readback = Some(Vec::new());
            let snapshot = |c: &D2dCanvas| {
                c.presenter
                    .composition
                    .as_ref()
                    .unwrap()
                    .readback
                    .clone()
                    .unwrap()
            };
            let reference: Vec<_> = (0..4)
                .map(|n| {
                    assert!(window.frame(&mut canvas, whole(), n, 96));
                    snapshot(&canvas)
                })
                .collect();
            assert_ne!(
                reference[0]
                    .iter()
                    .zip(&reference[1])
                    .filter(|(a, b)| a != b)
                    .count(),
                0
            );
            assert!(window.frame(&mut canvas, whole(), 0, 96));
            let mut previous = 0;
            for i in [1, 3, 2, 0, 3, 0, 1, 3] {
                let area = match i ^ previous {
                    1 => corners().rects()[0].into(),
                    2 => corners().rects()[1].into(),
                    _ => corners(),
                };
                assert!(window.frame(&mut canvas, area, i, 96));
                assert_eq!(canvas.report().dirty.area(), area.area());
                let partial = snapshot(&canvas);
                let full = &reference[i];
                assert!(
                    *full == partial,
                    "GPU frame {i} first differs at byte {:?}",
                    full.iter().zip(partial).position(|(a, b)| *a != b)
                );
                previous = i;
            }
            canvas.presenter.composition.as_mut().unwrap().readback = None;
            for dpi in [144, 96] {
                assert!(window.frame(&mut canvas, corners(), 0, dpi));
                assert_eq!(canvas.report().dirty, whole());
            }
            for (w, h) in [(636, 596), SIZE] {
                unsafe {
                    SetWindowPos(
                        window.0,
                        None,
                        0,
                        0,
                        w,
                        h,
                        SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOZORDER,
                    )?;
                }
                assert!(window.frame(&mut canvas, corners(), 0, 96));
                assert_eq!(canvas.report().dirty.area(), (w * h) as u64);
            }
        }
        for round in 1..=3 {
            for (cached, motion) in [(false, false), (true, false), (false, true), (true, true)] {
                if mode == PresentMode::Dc && motion {
                    continue;
                }
                canvas.configure(Presentation {
                    mode,
                    layer_budget: if cached { 1024 * 1024 } else { 0 },
                    compose_motion: motion,
                });
                canvas.cache.layers.stats.peak_bytes = canvas.cache.layers.stats.bytes;
                for regions in [whole(), corners()] {
                    let mut samples = Vec::new();
                    let mut waits = Vec::new();
                    let mut submits = Vec::new();
                    for i in 0..35 {
                        assert!(window.frame(&mut canvas, regions, i % 2, 96));
                        if i >= 4 {
                            samples.push(canvas.report().frame_time.as_secs_f64() * 1e3);
                            waits.push(canvas.report().present_wait.as_secs_f64() * 1e3);
                            submits.push(
                                (canvas.report().frame_time - canvas.report().present_wait)
                                    .as_secs_f64()
                                    * 1e3,
                            );
                        }
                    }
                    samples.sort_by(f64::total_cmp);
                    waits.sort_by(f64::total_cmp);
                    submits.sort_by(f64::total_cmp);
                    let report = canvas.report();
                    log(format!(
                        "Window {round} {mode:?} {:?} {} cached={cached} motion={motion} areas={} pixels={} p50={:.3}ms p95={:.3}ms submit50={:.3}ms wait50={:.3}ms layer_peak={}B",
                        report.backend,
                        report.adapter,
                        report.dirty.rects().len(),
                        report.dirty.area(),
                        samples[15],
                        samples[29],
                        submits[15],
                        waits[15],
                        report.layers.peak_bytes
                    ));
                }
            }
        }
        // The compositor can finish a retargeted visual without scheduling
        // another UI frame. Include the native frame queue in the idle check.
        let frames = crate::motion::FrameQueue::new(window.0);
        let input = crate::Input::<u8>::default();
        input.schedule_frame(&frames);
        let mut paints = 0;
        let mut timers = 0;
        for _ in 0..25 {
            std::thread::sleep(Duration::from_millis(20));
            let mut message = MSG::default();
            unsafe {
                if PeekMessageW(&mut message, Some(window.0), WM_PAINT, WM_PAINT, PM_REMOVE)
                    .as_bool()
                {
                    paints += 1;
                    let _ = ValidateRect(Some(window.0), None);
                }
                if PeekMessageW(&mut message, Some(window.0), WM_TIMER, WM_TIMER, PM_REMOVE)
                    .as_bool()
                {
                    timers += 1;
                }
            }
        }
        log(format!(
            "Idle {mode:?} 500ms WM_PAINT={paints} WM_TIMER={timers}"
        ));
        if mode == PresentMode::Composition {
            for fault in [Fault::EndDraw, Fault::Present, Fault::Commit] {
                canvas.set_present_mode(mode);
                assert!(window.frame(&mut canvas, whole(), 0, 96));
                canvas.presenter.composition.as_mut().unwrap().fault = Some(fault);
                assert!(!window.frame(&mut canvas, corners(), 1, 96));
                assert!(canvas.take_recovery_redraw());
                assert!(!canvas.take_recovery_redraw());
                assert!(window.frame(&mut canvas, whole(), 2, 96));
                assert_eq!(canvas.report().actual, PresentMode::Dc);
                assert!(canvas.report().fallback.is_some());
            }
            log(
                "Composition GPU full/partial comparison, DPI change and three recovery paths passed",
            );
        }
    }
    Ok(())
}
