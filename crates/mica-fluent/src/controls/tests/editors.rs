use super::*;
use crate::{
    controls::extensions::ButtonsControls, controls::extensions::NumberControls,
    controls::extensions::SearchControls, controls::extensions::TextControls,
};
use crate::{
    number::{NumberBox, NumberEdit},
    primitives::Composition,
    search::SearchBox,
};

#[test]
fn automation_reveals_a_wrapped_bidi_selection_without_stealing_focus() {
    use crate::{
        testing::TestApp,
        text::{TextEdit, TextInputClient},
        uia::Request,
        window::Event,
    };
    let text = "First line\n第二行\nThird line\nFourth\nFifth\nSixth\nabc אבג xyz";
    let mut app = TestApp::with_model(
        184.,
        64.,
        TextEdit::multiline(text),
        |edit, _| crate::widget::text_box::<u8, ()>(1, "Notes", edit),
        |edit, event| match event {
            Event::TextSelection(1, range) => {
                edit.set_selection(range);
                true
            }
            Event::Text(1, value) => {
                edit.set_text(&value);
                true
            }
            _ => false,
        },
    );
    let node = app.node_at(0).unwrap();
    let selection = text.find("Sixth").unwrap()..text.len();
    let last = text.find("abc").unwrap()..text.len();
    assert!(app.model.bounds_for_range(last.clone())[0].top > 64.);
    assert!(app.request(node, Request::TextSelection(selection.clone(), text.into())));
    assert!(app.request(
        node,
        Request::TextScroll(selection.clone(), false, text.into())
    ));
    let boxes = app.model.bounds_for_range(last);
    assert!(boxes.len() >= 3, "expected distinct directional runs");
    assert!(boxes.iter().all(|r| r.top > 0. && r.bottom <= 64.));
    assert_eq!(app.focused_node(), None);
    assert_eq!(app.model.selected_text(), &text[selection.clone()]);
    let hebrew = text.find("אבג").unwrap();
    let aleph = app.model.bounds_for_range(hebrew..hebrew + "א".len())[0];
    let at = app
        .model
        .point_to_index(aleph.right - 0.25, (aleph.top + aleph.bottom) / 2.);
    assert_eq!(at, Some(hebrew));
    assert!(app.request(node, Request::Text("replacement".into())));
    assert!(!app.request(node, Request::TextSelection(selection, text.into())));
    assert_eq!(app.model.text(), "replacement");
    assert!(!app.model.selected());
}

#[test]
fn wrapped_text_uses_window_coordinates_for_hit_selection_scroll_and_ime() {
    use crate::text::{TextEdit, TextInputClient};
    let mut input = Window::default();
    let mut edit =
        TextEdit::multiline("one\n第二行😀\nabcdef\nfour\nfive\nsix\nseven\neight\nnine\nten");
    let draw = |input: &mut Window, edit: &TextEdit| {
        paint(input, |ui| {
            ui.viewport(21., 12., rect_f(16., 20., 270., 140.), |ui| {
                ui.text_box(rect_f(20., 16., 210., 92.), 1, "Notes", edit)
            })
        })
    };
    input.focus = Some(1);
    edit.set_caret(0, false);
    draw(&mut input, &edit);
    let first = edit.bounds_for_range(0..0)[0];
    let second = edit.bounds_for_range(4..4)[0];
    assert_eq!(first.left, 52.);
    assert!(second.top > first.top);
    assert!(edit.place_caret_at(second.left, second.top + 6., true));
    assert_eq!(edit.selected_text(), "one\n");
    assert!(edit.input(40, false, true, None, |_| false));
    assert_eq!(edit.selected_text(), "one\n第二行😀\n");
    draw(&mut input, &edit);
    assert!(edit.bounds_for_range(edit.selection()).len() >= 2);
    assert_eq!(input.wheel((71., 45.), 34.), 0.);
    draw(&mut input, &edit);
    assert!((edit.bounds_for_range(0..0)[0].top - first.top + 34.).abs() < 0.01);
    edit.set_caret(edit.text().len(), false);
    edit.composition(&Composition::Update {
        text: "拼".to_owned(),
        caret: 3,
    });
    draw(&mut input, &edit);
    let caret = input.text_caret().unwrap();
    assert!(caret.left >= 52 && caret.top >= 34 && caret.bottom <= 115);
    let tree = semantics(&input);
    assert_eq!(tree[0].kind(), &Kind::Text(edit.text().into()));
    assert!(tree[0].editor_policy().unwrap().multiline);
    edit.composition(&Composition::Cancel);
    edit.set_read_only(true);
    draw(&mut input, &edit);
    assert!(input.text_caret().is_none());
    use crate::uia::Request;
    assert!(
        input
            .apply_request(0, Request::Text("replace".into()), false)
            .is_none()
    );
    let selection = edit.selection();
    let scroll = Request::TextScroll(0..3, true, edit.text().to_owned());
    assert_eq!(
        input.apply_request(0, scroll, false).unwrap().1,
        Request::Scroll
    );
    draw(&mut input, &edit);
    assert_eq!(edit.bounds_for_range(0..0)[0], first);
    assert_eq!(edit.selection(), selection);
    let stale = Request::TextScroll(0..3, true, "old".into());
    assert!(input.apply_request(0, stale, false).is_none());
}

fn offset(edit: Option<&NumberEdit>) -> NumberBox<'_, u8> {
    NumberBox {
        name: "Offset",
        action: 2,
        value: -500,
        bounds: (-9999, 9999),
        unit: "px",
        edit,
    }
}

#[test]
fn slider_and_number_box_share_the_value_but_keep_distinct_ranges() {
    let mut input = Window::default();
    let idle = paint(&mut input, |ui| {
        ui.slider_number(12., 1, (-256, 256), offset(None))
    });
    let tree = semantics(&input);
    assert_eq!(tree[0].kind(), &Kind::Slider(-256, 256, -256));
    assert_eq!(tree[1].kind(), &Kind::Edit(-9999, 9999, "-500".into()));
    let rail = input.get(0).unwrap().area;
    let field = input.get(1).unwrap().area;
    assert_eq!(click(&mut input, rail.right + 3., 40.), Pointer::Idle);
    assert_eq!(
        input.pointer(Phase::Down, (rail.right - 1., 40.), None, |_| false),
        Pointer::Set(1, 256)
    );
    assert_eq!(
        input.pointer(Phase::Up, (-1., 40.), None, |_| false),
        Pointer::Set(1, -256)
    );
    input.focus_action(2);
    let mut edit = NumberEdit::new(-500);
    edit.number("+9999", (-9999, 9999));
    let focused = paint(&mut input, |ui| {
        ui.slider_number(12., 1, (-256, 256), offset(Some(&edit)))
    });
    assert_eq!(
        semantics(&input)[1].kind(),
        &Kind::Edit(-9999, 9999, "+9999".into())
    );
    assert_ne!(idle.pixel(720, 55), focused.pixel(720, 55));
    let caret = input.text_caret().unwrap();
    assert!(caret.left >= field.left as i32 && caret.right < field.right as i32);
    assert!(edit.place_caret(field.left, false));
    assert_eq!(edit.caret(), 0);
    paint(&mut input, |ui| {
        ui.width = 208.;
        ui.slider_number(12., 1, (-256, 256), offset(Some(&edit)));
    });
    assert_eq!(semantics(&input).len(), 1);
    assert_eq!(input.focused_node(), input.node_at(0));
    assert_eq!(input.get(0).unwrap().action, 2);
}

#[test]
fn search_projects_committed_text_and_restores_full_field_after_clear() {
    let mut input = Window::default();
    let mut query = SearchBox::default();
    let draw = |ui: &mut View<'_>, state: &SearchBox| {
        ui.search_box(rect_f(40., 40., 240., 32.), 1, 2, "Filter", state)
    };
    paint(&mut input, |ui| draw(ui, &query));
    let field = input.node_at(0).unwrap();
    assert_eq!(click(&mut input, 268., 56.), Pointer::Activate(1));
    assert!(input.focus_node(field));
    query.set_text("中😀");
    query.composition(&Composition::Update {
        text: "wen".into(),
        caret: 3,
    });
    paint(&mut input, |ui| draw(ui, &query));
    let tree = semantics(&input);
    assert_eq!(tree[0].kind(), &Kind::Search("中😀".into()));
    assert!(tree[0].focused());
    assert_eq!(tree[1].name(), "Clear search");
    assert!(input.text_caret().is_some());
    query.composition(&Composition::Commit("文".into()));
    paint(&mut input, |ui| draw(ui, &query));
    assert_eq!(semantics(&input)[0].kind(), &Kind::Search("中😀文".into()));
    assert_eq!(click(&mut input, 268., 56.), Pointer::Activate(2));
    let clear = input.node_at(1).unwrap();
    query.set_text("");
    paint(&mut input, |ui| draw(ui, &query));
    assert_eq!(input.node_at(0), Some(field));
    assert_eq!(input.get(0).unwrap().area.right, 280.);
    assert!(!input.tree().contains(clear));
}

#[test]
fn resizing_search_preserves_its_role_and_edit_policy_when_the_icon_or_text_disappears() {
    use crate::{testing::TestApp, text::TextInputClient, uia::Request};
    let mut query = SearchBox::default();
    query.set_text("Find me");
    let policy = query.editor().policy();
    let mut app = TestApp::with_model(
        120.,
        32.,
        query,
        |query, _| crate::widget::search_box::<u8, ()>(1, 2, "Filter", query),
        |_, _| false,
    );
    let id = app.node_at(0).unwrap();
    for (width, height, icon) in [
        (120., 32., true),
        (44., 32., false),
        (20., 32., false),
        (120., 12., false),
        (120., 32., true),
    ] {
        app.resize(width, height);
        let nodes = app.semantics(|a| a.to_string());
        assert_eq!(app.node_at(0), Some(id));
        assert_eq!(nodes.len(), if icon { 2 } else { 1 });
        assert_eq!(nodes[0].kind(), &Kind::Search("Find me".into()));
        assert_eq!(nodes[0].editor_policy(), Some(policy));
        assert_eq!(
            nodes[0].bounds().right,
            if icon { width - 32. } else { width }
        );
        assert!(
            app.automation(id, Request::Text("字".repeat(policy.limit + 1)))
                .is_none()
        );
        let bounds = app.model.editor().bounds_for_range(0..1);
        assert_eq!(bounds.is_empty(), width == 20.);
    }
}

#[test]
fn cancelling_search_preedit_preserves_the_selection_for_replacement_and_undo() {
    let mut input = Window::default();
    let mut query = SearchBox::default();
    query.set_text("中😀文");
    paint(&mut input, |ui| {
        ui.search_box(rect_f(40., 40., 240., 32.), 1, 2, "Filter", &query)
    });
    query.set_caret("中".len(), false);
    assert!(query.place_caret(230., true));
    query.composition(&Composition::Update {
        text: "zi".into(),
        caret: 2,
    });
    assert!(query.key_with_paste(8, false, None)); // Backspace belongs to the IME.
    assert!(query.composing());
    assert!(query.key_with_paste(27, false, None));
    assert!(!query.composing());
    assert_eq!(&query.text()[query.selection()], "😀文");
    query.key_with_paste(86, true, Some("字"));
    assert_eq!(query.text(), "中字");
    assert!(!query.selected());
    assert!(!query.place_caret(230., true)); // The old layout is now stale.
    query.key_with_paste(90, true, None);
    assert_eq!(query.text(), "中😀文");
    assert_eq!(&query.text()[query.selection()], "😀文");
}

#[test]
fn narrow_search_does_not_steal_clicks_from_the_previous_control() {
    let mut input = Window::default();
    let mut query = SearchBox::default();
    query.set_text("a");
    paint(&mut input, |ui| {
        ui.button(rect_f(10., 40., 110., 32.), "Back", 3, false);
        ui.search_box(rect_f(120., 40., 24., 32.), 1, 2, "Find", &query);
        ui.search_box(rect_f(20., 80., 0., 32.), 4, 5, "Hidden", &query);
    });
    assert_eq!(click(&mut input, 116., 56.), Pointer::Activate(3));
    assert_eq!(click(&mut input, 130., 56.), Pointer::Activate(1));
    assert_eq!(semantics(&input).len(), 2);
}
