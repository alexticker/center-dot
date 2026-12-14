use mica_core::{FramePath, draw::rect_f, prelude::*, testing::TestApp};
use std::{cell::Cell, rc::Rc, time::Duration};
fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}
fn linear() -> Transition {
    Transition::tween(ms(100), Easing::Linear)
}

#[test]
fn changes_redirect_in_flight_and_stop_requesting_frames() {
    let seen = Rc::new(Cell::new(0.));
    let output = seen.clone();
    let mut app = TestApp::<u8, _>::with_model(
        260.,
        150.,
        (None, true),
        move |(slot, visible), env| {
            let value = slot
                .get_or_insert_with(|| env.runtime.signal(0_f32))
                .clone();
            let output = output.clone();
            if !*visible {
                return Element::empty();
            }
            Element::animated_prop("progress", value, linear(), move |_, _, v: f32| {
                output.set(v)
            })
            .at(rect_f(8., 4., 150., 20.))
        },
        |_, _| false,
    );
    app.advance(Duration::ZERO);
    let target = app.model.0.clone().unwrap();
    target.set(100.);
    assert!(app.refresh());
    assert_eq!(app.stats().path, FramePath::Replay);
    assert!((seen.get() - 0.).abs() < 1e-4);
    assert!(app.tick(ms(40)));
    assert!((seen.get() - 40.).abs() < 1e-4);
    assert_eq!(
        (
            app.stats().built,
            app.stats().measured,
            app.stats().projected
        ),
        (0, 0, 0)
    );
    target.set(80.);
    target.set(0.);
    app.refresh();
    assert!((seen.get() - 40.).abs() < 1e-4);
    assert!(app.tick(ms(50)));
    assert!((seen.get() - 20.).abs() < 1e-4);
    assert!(app.tick(ms(50)));
    assert!((seen.get() - 0.).abs() < 1e-4);
    assert!(!app.tick(ms(20)));
    target.set(20.);
    app.refresh();
    assert!(app.tick(ms(30)));
    app.model.1 = false;
    app.redraw();
    target.set(30.);
    assert!(!app.tick(ms(30)));
}

#[test]
fn disabled_motion_uses_final_value_and_replay_paints_only_the_moving_visual() {
    let sample = Rc::new(Cell::new(-1.));
    let other = Rc::new(Cell::new(0));
    let (value, paints) = (sample.clone(), other.clone());
    let mut app = TestApp::<u8, _>::with_model(
        300.,
        180.,
        0_f32,
        move |target, _| {
            let (value, paints) = (value.clone(), paints.clone());
            Element::overlay([
                Element::animated("x", *target, linear(), move |_, _, v| value.set(v))
                    .at(rect_f(10., 10., 40., 40.)),
                Element::visual(move |_, _| paints.set(paints.get() + 1))
                    .at(rect_f(150., 10., 40., 40.)),
            ])
        },
        |_, _| false,
    );
    app.model = 10.;
    app.redraw();
    assert_eq!(sample.get(), 10.);
    assert!(!app.tick(ms(10)));
    app.model = 20.;
    app.redraw();
    let count = other.get();
    assert!(app.tick(ms(50)));
    assert_eq!(sample.get(), 15.);
    assert_eq!(app.stats().path, FramePath::Replay);
    assert_eq!(other.get(), count);
    assert!(app.tick(ms(100)));
    assert_eq!(sample.get(), 20.);
    assert!(!app.tick(ms(20)));
}

#[test]
fn timeline_survives_redeclaration_and_invisible_loops_are_idle() {
    let seen = Rc::new(Cell::new(-1.));
    let output = seen.clone();
    let mut app = TestApp::<u8, _>::with_model(
        180.,
        150.,
        false,
        move |hidden, _| {
            let output = output.clone();
            Element::timeline(
                "loop",
                Keyframes::new(0.).at(ms(100), 1., Easing::Linear).forever(),
                move |_, _, v| output.set(v),
            )
            .at(rect_f(0., if *hidden { 300. } else { 10. }, 50., 40.))
        },
        |_, _| false,
    );
    app.advance(ms(0));
    assert!(app.tick(ms(50)));
    assert_eq!(seen.get(), 0.5);
    app.redraw();
    assert_eq!(seen.get(), 0.5);
    app.model = true;
    app.redraw();
    assert!(!app.tick(ms(10)));
}
