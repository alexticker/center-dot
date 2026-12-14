use super::super::*;
use crate::{
    WindowRuntime,
    draw::{fill_rect, rect_f},
    input::{Behavior, ControlEvent, ScrollOffset},
    rgb,
    uia::{Kind, Request},
};

#[test]
fn arrows_commit_a_choice_before_notifying_its_focus_in_one_frame() {
    let mut app =
        TestApp::<u8, _>::with_model(
            240.,
            100.,
            vec![],
            |_, _| {
                Element::overlay([1, 2].map(|a| {
                    Element::interactive(a, "Choice", Kind::Choice(false), |_, _, _, _| {})
                        .at(rect_f(f32::from(a) * 50., 0., 40., 32.))
                }))
                .selection_group(false)
            },
            |log, event| {
                match event {
                    Event::Focus(Some(a)) => log.push(("focus", a)),
                    Event::Activate(a) => log.push(("activate", a)),
                    _ => return false,
                }
                true
            },
        );
    app.tab();
    let before = app.passes();
    assert_eq!(app.key(39, false), Navigation::Select(2));
    assert_eq!(app.model, [("focus", 1), ("activate", 2), ("focus", 2)]);
    assert_eq!(app.focused_node(), app.node_at(1));
    assert_eq!(app.passes(), before + 1);
}

#[test]
fn a_caret_press_stays_in_its_editor_even_with_shared_actions() {
    let mut app = TestApp::<u8, _>::with_model(
        320.,
        80.,
        vec![],
        |_, _| {
            Element::with_content(
                (),
                |_, _| Default::default(),
                |(), ui, _| {
                    for (key, x) in [("first", 0.), ("second", 160.)] {
                        ui.input
                            .register_keyed(key, rect_f(x, 0., 100., 32.), 1, || {
                                ("Name".into(), Kind::Button)
                            });
                    }
                    if ui.input.focused_node().is_some() {
                        ui.input.set_text_caret(rect_f(4., 4., 1., 18.));
                    }
                },
            )
        },
        |log, event| {
            match event {
                Event::PlaceCaret {
                    action: 1,
                    x: 10.,
                    y: 8.,
                    extend: false,
                } => log.push("caret"),
                Event::PlaceCaret {
                    action: 1,
                    x: 36.,
                    y: 8.,
                    extend: true,
                } => log.push("extend"),
                Event::Key {
                    code: 65,
                    ctrl: true,
                    shift: false,
                } => log.push("select all"),
                Event::Focus(None) => log.push("blur"),
                _ => return false,
            }
            true
        },
    );
    let first = app.tab();
    assert_eq!(app.click(10., 8.), None);
    assert_eq!(
        app.pointer_with_shift(Phase::Down, 36., 8., true),
        Pointer::Idle
    );
    assert!(!app.runtime().captured());
    assert_eq!(app.pointer(Phase::Up, 36., 8.), Pointer::Idle);
    assert_eq!(app.key_with_modifiers(65, true, false), Navigation::Handled);
    assert_eq!(app.focused_node(), first);
    assert_eq!(app.click(170., 8.), Some(1));
    assert_eq!(app.focused_node(), None);
    assert_eq!(app.model, ["caret", "extend", "select all", "blur"]);
}

#[test]
fn pointer_damage_tracks_old_focus_and_new_press_without_invalidating_the_page() {
    let mut app = TestApp::<u8>::new(400., 180., |_| {
        Element::overlay([1, 2].map(|a| {
            Element::interactive(a, "Save", Kind::Button, |surface, area, _, down| {
                fill_rect(
                    surface.rt,
                    area,
                    rgb(if down { 0x885544 } else { 0x333333 }),
                );
            })
            .at(rect_f(if a == 1 { 16. } else { 316. }, 16., 64., 32.))
        }))
    });
    let before = app.passes();
    app.click(200., 120.);
    assert_eq!(app.passes(), before);
    app.tab();
    app.pointer(Phase::Down, 330., 30.);
    assert_eq!(app.pixel(330, 30), 0x885544);
    assert_eq!(app.last_damage().rects().len(), 2);
    assert!(app.last_damage().area() < 10_000);
    let partial = app.snapshot(|a| a.to_string());
    app.redraw();
    partial.assert_matches(&app.snapshot(|a| a.to_string()));
    app.cancel_capture();
    assert_eq!(app.pixel(330, 30), 0x333333);
    assert_eq!(app.last_damage().rects().len(), 1);
}

#[derive(Default)]
struct Trigger;
impl Behavior<u8, ()> for Trigger {
    fn event(
        input: &mut WindowRuntime<u8>,
        owner: NodeId,
        event: ControlEvent<u8>,
    ) -> Navigation<u8> {
        if let ControlEvent::Activate(..) = event {
            assert!(input.focus_node(owner));
            Navigation::Handled
        } else {
            Navigation::Pass
        }
    }
}

#[test]
fn revealing_an_offscreen_automation_target_preserves_its_activation_identity() {
    let mut app = TestApp::<u8>::with_model(
        240.,
        120.,
        (),
        |_, env| {
            Element::with_content(
                (),
                |_, _| Default::default(),
                move |(), ui, _| {
                    let (_, offset) =
                        ui.input
                            .measure_scrollbar(120., 0., 400., env.scroll, |_| None);
                    for (key, y) in [("first", 0.), ("second", 300.)] {
                        let i = ui.input.cursor();
                        ui.input
                            .register_keyed(key, rect_f(0., y - offset, 90., 28.), 1, || {
                                (key.into(), Kind::Button)
                            });
                        let node = ui.input.node_at(i).unwrap();
                        ui.input.bind_behavior::<Trigger>(node, None);
                    }
                },
            )
        },
        |_, _| false,
    );
    let second = app.node_at(1).unwrap();
    app.pointer(Phase::Move, 20., 10.);
    assert_eq!(app.runtime().hovered_node(), app.node_at(0));
    assert_eq!(app.wheel((20., 10.), 40.), 0.);
    assert_eq!(app.runtime().hovered_node(), None);
    let before = app.passes();
    assert!(app.request(second, Request::Activate));
    assert!(app.runtime().get(1).unwrap().area.bottom <= 120.);
    assert_eq!(app.focused_node(), Some(second));
    assert_eq!(app.passes(), before + 1);
}

#[test]
fn automation_reveals_only_the_requested_viewport_when_clipped_rows_coincide() {
    let mut app = TestApp::<u8, _>::with_model(
        240.,
        200.,
        [ScrollOffset::default(), ScrollOffset::default()],
        |offsets, _| {
            Element::with_content(
                (),
                |_, _| Default::default(),
                |(), ui, _| {
                    for (i, offset) in offsets.iter().enumerate() {
                        let viewport = rect_f(0., i as f32 * 100., 180., 80.);
                        ui.scroll_scope(viewport, offset, 300., |ui| {
                            ui.viewport(0., -(offset.get() as f32), viewport, |ui| {
                                ui.input.register_keyed(
                                    crate::Key("row", i as u64),
                                    rect_f(0., 240., 80., 20.),
                                    1,
                                    || ("Row".into(), Kind::Button),
                                );
                            });
                        });
                    }
                },
            )
        },
        |_, _| false,
    );
    let second = app.node_at(1).unwrap();
    assert!(app.request(second, Request::Scroll));
    assert_eq!(app.model[0].get(), 0.);
    assert_eq!(app.model[1].get(), 80.);
    assert_eq!(app.runtime().get(1).unwrap().area.bottom, 180.);
    assert_eq!(app.focused_node(), None);
}
