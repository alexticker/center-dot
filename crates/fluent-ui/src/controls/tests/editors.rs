use super::*;
use crate::{
    number::{NumberBox, NumberEdit},
    primitives::Composition,
    search::SearchBox,
};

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
