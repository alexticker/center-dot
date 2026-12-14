//! Input state belongs to the mounted control, including when multiple
//! controls in the same slot share an application command.
use mica_fluent::{
    input::{Phase, Pointer},
    prelude::*,
    testing::TestApp,
    uia::Request,
    window::Event,
};

#[test]
fn a_slider_replaced_during_its_change_event_cannot_click_the_new_button() {
    let mut app = TestApp::<u8, _>::with_model(
        240.,
        48.,
        (false, 0),
        |(changed, _), _| {
            if *changed {
                button("Save").on_click(1)
            } else {
                slider().value(50).on_change(1)
            }
            .key("slot")
        },
        |(changed, clicks), event| match event {
            Event::Set(1, _) => {
                *changed = true;
                true
            }
            Event::Activate(1) => {
                *clicks += 1;
                true
            }
            _ => false,
        },
    );
    let slider = app.node_at(0).unwrap();
    assert!(matches!(
        app.pointer(Phase::Down, 50., 18.),
        Pointer::Set(1, _)
    ));
    assert!(app.model.0);
    assert_eq!(app.pointer(Phase::Up, 50., 18.), Pointer::Idle);
    assert_eq!(app.model.1, 0);
    assert_ne!(app.node_at(0), Some(slider));
    assert!(!app.request(slider, Request::Focus));
    assert_eq!(app.click(50., 18.), Some(1));
    assert_eq!(app.model.1, 1);
}

#[test]
fn a_switch_preserves_focus_across_value_changes_but_retires_on_replacement() {
    let mut app = TestApp::<u8, _>::with_model(
        180.,
        32.,
        Some(false),
        |checked, _| {
            match *checked {
                Some(value) => toggle_switch().checked(value).on_change(1),
                None => button("Open").on_click(1),
            }
            .key("slot")
        },
        |_, _| false,
    );
    let original = app.tab().unwrap();
    app.pointer(Phase::Move, 150., 16.);
    app.model = Some(true);
    app.redraw();
    assert_eq!(app.focused_node(), Some(original));
    assert_eq!(app.runtime().hovered_node(), Some(original));
    app.model = None;
    app.redraw();
    assert_eq!(app.focused_node(), None);
    assert_eq!(app.runtime().hovered_node(), None);
    assert!(!app.request(original, Request::Activate));
    assert!(!app.semantics(|_| "slot".into())[0].focused());
    assert_eq!(app.enter(), None);
}
