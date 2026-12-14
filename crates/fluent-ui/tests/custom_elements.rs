//! Integration boundary. No internal Ui, native HWND or input table access.
use fluent_ui::{
    Element, ItemsRepeater, Key, Pointer,
    draw::{fill_rounded_rect, rect_f},
    input::{Navigation, Phase, ScrollOffset},
    layout::Size,
    rgb,
    testing::TestApp,
    theme::ThemePalette,
    uia::{Kind, Request},
    window::Event,
};

fn volume(value: i32, enabled: bool) -> Element<'static, u8> {
    Element::custom(
        value,
        |_, c| c.constrain(Size::new(128., 32.)),
        move |value, ctrl| {
            if !enabled {
                ctrl.passive(1, "Volume", Kind::Slider(0, 100, value));
                return;
            }
            let state = ctrl.slider(1, "Volume", value, (0, 100));
            let focused = ctrl.focused(state.button.node);
            ctrl.paint(|s, r| {
                let track = rect_f(
                    r.left + 12.,
                    r.top + 14.,
                    (r.right - r.left - 24.) * state.fraction,
                    4.,
                );
                fill_rounded_rect(
                    s.rt,
                    track,
                    2.,
                    if focused {
                        s.pal.accent
                    } else {
                        s.pal.text_secondary
                    },
                );
                fill_rounded_rect(
                    s.rt,
                    rect_f(track.right - 6., track.top - 4., 12., 12.),
                    6.,
                    s.pal.accent,
                );
            });
        },
    )
}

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
                move |name| Element::button(name.as_str(), id, false),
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
fn external_skin_reuses_range_input_and_accessibility_at_high_dpi() {
    let mut app = TestApp::with_model(
        160.,
        32.,
        (50, true),
        |m, _| volume(m.0, m.1),
        |m, e| {
            if let Event::Set(1, v) = e {
                m.0 = v;
                return true;
            }
            false
        },
    );
    app.theme(ThemePalette::standard(true, rgb(0x336699)), 192);
    let id = app.node_at(0).unwrap();
    assert_eq!(app.tab(), Some(id));
    assert_eq!(app.key(39, false), Navigation::Set(1, 51));
    assert_eq!(app.model.0, 51);
    assert!(!app.request(id, Request::Set(101)));
    assert!(app.request(id, Request::Set(36)));
    let snapshot = app.snapshot(|_| "volume".into());
    assert_eq!(snapshot.size, (320, 64));
    assert_eq!(snapshot.nodes[0].kind(), &Kind::Slider(0, 100, 36));
    assert!(snapshot.nodes[0].focused());
    assert_eq!(app.find(|_| "volume".into(), "volume"), Some(id));
    assert_eq!(app.pointer(Phase::Down, 159., 10.), Pointer::Set(1, 100));
    assert!(app.runtime().captured());
    app.cancel_capture();
    assert!(!app.runtime().captured());
    app.pointer(Phase::Move, 0., 10.);
    assert_eq!(app.model.0, 100);
    app.model.1 = false;
    app.redraw();
    assert_eq!(app.tab(), None);
    assert!(!app.request(app.node_at(0).unwrap(), Request::Set(0)));
    assert_eq!(app.pointer(Phase::Down, 10., 10.), Pointer::Idle);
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
                    Element::button(format!("Row {id}"), id, false)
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
                    Element::button(i.to_string(), i, false)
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
