use crate::PageExt;
use crate::testing::TestApp;
use crate::{
    Element, Key, Pointer, ToggleLabels,
    draw::rect_f,
    input::{Navigation, Phase},
    layout::Track,
    reactive::Signal,
    uia,
};
type Host<T> = TestApp<u16, Option<Signal<T>>>;

#[test]
fn combo_flyout_routes_input_before_the_page_and_repaints_on_dismissal() {
    use crate::window::Event;
    let mut app = TestApp::with_model(
        240.,
        200.,
        Vec::new(),
        |_, _| {
            Element::<u8>::stack(
                8.,
                [
                    crate::widget::combo_box("Mode", 1, [("A", 2), ("B", 3), ("C", 4)], 2),
                    crate::widget::button("Other", 5, false),
                ],
            )
        },
        |actions, event| {
            match event {
                Event::Activate(action) => actions.push(action),
                Event::Key { code: 27 | 40, .. } | Event::Character(_) => {
                    panic!("the page received raw input while a flyout was open")
                }
                _ => {}
            }
            false
        },
    );
    let trigger = app.node_at(0).unwrap();
    app.click(32., 16.);
    assert!(app.model.is_empty());
    assert_eq!(app.runtime().top_layer(), Some(trigger));
    assert!(app.dispatch(Event::Character('x')));
    assert_eq!(app.wheel((32., 16.), 48.), 0.);
    assert_eq!(app.runtime().focus, Some(3));
    assert_eq!(app.key(40, false), Navigation::Handled);
    assert_eq!(app.runtime().focus, Some(4));
    assert_eq!(app.enter(), Some(4));
    assert_eq!(app.model, [4]);
    assert_eq!(app.focused_node(), Some(trigger));
    let closed = app.snapshot(|a| a.to_string());
    assert_eq!(closed.nodes[0].kind(), &uia::Kind::Combo(false));
    assert_eq!(app.key(13, false), Navigation::Handled);
    let open = app.semantics(|a| a.to_string());
    assert_eq!(open[0].kind(), &uia::Kind::Combo(true));
    assert_eq!(open.len(), 5);
    assert_eq!(app.key(27, false), Navigation::Handled);
    closed.assert_matches(&app.snapshot(|a| a.to_string()));

    assert!(app.request(trigger, uia::Request::Activate));
    let item = open[3].bounds();
    app.click(item.left + 10., item.top + 10.);
    assert_eq!(app.model, [4, 3]);
    assert_eq!(app.focused_node(), Some(trigger));
    assert!(app.request(trigger, uia::Request::Activate));
    app.click(20., 180.);
    assert_eq!(app.model, [4, 3]);
    closed.assert_matches(&app.snapshot(|a| a.to_string()));
}

#[test]
fn nested_scroll_remainder_moves_the_page_and_survives_partial_refreshes() {
    use crate::input::ScrollOffset;
    let mut app = TestApp::<u8, _>::with_model(
        240.,
        200.,
        ScrollOffset::default(),
        |offset, env| {
            let rows = Element::stack(
                0.,
                [
                    Element::empty().sized(0., 120.),
                    crate::widget::button("Inner", 1, false).sized(0., 40.),
                ],
            );
            Element::stack(
                0.,
                [
                    Element::scroll_view(offset, rows, 80.),
                    Element::empty().sized(0., 260.),
                    crate::widget::button("Bottom", 2, false).sized(0., 40.),
                ],
            )
            .scrolling((), |_| false, 20., env.scroll, Element::empty())
        },
        |_, _| false,
    );
    assert_eq!(app.wheel((24., 45.), 120.), 0.);
    assert_eq!(app.model.get(), 80.);
    assert_eq!(app.runtime().scroll_position(), 40.);
    app.redraw();
    assert_eq!(app.runtime().scroll_position(), 40.);
    assert_eq!(app.wheel((140., 125.), 180.), 20.);
    assert_eq!(app.runtime().scroll_position(), 200.);
    assert_eq!(app.click(80., 180.), Some(2));
    assert_eq!(app.key(36, false), Navigation::Start);
    assert_eq!(app.runtime().scroll_position(), 0.);
    assert_eq!(app.tab(), app.node_at(0));
    let last = app.node_at(1).unwrap();
    assert_eq!(app.tab(), Some(last));
    assert_eq!(app.runtime().scroll_position(), 200.);
    app.key(36, false);
    assert!(app.request(last, uia::Request::Scroll));
    assert_eq!(app.runtime().scroll_position(), 200.);
    app.resize(240., 450.);
    assert_eq!(app.runtime().scroll_position(), 0.);
}

#[test]
fn root_thumb_uses_dips_and_page_keys_use_the_measured_viewport() {
    let mut app = TestApp::<u8>::with_model(
        200.,
        180.,
        (),
        |_, env| {
            Element::empty().sized(0., 500.).scrolling(
                (),
                |_| false,
                20.,
                env.scroll,
                Element::empty(),
            )
        },
        |_, _| false,
    );
    app.theme(crate::theme::standard(false, crate::rgb(0x005fb8)), 144);
    app.key(34, false);
    assert_eq!(app.runtime().scroll_position(), 112.);
    app.key(33, false);
    let y = app.runtime().scrollbar(180., 0.).top + 3.;
    assert_eq!(app.pointer(Phase::Down, 195., y), Pointer::Scroll(0.));
    assert_eq!(app.wheel((30., 50.), 20.), 20.);
    app.pointer(Phase::Move, 205., 350.);
    assert_eq!(app.pointer(Phase::Up, 190., 350.), Pointer::Scroll(340.));
    assert_eq!(app.runtime().scroll_position(), 340.);
    assert!(!app.runtime().captured());
}

const SWITCH: ToggleLabels<'static> = ToggleLabels {
    on: "On",
    off: "Off",
};

// Allocate the signal exactly once in the window's runtime, like application
// state. Every redraw rebuilds the declaration from the same model.
fn bound<T: Clone + 'static>(
    width: f32,
    height: f32,
    initial: T,
    view: impl Fn(Signal<T>) -> Element<'static, u16> + 'static,
) -> (Host<T>, Signal<T>) {
    let app = TestApp::with_model(
        width,
        height,
        None,
        move |model, env| {
            let value = model.get_or_insert_with(|| env.runtime.signal(initial.clone()));
            view(value.clone())
        },
        |_, _| false,
    );
    let handle = app.model.as_ref().unwrap().clone();
    (app, handle)
}

#[test]
fn keyed_items_keep_their_nodes_when_commands_repeat_and_cancel_removed_captures() {
    let (mut app, order) = bound(180., 128., vec![10, 20], |keys| {
        let list = Element::observe(
            "order",
            move || keys.get(),
            |items| {
                Element::stack(
                    0.,
                    items.into_iter().map(|id| {
                        crate::widget::button(format!("Item {id}"), 7, false).key(Key("row", id))
                    }),
                )
            },
        );
        Element::column(
            0.,
            [
                (
                    Track::fixed(32.),
                    crate::widget::button("Header", 7, false).key("header"),
                ),
                (Track::fixed(64.), list),
                (
                    Track::fixed(32.),
                    crate::widget::button("Footer", 7, false).key("footer"),
                ),
            ],
        )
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
    let (mut app, order) = bound(208., 128., (vec![1_u16, 2], vec![3_u16, 4]), |order| {
        Element::observe(
            "order",
            move || order.get(),
            |(rows, columns)| {
                Element::stack(
                    0.,
                    rows.into_iter().map(|row| {
                        let cell = |column: u16| {
                            let id = row * 100 + column * 10;
                            Element::stack(
                                0.,
                                [
                                    crate::widget::radio("One", id + 1, true),
                                    crate::widget::radio("Two", id + 2, false),
                                ],
                            )
                            .selection_group(true)
                            .key(Key("column", column.into()))
                        };
                        let first = (Track::flex(1.), cell(columns[0]));
                        let row_view = if let Some(&second) = columns.get(1) {
                            Element::row(8., [first, (Track::flex(1.), cell(second))])
                        } else {
                            Element::row(0., [first])
                        };
                        row_view.sized(0., 64.).key(Key("row", row.into()))
                    }),
                )
            },
        )
    });
    let first = app.node_at(0).unwrap();
    assert!(app.focus_node(first));
    order.set((vec![2, 1], vec![4, 3]));
    assert!(app.refresh());
    assert_eq!(app.focused_node(), Some(first));
    assert_eq!(app.node_at(6), Some(first));
    assert_eq!(app.key(40, false), Navigation::Select(132));
    assert_eq!(app.click(104., 16.), None);
    assert_eq!(app.click(12., 16.), Some(241));
    assert_eq!(app.click(190., 100.), Some(132));
    assert_eq!(app.semantics(|id| id.to_string()).len(), 12);
    order.update(|(_, columns)| *columns = vec![3]);
    assert!(app.resize(180., 128.));
    assert_eq!(app.node_at(2), Some(first));
    assert_eq!(
        app.runtime().get(2).unwrap().area,
        rect_f(0., 64., 180., 32.)
    );
}

#[test]
fn zero_sized_headless_views_retire_subscriptions_and_remount_with_current_values() {
    let (mut app, state) = bound(160., 32., false, |state| {
        Element::observe(
            "value",
            move || state.get(),
            |checked| crate::widget::toggle(1, ("Sync", checked), SWITCH),
        )
    });
    assert!(app.resize(0., 0.));
    state.set(true);
    assert!(!app.refresh());
    assert!(app.resize(160., 32.));
    assert_eq!(
        app.semantics(|a| a.to_string())[0].kind(),
        &uia::Kind::Toggle(true)
    );
    state.set(false);
    assert!(app.refresh());
    assert_eq!(
        app.semantics(|a| a.to_string())[0].kind(),
        &uia::Kind::Toggle(false)
    );
}

#[test]
fn checkbox_switch_and_link_use_one_projection_for_input_and_semantics() {
    let (mut app, mixed) = bound(200., 96., None::<bool>, |state| {
        let checked = state.clone();
        Element::column(
            0.,
            [
                (
                    Track::fixed(32.),
                    crate::widget::check_state("all", 1, "All", move || state.get()),
                ),
                (
                    Track::fixed(32.),
                    crate::widget::toggle_value("sync", 2, "Sync", SWITCH, move || {
                        checked.get().unwrap_or(false)
                    }),
                ),
                (Track::fixed(32.), crate::widget::hyperlink("Help", 3)),
            ],
        )
    });
    let nodes = app.semantics(|a| a.to_string());
    assert_eq!(nodes.len(), 3);
    assert_eq!(nodes[0].kind(), &uia::Kind::Mixed);
    assert_eq!(nodes[1].kind(), &uia::Kind::Toggle(false));
    assert_eq!(nodes[2].kind(), &uia::Kind::Link);
    assert_eq!(app.tab(), app.node_at(0));
    assert_eq!(app.key(32, false), Navigation::Activate(1));
    let before_update = app.passes();
    mixed.set(Some(true));
    assert_eq!(app.tab(), app.node_at(1));
    // Flush the pending binding before routing Tab, then draw its new focus.
    assert_eq!(app.passes(), before_update + 2);
    assert_eq!(app.enter(), Some(2));
    let before_click = app.passes();
    assert_eq!(app.click(5., 85.), Some(3));
    let nodes = app.semantics(|a| a.to_string());
    assert_eq!(nodes[0].kind(), &uia::Kind::Toggle(true));
    assert_eq!(nodes[1].kind(), &uia::Kind::Toggle(true));
    assert_eq!(app.passes(), before_click + 3); // hover, press, release
}

#[test]
fn disabled_buttons_remain_accessible_without_hover_focus_or_capture() {
    let (mut app, enabled) = bound(120., 32., true, |state| {
        crate::widget::button_enabled("enabled", 1, "Save", move || state.get())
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
    let (mut app, value) = bound(120., 96., 20, |value| {
        let (bar, ring) = (value.clone(), value.clone());
        Element::column(
            0.,
            [
                (
                    Track::fixed(32.),
                    crate::widget::slider_value("volume", 1, "Volume", (0, 100), move || {
                        value.get()
                    }),
                ),
                (
                    Track::fixed(32.),
                    crate::widget::progress_value("upload", 2, "Upload", false, move || bar.get()),
                ),
                (
                    Track::fixed(32.),
                    crate::widget::progress_value("verify", 3, "Verify", true, move || ring.get()),
                ),
            ],
        )
    });
    assert_eq!(app.tab(), app.node_at(0));
    assert_eq!(app.key(39, false), Navigation::Set(1, 21));
    assert_eq!(app.key(33, false), Navigation::Set(1, 30));
    assert_eq!(app.pointer(Phase::Down, 119., 16.), Pointer::Set(1, 100));
    assert_eq!(app.pointer(Phase::Move, 60., 16.), Pointer::Set(1, 50));
    assert_eq!(app.pointer(Phase::Up, 60., 16.), Pointer::Set(1, 50));
    let before_update = app.passes();
    value.set(50);
    let nodes = app.semantics(|a| a.to_string());
    assert_eq!(app.passes(), before_update + 1);
    assert_eq!(nodes.len(), 3);
    assert_eq!(nodes[0].kind(), &uia::Kind::Slider(0, 100, 50));
    assert_eq!(nodes[1].kind(), &uia::Kind::Progress(0, 100, 50));
    assert_eq!(nodes[2].kind(), &uia::Kind::Progress(0, 100, 50));
    assert_eq!(app.click(50., 48.), None);
    assert_eq!(app.tab(), app.node_at(0));
    let before_clamp = app.passes();
    assert_eq!(app.tab(), app.node_at(0));
    value.set(160);
    assert_eq!(app.key(39, false), Navigation::Set(1, 100));
    value.set(170);
    assert!(!app.refresh());
    assert_eq!(app.passes(), before_clamp + 1);
}

#[test]
fn nested_radio_group_wraps_arrows_without_selecting_its_neighbors() {
    let (mut app, choice) = bound(160., 128., 1, |choice| {
        let group = Element::observe(
            "format",
            move || choice.get(),
            |active| {
                Element::stack(
                    0.,
                    [
                        crate::widget::radio("First", 1, active == 1),
                        crate::widget::radio("Second", 2, active == 2),
                    ],
                )
                .selection_group(true)
            },
        );
        Element::column(
            0.,
            [
                (Track::fixed(32.), crate::widget::button("Before", 0, false)),
                (Track::fixed(64.), group),
                (Track::fixed(32.), crate::widget::button("After", 3, false)),
            ],
        )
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
    assert_eq!(nodes[1].parent_index(), Some(4));
    assert_eq!(nodes[2].parent_index(), Some(4));
    assert_eq!(nodes[2].kind(), &uia::Kind::Choice(true));
    assert!(nodes[2].focused());
    assert_eq!(app.key(40, false), Navigation::Select(1));
}

fn repeated_action() -> TestApp<u8> {
    TestApp::new(240., 32., |_| {
        Element::row(
            4.,
            [
                (
                    Track::flex(1.),
                    crate::widget::button("First", 1, false).key("first"),
                ),
                (
                    Track::fixed(32.),
                    crate::widget::centered("or", 14., crate::rgb(0x101010)).passive(
                        2,
                        "Separator",
                        uia::Kind::Label,
                    ),
                ),
                (
                    Track::flex(1.),
                    crate::widget::button("Last", 1, false).key("last"),
                ),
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
    let before_focus = app.passes();
    assert!(app.focus_node(first));
    assert_eq!(app.enter(), Some(1));
    assert_eq!(app.passes(), before_focus + 1);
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
    let before_resize = app.passes();
    assert!(app.resize(440., 32.));
    assert_eq!(app.passes(), before_resize + 1);
    assert_eq!(app.node_at(2), Some(last));
    assert_eq!(app.click(220., 16.), None);
    let before_click = app.passes();
    assert_eq!(app.click(420., 16.), Some(1));
    assert_eq!(app.passes(), before_click + 3);
}

#[test]
fn reactive_changes_reflow_wrapped_text_without_changing_focus_or_identity() {
    let (mut app, count) = bound(240., 100., 0, |value| {
        Element::stack(
            4.,
            [
                crate::widget::button("Add", 1, true),
                crate::widget::text_value("count", 2, move || format!("Count: {}", value.get())),
            ],
        )
    });
    let button = app.node_at(0).unwrap();
    let label = app.node_at(1);
    assert!(app.focus_node(button));
    let focused = app.passes();
    assert!(!app.resize(240., 100.));
    assert_eq!(app.passes(), focused);
    if app.enter() == Some(1) {
        count.update(|n| *n += 1);
    }
    assert!(app.refresh());
    assert_eq!(app.focused_node(), Some(button));
    let nodes = app.semantics(|a| a.to_string());
    assert_eq!(nodes[1].kind(), &uia::Kind::Label);
    assert_eq!(nodes[1].name(), "Count: 1");
    assert!(!count.set(1));
    assert!(!app.refresh());
    assert_eq!(app.passes(), focused + 1);
    count.set(2);
    count.set(3);
    assert_eq!(app.semantics(|a| a.to_string())[1].name(), "Count: 3");
    assert_eq!(app.node_at(1), label);
    assert_eq!(app.passes(), focused + 2);
}

#[test]
fn collapsing_a_view_clears_capture_and_retires_its_node_ids() {
    let mut app = TestApp::new(120., 32., |_| crate::widget::button("Save", 1, true));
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
