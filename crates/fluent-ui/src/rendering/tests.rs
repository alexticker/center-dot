use super::*;
use crate::{draw::rect_f, layout::Track};
use std::cell::{Cell, RefCell};

#[test]
fn content_grid_remeasures_wrapped_paragraphs_across_spans_and_insets() {
    use crate::layout::{Grid, GridCell};
    let rt = Runtime::new();
    let text = rt.signal(String::from("Status"));
    let label = text.clone();
    let view = View::grid(
        Grid::new(
            [Track::content(), Track::flex(1.)],
            [Track::fixed(32.), Track::fixed(32.), Track::content()],
        )
        .gap(8., 4.),
        [
            (GridCell::new(0, 0).span(2, 1), View::button("Save", 1)),
            (GridCell::new(0, 1), View::text("Name")),
            (GridCell::new(1, 1), View::text("Description")),
            (
                GridCell::new(2, 0).span(1, 2),
                View::column(
                    6.,
                    [
                        (
                            Track::content(),
                            View::text("").bind_text(move || label.get()),
                        ),
                        (Track::content(), View::button("Continue", 2)),
                    ],
                )
                .inset([8., 3., 8., 3.]),
            ),
        ],
    );
    let mut scene = Scene::new(&rt, view);
    let narrow = Constraints::for_width(180.);
    let first = scene.measure(narrow);
    let cmds = scene.prepare(first.at(24., 12.));
    assert_eq!(cmds[0].area.bottom, cmds[2].area.bottom);
    assert_eq!(cmds[0].area.right + 8., cmds[1].area.left);
    assert_eq!(cmds[1].area.left, cmds[2].area.left);
    assert_eq!((cmds[3].area.left, cmds[3].area.right), (32., 196.));
    let old_top = cmds[4].area.top;
    text.set("Long localized text, 中文说明和标点。".repeat(5));
    let second = scene.measure(narrow);
    assert!(second.height > first.height);
    let cmds = scene.prepare(second.at(24., 12.));
    assert!(cmds[4].area.top > old_top);
    assert_eq!(cmds[4].area.top, cmds[3].area.bottom + 6.);
    assert_eq!(cmds[4].area.bottom + 3., 12. + second.height);
    assert!(scene.measure(Constraints::for_width(600.)).height < second.height);
}

#[test]
fn wrapping_reflows_siblings_but_state_changes_are_local() {
    use crate::damage::Damage;
    let mut input = WindowRuntime::<u8>::default();
    let rt = input.reactive().clone();
    let text = rt.signal("A".to_owned());
    let enabled = rt.signal(true);
    let (label, active) = (text.clone(), enabled.clone());
    let actions = View::wrap(
        6.,
        4.,
        [
            View::button("", 1)
                .bind_text(move || label.get())
                .bind_enabled(move || active.get()),
            View::button("B", 2),
        ],
    );
    let mut scene = Scene::new(&rt, actions);
    let damage = Rc::new(Cell::new(Damage::Empty));
    rt.set_damage_waker({
        let damage = damage.clone();
        move |region| damage.set(region)
    });
    let area = rect_f(10., 20., 160., 80.);
    let mut paint = |scene: &mut Scene<u8>| {
        input.begin_pass(true);
        scene.replay(&mut input, area, Some(1.), |_, _| {});
        input.end_pass();
    };
    paint(&mut scene);
    let first = scene.commands()[0].area;
    assert_eq!(scene.commands()[1].area.top, first.top);
    enabled.set(false);
    assert_eq!(damage.get(), Damage::area(first, 1.));
    paint(&mut scene);
    assert_eq!(scene.stats().layouts, 1);
    text.set("Change the current selection".into());
    assert_eq!(damage.get(), Damage::area(area, 1.));
    paint(&mut scene);
    assert_eq!(scene.stats().layouts, 2);
    assert_eq!(scene.commands()[1].area.top, first.bottom + 4.);
    text.set("A".into());
    paint(&mut scene);
    assert_eq!(scene.commands()[1].area.top, first.top);
}

#[test]
fn parent_measured_keyed_list_notifies_the_host_when_its_extent_changes() {
    use crate::damage::Damage;
    let mut input = WindowRuntime::<u64>::default();
    let rt = input.reactive().clone();
    let rows = rt.signal(vec![]);
    let keys = rows.clone();
    let mut scene = Scene::new(
        &rt,
        View::column(
            0.,
            [
                (
                    Track::content(),
                    View::keyed_column(
                        4.,
                        move || keys.get(),
                        |id, _| View::button(id.to_string(), id),
                    ),
                ),
                (Track::content(), View::divider()),
            ],
        ),
    );
    let damage = Rc::new(Cell::new(Damage::Empty));
    rt.set_damage_waker({
        let damage = damage.clone();
        move |region| damage.set(region)
    });
    let limits = Constraints::for_width(200.);
    let mut project = |scene: &mut Scene<u64>| {
        let size = scene.measure(limits);
        input.begin_pass(true);
        scene.replay(&mut input, size.at(0., 0.), Some(1.), |_, _| {});
        input.end_pass();
        size
    };
    let initial = project(&mut scene);
    rows.set(vec![2, 4, 6]);
    assert_eq!(damage.get(), Damage::Full);
    let grown = project(&mut scene);
    assert_eq!(grown.height, initial.height + 3. * 32. + 2. * 4.);
    assert_eq!(scene.commands()[3].area.top, grown.height - 1.);
    rows.set(vec![]);
    assert_eq!(project(&mut scene), initial);
}

#[test]
fn collection_cleanup_writes_only_notify_survivors_once() {
    let rt = Runtime::new();
    let order = rt.signal(vec![1, 2, 3]);
    let count = rt.signal(0);
    let log = Rc::new(RefCell::new(Vec::new()));
    let keys = order.clone();
    let list = View::keyed_row(0., move || keys.get(), {
        let (count, log) = (count.clone(), log.clone());
        move |id, scope| {
            let (log, read, write) = (log.clone(), count.clone(), count.clone());
            scope.effect(move || log.borrow_mut().push((id, read.get())));
            scope.on_cleanup(move || {
                write.update(|value| *value += 1);
            });
            View::button(id.to_string(), id)
        }
    });
    let mut scene = Scene::new(&rt, list);
    let area = rect_f(0., 0., 192., 32.);
    scene.prepare(area);
    log.borrow_mut().clear();
    order.set(vec![3]);
    scene.prepare(area);
    assert_eq!(*log.borrow(), [(3, 2)]);
    order.set(vec![1, 2, 3]);
    scene.prepare(area);
    log.borrow_mut().clear();
    drop(scene);
    assert_eq!(count.get(), 5);
    assert!(log.borrow().is_empty());
}

#[test]
fn keyed_properties_follow_reorders_and_dispose_removed_subscriptions() {
    let rt = Runtime::new();
    let order = rt.signal(vec![1, 2, 3]);
    let labels = [1, 2, 3, 4].map(|id| rt.signal(id.to_string()));
    let mounted = Rc::new(RefCell::new(Vec::new()));
    let retired = Rc::new(RefCell::new(Vec::new()));
    let view = View::keyed_column(
        0.,
        {
            let order = order.clone();
            move || order.get()
        },
        {
            let (mounted, retired, labels) = (mounted.clone(), retired.clone(), labels.clone());
            move |id, scope| {
                mounted.borrow_mut().push(id);
                let log = retired.clone();
                scope.on_cleanup(move || log.borrow_mut().push(id));
                let label = labels[id as usize - 1].clone();
                View::button(id.to_string(), id).bind_text(move || label.get())
            }
        },
    )
    .accent();
    let mut scene = Scene::new(&rt, view);
    let area = rect_f(0., 0., 150., 96.);
    let original = scene.prepare(area)[0].label.as_ptr();
    assert_eq!(*mounted.borrow(), [1, 2, 3]);
    rt.batch(|| {
        labels[1].set("obsolete".into());
        labels[2].set("third".into());
        order.set(vec![3, 1, 4]);
    });
    let commands = scene.prepare(area);
    assert_eq!(commands[0].label, "third");
    assert_eq!(commands[1].label.as_ptr(), original);
    assert_eq!(commands[2].label, "4");
    assert!(commands.iter().all(|c| c.accent));
    assert_eq!(*mounted.borrow(), [1, 2, 3, 4]);
    assert_eq!(*retired.borrow(), [2]);
    assert_eq!(
        scene.stats(),
        Stats {
            layouts: 2,
            updates: 1
        }
    );
    labels[1].set("ignored".into());
    assert!(!scene.is_dirty());
    labels[0].set("first".into());
    assert_eq!(scene.prepare(area)[1].label, "first");
    assert_eq!(
        scene.stats(),
        Stats {
            layouts: 2,
            updates: 2
        }
    );
    order.set(vec![]);
    assert!(scene.prepare(area).is_empty());
    assert_eq!(retired.borrow().len(), 4);
    order.set(vec![2]);
    assert_eq!(scene.prepare(area)[0].label, "ignored");
    assert_eq!(*mounted.borrow(), [1, 2, 3, 4, 2]);
    drop(scene);
    assert_eq!(retired.borrow().len(), 5);
}

#[test]
fn empty_insert_reorder_and_remove_damage_the_collection_but_values_follow_their_cell() {
    use crate::damage::Damage;
    let mut input = WindowRuntime::<u64>::default();
    let rt = input.reactive().clone();
    let order = rt.signal(Vec::new());
    let enabled = rt.signal(true);
    let (keys, active) = (order.clone(), enabled.clone());
    let list = View::keyed_row(
        4.,
        move || keys.get(),
        move |id, _| {
            let button = View::button(id.to_string(), id);
            if id == 1 {
                let value = active.clone();
                button.bind_enabled(move || value.get())
            } else {
                button
            }
        },
    );
    let mut scene = Scene::new(
        &rt,
        View::column(
            0.,
            [
                (Track::fixed(24.), View::text("Caption")),
                (Track::flex(1.), list),
            ],
        ),
    );
    let updates = Rc::new(RefCell::new(Vec::new()));
    rt.set_damage_waker({
        let updates = updates.clone();
        move |region| updates.borrow_mut().push(region)
    });
    let mut project = || {
        input.begin_pass(true);
        input.push_viewport(8., -10., rect_f(0., 0., 300., 100.));
        scene.replay(
            &mut input,
            rect_f(20., 30., 104., 56.),
            Some(1.5),
            |_, _| {},
        );
        input.pop_viewport();
        input.end_pass();
    };
    project();
    order.set(vec![1, 2]);
    project();
    enabled.set(false);
    project();
    order.set(vec![2, 1]);
    project();
    enabled.set(true);
    project();
    order.set(vec![]);
    project();
    enabled.set(false);
    let full = Damage::area(rect_f(28., 44., 104., 32.), 1.5);
    assert_eq!(
        *updates.borrow(),
        [
            full,
            Damage::area(rect_f(28., 44., 50., 32.), 1.5),
            full,
            Damage::area(rect_f(82., 44., 50., 32.), 1.5),
            full,
        ]
    );
}

#[test]
#[should_panic(expected = "duplicate item key 8")]
fn duplicate_keys_fail_before_any_new_child_is_built() {
    let list = View::<u64>::keyed_column(0., || vec![8, 8], |_, _| panic!("built a duplicate"));
    Scene::new(&Runtime::new(), list).prepare(rect_f(0., 0., 100., 64.));
}

#[test]
fn label_and_state_share_a_leaf_damage_region_after_translation_and_resize() {
    use crate::{WindowRuntime, damage::Damage};
    let mut input = WindowRuntime::<u8>::default();
    let rt = input.reactive().clone();
    let enabled = rt.signal(true);
    let text = rt.signal("Save".to_string());
    let (value, label) = (enabled.clone(), text.clone());
    let view = View::button("Save", 1)
        .bind_text(move || label.get())
        .bind_enabled(move || value.get());
    let mut scene = Scene::new(&rt, view);
    let updates = Rc::new(RefCell::new(Vec::new()));
    rt.set_damage_waker({
        let updates = updates.clone();
        move |region| updates.borrow_mut().push(region)
    });
    let mut project = |scene: &mut Scene<u8>, width| {
        input.begin_pass(true);
        input.push_viewport(8., -10., rect_f(0., 0., 300., 100.));
        scene.replay(
            &mut input,
            rect_f(20., 30., width, 32.),
            Some(1.5),
            |_, _| {},
        );
        input.pop_viewport();
        input.end_pass();
    };
    project(&mut scene, 96.);
    rt.batch(|| {
        enabled.set(false);
        text.set("Saving".to_string());
    });
    assert_eq!(
        *updates.borrow(),
        [Damage::area(rect_f(28., 20., 96., 32.), 1.5)]
    );
    project(&mut scene, 132.);
    assert_eq!(
        scene.stats(),
        Stats {
            layouts: 2,
            updates: 1
        }
    );
    assert_eq!(scene.commands()[0].kind, Kind::DisabledButton);
    assert_eq!(scene.commands()[0].label, "Saving");
    text.set("Saved".to_string());
    assert_eq!(
        updates.borrow()[1],
        Damage::area(rect_f(28., 20., 132., 32.), 1.5)
    );
    drop(scene);
    enabled.set(true);
    assert_eq!(updates.borrow().len(), 2);
}

#[test]
fn hidden_repeated_command_does_not_hand_focus_or_capture_to_its_sibling() {
    use crate::{Pointer, input::Phase, testing::TestApp};
    let mut app = TestApp::new(120., 32., |_| {
        View::row(
            0.,
            [
                (Track::flex(1.), View::button("Flexible", 1)),
                (Track::fixed(60.), View::button("Fixed", 1)),
            ],
        )
    });
    let first = app.node_at(0).unwrap();
    let second = app.node_at(1).unwrap();
    assert!(app.focus_node(first));
    app.resize(60., 32.);
    assert_eq!(app.focused_node(), None);
    assert_eq!(app.node_at(0), Some(second));
    assert!(!app.runtime().tree().contains(first));
    assert!(app.focus_node(second));
    for width in [55., 120., 60., 120.] {
        app.resize(width, 32.);
        assert_eq!(app.focused_node(), Some(second));
    }
    assert_ne!(app.node_at(0), Some(first));
    app.pointer(Phase::Down, 12., 16.);
    app.resize(60., 32.);
    assert!(!app.runtime().captured());
    assert_eq!(app.pointer(Phase::Up, 12., 16.), Pointer::Idle);
    assert_eq!(app.node_at(0), Some(second));
    assert_eq!(app.click(12., 16.), Some(1));
}

#[test]
fn nested_tracks_layout_once_per_area_and_preserve_order() {
    let rt = Runtime::new();
    let view = View::row(
        8.,
        [
            (Track::fixed(104.), View::button("Save", 1).accent()),
            (Track::flex(1.), View::spacer()),
            (Track::fixed(1.), View::divider()),
            (
                Track::fixed(128.),
                View::column(
                    2.,
                    [
                        (Track::fixed(18.), View::text("Status").caption()),
                        (Track::fixed(24.), View::text("OK").accessible(2, "Status")),
                    ],
                )
                .inset([0., 6., 0., 6.]),
            ),
        ],
    );
    let mut scene = Scene::new(&rt, view);
    let area = rect_f(20., 32., 400., 56.);
    let cmds = scene.prepare(area);
    assert_eq!(cmds.len(), 4);
    assert!(cmds[0].accent && cmds[2].secondary);
    assert_eq!(cmds[0].action, Some(1));
    assert_eq!(cmds[0].area, rect_f(20., 32., 104., 56.));
    assert_eq!(cmds[1].area, rect_f(283., 32., 1., 56.));
    assert_eq!(cmds[3].area, rect_f(292., 58., 128., 24.));
    assert_eq!(cmds[3].action, Some(2));
    assert_eq!(cmds[3].accessible_name(), "Status: OK");
    let buffer = cmds.as_ptr();
    assert_eq!(scene.prepare(area).as_ptr(), buffer);
    assert_eq!(scene.stats().layouts, 1);
    assert_eq!(
        scene.prepare(rect_f(20., 32., 600., 56.))[3].area.left,
        492.
    );
    assert_eq!(scene.stats().layouts, 2);
}

#[test]
fn one_binding_patches_one_command_without_layout_then_drops() {
    let rt = Runtime::new();
    let reads = Rc::new(Cell::new(0));
    let n = rt.signal(0);
    let label = View::text("0").bind_text({
        let (reads, n) = (reads.clone(), n.clone());
        move || {
            reads.set(reads.get() + 1);
            n.get().to_string()
        }
    });
    let view = View::row(
        4.,
        [
            (Track::fixed(100.), View::button("Add", 1)),
            (Track::flex(1.), label),
        ],
    );
    let mut scene = Scene::new(&rt, view);
    let area = rect_f(0., 0., 320., 32.);
    assert!(scene.is_dirty());
    let cmds = scene.prepare(area);
    let static_label = cmds[0].label.as_ptr();
    assert_eq!(cmds[1].label, "0");
    assert!(!scene.is_dirty());
    rt.batch(|| {
        n.set(1);
        n.set(2);
    });
    assert!(scene.is_dirty());
    let cmds = scene.prepare(area);
    assert_eq!(cmds[0].label.as_ptr(), static_label);
    assert_eq!(cmds[1].label, "2");
    assert_eq!(
        scene.stats(),
        Stats {
            layouts: 1,
            updates: 1
        }
    );
    assert_eq!(reads.get(), 2);
    drop(scene);
    n.set(3);
    assert_eq!(reads.get(), 2);
}
