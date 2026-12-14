//! The assertions exercise the public tree and both sides of the projection.
use crate::{
    Element, FrameStats, Key, Pointer, input::Phase, layout::Track, reactive::Signal,
    testing::TestApp, uia::Kind,
};

#[test]
fn updates_beyond_the_client_do_not_lose_accessibility_or_repaint_visible_rows() {
    let mut app = TestApp::with_model(
        180.,
        120.,
        None,
        |model, env| {
            let count = model.get_or_insert_with(|| env.runtime.signal(0));
            Element::<u32>::stack(
                0.,
                (0..1000).map(|id| {
                    let count = count.clone();
                    crate::widget::button_text(Key("row", id.into()), id, false, move || {
                        if id == 999 {
                            count.get().to_string()
                        } else {
                            id.to_string()
                        }
                    })
                }),
            )
        },
        |_, _| false,
    );
    let before = app.snapshot(|n| n.to_string());
    for n in 1..100 {
        app.model.as_ref().unwrap().set(n);
    }
    assert!(app.refresh());
    let after = app.snapshot(|n| n.to_string());
    assert_eq!(app.stats().projected, 1);
    assert_eq!(after.nodes[999].name(), "99");
    assert_eq!(after.pixels, before.pixels);
    assert_eq!(after.changes_since(&before).properties, ["999"]);
    app.runtime()
        .invalidate(crate::draw::rect_f(-200., -200., 20., 20.));
    assert!(!app.refresh());
}

#[test]
fn changing_one_row_does_not_scan_rebuild_or_remeasure_its_siblings() {
    let mut costs = Vec::new();
    for rows in [100, 1000] {
        let mut app = TestApp::with_model(
            196.,
            320.,
            None,
            move |state, env| {
                let source = state.get_or_insert_with(|| env.runtime.signal(0u32));
                Element::<u32>::stack(
                    0.,
                    (0..rows).map(|id| {
                        let source = source.clone();
                        crate::widget::button_text(Key("row", id.into()), id, false, move || {
                            if id == 3 {
                                source.get().to_string()
                            } else {
                                format!("Row {id}")
                            }
                        })
                    }),
                )
            },
            |_, _| false,
        );
        let previous = app.node_at(4);
        app.model.as_ref().unwrap().set(1);
        assert!(app.refresh());
        let stats = app.stats();
        assert_eq!(stats.projected, 1);
        assert_eq!((stats.built, stats.measured, stats.arranged), (0, 0, 0));
        assert!(stats.visited <= 3);
        assert_eq!(stats.cached_commands, rows as usize);
        costs.push((stats.path, stats.visited, stats.painted));
        assert_eq!(previous, app.node_at(4));
        let semantic = app.semantics(|n| n.to_string());
        assert_eq!(semantic[3].name(), "1");
        assert_eq!(semantic[4].name(), "Row 4");
        assert_eq!(app.click(50., 145.), Some(4));
        assert!(!app.refresh());
    }
    assert_eq!(costs[0], costs[1]);
}

#[test]
fn disjoint_selections_change_two_targets_and_replay_neighboring_pixels() {
    let mut app = TestApp::with_model(
        200.,
        400.,
        None,
        |model, env| {
            let (value, selector, _scope) = model.get_or_insert_with(|| {
                let value = env.runtime.signal(1u32);
                let scope = env.runtime.scope();
                let selected = scope.selector(value.clone());
                (value, selected, scope)
            });
            let _ = value;
            Element::<u32>::stack(
                0.,
                (0..10u32).map(|id| {
                    let selected = selector.clone();
                    crate::widget::check_state(
                        Key("check", id.into()),
                        id,
                        format!("Row {id}"),
                        move || Some(selected.is(id)),
                    )
                }),
            )
        },
        |_, _| false,
    );
    let initial = app.snapshot(|id| id.to_string());
    let (value, _, _) = app.model.as_ref().unwrap();
    value.set(7);
    assert!(app.refresh());
    assert_eq!(app.stats().projected, 2);
    assert_eq!(app.last_damage().rects().len(), 2);
    let before = app.snapshot(|id| id.to_string());
    let changes = before.changes_since(&initial);
    assert!(!changes.structure);
    assert_eq!(changes.properties, ["1", "7"]);
    assert_eq!(before.nodes[7].kind(), &Kind::Toggle(true));
    assert_eq!(before.nodes[1].kind(), &Kind::Toggle(false));
    app.redraw();
    let full = app.snapshot(|id| id.to_string());
    before.assert_matches(&full);
    assert_eq!(full.changes_since(&before), Default::default());
}

#[test]
fn a_reorder_preserves_focus_and_removing_the_pressed_item_cancels_its_action() {
    let mut app = TestApp::with_model(
        180.,
        150.,
        vec![1u64, 2, 3],
        |ids, _| {
            Element::<u8>::stack(
                0.,
                ids.iter().map(|&id| {
                    crate::widget::button(format!("{id}"), 7, false).key(Key("item", id))
                }),
            )
        },
        |_, _| false,
    );
    let second = app.node_at(1).unwrap();
    assert!(app.focus_node(second));
    app.model.reverse();
    app.model.rotate_left(1);
    app.redraw();
    assert_eq!(Some(second), app.node_at(0));
    assert_eq!(app.focused_node(), Some(second));
    app.pointer(Phase::Down, 48., 10.);
    app.model.remove(0);
    app.redraw();
    assert_eq!(app.pointer(Phase::Up, 48., 10.), Pointer::Idle);
    assert_ne!(app.node_at(0), Some(second));
}

#[test]
fn measured_text_uses_its_final_width_and_reflows_siblings_after_expansion_and_shrink() {
    let mut app = TestApp::with_model(
        180.,
        380.,
        None,
        |model: &mut Option<Signal<String>>, env| {
            let text = model
                .get_or_insert_with(|| env.runtime.signal("Ready".into()))
                .clone();
            Element::<u8>::column(
                6.,
                [
                    (
                        Track::content(),
                        crate::widget::text_value("text", 1, move || text.get()),
                    ),
                    (
                        Track::fixed(32.),
                        crate::widget::button("Continue", 2, true),
                    ),
                ],
            )
            .inset([8.; 4])
        },
        |_, _| false,
    );
    let short = app.runtime().get(1).unwrap().area;
    app.model
        .as_ref()
        .unwrap()
        .set("The current monitor information is unavailable. Select a different display.".into());
    app.refresh();
    assert!(app.runtime().get(1).unwrap().area.top > short.bottom);
    app.model.as_ref().unwrap().set("Ready".into());
    app.refresh();
    assert_eq!(app.runtime().get(1).unwrap().area, short);
}

#[test]
fn zero_size_and_unmount_cancel_previous_binding_and_paint_records() {
    let mut app = TestApp::with_model(
        170.,
        140.,
        None,
        |model, env| {
            let signal = model
                .get_or_insert_with(|| env.runtime.signal(1i32))
                .clone();
            Element::<u8>::stack(
                4.,
                [crate::widget::slider_value(
                    "value",
                    1,
                    "Value",
                    (0, 100),
                    move || signal.get(),
                )],
            )
        },
        |_, _| false,
    );
    let first = app.node_at(0);
    assert!(first.is_some());
    app.resize(0., 0.);
    assert_eq!(app.node_at(0), None);
    app.model.as_ref().unwrap().set(20);
    assert!(!app.refresh());
    app.resize(170., 140.);
    assert_ne!(first, app.node_at(0));
    let FrameStats { projected, .. } = app.stats();
    assert_eq!(projected, 1);
    assert_eq!(
        app.semantics(|_| String::new())[0].kind(),
        &Kind::Slider(0, 100, 20)
    );
}

#[test]
fn a_new_declaration_rebinds_the_same_key_and_disposes_the_old_source() {
    let mut app = TestApp::with_model(
        180.,
        140.,
        (None, false, false),
        |model, env| {
            let signals = model
                .0
                .get_or_insert_with(|| [env.runtime.signal(1), env.runtime.signal(2)]);
            let value = signals[model.1 as usize].clone();
            let row = if model.2 {
                crate::widget::slider_value::<u8, ()>("row", 1, "Value", (0, 10), move || {
                    value.get()
                })
            } else {
                crate::widget::button_text("row", 1, false, move || value.get().to_string())
            };
            Element::stack(0., [row])
        },
        |_, _| false,
    );
    let first = app.node_at(0).unwrap();
    app.model.1 = true;
    app.redraw();
    assert_eq!(app.node_at(0), Some(first));
    assert_eq!(app.semantics(|_| String::new())[0].name(), "2");
    app.model.0.as_ref().unwrap()[0].set(4);
    assert!(!app.refresh());
    app.model.2 = true;
    app.redraw();
    assert_ne!(app.node_at(0), Some(first));
    assert!(!app.request(first, crate::uia::Request::Activate));
    app.model.0.as_ref().unwrap()[1].set(6);
    assert_eq!(
        app.semantics(|_| String::new())[0].kind(),
        &Kind::Slider(0, 10, 6)
    );
}

#[test]
fn equal_height_paragraphs_patch_one_row_then_reflow_matches_a_fresh_tree() {
    fn create(content: String) -> TestApp<u8, Option<Signal<String>>> {
        TestApp::with_model(
            180.,
            240.,
            None,
            move |model, env| {
                let value = model
                    .get_or_insert_with(|| env.runtime.signal(content.clone()))
                    .clone();
                Element::stack(
                    6.,
                    [
                        crate::widget::text_value("header", 1, move || value.get()),
                        crate::widget::button_text("action", 2, true, || "Action".into()),
                    ],
                )
            },
            |_, _| false,
        )
    }
    let mut app = create("First".into());
    for (i, s) in [
        "Ready",
        "Longer text with enough words to span several lines.",
        "Ready",
    ]
    .into_iter()
    .enumerate()
    {
        app.model.as_ref().unwrap().set(s.to_owned());
        assert!(app.refresh());
        if i == 0 {
            assert_eq!(app.stats().projected, 1);
        }
        let mut full = create(s.to_owned());
        app.snapshot(|a| a.to_string())
            .assert_matches(&full.snapshot(|a| a.to_string()));
    }
}

#[test]
fn intrinsic_observed_collection_keeps_focus_across_insertions_and_remeasures_after_removal() {
    let mut app = TestApp::with_model(
        200.,
        210.,
        None,
        |model, env| {
            let items = model
                .get_or_insert_with(|| env.runtime.signal(vec![2, 3]))
                .clone();
            Element::<u64>::stack(
                4.,
                [
                    Element::keyed_stack("items", 0., items, |id| {
                        crate::widget::button(id.to_string(), id, false)
                    }),
                    crate::widget::button("Done", 100, true),
                ],
            )
        },
        |_, _| false,
    );
    let first = app.node_at(0).unwrap();
    assert!(app.focus_node(first));
    let ids = app.model.clone().unwrap();
    ids.set(vec![3, 1, 2]);
    assert!(app.refresh());
    assert_eq!(app.focused_node(), Some(first));
    assert_eq!(app.node_at(2), Some(first));
    assert_eq!(app.runtime().get(3).unwrap().area.top, 100.);
    ids.set(vec![1]);
    assert!(app.refresh());
    assert_eq!(app.runtime().get(1).unwrap().area.top, 36.);
    assert_eq!(app.focused_node(), None);
}

mod intrinsic {
    use super::*;
    use crate::{
        SettingsCard,
        layout::{Constraints, Size},
    };
    type Item<'a> = Element<'a, u8>;
    #[test]
    fn single_line_labels_reserve_their_natural_width_before_flexible_fields() {
        use crate::draw::{WEIGHT_MEDIUM, WEIGHT_NORMAL, label_width};
        let label = "显示设备";
        let value = "On";
        let ink = crate::rgb(0);
        let app = TestApp::new(320., 32., move |_| {
            Item::row(
                8.,
                [
                    (
                        Track::content(),
                        crate::widget::caption(label, 14., ink).passive(1, "Label", Kind::Label),
                    ),
                    (
                        Track::flex(1.),
                        Item::empty().passive(2, "Spacer", Kind::Label),
                    ),
                    (
                        Track::content(),
                        crate::widget::centered(value, 14., ink).passive(3, "Value", Kind::Label),
                    ),
                ],
            )
        });
        let cells = [0, 1, 2].map(|i| app.runtime().get(i).unwrap().area);
        assert_eq!(cells[0].right, label_width(label, 14., WEIGHT_NORMAL));
        assert_eq!(320. - cells[2].left, label_width(value, 14., WEIGHT_MEDIUM));
        assert!(cells[0].right > 0. && cells[2].left < 320.);
        assert_eq!(cells[0].right + 8., cells[1].left);
        assert_eq!(cells[1].right + 8., cells[2].left);
    }

    #[test]
    fn overlays_and_decorators_preserve_content_measurement_during_expansion() {
        let body = Item::overlay([Item::empty().sized(90., 22.), Item::empty().sized(60., 36.)])
            .selection_group(true)
            .passive(1, "Summary", Kind::Label);
        assert_eq!(
            body.measure(Constraints::new(Size::default(), Size::new(200., 150.))),
            Size::new(90., 36.)
        );
        let card = SettingsCard::new("i", "Details");
        let closed =
            crate::widget::settings_expander(card, 2, false, Item::empty().sized(30., 120.));
        let open = crate::widget::settings_expander(card, 2, true, body);
        for width in [320., 180., 320.] {
            assert_eq!(open.height_for(width), closed.height_for(width) + 1. + 36.);
        }
    }
}
