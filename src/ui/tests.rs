use super::*;
use fluent_ui::{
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
    view: View,
    config: Config,
    screens: [Screen; 1],
    pal: ThemePalette,
    surface: Surface,
    pixels: (i32, i32),
    dpi: u32,
}

impl SettingsFixture {
    fn new(page: Page, (width, height): (i32, i32), dpi: u32) -> Self {
        // Construct all state locally. View::new would query the startup registry.
        let mut view = View {
            page,
            scroll: 0.,
            visible: true,
            zoom: true,
            light: false,
            launch: false,
            recording: false,
            number: None,
            key_ok: true,
            saved: true,
            update: Default::default(),
            overlay_ok: true,
        };
        let config = Config {
            english: true,
            monitor: "Mock".into(),
            ..Default::default()
        };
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
            view.scroll = view.scrollbar(&config, height as f32, width as f32).limit;
        }
        let pal = ThemePalette::standard(false, rgb(0x305cb0));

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
    fn draw(&self, canvas: &mut D2dCanvas, input: &mut Input, accessible: bool) {
        let dirty = RECT {
            right: self.pixels.0,
            bottom: self.pixels.1,
            ..Default::default()
        };
        self.draw_region(canvas, input, accessible, dirty);
    }
    fn draw_region(
        &self,
        canvas: &mut D2dCanvas,
        input: &mut Input,
        accessible: bool,
        dirty: RECT,
    ) {
        let scale = self.dpi as f32 / 96.;
        input.begin_offscreen(accessible, self.dpi, dirty);
        assert!(canvas.render_region(
            self.surface.dc,
            self.pixels,
            self.dpi,
            Some(self.pal.window_bg),
            dirty,
            |rt, dw, _, width, height| {
                let bar = self.view.scrollbar(&self.config, height, width);
                fluent_ui::Frame::new(
                    fluent_ui::Surface {
                        rt,
                        dw,
                        pal: &self.pal,
                    },
                    input,
                    width,
                    height,
                    scale,
                )
                .margins(LEFT, 24.)
                .show(bar, self.view.scroll, Action::fixed, |env| {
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
        let mut input = Input::default();
        input.motion.enabled = false;
        fixture.draw(&mut canvas, &mut input, true);
        let requests = Rc::new(RefCell::new(Vec::new()));
        input.set_offscreen_waker({
            let requests = requests.clone();
            move |area| {
                requests
                    .borrow_mut()
                    .push(area.expect("unexpected full repaint"))
            }
        });
        for value in values {
            let previous = field.get(&fixture.config);
            field.set(&mut fixture.config, value);
            crate::app::invalidate_field(
                &input,
                field,
                size.0 as f32,
                &fixture.screens[0],
                previous,
                value,
            )
            .unwrap();
            let regions = requests.take();
            assert!(!regions.is_empty());
            for area in regions {
                assert!(
                    area.left > 0,
                    "a field adjustment should not touch the rail"
                );
                fixture.draw_region(&mut canvas, &mut input, true, area);
            }
            let partial = fixture.snapshot();
            fixture.draw(&mut canvas, &mut input, true);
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
            let mut input = Input::default();
            for _ in 0..12 {
                fixture.draw(&mut canvas, &mut input, false);
            }
            assert!(!input.tree().nodes().is_empty());
            let mut ms = [0.; 101];
            for elapsed in &mut ms {
                let start = std::time::Instant::now();
                fixture.draw(&mut canvas, &mut input, false);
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
    input: &mut Input,
    page: Page,
    (width, height): (i32, i32),
    dpi: u32,
) {
    let fixture = SettingsFixture::new(page, (width, height), dpi);
    input.motion.enabled = false;
    fixture.draw(canvas, input, true);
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
        input.at(12.5, nav_y, Action::fixed).unwrap().action,
        Action::Page(page)
    );
    assert!(
        input
            .tree()
            .nodes()
            .iter()
            .any(|&id| input.command(id) == Some(control))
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
            let hit = input.at(point, y, Action::fixed);
            assert_eq!(hit.is_some_and(|h| h.action == Action::Center), inside);
        }
    }
}

fn check_center(input: &mut Input, button: NodeId) {
    assert_eq!(input.focused_node(), Some(button));
    assert_eq!(
        input.navigate(13, false),
        Navigation::Activate(Action::Center)
    );
    assert_eq!(
        input.navigate(32, false),
        Navigation::Activate(Action::Center)
    );
}

#[test]
fn settings_keep_recenter_across_resize_and_retire_it_on_navigation() -> windows_core::Result<()> {
    let mut canvas = D2dCanvas::new()?;
    let mut input = Input::default();
    let mut paint = |input: &mut Input, page, size, dpi| {
        paint_settings(&mut canvas, input, page, size, dpi);
    };
    let normal = (WIDTH, HEIGHT);
    paint(&mut input, Page::Mark, normal, 96);
    paint(&mut input, Page::Presets, normal, 144);
    paint(&mut input, Page::Display, normal, 96);
    input.focus_action(Action::Center);
    let button = input.focused_node().unwrap();
    let mounted = input.tree().parent(button).expect("mounted Recenter");
    check_center(&mut input, button);
    for (size, dpi) in [
        (normal, 144),
        ((960, 720), 144),
        ((MIN_WIDTH, MIN_HEIGHT), 216),
    ] {
        paint(&mut input, Page::Display, size, dpi);
        assert_eq!(input.tree().parent(button), Some(mounted));
        check_center(&mut input, button);
    }
    let pos = (MIN_WIDTH as f32 - 77., MIN_HEIGHT as f32 - 28.);
    input.pointer(Phase::Down, pos, None, Action::fixed);
    assert_eq!(
        input.pointer(Phase::Up, pos, None, Action::fixed),
        Pointer::Activate(Action::Center)
    );
    assert!(input.focus_node(button));
    paint(&mut input, Page::General, normal, 96);
    assert!(!input.tree().contains(mounted));
    assert!(!input.tree().contains(button));
    assert!(input.focused_node().is_none());
    paint(&mut input, Page::Display, normal, 96);
    assert!(!input.focus_node(button));
    input.focus_action(Action::Center);
    assert_ne!(input.focused_node().unwrap(), button);
    Ok(())
}

#[test]
fn fixed_preview_blocks_scrolled_controls() {
    let mut input = Input::default();
    input.clip_top = 192.;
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
        input.register(hit.area, hit.action, || unreachable!());
    }
    assert!(input.at(250., 165., Action::fixed).is_none());
    assert!(input.at(390., 185., Action::fixed).is_none());
    assert_eq!(
        input.at(390., 200., Action::fixed).unwrap().action,
        Action::Slide(Field::Gap)
    );
    assert_eq!(
        input.at(680., 165., Action::fixed).unwrap().action,
        Action::Zoom
    );
}

#[test]
fn menu_focus_wraps_in_both_directions() {
    let mut input = Input::default();
    for action in [Action::Show, Action::Open, Action::Exit] {
        input.register(rect_f(0., 0., 1., 1.), action, || unreachable!());
    }
    input.advance(-1);
    assert_eq!(input.focus, Some(Action::Exit));
    input.advance(1);
    assert_eq!(input.focus, Some(Action::Show));
}

#[test]
fn mark_sections_follow_visibility_and_keep_the_footer_reachable() -> windows_core::Result<()> {
    use crate::config::Shape;
    let mut canvas = D2dCanvas::new()?;
    for (w, h) in [(MIN_WIDTH, MIN_HEIGHT), (WIDTH, HEIGHT), (920, 1180)] {
        let mut fixture = SettingsFixture::new(Page::Mark, (w, h), 96);
        let mut input = Input::default();
        input.motion.enabled = false;
        for shape in [Shape::Dot, Shape::Ring, Shape::Cross, Shape::Bullseye] {
            for enabled in [false, true] {
                let style = &mut fixture.config.style;
                style.shape = shape;
                style.outline_enabled = enabled;
                style.cross.dot = enabled;
                style.cross.dot_color = None;
                let height = fixture
                    .view
                    .mark_height(&fixture.config, h as f32, w as f32);
                fixture.config.style.cross.dot_color = Some(0x112233);
                let independent = fixture
                    .view
                    .mark_height(&fixture.config, h as f32, w as f32);
                let cross = shape == Shape::Cross;
                assert_eq!(
                    independent - height,
                    if enabled && cross {
                        fluent_ui::DETAIL
                    } else {
                        0.
                    }
                );
                fixture.view.scroll = fixture
                    .view
                    .scrollbar(&fixture.config, h as f32, w as f32)
                    .limit;
                fixture.draw(&mut canvas, &mut input, true);
                let find = |a| {
                    (0..)
                        .map_while(|i| input.get(i))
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
