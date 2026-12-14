//! Public contracts that must survive composition and a second frame.
use mica_core::{draw::rect_f, layout::Track, prelude::*, style::Resources, testing::TestApp};
use mica_fluent::prelude::*;
use std::{cell::Cell, rc::Rc};

#[test]
fn padding_and_resources_do_not_invalidate_a_thousand_siblings() {
    for padding in [0., 1.] {
        let mut app = TestApp::<u32, _>::with_model(
            200.,
            360.,
            None,
            move |model, env| {
                let value = model.get_or_insert_with(|| env.runtime.signal(0u32));
                column()
                    .padding(padding)
                    .children((0u32..1000).map(|id| {
                        let source = value.clone();
                        button(bind(Key("row", id.into()), move || {
                            if id == 0 {
                                source.get().to_string()
                            } else {
                                id.to_string()
                            }
                        }))
                        .on_click(id)
                    }))
                    .into_element()
                    .style(Resources {
                        text_scale: Some(1.25),
                        ..Default::default()
                    })
                    .key("body")
            },
            |_, _| false,
        );
        let before = app.node_at(999);
        app.model.as_ref().unwrap().set(1);
        assert!(app.refresh());
        let stats = app.stats();
        assert_eq!(
            (stats.built, stats.measured, stats.arranged, stats.projected),
            (0, 0, 0, 1)
        );
        assert!(stats.visited <= 3);
        assert_eq!(app.node_at(999), before);
        let partial = app.snapshot(|id| id.to_string());
        assert_eq!(partial.nodes[0].name(), "1");
        app.redraw();
        partial.assert_matches(&app.snapshot(|id| id.to_string()));
    }
}

#[test]
fn grid_cells_keep_their_clip_style_and_input_index_on_replay() {
    let mut app = TestApp::<u8, _>::with_model(
        280.,
        160.,
        None,
        |model, env| {
            let text = model
                .get_or_insert_with(|| env.runtime.signal(String::from("Before")))
                .clone();
            let left = button(bind("first", || "First".to_string())).on_click(1);
            let right = button(bind("second", move || text.get()))
                .accent()
                .on_click(2)
                .style(Resources {
                    accent: Some(mica_core::rgb(0x127731)),
                    ..Default::default()
                });
            Element::row(8., [(Track::flex(1.), left), (Track::flex(1.), right)])
                .at(rect_f(0., 0., 240., 36.))
                .viewport(15., 24., rect_f(12., 18., 214., 64.))
        },
        |_, _| false,
    );
    let id = app.node_at(1);
    app.model.as_ref().unwrap().set("After".into());
    assert!(app.refresh());
    assert_eq!(app.stats().built, 0);
    assert_eq!(app.stats().projected, 1);
    let partial = app.snapshot(|n| n.to_string());
    assert_eq!(app.node_at(1), id);
    assert_eq!(partial.nodes[1].name(), "After");
    app.redraw();
    partial.assert_matches(&app.snapshot(|n| n.to_string()));
    assert_eq!(app.click(200., 35.), Some(2));
    assert_eq!(app.click(235., 35.), None);
}

#[test]
fn styled_and_overlaid_sections_keep_their_arranged_positions() {
    let key = Key("row", 2);
    let second = button("second")
        .on_click::<u8, ()>(2)
        .key(key)
        .style(Resources {
            padding: Some([4., 6., 8., 10.]),
            ..Default::default()
        });
    let view = column()
        .child(button("first").on_click(1))
        .child(Element::overlay([second]))
        .into_element()
        .margins(0., 0.);
    assert_eq!(
        view.section(key, rect_f(10., 12., 240., 120.)),
        Some(rect_f(14., 50., 228., 32.))
    );
}

#[test]
fn a_borrowed_component_builds_once_and_measures_its_retained_state() {
    let standalone = Element::<u8>::component("button", |_| (), |_| button("Button").on_click(1));
    assert_eq!(standalone.height_for(200.), 32.);
    let builds = Rc::new(Cell::new(0));
    let calls = builds.clone();
    let mut app = TestApp::<u8>::new(220., 200., move |_| {
        let calls = calls.clone();
        let child = Element::component(
            "label",
            |_| (String::from("Name"), 0u32),
            move |state| {
                calls.set(calls.get() + 1);
                state.1 += 1;
                button(state.0.as_str())
                    .on_click(1)
                    .sized(120., state.1 as f32 * 32.)
            },
        );
        column()
            .child(child.style(Resources::default()))
            .child(button("Next").on_click(2))
            .into_element()
            .key("parent")
    });
    let first = app.node_at(0);
    assert_eq!(app.runtime().get(1).unwrap().area.top, 32.);
    app.redraw();
    assert_eq!(app.node_at(0), first);
    assert_eq!(app.runtime().get(1).unwrap().area.top, 64.);
    assert_eq!(builds.get(), 2);
}

#[test]
fn page_and_nested_scrollbars_replay_after_a_change_under_the_thumb() {
    for nested in [false, true] {
        let mut app = TestApp::<u32, _>::with_model(
            208.,
            142.,
            None,
            move |model, env| {
                let (value, offset) = model.get_or_insert_with(|| {
                    (
                        env.runtime.signal(0u32),
                        mica_core::input::ScrollOffset::default(),
                    )
                });
                let body = column()
                    .padding(1.)
                    .children((0u32..48).map(|id| {
                        let value = value.clone();
                        button(bind(Key("entry", id.into()), move || {
                            if id == 0 {
                                value.get().to_string()
                            } else {
                                id.to_string()
                            }
                        }))
                        .on_click(id)
                    }))
                    .into_element();
                if nested {
                    Element::scroll_view(offset, body, 142.)
                } else {
                    body.scrolling((), |_| false, 12., env.scroll, Element::empty())
                        .margins(0., 0.)
                }
            },
            |_, _| false,
        );
        app.model.as_ref().unwrap().0.set(99);
        assert!(app.refresh());
        assert_eq!(app.stats().built, 0);
        assert_eq!(app.stats().projected, 1);
        let partial = app.snapshot(|n| n.to_string());
        assert_eq!(partial.nodes[0].name(), "99");
        app.redraw();
        partial.assert_matches(&app.snapshot(|n| n.to_string()));
    }
}

#[test]
fn observed_keyed_children_reuse_state_across_reorder_and_release_removed_scopes() {
    let mut app = TestApp::<u64, _>::with_model(
        240.,
        240.,
        None,
        |model, env| {
            let order = model.get_or_insert_with(|| env.runtime.signal(vec![1, 2, 3]));
            Element::keyed_stack("order", 2., order.clone(), |id| {
                Element::component(
                    "visits",
                    |_| 0,
                    move |visits| {
                        *visits += 1;
                        button(format!("{id}/{}", *visits)).on_click(id)
                    },
                )
            })
        },
        |_, _| false,
    );
    let first = app.node_at(0);
    let second = app.node_at(1).unwrap();
    app.model.as_ref().unwrap().set(vec![3, 1, 4]);
    assert!(app.refresh());
    assert_eq!(app.node_at(1), first);
    assert!(!app.runtime().tree().contains(second));
    let names: Vec<_> = app
        .semantics(|n| n.to_string())
        .into_iter()
        .map(|n| n.name().to_owned())
        .collect();
    assert_eq!(names, ["3/2", "1/2", "4/1"]);
}

#[test]
fn scene_preserves_paint_order_for_overlapping_out_of_order_controls() {
    let mut app = TestApp::<u32, _>::with_model(
        250.,
        360.,
        None,
        |model, env| {
            let value = model.get_or_insert_with(|| env.runtime.signal(false));
            Element::overlay((0u32..25).map(|i| {
                let value = value.clone();
                button(bind(Key("layer", i.into()), move || {
                    if i == 0 && value.get() {
                        "New".into()
                    } else {
                        i.to_string()
                    }
                }))
                .on_click(i)
                .at(rect_f(
                    20. + (i % 2) as f32 * 36.,
                    (i % 8) as f32 * 39.,
                    155.,
                    32.,
                ))
            }))
        },
        |_, _| false,
    );
    app.model.as_ref().unwrap().set(true);
    assert!(app.refresh());
    assert_eq!(app.stats().built, 0);
    assert_eq!(app.stats().projected, 1);
    let updated = app.snapshot(|id| id.to_string());
    assert_eq!(updated.nodes[0].name(), "New");
    app.redraw();
    updated.assert_matches(&app.snapshot(|id| id.to_string()));
}

#[test]
fn sibling_semantic_scopes_do_not_swap_or_recreate_their_state() {
    let mut app = TestApp::<u8>::new(180., 96., |_| {
        column()
            .children((0..2).map(|id| {
                Element::component(
                    "local",
                    move |_| (id, 0),
                    move |state| {
                        state.1 += 1;
                        button(format!("{}/{}", state.0, state.1)).on_click(id)
                    },
                )
                .selection_group(true)
            }))
            .into_element()
    });
    app.redraw();
    let nodes = app.semantics(|n| n.to_string());
    assert_eq!(nodes[0].name(), "0/2");
    assert_eq!(nodes[1].name(), "1/2");
    assert_ne!(nodes[0].parent_index(), nodes[1].parent_index());
}

#[test]
fn leaf_replay_under_an_observer_yields_to_a_batched_structure_change() {
    let mut app = TestApp::<u8, _>::with_model(
        170.,
        180.,
        None,
        |model, env| {
            let (open, text) = model
                .get_or_insert_with(|| (env.runtime.signal(false), env.runtime.signal(0)))
                .clone();
            Element::observe(
                "parent",
                move || open.get(),
                move |open| {
                    let child = button(bind("child", move || text.get().to_string())).on_click(1);
                    if open {
                        column()
                            .child(child)
                            .child(button("Second").on_click(2))
                            .into_element()
                    } else {
                        child
                    }
                },
            )
            .at(rect_f(0., 0., 160., 84.))
            .invalidate_on("value")
        },
        |_, _| false,
    );
    let (open, text) = app.model.as_ref().unwrap().clone();
    text.set(1);
    assert!(app.refresh());
    assert_eq!((app.stats().built, app.stats().projected), (0, 1));
    text.set(2);
    open.set(true);
    assert!(app.refresh());
    assert_eq!(app.stats().projected, 2);
    let partial = app.snapshot(|n| n.to_string());
    assert_eq!(partial.nodes[0].name(), "2");
    assert_eq!(partial.nodes[1].name(), "Second");
    app.redraw();
    partial.assert_matches(&app.snapshot(|n| n.to_string()));
    text.set(3);
    assert!(app.runtime().invalidate_keys(["value".into()]));
    assert!(app.refresh());
    assert!(app.stats().built > 0);
}
