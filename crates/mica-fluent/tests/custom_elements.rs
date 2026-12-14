//! Application components can embed Fluent controls and custom layouts.
use mica_core::{
    Element, ItemsRepeater, Key, draw::rect_f, input::ScrollOffset, layout::Size, testing::TestApp,
};
use mica_fluent::prelude::button;

#[test]
fn component_state_lives_until_its_key_leaves_the_tree() {
    use std::{cell::Cell, rc::Rc};
    let disposed = Rc::new(Cell::new(0));
    let mut app = TestApp::with_model(
        120.,
        32.,
        (1u64, disposed.clone()),
        |model, _| {
            let counter = model.1.clone();
            let id = model.0;
            Element::<u64>::component(
                Key("editor", id),
                move |scope| {
                    scope.on_cleanup(move || counter.set(counter.get() + 1));
                    format!("Editor {id}")
                },
                move |name| button(name.as_str()).on_click(id),
            )
        },
        |_, _| false,
    );
    let first = app.tab().unwrap();
    app.redraw();
    assert_eq!(app.focused_node(), Some(first));
    assert_eq!(disposed.get(), 0);
    app.model.0 = 2;
    app.redraw();
    assert_eq!(disposed.get(), 1);
    assert!(app.focused_node().is_none());
    assert_ne!(app.node_at(0), Some(first));
    drop(app);
    assert_eq!(disposed.get(), 2);
}

#[test]
fn external_panel_reflows_children_and_clips_hit_testing_on_scroll() {
    let mut app = TestApp::with_model(
        200.,
        64.,
        (ScrollOffset::default(), 32.),
        |model, _| {
            let panel = Element::<u64>::custom_panel(
                (0..6).map(|id| {
                    button(format!("Row {id}"))
                        .on_click(id)
                        .key(Key("row", id))
                        .sized(160., if id == 1 { model.1 } else { 32. })
                }),
                |limits, children| {
                    let width = limits.max_size().width;
                    let mut y = 0.;
                    let slots = children
                        .iter()
                        .map(|child| {
                            let h = child.height_for(width);
                            let slot = rect_f(0., y, width, h);
                            y += h;
                            slot
                        })
                        .collect();
                    (Size::new(width, y), slots)
                },
            );
            Element::scroll_view(&model.0, panel, 64.)
        },
        |_, _| false,
    );
    let next = app.node_at(2);
    assert_eq!(app.wheel((56., 28.), 32.), 0.);
    assert_eq!(app.node_at(2), next);
    assert_eq!(app.click(56., 49.), Some(2));
    assert_eq!(app.click(56., 65.), None);
    app.model.1 = 60.;
    app.redraw();
    assert_eq!(app.click(56., 49.), Some(1));
    assert_eq!(app.node_at(2), next);
    assert_eq!(app.wheel((56., 28.), 160.), 36.);
    assert_eq!(app.click(56., 49.), Some(5));
}

#[test]
fn external_virtual_panel_only_builds_rows_near_the_viewport() {
    let mut app = TestApp::with_model(
        200.,
        100.,
        (ItemsRepeater::new(1_000_000, 32.), 0usize),
        |model, _| {
            let (rows, builds) = model;
            Element::<usize>::items_repeater(
                "pages",
                "Pages",
                rows,
                |i| i as u64,
                move |i| {
                    *builds += 1;
                    button(i.to_string()).on_click(i)
                },
            )
        },
        |_, _| false,
    );
    assert!(app.model.0.reveal(999_999));
    app.redraw();
    assert!(app.model.1 < 32);
    assert_eq!(app.click(80., 96.), Some(999_999));
}
