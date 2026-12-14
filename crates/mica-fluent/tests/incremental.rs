use mica_core::{FramePath, ItemsRepeater, input::Phase, prelude::*, testing::TestHost};
use mica_fluent::{Fluent, prelude::*};
use std::time::Duration;

#[test]
fn moving_across_a_thousand_rows_only_projects_changed_targets() {
    let mut app = TestHost::<u64, _, (), Fluent>::with_model(
        320.,
        190.,
        (None, 0usize, None),
        |(items, builds, value), env| {
            let label = value
                .get_or_insert_with(|| env.runtime.signal(0_u32))
                .clone();
            let ids = items
                .get_or_insert_with(|| env.runtime.signal((0_u64..1000).collect::<Vec<_>>()))
                .clone();
            Element::keyed_stack("stack", 0., ids, move |id| {
                *builds += 1;
                let current = label.clone();
                button(bind(Key("row", id), move || {
                    if id == 3 {
                        current.get().to_string()
                    } else {
                        format!("Row {id}")
                    }
                }))
                .on_click(id)
            })
        },
        |_, _| false,
    );
    app.advance(Duration::ZERO);
    app.model.1 = 0;
    app.pointer(Phase::Move, 32., 48.);
    assert_eq!(app.model.1, 0);
    assert_eq!(app.stats().projected, 1);
    assert_eq!(app.stats().path, FramePath::Replay);
    app.pointer(Phase::Move, 32., 84.);
    assert_eq!(app.stats().projected, 2);
    assert!(app.tick(Duration::from_millis(50)));
    assert!(app.stats().projected <= 2);
    assert_eq!(app.model.1, 0);
    app.model.2.as_ref().unwrap().set(1);
    app.refresh();
    assert_eq!(app.stats().built, 0);
    assert_eq!(app.stats().measured, 0);
    assert!(app.stats().projected <= 3);
    assert!(app.tick(Duration::from_secs(1)));
    assert!(!app.tick(Duration::from_secs(1)));
    assert_eq!(app.model.1, 0);
}

#[test]
fn live_row_height_updates_the_next_row_at_unchanged_width() {
    let mut app = TestHost::<usize, _, (), Fluent>::with_model(
        320.,
        190.,
        (ItemsRepeater::new(80, 32.), None),
        |(rows, signal), env| {
            let height = signal
                .get_or_insert_with(|| env.runtime.signal(32_u32))
                .clone();
            Element::items_repeater(
                "rows",
                "Rows",
                rows,
                |i| i as u64,
                move |i| {
                    let make = move |h| button(i.to_string()).on_click(i).sized(200., h as f32);
                    if i == 0 {
                        let height = height.clone();
                        Element::watch(move || height.get(), make)
                    } else {
                        make(32)
                    }
                },
            )
        },
        |_, _| false,
    );
    assert_eq!(app.runtime().get(1).unwrap().area.top, 32.);
    let height = app.model.1.clone().unwrap();
    for h in [80, 48, 32] {
        height.set(h);
        assert!(app.refresh());
        assert_eq!(app.runtime().get(1).unwrap().area.top, h as f32);
        assert_eq!(app.model.0.extent(), 79. * 32. + h as f64);
    }
}

#[test]
fn fluent_button_defaults_are_scoped_and_overridable() {
    let app = TestHost::<u8, (), (), Fluent>::new(200., 180., |_| {
        let group = Element::provide(ButtonStyle { accent: true }, || {
            Element::stack(
                8.,
                [
                    button("Save").on_click(1),
                    button("More").accent_if(false).on_click(2),
                ],
            )
        });
        Element::stack(8., [group, button("More").on_click(3)])
    });
    let fill = |id| {
        let r = app.runtime().get(id).unwrap().area;
        app.pixel((r.left + 12.) as i32, (r.top + 12.) as i32)
    };
    assert_ne!(fill(0), fill(1));
    assert_eq!(fill(1), fill(2));
}
