use super::*;
use crate::PageExt;
use crate::controls::buttons::ButtonsControls;
use crate::{AutoSuggestBox, Element, ItemsRepeater, Key, SuggestionKey, TeachingTip};

#[test]
fn root_reveal_uses_the_expanded_layout_and_forgets_removed_rows() {
    let mut input = Window::default();
    let draw = |input: &mut Window, height: f32, offset: f32| {
        paint(input, |ui| {
            let env = ui.context(offset);
            Element::stack(
                10.,
                [
                    Element::empty().sized(0., height),
                    crate::widget::button("Reset", 7, false).key("footer"),
                    Element::empty().sized(0., 90.),
                ],
            )
            .inset([20., 14., 20., 8.])
            .scrolling((), |_| false, 42., offset, Element::empty())
            .present(ui, env.bounds());
        });
    };
    draw(&mut input, 200., 0.);
    assert_eq!(input.scrollbar(640., 0.).limit, 0.);
    input.request_reveal("footer");
    draw(&mut input, 900., 0.);
    let offset = input.scroll_position();
    assert!(offset > 0.);
    assert_eq!(input.get(0).unwrap().area.bottom, 636.);
    draw(&mut input, 0., offset);
    assert_eq!(input.scroll_position(), 0.);
    assert_eq!(input.get(0).unwrap().area.top, 56.);
}

#[test]
fn suggestions_stay_above_content_and_out_of_the_ime_focus_path() {
    let mut input = Window::default();
    let mut suggest = AutoSuggestBox::default();
    suggest.query.set_text("item");
    suggest.set_results(Ok((0..10).map(|i| format!("Item {i}")).collect()));
    assert_eq!(suggest.key(38), SuggestionKey::Handled);
    let render = |input: &mut Window, suggest: &AutoSuggestBox| {
        paint(input, |ui| {
            crate::widget::auto_suggest_box(1, 2, "Find", suggest, |i| i as u8 + 10)
                .present(ui, rect_f(60., 555., 214., 32.));
            ui.button(rect_f(60., 510., 214., 36.), "Behind popup", 3, false);
        });
    };
    input.focus = Some(1);
    render(&mut input, &suggest);
    assert_eq!(input.top_layer(), None);
    assert_eq!(input.focus, Some(1));
    assert!(input.text_caret().is_some());
    assert_eq!(
        node(&semantics(&input), "Item 9").kind(),
        &Kind::ListItem(true)
    );
    assert_eq!(click(&mut input, 108., 530.), Pointer::Activate(19));
    assert!(suggest.choose(9));
    render(&mut input, &suggest);
    assert_eq!(suggest.query.text(), "Item 9");
    assert_eq!(click(&mut input, 108., 530.), Pointer::Activate(3));
}

#[test]
fn teaching_tip_repositions_and_closes_when_scrolling_hides_its_anchor() {
    let mut input = Window::default();
    let render = |input: &mut Window, y: f32| {
        paint(input, |ui| {
            let trigger = crate::widget::teaching_tip(TeachingTip {
                trigger: ("Density", 1),
                title: "Compact view",
                message: "Fit more rows.",
                action: Some(("Try it", 2)),
                close: ("Close", 3),
            });
            let clip = rect_f(0., 40., 800., 600.);
            ui.viewport(0., 0., clip, |ui| {
                trigger.present(ui, rect_f(590., y, 100., 32.))
            });
        });
    };
    render(&mut input, 48.);
    input.focus_action(1);
    let owner = input.focused_node();
    assert!(input.activate_control(1));
    render(&mut input, 48.);
    assert_eq!(input.top_layer(), owner);
    assert_eq!(input.focus, Some(2));
    assert!(input.focused().unwrap().area.top > 80.);
    render(&mut input, 580.);
    assert!(input.focused().unwrap().area.bottom < 580.);
    assert!(node(&semantics(&input), "Try it").focused());
    render(&mut input, 0.);
    assert_eq!(input.top_layer(), None);
    assert_eq!(input.focused_node(), owner);
}

#[test]
fn repeater_stable_keys_keep_focus_but_recycling_never_redirects_a_press() {
    let mut input = WindowRuntime::<usize>::default();
    let mut model = ItemsRepeater::new(1_000_000, 36.);
    let render = |input: &mut WindowRuntime<usize>, model: &mut ItemsRepeater, first: usize| {
        paint(input, |ui| {
            Element::items_repeater(
                Key("list", 0),
                "Messages",
                model,
                |i| (first + i) as u64,
                |i| crate::widget::list_row(format!("Row {}", i + first), i + first, false),
            )
            .present(ui, rect_f(20., 40., 240., 156.));
        });
    };
    render(&mut input, &mut model, 10);
    input.focus_action(11);
    let owner = input.focused_node().unwrap();
    model.remap(1_000_001, |id| Some(id as usize - 9));
    render(&mut input, &mut model, 9);
    assert_eq!(input.focused_node(), Some(owner));
    let y = input.focused().unwrap().area.top + 8.;
    input.pointer(Phase::Down, (98., y), None, |_| false);
    assert!(input.captured());
    model.reveal(1_000_000);
    render(&mut input, &mut model, 9);
    assert!(input.get(16).is_none());
    assert!(!input.captured());
    assert_eq!(
        input.pointer(Phase::Up, (98., y), None, |_| false),
        Pointer::Idle
    );
    assert!(semantics(&input).iter().any(|n| n.name() == "Row 1000009"));
}
