use super::*;
use crate::{draw::rect_f, testing::TestApp, uia::Kind};
use std::{
    cell::Cell,
    panic::{AssertUnwindSafe, catch_unwind},
    rc::Rc,
};

type View = Element<'static, u8>;

#[test]
fn a_view_cannot_consume_the_factory_before_the_parent_can_supply_its_mount() {
    let creations = Rc::new(Cell::new(0));
    let calls = creations.clone();
    let mut app = TestApp::new(200., 80., move |_| {
        let before = calls.get();
        let count = calls.clone();
        let component = View::component(
            "component",
            move |_| {
                count.set(count.get() + 1);
                0u8
            },
            |state| {
                *state += 1;
                Element::interactive(*state, "Value", Kind::Button, |_, _, _, _| {}).key("content")
            },
        );
        let frame = rect_f(0., 0., 200., 80.);
        assert_eq!(component.section("component".into(), frame), Some(frame));
        for read in [false, true] {
            let failure = catch_unwind(AssertUnwindSafe(|| {
                if read {
                    component.section("content".into(), frame);
                } else {
                    component.height_for(200.);
                }
            }))
            .unwrap_err();
            assert!(
                failure
                    .downcast_ref::<String>()
                    .unwrap()
                    .contains("Element::prepare")
            );
        }
        let component = component.sized(100., 20.);
        assert_eq!(component.height_for(200.), 20.);
        assert_eq!(calls.get(), before);
        component
    });
    for expected in 1..=3 {
        assert_eq!(app.runtime().get(0).unwrap().action, expected);
        assert_eq!(creations.get(), 1);
        app.redraw();
    }
}

#[test]
fn a_custom_host_can_prepare_then_probe_the_same_borrowed_child_it_presents() {
    let mut app = TestApp::new(200., 80., |_| {
        View::empty().scope(|_, ui, area| {
            let component = View::component(
                "counter",
                |_| 0u8,
                |count| {
                    *count += 1;
                    Element::interactive(*count, "Value", Kind::Button, |_, _, _, _| {})
                        .key("button")
                        .sized(100., *count as f32 * 16.)
                },
            );
            component.prepare(ui);
            let slot = rect_f(area.left, area.top, 100., component.height_for(100.));
            assert_eq!(component.section("button".into(), slot), Some(slot));
            component.present(ui, slot);
        })
    });
    assert_eq!(app.runtime().get(0).unwrap().area.bottom, 16.);
    app.redraw();
    assert_eq!(app.runtime().get(0).unwrap().area.bottom, 32.);
}

#[test]
fn a_standalone_probe_cannot_displace_a_live_mount() {
    let mut input = WindowRuntime::<u8>::default();
    input.begin_pass(false);
    input.retained("same", |_| 17u8, |_, _| {});
    input.end_pass();

    let probe = View::component(
        "same",
        |_| 1u8,
        |n| Element::empty().sized(100., *n as f32 * 12.).key("content"),
    );
    assert_eq!(probe.height_for(100.), 12.);
    let area = rect_f(0., 0., 100., 12.);
    assert_eq!(probe.section("content".into(), area), Some(area));
    input.begin_pass(false);
    assert!(
        catch_unwind(AssertUnwindSafe(
            || probe.prepare_under(&mut input, Parent::Root)
        ))
        .is_err()
    );
    let kept = input.retained("same", |_| 0u8, |_, state| *state);
    assert_eq!(kept, 17);
    input.end_pass();
}
