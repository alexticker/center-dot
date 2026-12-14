//! Exercise the same public imports an application uses. These tests render
//! offscreen with real input projection, DirectWrite and automation semantics.
use mica_core::{prelude::*, testing::TestApp, uia::Kind};
use mica_fluent::prelude::*;

#[test]
fn switches_share_one_minimum_size_for_paint_hit_testing_and_semantics() {
    const LABELS: mica_fluent::ToggleLabels<'static> = mica_fluent::ToggleLabels {
        on: "On",
        off: "Off",
    };
    for kind in 0..5 {
        let mut app = TestApp::<u8>::new(40., 20., move |_| match kind {
            0 => toggle_switch().checked(true).on_change(1),
            1 => toggle_switch().checked(bind("power", || true)).on_change(1),
            2 => widget::toggle_value("power", 1, "Power", LABELS, || true),
            3 => widget::toggle(1, ("Power", true), LABELS),
            _ => widget::toggle_button(1, ("Power", true), LABELS),
        });
        let original = app.tab().expect("minimum switch fits");
        assert_eq!(app.click(16., 10.), Some(1));
        for (width, height) in [(30., 32.), (64., 19.)] {
            app.resize(width, height);
            let mut empty = TestApp::<u8>::new(width, height, |_| Element::empty());
            let snapshot = app.snapshot(|id| id.to_string());
            assert_eq!(snapshot.pixels, empty.snapshot(|id| id.to_string()).pixels);
            assert!(snapshot.nodes.is_empty());
            assert_eq!(app.focused_node(), None);
            assert_eq!(app.tab(), None);
            assert_eq!(app.click(16., 10.), None);
        }
        app.resize(40., 20.);
        let restored = app.tab().expect("switch returns when space allows");
        assert_ne!(restored, original);
        assert_eq!(app.click(16., 10.), Some(1));
    }
}

#[test]
fn centered_settings_cards_arrange_at_the_width_used_for_measuring() {
    let mut app = TestApp::new(400., 360., |_| {
        column()
            .align(Align::Center)
            .child(settings_card("Keyboard").content(button("Save").on_click(1u8)))
            .child(button("Next").on_click(2))
            .child(widget::described_setting(
                "",
                "Mouse",
                "Pointer options",
                64.,
                button("Edit").on_click(3),
            ))
            .child(button("Done").on_click(4))
            .into_element()
    });
    let nodes = app.semantics(|a| a.to_string());
    for index in [0, 2] {
        let action = nodes[index].bounds();
        assert!(action.bottom <= nodes[index + 1].bounds().top);
        assert_eq!(action.right, 400. - mica_fluent::tokens::CARD_PADDING);
    }
}

#[test]
fn adaptive_cards_defer_child_height_and_resolve_a_finite_intrinsic_width() {
    use mica_core::{layout::Constraints, layout::Size};

    let visits = std::cell::Cell::new(0);
    let mut card = Element::<u8>::empty().measured(|_| {
        visits.set(visits.get() + 1);
        Size::new(64., 40.)
    });
    for _ in 0..10 {
        card = settings_card("Layout").content(card);
    }
    assert!(card.height_for(640.) >= 40.);
    assert!(visits.get() <= 2, "{} measurements", visits.get());

    let natural = card.measure(Constraints::new(
        Size::default(),
        Size::new(f32::INFINITY, f32::INFINITY),
    ));
    assert!(natural.width.is_finite() && natural.width > 64.);
    assert_eq!(natural.height, card.height_for(natural.width));
}

#[test]
fn nested_builders_reflow_cards_and_deliver_typed_actions() {
    #[derive(Clone, Copy, PartialEq, Debug)]
    enum Action {
        Toggle,
        Opacity,
        Save,
        Discard,
    }

    fn appearance(title: &str) -> impl IntoElement<'_, Action> {
        settings_group(title)
            .child(
                settings_card("Enable outline").icon("\u{E7C1}").content(
                    toggle_switch()
                        .name("Outline")
                        .checked(true)
                        .on_change(Action::Toggle),
                ),
            )
            .child(
                settings_card("Opacity")
                    .description("Adjust transparency")
                    .min_width(144.)
                    .content(
                        slider()
                            .name("Opacity")
                            .range(-50, 50)
                            .value(90)
                            .on_change(Action::Opacity),
                    ),
            )
    }

    let mut app = TestApp::new(540., 600., |_| {
        column()
            .padding(8.)
            .gap(12.)
            .child(text("Settings").typography(Typography::Title))
            .child(appearance("Appearance"))
            .child(
                row()
                    .gap(8.)
                    .align(Align::Center)
                    .child(
                        button("Save")
                            .accent()
                            .name("Save settings")
                            .on_click(Action::Save),
                    )
                    .child(button("Discard").disabled().on_click(Action::Discard)),
            )
            .into_element()
    });
    let nodes = app.semantics(|a| format!("{a:?}"));
    assert_eq!(nodes[0].kind(), &Kind::Toggle(true));
    assert_eq!(nodes[0].name(), "Outline");
    assert_eq!(nodes[1].kind(), &Kind::Slider(-50, 50, 50));
    assert_eq!(nodes[2].name(), "Save settings");
    assert_eq!(nodes[3].kind(), &Kind::DisabledButton);
    let save = nodes[2].bounds();
    let discard = nodes[3].bounds();
    assert_eq!(save.right + 8., discard.left);
    assert_eq!(app.click(discard.left + 8., discard.top + 8.), None);
    assert_eq!(app.click(save.left + 8., save.top + 8.), Some(Action::Save));
    app.resize(240., 600.);
    let narrow = app.semantics(|a| format!("{a:?}"));
    assert!(narrow[2].bounds().top > save.top);
}

#[test]
fn bound_builders_share_the_retained_stack_and_update_one_projection() {
    let mut app: TestApp<u8, _> = TestApp::with_model(
        260.,
        144.,
        None,
        |model, env| {
            let (volume, visible, name) = model
                .get_or_insert_with(|| {
                    (
                        env.runtime.signal(10),
                        env.runtime.signal(true),
                        env.runtime.signal(String::from("Save")),
                    )
                })
                .clone();
            let all_visible = visible.clone();
            column()
                .gap(4.)
                .child(
                    slider()
                        .name("Volume")
                        .value(bind("level", move || volume.get()))
                        .on_change(0),
                )
                .child(
                    toggle_switch()
                        .name("Visible")
                        .checked(bind("visible", move || visible.get()))
                        .on_change(1),
                )
                .child(
                    button(bind("title", move || name.get()))
                        .accent()
                        .on_click(2),
                )
                .child(
                    checkbox("All visible")
                        .checked(bind("all", move || all_visible.get().then_some(true)))
                        .on_change(3),
                )
                .into_element()
        },
        |_, _| false,
    );
    let initial = app.snapshot(|n| n.to_string());
    app.model.as_ref().unwrap().0.set(88);
    assert!(app.refresh());
    let stats = app.stats();
    assert_eq!(
        (stats.built, stats.measured, stats.arranged, stats.projected),
        (0, 0, 0, 1)
    );
    let next = app.snapshot(|n| n.to_string());
    assert_eq!(next.changes_since(&initial).properties, ["0"]);
    assert_eq!(next.nodes[0].kind(), &Kind::Slider(0, 100, 88));
    let (_, visible, name) = app.model.as_ref().unwrap();
    visible.set(false);
    name.set("Apply".into());
    assert!(app.refresh());
    assert_eq!(app.stats().projected, 3);
    let snapshot = app.snapshot(|n| n.to_string());
    assert_eq!(snapshot.nodes[1].kind(), &Kind::Toggle(false));
    assert_eq!(snapshot.nodes[2].name(), "Apply");
    assert_eq!(snapshot.nodes[3].kind(), &Kind::Mixed);
    app.redraw();
    snapshot.assert_matches(&app.snapshot(|n| n.to_string()));
}

#[test]
fn text_builder_measures_with_the_same_weight_used_for_wrapping() {
    use mica_core::{draw::WEIGHT_SEMIBOLD, draw::text_size_with_weight};
    use mica_fluent::tokens;
    let title = "An unusually wide title that spans several lines";
    let paragraph: Element<u8> = text(title).typography(Typography::Title).into_element();
    for width in [96., 208., 420.] {
        assert_eq!(
            paragraph.height_for(width),
            text_size_with_weight(title, tokens::TITLE, WEIGHT_SEMIBOLD, width).height
        );
    }
}

#[test]
fn static_and_bound_controls_share_pixels_hit_targets_and_semantics() {
    use mica_core::{Pointer, input::Phase};
    let mut fixed: TestApp<u8> = TestApp::new(240., 160., |_| {
        column()
            .gap(4.)
            .child(slider().value(45).on_change(1))
            .child(slider().value(12).on_change(2))
            .child(toggle_switch().name("Alerts").checked(true).on_change(3))
            .child(checkbox("Sound").checked(None).on_change(4))
            .into_element()
    });
    let mut bound: TestApp<u8> = TestApp::new(240., 160., |_| {
        column()
            .gap(4.)
            .child(slider().value(bind("first", || 45)).on_change(1))
            .child(slider().value(bind("second", || 12)).on_change(2))
            .child(
                toggle_switch()
                    .name("Alerts")
                    .checked(bind("alerts", || true))
                    .on_change(3),
            )
            .child(
                checkbox("Sound")
                    .checked(bind("sound", || None))
                    .on_change(4),
            )
            .into_element()
    });
    let original = fixed.snapshot(|a| a.to_string());
    original.assert_matches(&bound.snapshot(|a| a.to_string()));
    assert_eq!(original.nodes[2].name(), "Alerts");
    let gap = original.hits[0].bottom + 2.;
    for app in [&mut fixed, &mut bound] {
        assert_eq!(app.pointer(Phase::Down, 120., gap), Pointer::Idle);
        assert!(!app.runtime().captured());
        app.pointer(Phase::Up, 120., gap);
        assert_eq!(app.pointer(Phase::Down, 9., gap + 6.), Pointer::Set(2, 0));
        app.pointer(Phase::Up, 9., gap + 6.);
        assert_eq!(app.click(230., original.hits[2].top + 12.), Some(3));
    }
}

#[test]
fn natural_size_follows_visible_text_and_text_scale() {
    use mica_core::{layout::Constraints, layout::Size, style};
    const LABEL: &str = "Open advanced settings";
    let limits = Constraints::new(Size::default(), Size::new(1200., 500.));
    let measure = |element: Element<u8>| element.measure(limits);
    for scale in [1., 1.75] {
        style::with_text_scale(scale, || {
            let expected = measure(button(LABEL).on_click(1));
            assert!(expected.width > 96.);
            assert_eq!(expected.height, mica_fluent::style::control_height());
            assert_eq!(measure(button(LABEL).name("Open").on_click(1)), expected);
            assert_eq!(measure(button(LABEL).disabled().on_click(1)), expected);
            assert_eq!(
                measure(button(bind("label", || LABEL.to_owned())).on_click(1)),
                expected
            );
            let checkbox_size = measure(checkbox("Alerts").checked(true).on_change(2));
            assert_eq!(checkbox_size.height, expected.height);
            assert_eq!(
                measure(
                    checkbox("Alerts")
                        .checked(bind("alerts", || true))
                        .on_change(2)
                ),
                checkbox_size
            );
            assert_eq!(
                measure(
                    toggle_switch()
                        .name(LABEL)
                        .checked(bind("toggle", || true))
                        .on_change(3)
                ),
                measure(toggle_switch().name(LABEL).checked(true).on_change(3)),
            );
        });
    }
}

#[test]
fn static_and_bound_actions_share_visuals_and_accessible_names() {
    use mica_fluent::feedback::Progress;
    let mut fixed: TestApp<u8> = TestApp::new(240., 192., |_| {
        column()
            .gap(4.)
            .child(button("Save").accent().name("Save draft").on_click(1))
            .child(button("Delete").disabled().name("Delete draft").on_click(2))
            .child(radio_button("Private").selected(true).on_select(3))
            .child(widget::progress_bar("Upload", 4, Progress::Percent(255)))
            .child(widget::progress_ring("Sync", 5, Progress::Percent(34)))
            .child(list_row("Archive").selected(true).on_select(6))
            .into_element()
    });
    let mut bound: TestApp<u8> = TestApp::new(240., 192., |_| {
        column()
            .gap(4.)
            .child(
                button(bind("save", || "Save".to_owned()))
                    .accent()
                    .name("Save draft")
                    .on_click(1),
            )
            .child(
                button(bind("delete", || "Delete".to_owned()))
                    .disabled()
                    .name("Delete draft")
                    .on_click(2),
            )
            .child(
                radio_button("Private")
                    .selected(bind("private", || true))
                    .on_select(3),
            )
            .child(widget::progress_value("upload", 4, "Upload", false, || 201))
            .child(widget::progress_value("sync", 5, "Sync", true, || 34))
            .child(
                list_row("Archive")
                    .selected(bind("archive", || true))
                    .on_select(6),
            )
            .into_element()
    });
    let original = fixed.snapshot(|id| id.to_string());
    original.assert_matches(&bound.snapshot(|id| id.to_string()));
    assert_eq!(original.nodes[0].name(), "Save draft");
    assert_eq!(original.nodes[1].name(), "Delete draft");
    assert_eq!(original.nodes[1].kind(), &Kind::DisabledButton);
    assert_eq!(original.nodes[2].kind(), &Kind::Choice(true));
    assert_eq!(original.nodes[3].kind(), &Kind::Progress(0, 100, 100));
    assert_eq!(original.nodes[5].kind(), &Kind::ListItem(true));
    for app in [&mut fixed, &mut bound] {
        assert_eq!(app.click(10., 48.), None);
        assert_eq!(app.click(10., 80.), Some(3));
    }
}

#[test]
fn radio_binding_updates_without_rebuilding_adjacent_static_controls() {
    let mut app = TestApp::with_model(
        240.,
        144.,
        None,
        |model, env| {
            let selected = model
                .get_or_insert_with(|| env.runtime.signal(false))
                .clone();
            column::<u8, ()>()
                .child(button("Before").on_click(1u8))
                .child(
                    radio_button("Private")
                        .selected(bind("private", move || selected.get()))
                        .on_select(2),
                )
                .child(widget::hyperlink("More", 3))
                .into_element()
        },
        |_, _| false,
    );
    let old = app.snapshot(|id| id.to_string());
    app.model.as_ref().unwrap().set(true);
    assert!(app.refresh());
    let stats = app.stats();
    assert_eq!(stats.path, mica_core::FramePath::Replay);
    assert_eq!((stats.projected, stats.built, stats.measured), (1, 0, 0));
    let updated = app.snapshot(|id| id.to_string());
    assert_eq!(updated.changes_since(&old).properties, ["2"]);
    assert_eq!(updated.nodes[1].kind(), &Kind::Choice(true));
    app.redraw();
    updated.assert_matches(&app.snapshot(|id| id.to_string()));
}
