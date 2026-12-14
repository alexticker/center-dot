//! Exercise property bindings through real layout, paint and input projection.
use mica_core::{FramePath, prelude::*, testing::TestHost, uia::Kind};
use mica_fluent::{Fluent, prelude::*};
use std::{cell::Cell, rc::Rc};

type TestApp<A, M> = TestHost<A, M, (), Fluent>;

#[test]
fn independent_button_properties_patch_a_single_target() {
    let labels = Rc::new(Cell::new(0));
    let counted = labels.clone();
    let mut app = TestApp::<u8, _>::with_model(
        240.,
        120.,
        None,
        move |model, env| {
            let (_, label, name, accent, disabled) = model
                .get_or_insert_with(|| {
                    (
                        env.runtime.clone(),
                        env.runtime.signal(String::from("Save")),
                        env.runtime.signal("Save file"),
                        env.runtime.signal(false),
                        env.runtime.signal(false),
                    )
                })
                .clone();
            let reads = counted.clone();
            column()
                .child(
                    button(move || {
                        reads.set(reads.get() + 1);
                        label.get()
                    })
                    .name(&name)
                    .accent_if(accent)
                    .disabled_if(disabled)
                    .on_click(1),
                )
                .child(button("Cancel").on_click(2))
                .into_element()
        },
        |_, _| false,
    );
    let original = app.snapshot(|id| id.to_string());
    let before = labels.get();
    let (runtime, label, name, accent, disabled) = app.model.clone().unwrap();
    accent.set(true);
    assert!(app.refresh());
    let stats = app.stats();
    assert_eq!(stats.path, FramePath::Replay);
    assert_eq!((stats.projected, stats.measured, stats.built), (1, 0, 0));
    assert_eq!(
        labels.get(),
        before,
        "the label is independent of the accent"
    );
    let accented = app.snapshot(|id| id.to_string());
    assert!(original.pixels != accented.pixels);
    runtime.batch(|| {
        name.set("Saving file");
        label.set(String::from("Saving"));
        disabled.set(true);
    });
    assert!(app.refresh());
    assert_eq!(app.stats().path, FramePath::Replay);
    assert_eq!(app.stats().projected, 1);
    assert_eq!(labels.get(), before + 1);
    let saving = app.snapshot(|id| id.to_string());
    assert_eq!(saving.changes_since(&original).properties, ["1"]);
    assert_eq!(saving.nodes[0].name(), "Saving file");
    assert_eq!(saving.nodes[0].kind(), &Kind::DisabledButton);
    app.redraw();
    saving.assert_matches(&app.snapshot(|id| id.to_string()));
    assert_eq!(app.click(20., 16.), None);
    disabled.set(false);
    assert_eq!(app.click(20., 16.), Some(1));
}

#[test]
fn decorative_text_replays_repeatedly_without_adding_an_input_target() {
    let mut app = TestApp::<u8, _>::with_model(
        300.,
        120.,
        None,
        |model, env| {
            let value = model.get_or_insert_with(|| env.runtime.signal("0")).clone();
            column()
                .child(text(value).single_line())
                .child(text(|| "unchanged").single_line())
                .child(button("OK").on_click(1))
                .into_element()
        },
        |_, _| false,
    );
    let mut previous = app.snapshot(|id| id.to_string());
    for number in ["1", "2", "3"] {
        app.model.as_ref().unwrap().set(number);
        assert!(app.refresh());
        let stats = app.stats();
        assert_eq!(stats.path, FramePath::Replay);
        assert_eq!((stats.projected, stats.measured, stats.built), (0, 0, 0));
        let current = app.snapshot(|id| id.to_string());
        assert_eq!(current.nodes.len(), 1);
        assert_eq!(current.nodes[0].name(), "OK");
        assert!(previous.pixels != current.pixels);
        previous = current;
    }
    app.redraw();
    previous.assert_matches(&app.snapshot(|id| id.to_string()));
}

#[test]
fn reactive_text_can_publish_a_label_and_reflow_the_following_row() {
    let mut app = TestApp::<u8, _>::with_model(
        200.,
        200.,
        None,
        |model, env| {
            let (value, size) = model
                .get_or_insert_with(|| (env.runtime.signal("Line one"), env.runtime.signal(14.)))
                .clone();
            column()
                .child(text(value).size(size).on_read(1))
                .child(button("OK").on_click(2))
                .into_element()
        },
        |_, _| false,
    );
    let before = app.semantics(|id| id.to_string());
    let (value, size) = app.model.clone().unwrap();
    value.set("Line one\nLine two");
    size.set(18.);
    let after = app.semantics(|id| id.to_string());
    assert_eq!(after[0].name(), "Line one\nLine two");
    assert_eq!(after[0].kind(), &Kind::Label);
    assert!(after[1].bounds().top > before[1].bounds().top);
}

#[test]
fn range_changes_clamp_the_current_value_without_a_new_declaration() {
    let mut app = TestApp::<u8, _>::with_model(
        240.,
        120.,
        None,
        |model, env| {
            let (name, min, max, value) = model
                .get_or_insert_with(|| {
                    (
                        env.runtime.signal("Gain"),
                        env.runtime.signal(0),
                        env.runtime.signal(100),
                        env.runtime.signal(90),
                    )
                })
                .clone();
            column()
                .child(
                    slider()
                        .name(name)
                        .range(min, max)
                        .value(value)
                        .on_change(1),
                )
                .child(button("OK").on_click(2))
                .into_element()
        },
        |_, _| false,
    );
    let (name, min, max, value) = app.model.clone().unwrap();
    name.set("Volume");
    max.set(70);
    let nodes = app.semantics(|id| id.to_string());
    assert_eq!(app.stats().path, FramePath::Replay);
    assert_eq!(nodes[0].name(), "Volume");
    assert_eq!(nodes[0].kind(), &Kind::Slider(0, 70, 70));
    min.set(150);
    value.set(-2);
    let nodes = app.semantics(|id| id.to_string());
    assert_eq!(nodes[0].kind(), &Kind::Slider(150, 150, 150));
}
