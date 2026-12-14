use super::*;
use mica_fluent::{
    NodeId, Pointer,
    draw::D2dCanvas,
    input::{Navigation, Phase},
    theme::ThemePalette,
};
use windows::Win32::{
    Foundation::RECT,
    Graphics::Gdi::{
        CreateBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetBitmapBits, GetPixel, HBITMAP,
        HDC, HGDIOBJ, SelectObject,
    },
};

struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
}

impl Surface {
    fn new(w: i32, h: i32) -> Self {
        // A fresh memory DC defaults to a monochrome bitmap.
        unsafe {
            let dc = CreateCompatibleDC(None);
            let bitmap = CreateBitmap(w, h, 1, 32, None);
            let previous = SelectObject(dc, bitmap.into());
            let surface = Self {
                dc,
                bitmap,
                previous,
            };
            assert!(!dc.is_invalid() && !bitmap.is_invalid() && !previous.is_invalid());
            surface
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.previous);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

struct SettingsFixture {
    view: SettingsState,
    config: Config,
    screens: [Screen; 1],
    pal: ThemePalette,
    surface: Surface,
    pixels: (i32, i32),
    dpi: u32,
}

impl SettingsFixture {
    fn new(page: Page, (width, height): (i32, i32), dpi: u32) -> Self {
        let config = Config {
            english: true,
            monitor: "Mock".into(),
            ..Default::default()
        };
        let mut view = SettingsState::new(&config, false);
        view.page = page;
        let screens = [Screen {
            name: config.monitor.clone(),
            rect: RECT {
                left: 0,
                top: 0,
                right: 3840,
                bottom: 2160,
            },
            primary: true,
        }];
        if page == Page::Display {
            view.scroll = f32::INFINITY;
        }
        let pal = mica_fluent::theme::standard(false, rgb(0x305cb0));

        let (w, h) = (width * dpi as i32 / 96, height * dpi as i32 / 96);
        Self {
            view,
            config,
            screens,
            pal,
            surface: Surface::new(w, h),
            pixels: (w, h),
            dpi,
        }
    }
    fn draw(&self, canvas: &mut D2dCanvas, runtime: &mut WindowRuntime, accessible: bool) {
        let dirty = RECT {
            right: self.pixels.0,
            bottom: self.pixels.1,
            ..Default::default()
        };
        self.draw_region(canvas, runtime, accessible, dirty);
    }
    fn draw_region(
        &self,
        canvas: &mut D2dCanvas,
        runtime: &mut WindowRuntime,
        accessible: bool,
        dirty: RECT,
    ) {
        let scale = self.dpi as f32 / 96.;
        runtime.begin_offscreen(accessible, self.dpi, dirty);
        assert!(canvas.render_region(
            self.surface.dc,
            self.pixels,
            self.dpi,
            Some(self.pal.window_bg),
            dirty,
            |rt, dw, _, width, height| {
                mica_fluent::Frame::new(
                    mica_fluent::Surface {
                        rt,
                        dw,
                        pal: &self.pal,
                    },
                    runtime,
                    width,
                    height,
                    scale,
                )
                .margins(LEFT, 24.)
                .show(self.view.scroll, Action::fixed, |env| {
                    settings(env, &self.config, &self.view, &self.screens)
                });
            },
        ));
    }
    fn snapshot(&self) -> Vec<u32> {
        let mut pixels = vec![0u32; (self.pixels.0 * self.pixels.1) as usize];
        let size = size_of_val(pixels.as_slice()) as i32;
        let copied =
            unsafe { GetBitmapBits(self.surface.bitmap, size, pixels.as_mut_ptr().cast()) };
        assert_eq!(copied, size);
        pixels
    }
}

fn target(runtime: &WindowRuntime, action: Action) -> Hit {
    (0..)
        .map_while(|i| runtime.get(i))
        .find(|hit| hit.action == action)
        .unwrap_or_else(|| panic!("missing {action:?}"))
}

#[test]
fn trailing_commands_measure_their_content_and_track_the_page_edge() -> windows_core::Result<()> {
    let mut canvas = D2dCanvas::new()?;
    let mut runtime = WindowRuntime::default();
    runtime.motion.enabled = false;
    for (page, action) in [
        (Page::General, Action::Exit),
        (Page::Presets, Action::SavePreset),
        (Page::Mark, Action::Show),
    ] {
        let mut previous_width = 0.;
        for (size, dpi, text_scale) in [
            ((MIN_WIDTH, MIN_HEIGHT), 96, 1.),
            ((WIDTH, HEIGHT), 144, 1.5),
            ((960, 840), 120, 2.),
        ] {
            let mut fixture = SettingsFixture::new(page, size, dpi);
            fixture.pal.text_scale = text_scale;
            fixture.draw(&mut canvas, &mut runtime, true);
            let area = target(&runtime, action).area;
            assert_eq!(area.right, size.0 as f32 - 24.);
            assert!(area.right - area.left > previous_width);
            previous_width = area.right - area.left;
            let center = (area.top + area.bottom) / 2.;
            assert_eq!(
                runtime
                    .at(area.right - 6., center, Action::fixed)
                    .unwrap()
                    .action,
                action
            );
            if page != Page::Mark {
                assert_eq!(runtime.clip_top, 0.);
                continue;
            }

            let background = target(&runtime, Action::Background).area;
            let zoom = target(&runtime, Action::Zoom).area;
            assert_eq!(background.right, area.right - 12.);
            assert_eq!(zoom.right, background.right);
            assert!(area.bottom < background.top && background.bottom < zoom.top);
            assert_eq!(zoom.bottom + 16., runtime.clip_top);
            assert!(
                target(&runtime, Action::Picker(ColorTarget::Main)).area.top > runtime.clip_top
            );

            fixture.view.scroll = f32::INFINITY;
            fixture.draw(&mut canvas, &mut runtime, true);
            assert_eq!(target(&runtime, Action::Zoom).area, zoom);
            assert_eq!(target(&runtime, Action::Background).area, background);
        }
    }
    Ok(())
}

#[test]
fn expanded_sections_reveal_below_the_measured_preview() -> windows_core::Result<()> {
    use center_dot::config::Shape;
    let mut canvas = D2dCanvas::new()?;
    let mut runtime = WindowRuntime::default();
    runtime.motion.enabled = false;
    let mut fixture = SettingsFixture::new(Page::Mark, (WIDTH, HEIGHT), 144);
    fixture.pal.text_scale = 1.5;
    fixture.config.style.shape = Shape::Cross;
    fixture.config.style.cross.dot = true;
    fixture.config.style.cross.dot_color = Some(0x123456);
    fixture.config.style.outline_enabled = true;
    fixture.draw(&mut canvas, &mut runtime, true);
    let pinned = target(&runtime, Action::Zoom).area;
    for (section, toggle, picker) in [
        (OUTLINE_GROUP, Action::ToggleOutline, ColorTarget::Outline),
        (CENTER_GROUP, Action::ToggleDot, ColorTarget::Center),
    ] {
        runtime.request_reveal(section);
        fixture.draw(&mut canvas, &mut runtime, true);
        fixture.view.scroll = runtime.scroll_position();
        assert!(fixture.view.scroll > 0.);
        assert_eq!(target(&runtime, Action::Zoom).area, pinned);
        for action in [toggle, Action::Picker(picker)] {
            let area = target(&runtime, action).area;
            assert!(area.top >= runtime.clip_top && area.bottom <= HEIGHT as f32);
            let x = (area.left + area.right) / 2.;
            let y = (area.top + area.bottom) / 2.;
            assert_eq!(runtime.at(x, y, Action::fixed).unwrap().action, action);
        }
    }
    Ok(())
}

#[test]
fn preset_thumbnails_follow_replaced_styles_and_display_alignment() -> windows_core::Result<()> {
    let mut canvas = D2dCanvas::new()?;
    let mut runtime = WindowRuntime::default();
    runtime.motion.enabled = false;
    let mut fixture = SettingsFixture::new(Page::Presets, (WIDTH, HEIGHT), 96);
    fixture.config.save_preset(None, "Test");
    fixture.config.presets[0].style.color = 0xf07030;
    fixture.draw(&mut canvas, &mut runtime, false);
    let first = fixture.snapshot();
    fixture.draw(&mut canvas, &mut runtime, false);
    assert!(first == fixture.snapshot());

    fixture.config.presets[0].style.color = 0x3070f0;
    fixture.draw(&mut canvas, &mut runtime, false);
    let changed = fixture.snapshot();
    assert!(
        first != changed,
        "the same slot must refresh a changed style"
    );
    fixture.screens[0].rect.right += 1;
    fixture.draw(&mut canvas, &mut runtime, false);
    let odd_width = fixture.snapshot();
    assert!(
        changed != odd_width,
        "odd display width changes raster alignment"
    );

    let mut fresh = WindowRuntime::default();
    fresh.motion.enabled = false;
    fixture.draw(&mut canvas, &mut fresh, false);
    assert!(odd_width == fixture.snapshot());
    Ok(())
}

#[test]
fn display_scroll_extent_tracks_the_preview_and_footer() -> windows_core::Result<()> {
    let mut canvas = D2dCanvas::new()?;
    let mut runtime = WindowRuntime::default();
    runtime.motion.enabled = false;
    for (height, bottom) in [(340, 478.), (540, 478.), (612, 550.), (960, 798.)] {
        let mut fixture = SettingsFixture::new(Page::Display, (MIN_WIDTH, height), 96);
        fixture.view.scroll = 0.;
        fixture.draw(&mut canvas, &mut runtime, true);
        let button = target(&runtime, Action::Center).area;
        assert_eq!(button.right, MIN_WIDTH as f32 - 24.);
        assert_eq!(button.bottom + 12., bottom);
        assert_eq!(
            runtime.scrollbar(height as f32, 0.).limit,
            (bottom - height as f32).max(0.)
        );
        fixture.config.x = 4800;
        fixture.draw(&mut canvas, &mut runtime, true);
        assert_eq!(target(&runtime, Action::Center).area, button);
    }
    Ok(())
}

#[test]
fn field_damage_matches_a_full_frame_for_pinned_and_scrolled_previews() -> windows_core::Result<()>
{
    use std::{cell::RefCell, rc::Rc};
    let mut canvas = D2dCanvas::new()?;
    for (page, size, dpi, field, values) in [
        (Page::Mark, (WIDTH, HEIGHT), 96, Field::Size, [12, 3]),
        (Page::Mark, (WIDTH, HEIGHT), 120, Field::Size, [7, 19]),
        (Page::Mark, (WIDTH, HEIGHT), 144, Field::Opacity, [20, 80]),
        (Page::Mark, (WIDTH, HEIGHT), 168, Field::Opacity, [10, 100]),
        (
            Page::Display,
            (MIN_WIDTH, MIN_HEIGHT),
            216,
            Field::X,
            [-2200, 80],
        ),
        (Page::Display, (WIDTH, HEIGHT), 144, Field::Y, [130, 1080]),
    ] {
        let mut fixture = SettingsFixture::new(page, size, dpi);
        let mut runtime = WindowRuntime::default();
        runtime.motion.enabled = false;
        fixture.draw(&mut canvas, &mut runtime, true);
        let requests = Rc::new(RefCell::new(Vec::new()));
        runtime.set_damage_waker({
            let requests = requests.clone();
            move |area| {
                requests
                    .borrow_mut()
                    .extend_from_slice(area.expect("unexpected full repaint").rects())
            }
        });
        for value in values {
            field.set(&mut fixture.config, value);
            assert!(crate::app::invalidate_field(&runtime, field));
            let regions = requests.take();
            assert!(!regions.is_empty());
            for area in regions {
                assert!(
                    area.left > 0,
                    "a field adjustment should not touch the rail"
                );
                fixture.draw_region(&mut canvas, &mut runtime, true, area);
            }
            let partial = fixture.snapshot();
            fixture.draw(&mut canvas, &mut runtime, true);
            let full = fixture.snapshot();
            if let Some(i) = partial.iter().zip(full).position(|(a, b)| *a != b) {
                let width = fixture.pixels.0 as usize;
                panic!(
                    "{field:?} = {value}, {dpi} DPI, stale pixel at ({}, {})",
                    i % width,
                    i / width
                );
            }
        }
    }
    Ok(())
}

// Benchmark complete, warmed Direct2D frames into an opaque memory DC.
// No HWND, composition, UIA client, frame scheduler or on-screen overlay.
#[test]
#[ignore = "local performance measurement"]
fn settings_frame_cost() -> windows_core::Result<()> {
    let mut canvas = D2dCanvas::new()?;
    for dpi in [96, 144, 216] {
        for page in [Page::Mark, Page::Presets, Page::Display, Page::General] {
            let fixture = SettingsFixture::new(page, (WIDTH, HEIGHT), dpi);
            let mut runtime = WindowRuntime::default();
            for _ in 0..12 {
                fixture.draw(&mut canvas, &mut runtime, false);
            }
            assert!(!runtime.tree().nodes().is_empty());
            let mut ms = [0.; 101];
            for elapsed in &mut ms {
                let start = std::time::Instant::now();
                fixture.draw(&mut canvas, &mut runtime, false);
                *elapsed = start.elapsed().as_secs_f64() * 1000.;
            }
            ms.sort_by(f64::total_cmp);
            println!(
                "{dpi} DPI  {page:?}  median {:.3} ms  p95 {:.3} ms",
                ms[50], ms[95]
            );
        }
    }
    Ok(())
}

fn paint_settings(
    canvas: &mut D2dCanvas,
    runtime: &mut WindowRuntime,
    page: Page,
    (width, height): (i32, i32),
    dpi: u32,
) {
    let fixture = SettingsFixture::new(page, (width, height), dpi);
    runtime.motion.enabled = false;
    fixture.draw(canvas, runtime, true);
    let surface = &fixture.surface;
    let scale = dpi as f32 / 96.;
    // Sample solid fills away from antialiased edges and system font glyphs.
    let accent = |x: f32, y: f32| {
        let pixel = unsafe { GetPixel(surface.dc, (x * scale) as i32, (y * scale) as i32) };
        pixel.0 == 0xb05c30 // COLORREF stores the channels in BGR order.
    };
    let (nav_y, control) = match page {
        Page::Mark => (36., Action::Picker(ColorTarget::Main)),
        Page::Presets => (78., Action::SavePreset),
        Page::Display => (120., Action::Center),
        Page::General => (162., Action::Setting(ToggleSetting::Launch)),
    };
    assert!(
        accent(12.5, nav_y),
        "missing {page:?} indicator at {dpi} DPI"
    );
    assert_eq!(
        runtime.at(12.5, nav_y, Action::fixed).unwrap().action,
        Action::Page(page)
    );
    assert!(
        runtime
            .tree()
            .nodes()
            .iter()
            .any(|&id| runtime.command(id) == Some(control))
    );
    if page == Page::Display {
        // The short window is scrolled to the bottom, with 12 DIPs below the button.
        let x = width as f32 - 24. - 106.;
        let y = height as f32 - if height == MIN_HEIGHT { 28. } else { 90. };
        for (point, inside) in [
            (x - 8., false),
            (x + 8., true),
            (x + 98., true),
            (x + 114., false),
        ] {
            assert_eq!(
                accent(point, y),
                inside,
                "button at {point},{y} at {dpi} DPI"
            );
            let hit = runtime.at(point, y, Action::fixed);
            assert_eq!(hit.is_some_and(|h| h.action == Action::Center), inside);
        }
    }
}

fn check_center(runtime: &mut WindowRuntime, button: NodeId) {
    assert_eq!(runtime.focused_node(), Some(button));
    assert_eq!(
        runtime.navigate(13, false),
        Navigation::Activate(Action::Center)
    );
    assert_eq!(
        runtime.navigate(32, false),
        Navigation::Activate(Action::Center)
    );
}

#[test]
fn settings_keep_recenter_across_resize_and_retire_it_on_navigation() -> windows_core::Result<()> {
    let mut canvas = D2dCanvas::new()?;
    let mut runtime = WindowRuntime::default();
    let mut paint = |runtime: &mut WindowRuntime, page, size, dpi| {
        paint_settings(&mut canvas, runtime, page, size, dpi);
    };
    let normal = (WIDTH, HEIGHT);
    paint(&mut runtime, Page::Mark, normal, 96);
    paint(&mut runtime, Page::Presets, normal, 144);
    paint(&mut runtime, Page::Display, normal, 96);
    runtime.focus_action(Action::Center);
    let button = runtime.focused_node().unwrap();
    let mounted = runtime.tree().parent(button).expect("mounted Recenter");
    check_center(&mut runtime, button);
    for (size, dpi) in [
        (normal, 144),
        ((960, 720), 144),
        ((MIN_WIDTH, MIN_HEIGHT), 216),
    ] {
        paint(&mut runtime, Page::Display, size, dpi);
        assert_eq!(runtime.tree().parent(button), Some(mounted));
        check_center(&mut runtime, button);
    }
    let pos = (MIN_WIDTH as f32 - 77., MIN_HEIGHT as f32 - 28.);
    runtime.pointer(Phase::Down, pos, None, Action::fixed);
    assert_eq!(
        runtime.pointer(Phase::Up, pos, None, Action::fixed),
        Pointer::Activate(Action::Center)
    );
    assert!(runtime.focus_node(button));
    paint(&mut runtime, Page::General, normal, 96);
    assert!(!runtime.tree().contains(mounted));
    assert!(!runtime.tree().contains(button));
    assert!(runtime.focused_node().is_none());
    paint(&mut runtime, Page::Display, normal, 96);
    assert!(!runtime.focus_node(button));
    runtime.focus_action(Action::Center);
    assert_ne!(runtime.focused_node().unwrap(), button);
    Ok(())
}

#[test]
fn fixed_preview_blocks_scrolled_controls() {
    let mut runtime = WindowRuntime::default();
    runtime.clip_top = 192.;
    for hit in [
        Hit {
            area: rect_f(240., 150., 34., 36.),
            action: Action::Color(0xff0000),
        },
        Hit {
            area: rect_f(660., 146., 48., 30.),
            action: Action::Zoom,
        },
        Hit {
            area: rect_f(380., 180., 200., 38.),
            action: Action::Slide(Field::Gap),
        },
    ] {
        runtime.register(hit.area, hit.action, || unreachable!());
    }
    assert!(runtime.at(250., 165., Action::fixed).is_none());
    assert!(runtime.at(390., 185., Action::fixed).is_none());
    assert_eq!(
        runtime.at(390., 200., Action::fixed).unwrap().action,
        Action::Slide(Field::Gap)
    );
    assert_eq!(
        runtime.at(680., 165., Action::fixed).unwrap().action,
        Action::Zoom
    );
}

#[test]
fn menu_focus_wraps_in_both_directions() {
    let mut runtime = WindowRuntime::default();
    for action in [Action::Show, Action::Open, Action::Exit] {
        runtime.register(rect_f(0., 0., 1., 1.), action, || unreachable!());
    }
    runtime.advance(-1);
    assert_eq!(runtime.focus, Some(Action::Exit));
    runtime.advance(1);
    assert_eq!(runtime.focus, Some(Action::Show));
}

#[test]
fn mark_sections_follow_visibility_and_keep_the_footer_reachable() -> windows_core::Result<()> {
    use center_dot::config::Shape;
    let mut canvas = D2dCanvas::new()?;
    for (w, h) in [(MIN_WIDTH, MIN_HEIGHT), (WIDTH, HEIGHT), (920, 1180)] {
        let mut fixture = SettingsFixture::new(Page::Mark, (w, h), 96);
        let mut runtime = WindowRuntime::default();
        runtime.motion.enabled = false;
        for shape in [Shape::Dot, Shape::Ring, Shape::Cross, Shape::Bullseye] {
            for enabled in [false, true] {
                let style = &mut fixture.config.style;
                style.shape = shape;
                style.outline_enabled = enabled;
                style.cross.dot = enabled;
                style.cross.dot_color = None;
                let footer =
                    |runtime: &WindowRuntime| target(runtime, Action::Reset).area.bottom + 12.;
                fixture.view.scroll = 0.;
                fixture.draw(&mut canvas, &mut runtime, true);
                let height = footer(&runtime);
                fixture.config.style.cross.dot_color = Some(0x112233);
                fixture.draw(&mut canvas, &mut runtime, true);
                let independent = footer(&runtime);
                let cross = shape == Shape::Cross;
                assert_eq!(
                    independent - height,
                    if enabled && cross {
                        mica_fluent::DETAIL
                    } else {
                        0.
                    }
                );
                fixture.view.scroll = runtime.scrollbar(h as f32, 0.).limit;
                fixture.draw(&mut canvas, &mut runtime, true);
                let find = |a| {
                    (0..)
                        .map_while(|i| runtime.get(i))
                        .find(|hit| hit.action == a)
                };
                assert_eq!(find(Action::ToggleDot).is_some(), cross);
                assert_eq!(find(Action::Number(Field::Size)).is_some(), !cross);
                assert_eq!(
                    find(Action::Picker(ColorTarget::Center)).is_some(),
                    enabled && cross
                );
                assert_eq!(find(Action::Number(Field::Outline)).is_some(), enabled);
                let reset = find(Action::Reset).unwrap();
                assert_eq!(reset.area.bottom, independent.min(h as f32) - 12.);
                assert_eq!(reset.area.right, w as f32 - 24.);
            }
        }
    }
    Ok(())
}
