use super::{super::*, Toggle};
use crate::{
    draw::rect_f,
    input::{EventResponse::*, PointerDevice, PointerKind::*},
    uia::{Kind, Request},
};
use std::cell::RefCell;

fn button(action: u8) -> Element<'static, u8> {
    Element::interactive(action, "Target", Kind::Button, |_, _, _, _| {}).sized(80., 28.)
}

#[test]
fn capture_and_bubble_keep_the_source_across_action_mapping() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let events = log.clone();
    let mut app = TestApp::<u8, _>::with_model(
        160.,
        80.,
        vec![],
        move |_, _| {
            let record = |label| {
                let events = events.clone();
                move |e: crate::input::RoutedEvent<'_, u8>| {
                    if let Event::Activate(a) = *e.event {
                        events.borrow_mut().push((label, a, e.target));
                    }
                    Pass
                }
            };
            Element::stack(
                0.,
                [
                    button(1).key("one"),
                    button(1)
                        .key("two")
                        .on_event(record("target"))
                        .map_action(|v| v + 4)
                        .capture_event(record("inner"))
                        .shortcut(Shortcut::new(83).ctrl().shift()),
                ],
            )
            .capture_event(record("root"))
            .on_event(record("bubble"))
        },
        |model, event| {
            if let Event::Activate(a) = event {
                model.push(a);
            }
            false
        },
    );
    let first = app.node_at(0).unwrap();
    let id = app.node_at(1).unwrap();
    assert!(app.focus_node(first));
    app.pointer(Phase::Move, 5., 5.);
    assert!(app.request(id, Request::Activate));
    assert_eq!(
        *log.borrow(),
        [
            ("root", 1, id),
            ("inner", 1, id),
            ("target", 1, id),
            ("bubble", 5, id)
        ]
    );
    assert_eq!(app.key_with_modifiers(83, true, false), Navigation::Pass);
    assert_eq!(
        app.key_with_modifiers(83, true, true),
        Navigation::Activate(1)
    );
    assert_eq!(app.focused_node(), Some(first));
    assert_eq!(app.model, [5, 5]);
    assert_eq!(log.borrow()[7], ("bubble", 5, id));
}

#[test]
fn handled_and_remapped_preview_keys_never_enter_the_inner_target() {
    let mut app = TestApp::<u8, _>::with_model(
        120.,
        40.,
        vec![],
        |_, _| {
            button(1)
                .on_action(|_| panic!("intercepted action reached the button"))
                .capture_event(|e| match e.event {
                    Event::Key { code: 32, .. } => Handled,
                    Event::Key { code: 13, .. } => Emit(8),
                    _ => Pass,
                })
                .map_action(|a| a + 1)
        },
        |model, event| {
            match event {
                Event::Activate(a) => model.push(a),
                Event::Key { code: 32 | 13, .. } => panic!("intercepted key reached the window"),
                _ => {}
            }
            false
        },
    );
    app.tab();
    assert_eq!(app.key(32, false), Navigation::Handled);
    assert_eq!(app.key(13, false), Navigation::Handled);
    assert_eq!(app.model, [9]);
}

#[test]
fn tab_arrow_groups_and_shortcuts_respect_scopes_and_disabled_targets() {
    let shortcut = Shortcut::new(65).alt();
    let mut app = TestApp::<u8>::new(240., 180., move |_| {
        let disabled = Element::control(
            (),
            |_, _| Default::default(),
            |(), ui, r| {
                ui.input.passive(r, 9, || ("Disabled".into(), Kind::Button));
            },
        )
        .shortcut(shortcut);
        Element::stack(
            0.,
            [
                button(1),
                disabled,
                Element::stack(0., [button(2), button(3).shortcut(shortcut)]).focus_scope(),
                button(4),
            ],
        )
        .selection_group(false)
    });
    assert_eq!(app.tab(), app.node_at(0));
    assert_eq!(app.tab(), app.node_at(2));
    assert_eq!(app.shift_tab(), app.node_at(3));
    assert_eq!(app.tab(), app.node_at(2));
    assert_eq!(app.key(37, false), Navigation::Select(3));
    assert_eq!(app.key(39, false), Navigation::Select(2));
    assert_eq!(app.shortcut(shortcut), Navigation::Activate(3));
    assert_eq!(app.focused_node(), app.node_at(2));
    assert!(app.focus_node(app.node_at(4).unwrap()));
    assert_eq!(app.tab(), app.node_at(0));
}

#[test]
fn pointer_capture_handles_secondary_click_double_click_and_wheel_without_default_activation() {
    let mut app = TestApp::<u8, _>::with_model(
        120.,
        40.,
        vec![],
        |_, _| {
            button(1)
                .on_pointer(|_, e| match e.kind {
                    SecondaryUp => Emit(2),
                    DoubleClick => Emit(3),
                    Wheel(d) if d > 0. => Emit(4),
                    _ => Pass,
                })
                .capture_pointer(|_, e| {
                    if matches!(e.kind, Down) {
                        Handled
                    } else {
                        Pass
                    }
                })
                .map_action(|a| a + 10)
        },
        |model, event| {
            if let Event::Activate(a) = event {
                model.push(a);
            }
            false
        },
    );
    assert_eq!(app.click(5., 5.), None);
    for kind in [SecondaryDown, SecondaryUp, DoubleClick, Up] {
        assert_eq!(
            app.pointer_event(PointerEvent::mouse(kind, (4., 4.))),
            Pointer::Idle
        );
    }
    assert_eq!(app.wheel((4., 4.), 32.), 0.);
    assert_eq!(app.wheel((4., 4.), -32.), -32.);
    assert!(!app.runtime().captured());
    assert_eq!(app.model, [12, 13, 14]);
}

#[test]
fn a_claimed_drag_tracks_the_pressed_source_and_ignores_unrelated_releases() {
    let events = Rc::new(RefCell::new(Vec::new()));
    let log = events.clone();
    let mut app = TestApp::<u8>::new(200., 100., move |_| {
        let log = log.clone();
        button(1)
            .on_pointer(move |id, e| {
                log.borrow_mut().push((id, e.kind, e.device));
                if matches!(e.kind, DragStart(_)) {
                    Handled
                } else {
                    Pass
                }
            })
            .at(rect_f(0., 0., 80., 30.))
    });
    let target = app.node_at(0).unwrap();
    let touch = |kind, x| PointerEvent {
        kind,
        position: (x, 10.),
        device: PointerDevice::Touch,
        id: 17,
        modifiers: Modifiers::default(),
    };
    app.pointer_event(touch(Down, 10.));
    app.pointer_event(touch(Move, 11.));
    app.pointer_event(touch(Move, 100.));
    app.pointer_event(PointerEvent {
        id: 18,
        ..touch(Up, 20.)
    });
    assert!(app.runtime().captured());
    app.pointer_event(touch(Move, 110.));
    assert_eq!(app.pointer_event(touch(Up, 10.)), Pointer::Idle);
    assert!(!app.runtime().captured());
    assert!(app.runtime().hovered_node().is_none());
    let start = (10., 10.);
    assert_eq!(
        *events.borrow(),
        [Down, Move, DragStart(start), Drag(start), DragEnd(start)].map(|kind| (
            target,
            kind,
            PointerDevice::Touch
        ))
    );
    app.pointer_event(PointerEvent {
        device: PointerDevice::Pen,
        ..touch(Down, 5.)
    });
    app.cancel_capture();
    assert_eq!(
        events.borrow().last(),
        Some(&(target, Cancel, PointerDevice::Pen))
    );
    assert!(!app.runtime().captured());
}

#[test]
fn editor_navigation_uses_the_same_wrapped_directwrite_lines_as_automation() {
    use crate::{
        draw::multiline_layout,
        text::{Editor, Geometry, TextEdit},
    };
    let text = "alpha beta gamma delta epsilon zeta eta theta iota kappa lambda\nnew line";
    let mut app = TestApp::<u8, _>::with_model(
        80.,
        65.,
        TextEdit::multiline(text),
        |edit, _| {
            Element::control(
                (),
                |_, _| Default::default(),
                move |(), ui, area| {
                    let geometry = Geometry {
                        line: Some(multiline_layout(ui.dw, edit.text(), 80.).unwrap()),
                        clip: area,
                        multiline: true,
                        origin: Default::default(),
                    };
                    ui.input.register(area, 1, || {
                        ("Text".into(), Kind::Text(edit.text().to_owned()))
                    });
                    ui.input.attach_editor(|| Editor {
                        selection: edit.selection(),
                        caret: edit.caret(),
                        policy: edit.policy(),
                        geometry: geometry.clone(),
                    });
                    edit.cache_hit(geometry);
                },
            )
        },
        |edit, event| match event {
            Event::Key { code, ctrl, shift } => edit.input(code, ctrl, shift, None, |_| false),
            Event::PlaceCaret { x, y, extend, .. } => edit.place_caret_at(x, y, extend),
            Event::Activate(_) => panic!("selection must not invoke the editor"),
            _ => false,
        },
    );
    app.tab();
    let lines = app.semantics(|_| "text".into())[0]
        .editor
        .as_ref()
        .unwrap()
        .geometry
        .lines(text);
    assert!(lines.len() > 4);
    app.model.set_caret(lines[1] + 1, false);
    app.key(36, false);
    assert_eq!(app.model.caret(), lines[1]);
    app.key(35, true);
    assert_eq!(app.model.selection(), lines[1]..lines[2]);
    app.key_with_modifiers(36, true, false);
    assert_eq!(app.model.caret(), 0);
    app.key(34, false);
    assert!(app.model.caret() >= lines[2]);
    app.key(33, false);
    assert_eq!(app.model.caret(), 0);
    assert!(app.model.select_word_at(4., 6.));
    assert_eq!(app.model.selected_text(), "alpha");
    app.model.set_read_only(true);
    app.redraw();
    app.pointer(Phase::Down, 0., 6.);
    assert!(app.runtime().captured());
    app.pointer(Phase::Move, 120., 6.);
    let selected = app.model.selection();
    assert_eq!(selected.start, 0);
    assert!(!selected.is_empty());
    app.pointer(Phase::Up, 120., 6.);
    assert!(!app.runtime().captured());
    assert_eq!(app.focused_node(), app.node_at(0));
    assert_eq!(
        app.semantics(|_| "text".into())[0].text_selection(),
        Some((selected.clone(), selected.end))
    );
}

#[test]
fn a_local_handler_survives_retained_patches_and_animation_only_ticks() {
    let mut app = TestApp::<u8, _>::with_model(
        480.,
        320.,
        None,
        |model, env| {
            let signal = model
                .get_or_insert_with(|| env.runtime.signal(false))
                .clone();
            let toggle = signal.clone();
            Element::bound("toggle", 1, move || Toggle(signal.get()))
                .on_action(move |_| {
                    toggle.set(!toggle.get());
                    Handled
                })
                .at(rect_f(16., 16., 100., 24.))
        },
        |_, e| {
            assert!(!matches!(e, Event::Activate(_)));
            false
        },
    );
    app.advance(Duration::ZERO);
    assert!(!app.tick(Duration::ZERO));
    let id = app.node_at(0).unwrap();
    assert!(app.request(id, Request::Activate));
    assert!(app.model.as_ref().unwrap().get());
    assert_eq!(app.stats().built, 0);
    assert!(app.tick(Duration::from_millis(30)));
    assert!(app.last_damage().area() < 12_000);
    assert!(app.tick(Duration::from_millis(250)));
    assert!(!app.tick(Duration::from_millis(16)));
    assert!(app.request(id, Request::Activate));
    assert!(!app.model.as_ref().unwrap().get());
    assert_eq!(app.stats().built, 0);
}
