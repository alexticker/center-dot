use super::*;
use crate::draw::rect_f;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

fn project(input: &mut WindowRuntime<u8>, items: &[(u64, u8)]) {
    input.begin_pass(true);
    for (i, &(key, action)) in items.iter().enumerate() {
        input.register_keyed(
            Key("item", key),
            rect_f(i as f32 * 100., 0., 88., 32.),
            action,
            || (key.to_string(), Kind::Button),
        );
    }
    input.finish_group(0, false);
    input.end_pass();
}

#[test]
fn reordered_focus_and_arrow_navigation_follow_nodes_with_repeated_commands() {
    let mut input = WindowRuntime::default();
    project(&mut input, &[(10, 1), (20, 1), (30, 1)]);
    let id = input.node_at(1).unwrap();
    assert!(input.focus_node(id));
    project(&mut input, &[(20, 1), (10, 1), (30, 1)]);
    assert_eq!(input.focused_node(), Some(id));
    assert_eq!(input.focused().unwrap().area.left, 0.);
    assert_eq!(input.navigate(39, false), Navigation::Select(1));
    assert_eq!(input.focused_node(), input.node_at(1));
    let nodes = input.semantic_nodes(|_| unreachable!(), |_| false, |_| None);
    assert_eq!(nodes.iter().filter(|n| n.focused()).count(), 1);
    assert_eq!(nodes.iter().find(|n| n.focused()).unwrap().name(), "10");
    project(&mut input, &[(20, 1), (30, 1), (10, 2)]);
    assert_eq!(input.focus, Some(2));
    assert_eq!(input.navigate(13, false), Navigation::Activate(2));
    project(&mut input, &[(20, 1), (30, 2)]);
    assert_eq!(input.focused_node(), None);
    assert_eq!(input.focus, None);
}

#[test]
fn projection_index_rejects_retired_slots_foreign_windows_and_truncated_overlays() {
    let mut input = WindowRuntime::<u8>::default();
    let mut foreign = WindowRuntime::<u8>::default();
    project(&mut input, &[(1, 10), (2, 20)]);
    project(&mut foreign, &[(1, 10), (2, 20)]);
    let anchor = input.node_at(0).unwrap();
    let stale = input.node_at(1).unwrap();
    let other = foreign.node_at(1).unwrap();
    assert_eq!(input.command(stale), Some(20));
    assert_eq!(input.command(other), None);
    input.remove_overlay(1);
    assert_eq!(input.command(stale), None);
    input.register(Rect::default(), 20, || ("Replacement".into(), Kind::Button));
    assert_eq!(input.index_of(stale), None);
    assert!(!input.focus_node(stale));
    assert!(input.node_anchor(stale).is_none());
    assert_eq!(input.index_of(anchor), Some(0));

    project(&mut input, &[]);
    assert_eq!(input.command(anchor), None);
    project(&mut input, &[(3, 30), (4, 40)]);
    let new = input.node_at(0).unwrap();
    assert_eq!(anchor.slot(), new.slot());
    assert_eq!(input.command(new), Some(30));
    assert_eq!(input.command(anchor), None);
    assert_eq!(input.index_of(stale), None);
}

#[test]
fn pointer_capture_ends_on_removal_or_rebinding() {
    let mut input = WindowRuntime::default();
    for next in [&[(2, 1)][..], &[(1, 2)][..]] {
        project(&mut input, &[(1, 1)]);
        input.pointer(Phase::Down, (10., 10.), None, |_| false);
        assert!(input.captured());
        // An invalid handle exercises cancellation without touching the desktop.

        project(&mut input, next);
        assert!(!input.captured());

        assert_eq!(
            input.pointer(Phase::Up, (10., 10.), None, |_| false),
            Pointer::Idle
        );
    }
}

#[test]
fn switching_a_retained_controls_gesture_cancels_the_old_press() {
    use std::any::TypeId;

    let mut input = WindowRuntime::<u8>::default();
    let project = |input: &mut WindowRuntime<u8>, drag| {
        input.begin_pass(false);
        let state = input.register_leaf(
            crate::runtime::Identity::Leaf(TypeId::of::<u8>()),
            rect_f(0., 0., 80., 32.),
            1,
            Some(drag),
            || unreachable!(),
        );
        input.end_pass();
        state
    };
    let original = project(&mut input, Drag::Plane);
    let point = (40., 16.);
    assert_eq!(
        input.pointer(Phase::Down, point, None, |_| false),
        Pointer::Point(1, 0.5, 0.5)
    );
    assert!(project(&mut input, Drag::Plane).pressed);
    let next = project(&mut input, Drag::Click);
    assert_eq!(next.node, original.node);
    assert!(!next.pressed);
    assert!(!input.captured());
    assert_eq!(
        input.pointer(Phase::Up, point, None, |_| false),
        Pointer::Idle
    );
}

#[test]
fn a_command_cannot_inherit_an_editors_keyboard_focus_even_without_uia() {
    let mut input = WindowRuntime::<u8>::default();
    let area = rect_f(0., 0., 120., 32.);
    input.begin_pass(false);
    input.register_editor(area, 1, || unreachable!());
    input.end_pass();
    let editor = input.node_at(0).unwrap();
    assert!(input.focus_node(editor));
    input.begin_pass(false);
    input.register(area, 1, || unreachable!());
    input.end_pass();
    assert!(!input.tree().contains(editor));
    assert_eq!(input.focus, None);
    assert_eq!(input.navigate(13, false), Navigation::Pass);
}

#[test]
fn retained_scopes_follow_parents_and_drop_child_subscriptions_first() {
    let mut input = WindowRuntime::<u8>::default();
    let signal = input.reactive().signal(0);
    let builds = Cell::new(0);
    let log = Rc::new(RefCell::new(vec![]));
    for pass in 0..3 {
        input.begin_pass(false);
        input.retained(
            "parent",
            |scope| {
                builds.set(builds.get() + 1);
                let log = log.clone();
                scope.on_cleanup(move || log.borrow_mut().push("parent"));
                0
            },
            |input, n| {
                assert_eq!(*n, pass);
                *n += 1;
                input.retained(
                    "child",
                    |scope| {
                        let output = log.clone();
                        scope.on_cleanup(move || output.borrow_mut().push("child"));
                        let output = log.clone();
                        let signal = signal.clone();
                        scope.bind(
                            move || signal.get(),
                            move |_| output.borrow_mut().push("bound"),
                        );
                    },
                    |_, _| {},
                );
            },
        );
        input.end_pass();
    }
    assert_eq!(builds.get(), 1);
    signal.set(1);
    input.begin_pass(false);
    input.end_pass();
    signal.set(2);
    assert_eq!(*log.borrow(), ["bound", "bound", "child", "parent"]);
}

#[test]
fn repeated_actions_have_independent_toggle_animation_and_clipped_anchors() {
    let mut input = WindowRuntime::<u8>::default();
    input.motion.enabled = true;
    input.motion.begin((), |_| false);
    input.begin_pass(false);
    input.push_viewport(20., 10., rect_f(30., 20., 120., 20.));
    for (x, checked) in [(0., false), (100., true)] {
        let state = input.toggle_base(rect_f(x, 0., 80., 32.), 1, checked, || unreachable!());
        assert_eq!(state.position, u8::from(checked) as f32);
    }
    input.pop_viewport();
    input.end_pass();
    input.advance(1);
    input.pointer(Phase::Move, (130., 25.), None, |_| false);
    let focused = input.focused_node().unwrap();
    let hovered = input.hovered_node().unwrap();
    assert_eq!(
        input.node_anchor(focused).unwrap().area,
        rect_f(30., 20., 70., 20.)
    );
    assert_eq!(
        input.node_anchor(hovered).unwrap().area,
        rect_f(120., 20., 30., 20.)
    );
    assert!(input.at(150., 25., |_| false).is_none());
}

#[test]
fn overscan_nodes_are_mounted_without_offscreen_popup_anchors() {
    let mut input = WindowRuntime::<u8>::default();
    input.begin_pass(false);
    input.push_viewport(10., 10., rect_f(10., 10., 60., 40.));
    for (x, y) in [(60., 0.), (0., 42.), (-30., 10.), (0., -20.)] {
        input.register(rect_f(x, y, 20., 20.), 1, || unreachable!());
    }
    input.pop_viewport();
    input.end_pass();
    for i in 0..4 {
        let node = input.node_at(i).unwrap();
        assert!(input.node_anchor(node).is_none());
    }
}

#[test]
fn visible_bounds_clip_in_window_coordinates() {
    let mut input = WindowRuntime::<u8>::default();
    let fallback = rect_f(0., 0., 60., 40.);
    let area = rect_f(40., 20., 40., 20.);
    assert_eq!(
        input.visible_bounds(area, fallback),
        Some(rect_f(40., 20., 20., 20.))
    );
    input.push_viewport(50., 30., rect_f(100., 55., 40., 20.));
    assert_eq!(
        input.visible_bounds(area, fallback),
        Some(rect_f(100., 55., 30., 15.))
    );
    assert!(
        input
            .visible_bounds(rect_f(0., 0., 50., 40.), fallback)
            .is_none()
    );
    input.pop_viewport();
}

#[test]
fn closing_a_window_disposes_children_before_their_owners() {
    let log = Rc::new(RefCell::new(vec![]));
    let mut input = WindowRuntime::<u8>::default();
    input.begin_pass(false);
    let mount = |name| {
        let log = log.clone();
        move |scope: &reactive::Scope| scope.on_cleanup(move || log.borrow_mut().push(name))
    };
    input.retained("outer", mount(1), |w, _| {
        w.retained("inner", mount(2), |_, _| {})
    });
    input.end_pass();
    drop(input);
    assert_eq!(*log.borrow(), [2, 1]);
}
