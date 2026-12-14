use mica_core::{
    Element, Key, Surface,
    draw::{fill_rect, rect_f},
    element::Rect,
    input::{Drag, ScrollOffset},
    layout::{Constraints, Size},
    rendering::{Interaction, Retained},
    rgb,
    testing::TestApp,
    uia::Kind,
};

fn tile(x: f32, color: u32) -> Element<'static, u8> {
    Element::canvas(move |surface, area| fill_rect(surface.rt, area, rgb(color)))
        .at(rect_f(x, 10., 40., 30.))
}

#[derive(Clone, PartialEq)]
struct Stripe(u32);

impl Retained for Stripe {
    type Visual = ();
    fn measure(&self, _: Constraints) -> Size {
        Size::new(120., 32.)
    }
    fn describe(&self) -> (String, Kind) {
        (format!("{:06x}", self.0), Kind::Button)
    }
    fn interaction(&self) -> Option<Drag> {
        Some(Drag::Click)
    }
    fn project(&self, _: &mut dyn Interaction) {}
    fn paint(&self, _: &(), surface: Surface<'_>, area: Rect) {
        fill_rect(surface.rt, area, rgb(self.0));
    }
}

#[test]
fn changing_scroll_offset_during_a_leaf_update_repaints_the_whole_viewport() {
    let offset = ScrollOffset::default();
    let mut app = TestApp::<u8, _>::with_model(
        320.,
        160.,
        (offset.clone(), None),
        |(offset, model), env| {
            let color = model
                .get_or_insert_with(|| env.runtime.signal(0xff0000))
                .clone();
            let body = Element::stack(
                0.,
                [
                    Element::bound("head", 1, move || Stripe(color.get())),
                    Element::bound("middle", 2, || Stripe(0x00ff00)),
                    Element::bound("end", 3, || Stripe(0x0000ff)),
                ],
            );
            Element::scroll_view(offset, body, 64.)
                .at(rect_f(30., 14., 120., 64.))
                .viewport(10., 20., rect_f(20., 18., 200., 100.))
        },
        |_, _| false,
    );
    let color = app.model.1.clone().unwrap();
    assert_eq!(app.pixel(100, 82), 0x00ff00);
    offset.set(32.);
    color.set(0xffff00);
    assert!(app.refresh());
    assert_eq!(app.runtime().at(100., 82., |_| false).unwrap().action, 3);
    assert_eq!(app.pixel(100, 82), 0x0000ff);
    assert!(app.last_damage().area() < 320 * 160);
    assert!(!app.refresh());
    let snapshot = app.snapshot(|id| id.to_string());
    app.redraw();
    snapshot.assert_matches(&app.snapshot(|id| id.to_string()));
    offset.set(0.);
    app.runtime().invalidate(rect_f(60., 42., 12., 12.));
    assert!(app.refresh());
    assert_eq!(app.pixel(100, 82), 0x00ff00);
    color.set(0xff00ff);
    assert!(app.refresh());
    assert_eq!(app.stats().projected, 1);
    assert_eq!(app.stats().built, 0);
}

#[test]
fn a_reveal_during_layout_also_invalidates_the_unpainted_root_rows() {
    let mut app = TestApp::<u8, _>::with_model(
        160.,
        124.,
        false,
        |reveal, env| {
            Element::widget(move |ui, area| {
                if std::mem::take(reveal) {
                    ui.input.request_reveal("end");
                }
                let (_, y) = ui.input.measure_scrollbar(124., 60., 96., env.scroll, |_| {
                    Some(rect_f(0., 64., 160., 32.))
                });
                let viewport = rect_f(0., 60., area.right, 64.);
                ui.viewport(0., 60. - y, viewport, |ui| {
                    for (row, color) in [0xff0000, 0x00ff00, 0x0000ff].into_iter().enumerate() {
                        let stripe = rect_f(0., row as f32 * 32., area.right, 32.);
                        fill_rect(ui.rt, stripe, rgb(color));
                    }
                });
            })
        },
        |_, _| false,
    );
    assert_eq!(app.pixel(80, 108), 0x00ff00);
    app.model = true;
    app.runtime().invalidate(rect_f(20., 66., 12., 12.));
    assert!(app.refresh());
    assert_eq!(app.runtime().scroll_position(), 32.);
    assert_eq!(app.pixel(80, 108), 0x0000ff);
    assert!(app.last_damage().bounds().top > 0);
    assert!(!app.refresh());
}

#[test]
fn observed_overflow_repaints_color_move_and_removal_within_one_refresh() {
    let mut app = TestApp::<u8, _>::with_model(
        420.,
        120.,
        None,
        |model, env| {
            let value = model.get_or_insert_with(|| env.runtime.signal(0)).clone();
            Element::observe(
                "outer",
                move || value.get(),
                |step| match step {
                    0 => tile(200., 0xff0000),
                    1 => tile(200., 0x00ff00),
                    2 => tile(320., 0x0000ff),
                    3 => Element::empty(),
                    _ => tile(110., 0xffff00),
                },
            )
            .at(rect_f(0., 0., 80., 50.))
        },
        |_, _| false,
    );
    let background = app.pixel(0, 0);
    assert_eq!(app.pixel(220, 20), 0xff0000);
    let value = app.model.clone().unwrap();
    for (i, expected) in [
        [0x00ff00, background, background],
        [background, 0x0000ff, background],
        [background, background, background],
        [background, background, 0xffff00],
    ]
    .into_iter()
    .enumerate()
    {
        let before = app.passes();
        value.set(i + 1);
        assert!(app.refresh());
        assert_eq!([220, 340, 130].map(|x| app.pixel(x, 20)), expected);
        assert!(app.last_damage().area() < 420 * 120);
        if i == 0 {
            assert_eq!(app.passes(), before + 1);
            assert_eq!(app.last_damage().rects().len(), 2);
        }
        assert!(!app.refresh(), "stable bounds must not queue another paint");
    }
}

#[test]
fn an_offscreen_scope_can_reveal_a_child_and_propagate_bounds_to_its_parent() {
    let field = Key("overlay", 1);
    let mut app = TestApp::<u8, _>::with_model(
        360.,
        100.,
        (0xff0000, None),
        move |(color, model), env| {
            let visible = model
                .get_or_insert_with(|| env.runtime.signal(false))
                .clone();
            Element::observe(
                "overlay",
                move || visible.get(),
                |visible| tile(if visible { 220. } else { 500. }, *color),
            )
            .at(rect_f(400., 0., 50., 40.))
            .invalidate_on(field)
        },
        |_, _| false,
    );
    app.theme(
        mica_core::theme::ThemePalette::standard(false, rgb(0x336699)),
        192,
    );
    app.model.1.as_ref().unwrap().set(true);
    assert!(app.refresh());
    assert_eq!(app.pixel(480, 40), 0xff0000);
    app.model.0 = 0x00ff00;
    assert!(app.runtime().invalidate_keys([field]));
    assert!(app.refresh());
    assert_eq!(app.pixel(480, 40), 0x00ff00);
    assert!(app.last_damage().area() < 720 * 200);
    assert!(!app.refresh());
}

#[test]
fn explicit_dependencies_follow_nested_viewports_and_shared_keys() {
    let paint = Key("paint", 1);
    let mut app = TestApp::<u8, _>::with_model(
        420.,
        120.,
        (200., 0xff0000),
        move |(x, color), _| {
            Element::overlay([
                tile(*x, *color)
                    .viewport(20., 10., rect_f(150., 0., 220., 90.))
                    .invalidate_on(paint)
                    .at(rect_f(0., 0., 40., 40.)),
                tile(70., *color).invalidate_on(paint),
            ])
        },
        |_, _| false,
    );
    let background = app.pixel(0, 0);
    assert_eq!(app.pixel(250, 35), 0xff0000);
    app.model = (320., 0x0000ff);
    assert!(app.runtime().invalidate_keys([paint]));
    assert!(app.refresh());
    assert_eq!(app.pixel(250, 35), background);
    assert_eq!(app.pixel(350, 35), 0x0000ff);
    assert_eq!(app.pixel(90, 25), 0x0000ff);
    assert_eq!(app.pixel(375, 35), background);
    assert!(!app.refresh());
}
