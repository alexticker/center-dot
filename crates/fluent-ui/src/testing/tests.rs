use super::*;
use crate::layout::Track;

#[test]
fn keyed_items_keep_their_nodes_when_commands_repeat_and_cancel_removed_captures() {
    let (mut app, order) = TestApp::with_state(180., 128., |rt| {
        let order = rt.signal(vec![10, 20]);
        let keys = order.clone();
        let list = View::keyed_column(
            0.,
            move || keys.get(),
            |id, _| View::button(format!("Item {id}"), 7),
        );
        let view = View::column(
            0.,
            [
                (Track::fixed(32.), View::button("Header", 7)),
                (Track::fixed(64.), list),
                (Track::fixed(32.), View::button("Footer", 7)),
            ],
        );
        (view, order)
    });
    let [header, first, second, footer] = [0, 1, 2, 3].map(|i| app.node_at(i).unwrap());
    assert!(app.focus_node(first));
    order.set(vec![20, 10]);
    assert!(app.refresh());
    assert_eq!(app.node_at(2), Some(first));
    assert_eq!(app.focused_node(), Some(first));
    assert_eq!(app.node_at(1), Some(second));
    let semantics = app.semantics(|id| id.to_string());
    assert_eq!(semantics[1].name(), "Item 20");
    assert_eq!(semantics[2].name(), "Item 10");
    assert!(semantics[2].focused());
    assert_eq!(app.tab(), Some(footer));
    assert_eq!(app.tab(), Some(header));
    assert_eq!(app.tab(), Some(second));
    app.pointer(Phase::Down, 10., 48.);
    assert!(app.runtime().captured());
    order.set(vec![10]);
    assert!(app.refresh());
    assert!(!app.runtime().captured());
    assert!(!app.runtime().tree().contains(second));
    assert_eq!(app.pointer(Phase::Up, 10., 48.), Pointer::Idle);
    assert_eq!(app.node_at(1), Some(first));
    assert_eq!(app.node_at(2), Some(footer));
    order.set(vec![20, 10]);
    assert!(app.refresh());
    assert_ne!(app.node_at(1), Some(second));
    assert!(!app.focus_node(second));
    assert_eq!(app.node_at(3), Some(footer));
}

#[test]
fn nested_keyed_rows_isolate_equal_ids_and_preserve_radio_navigation() {
    let (mut app, (rows, columns)) = TestApp::with_state(208., 128., |rt| {
        let rows = rt.signal(vec![1, 2]);
        let columns = rt.signal(vec![3, 4]);
        let (r, c) = (rows.clone(), columns.clone());
        let view = View::keyed_column(
            0.,
            move || r.get(),
            move |row, _| {
                let c = c.clone();
                View::keyed_row(
                    8.,
                    move || c.get(),
                    move |column, _| {
                        let id = row * 100 + column * 10;
                        View::radio_group(
                            format!("Options {id}"),
                            0.,
                            [
                                View::radio("One", id + 1, true),
                                View::radio("Two", id + 2, false),
                            ],
                        )
                    },
                )
            },
        );
        (view, (rows, columns))
    });
    let first = app.node_at(0).unwrap();
    assert!(app.focus_node(first));
    rows.set(vec![2, 1]);
    columns.set(vec![4, 3]);
    assert!(app.refresh());
    assert_eq!(app.focused_node(), Some(first));
    assert_eq!(app.node_at(6), Some(first));
    assert_eq!(app.key(40, false), Navigation::Select(132));
    assert_eq!(app.click(104., 16.), None);
    assert_eq!(app.click(12., 16.), Some(241));
    assert_eq!(app.click(190., 100.), Some(132));
    assert_eq!(app.semantics(|id| id.to_string()).len(), 12);
    columns.set(vec![3]);
    assert!(app.resize(180., 128.));
    assert_eq!(app.node_at(2), Some(first));
    assert_eq!(app.commands()[2].area, rect_f(0., 64., 180., 32.));
}

#[test]
fn zero_sized_headless_bindings_still_notify_the_test_host() {
    use std::{cell::Cell, rc::Rc};
    let wakes = Rc::new(Cell::new(0));
    let (mut app, state) = TestApp::with_state(0., 0., |rt| {
        let state = rt.signal(false);
        let checked = state.clone();
        rt.set_waker({
            let wakes = wakes.clone();
            move || wakes.set(wakes.get() + 1)
        });
        (
            View::toggle("Sync", 1, false).bind_checked(move || checked.get()),
            state,
        )
    });
    state.set(true);
    assert_eq!(wakes.get(), 1);
    assert!(app.resize(160., 32.));
    assert_eq!(
        app.semantics(|a| a.to_string())[0].kind(),
        &uia::Kind::Toggle(true)
    );
}

#[test]
fn checkbox_switch_and_link_use_one_projection_for_input_and_semantics() {
    let (mut app, mixed) = TestApp::with_state(200., 96., |rt| {
        let mixed = rt.signal(None::<bool>);
        let (state, checked) = (mixed.clone(), mixed.clone());
        let controls = View::column(
            0.,
            [
                (
                    Track::fixed(32.),
                    View::checkbox("All", 1, None).bind_check_state(move || state.get()),
                ),
                (
                    Track::fixed(32.),
                    View::toggle("Sync", 2, false)
                        .bind_checked(move || checked.get().unwrap_or(false)),
                ),
                (Track::fixed(32.), View::hyperlink("Help", 3)),
            ],
        );
        (controls, mixed)
    });
    let nodes = app.semantics(|a| a.to_string());
    assert_eq!(nodes.len(), 3);
    assert_eq!(nodes[0].kind(), &uia::Kind::Mixed);
    assert_eq!(nodes[1].kind(), &uia::Kind::Toggle(false));
    assert_eq!(nodes[2].kind(), &uia::Kind::Link);
    assert_eq!(app.tab(), app.node_at(0));
    assert_eq!(app.key(32, false), Navigation::Activate(1));
    mixed.set(Some(true));
    assert_eq!(app.tab(), app.node_at(1));
    assert_eq!(app.enter(), Some(2));
    assert_eq!(app.click(5., 85.), Some(3));
    let nodes = app.semantics(|a| a.to_string());
    assert_eq!(nodes[0].kind(), &uia::Kind::Toggle(true));
    assert_eq!(nodes[1].kind(), &uia::Kind::Toggle(true));
    assert_eq!(
        app.stats(),
        Stats {
            layouts: 1,
            updates: 2
        }
    );
}

#[test]
fn disabled_buttons_remain_accessible_without_hover_focus_or_capture() {
    let (mut app, enabled) = TestApp::with_state(120., 32., |rt| {
        let enabled = rt.signal(true);
        let state = enabled.clone();
        (
            View::button("Save", 1)
                .accent()
                .bind_enabled(move || state.get()),
            enabled,
        )
    });
    let button = app.tab().unwrap();
    enabled.set(false);
    assert_eq!(app.enter(), None);
    assert_eq!(
        app.semantics(|a| a.to_string())[0].kind(),
        &uia::Kind::DisabledButton
    );
    assert_eq!(app.tab(), None);
    assert_eq!(app.click(10., 16.), None);
    enabled.set(true);
    assert_eq!(app.enter(), None);
    assert_eq!(app.node_at(0), Some(button));
    app.pointer(Phase::Down, 10., 16.);
    assert!(app.runtime().captured());
    enabled.set(false);
    app.refresh();
    assert!(!app.runtime().captured());
    assert_eq!(app.runtime().hovered_node(), None);
    enabled.set(true);
    assert_eq!(app.pointer(Phase::Up, 10., 16.), Pointer::Idle);
    assert_eq!(app.click(10., 16.), Some(1));
}

#[test]
fn shared_numeric_binding_tracks_slider_input_and_read_only_progress() {
    let (mut app, value) = TestApp::with_state(120., 96., |rt| {
        let value = rt.signal(20);
        let (s, b, r) = (value.clone(), value.clone(), value.clone());
        let controls = View::column(
            0.,
            [
                (
                    Track::fixed(32.),
                    View::slider("Volume", 1, (0, 100), 20).bind_value(move || s.get()),
                ),
                (
                    Track::fixed(32.),
                    View::progress("Upload", 2, 20).bind_value(move || b.get()),
                ),
                (
                    Track::fixed(32.),
                    View::progress_ring("Verify", 3, 20).bind_value(move || r.get()),
                ),
            ],
        );
        (controls, value)
    });
    assert_eq!(app.tab(), app.node_at(0));
    assert_eq!(app.key(39, false), Navigation::Set(1, 21));
    assert_eq!(app.key(33, false), Navigation::Set(1, 30));
    assert_eq!(app.pointer(Phase::Down, 119., 16.), Pointer::Set(1, 100));
    assert_eq!(app.pointer(Phase::Move, 60., 16.), Pointer::Set(1, 50));
    assert_eq!(app.pointer(Phase::Up, 60., 16.), Pointer::Set(1, 50));
    value.set(50);
    let nodes = app.semantics(|a| a.to_string());
    assert_eq!(nodes.len(), 3);
    assert_eq!(nodes[0].kind(), &uia::Kind::Slider(0, 100, 50));
    assert_eq!(nodes[1].kind(), &uia::Kind::Progress(0, 100, 50));
    assert_eq!(nodes[2].kind(), &uia::Kind::Progress(0, 100, 50));
    assert_eq!(app.click(50., 48.), None);
    assert_eq!(app.tab(), app.node_at(0));
    assert_eq!(app.tab(), app.node_at(0));
    value.set(160);
    assert_eq!(app.key(39, false), Navigation::Set(1, 100));
    value.set(170);
    assert!(!app.refresh());
    assert_eq!(
        app.stats(),
        Stats {
            layouts: 1,
            updates: 6
        }
    );
}

#[test]
fn nested_radio_group_wraps_arrows_without_selecting_its_neighbors() {
    let (mut app, choice) = TestApp::with_state(160., 128., |rt| {
        let choice = rt.signal(1);
        let group = View::radio_group(
            "Format",
            0.,
            [1, 2].map(|i| {
                let current = choice.clone();
                View::radio(i.to_string(), i, i == 1).bind_checked(move || current.get() == i)
            }),
        );
        let controls = View::column(
            0.,
            [
                (Track::fixed(32.), View::button("Before", 0)),
                (Track::fixed(64.), group),
                (Track::fixed(32.), View::button("After", 3)),
            ],
        );
        (controls, choice)
    });
    assert!(app.focus_node(app.node_at(1).unwrap()));
    assert_eq!(app.key(38, false), Navigation::Select(2));
    choice.set(2);
    let nodes = app.semantics(|a| a.to_string());
    assert_eq!(nodes.len(), 5);
    assert_eq!(
        nodes[4].kind(),
        &uia::Kind::Container(uia::Container::Selection)
    );
    assert_eq!(nodes[4].name(), "Format");
    assert_eq!(nodes[2].kind(), &uia::Kind::Choice(true));
    assert!(nodes[2].focused());
    assert_eq!(app.key(40, false), Navigation::Select(1));
}

fn repeated_action() -> TestApp<u8> {
    TestApp::new(240., 32., |_| {
        View::row(
            4.,
            [
                (Track::flex(1.), View::button("First", 1)),
                (
                    Track::fixed(32.),
                    View::text("or").accessible(2, "Separator"),
                ),
                (Track::flex(1.), View::button("Last", 1)),
            ],
        )
    })
}

#[test]
fn tab_and_automation_track_nodes_even_for_equal_commands() {
    let mut app = repeated_action();
    let [first, label, last] = [0, 1, 2].map(|i| app.node_at(i).unwrap());
    assert_ne!(first, last);
    assert_eq!(app.enter(), None);
    assert_eq!(app.tab(), Some(first));
    assert_eq!(app.tab(), Some(last));
    assert_eq!(app.enter(), Some(1));
    assert!(!app.focus_node(label));
    assert_eq!(app.focused_node(), Some(last));
    let nodes = app.semantics(|a| a.to_string());
    assert_eq!(nodes.len(), 3);
    assert_eq!(nodes[2].name(), "Last");
    assert_eq!(nodes[2].kind(), &uia::Kind::Button);
    assert!(nodes[2].focused());
    assert!(!nodes[0].focused());
    assert_eq!(app.tab(), Some(first));
    assert_eq!(app.shift_tab(), Some(last));
    assert!(app.focus_node(first));
    assert_eq!(app.enter(), Some(1));
    assert_eq!(app.passes(), 1);
}

#[test]
fn pointer_capture_and_hit_testing_share_the_arranged_tracks() {
    let mut app = repeated_action();
    let last = app.node_at(2).unwrap();
    assert_eq!(app.click(120., 16.), None);
    app.pointer(Phase::Down, 10., 16.);
    assert!(app.runtime().captured());
    app.pointer(Phase::Move, 220., 16.);
    assert_eq!(app.runtime().hovered_node(), Some(last));
    assert_eq!(app.pointer(Phase::Up, 220., 16.), Pointer::Idle);
    assert!(!app.runtime().captured());
    assert_eq!(app.click(220., 16.), Some(1));
    assert!(app.resize(440., 32.));
    assert_eq!(app.node_at(2), Some(last));
    assert_eq!(app.click(220., 16.), None);
    assert_eq!(app.click(420., 16.), Some(1));
    assert_eq!(app.stats().layouts, 2);
}

#[test]
fn reactive_changes_patch_text_without_remount_or_relayout() {
    let (mut app, count) = TestApp::with_state(240., 60., |rt| {
        let count = rt.signal(0);
        let value = count.clone();
        let label = View::text("0")
            .accessible(2, "Count")
            .bind_text(move || value.get().to_string());
        let view = View::column(
            4.,
            [
                (Track::fixed(32.), View::button("Add", 1)),
                (Track::flex(1.), label),
            ],
        );
        (view, count)
    });
    let button = app.node_at(0).unwrap();
    assert!(app.focus_node(button));
    assert!(!app.resize(240., 60.));
    assert_eq!(app.passes(), 1);
    if app.enter() == Some(1) {
        count.update(|n| *n += 1);
    }
    assert!(app.refresh());
    assert_eq!(app.focused_node(), Some(button));
    assert_eq!(app.commands()[1].label, "1");
    let nodes = app.semantics(|a| a.to_string());
    assert_eq!(nodes[1].kind(), &uia::Kind::Label);
    assert_eq!(nodes[1].name(), "Count: 1");
    assert_eq!(
        app.stats(),
        Stats {
            layouts: 1,
            updates: 1
        }
    );
    assert!(!count.set(1));
    assert!(!app.refresh());
    assert_eq!(app.passes(), 2);
    count.set(2);
    count.set(3);
    assert_eq!(app.commands()[1].label, "3");
    assert_eq!(
        app.stats(),
        Stats {
            layouts: 1,
            updates: 2
        }
    );
    assert_eq!(app.passes(), 3);
}

#[test]
fn collapsing_a_view_clears_capture_and_retires_its_node_ids() {
    let mut app = TestApp::new(120., 32., |_| View::button("Save", 1));
    let id = app.tab().unwrap();
    assert!(app.resize(0., 32.));
    assert_eq!(app.focused_node(), None);
    assert_eq!(app.tab(), None);
    assert!(app.semantics(|a| a.to_string()).is_empty());
    assert!(app.resize(120., 32.));
    assert!(!app.focus_node(id));
    app.pointer(Phase::Down, 16., 16.);
    assert!(app.runtime().captured());
    assert!(app.resize(120., 0.));
    assert!(!app.runtime().captured());
    assert!(app.resize(120., 32.));
    assert_eq!(app.pointer(Phase::Up, 16., 16.), Pointer::Idle);
}
