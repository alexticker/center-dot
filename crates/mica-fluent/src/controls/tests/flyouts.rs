use super::*;
use crate::{controls::extensions::ComboControls, controls::extensions::CommandsControls};

#[test]
fn combo_virtualizes_rows_and_preserves_the_uncommitted_value_until_enter() {
    let mut input = Window::default();
    let options = std::array::from_fn::<_, 10, _>(|i| ("Option", 10 + i as u8));
    let draw = |ui: &mut View<'_>| {
        ui.combo_box(rect_f(610., 560., 164., 32.), "Size", 1, &options, 18);
        ui.combo_box(rect_f(28., 40., 120., 32.), "Empty", 2, &[], 0);
    };
    let before = paint(&mut input, draw);
    assert_eq!(semantics(&input)[1].kind(), &Kind::DisabledButton);
    assert_eq!(click(&mut input, 52., 50.), Pointer::Idle);
    let trigger = input.node_at(0).unwrap();
    assert!(input.focus_node(trigger));
    assert_eq!(input.navigate(115, false), Navigation::Handled);
    let expanded = paint(&mut input, draw);
    let tree = semantics(&input);
    assert_eq!(tree.len(), 10);
    assert_eq!(tree[0].kind(), &Kind::Combo(true));
    assert_eq!(input.get(2).unwrap().action, 12);
    assert_eq!(input.get(8).unwrap().action, 18);
    assert!(tree[8].focused());
    assert_eq!(tree[8].kind(), &Kind::ListItem(true));
    let top = input.get(2).unwrap().area;
    assert!(top.top > 0. && input.get(9).unwrap().area.bottom < 640.);
    let selected = input.get(8).unwrap().area;
    let (x, y) = (selected.left as i32 + 1, selected.top as i32 + 16);
    assert_ne!(before.pixel(x, y), expanded.pixel(x, y));
    assert_eq!(expanded.pixel(x, y), 0x005fb8);
    // Page Up/Down move by eight visible rows. Only Enter commits a change.
    for (key, action) in [(33, 10), (34, 18), (35, 19), (36, 10)] {
        assert_eq!(input.navigate(key, false), Navigation::Handled);
        paint(&mut input, draw);
        assert_eq!(input.focused().unwrap().action, action);
        let tree = semantics(&input);
        let focused = tree.iter().find(|node| node.focused()).unwrap();
        assert_eq!(focused.kind(), &Kind::ListItem(action == 18));
    }
    assert_eq!(input.get(2).unwrap().action, 10);
    assert_eq!(input.navigate(13, false), Navigation::Activate(10));
    assert!(!input.activate_control(10));
    assert_eq!(input.focused_node(), Some(trigger));
    assert!(input.get(2).is_none());
}

#[test]
fn paged_menu_skips_disabled_commands_and_wraps_to_the_last_enabled_row() {
    let mut input = Window::default();
    let items = std::array::from_fn::<_, 11, _>(|i| {
        Item::new("Command", i as u8).enabled(!matches!(i, 0 | 7 | 10))
    });
    let draw = |ui: &mut View<'_>| {
        ui.drop_down_button(rect_f(16., 16., 120., 32.), Item::new("More", 12), &items);
    };
    paint(&mut input, draw);
    assert!(input.activate_control(12));
    paint(&mut input, draw);
    // With six visible rows, Page Down from 1 must skip disabled row 7.
    for (key, expected) in [(34, 8), (33, 2), (33, 1), (38, 9), (34, 9), (36, 1)] {
        assert_eq!(input.navigate(key, false), Navigation::Handled);
        paint(&mut input, draw);
        assert_eq!(input.focused().unwrap().action, expected);
    }
    assert_eq!(input.navigate(13, false), Navigation::Activate(1));
    assert!(input.top_layer().is_none());
}

#[test]
fn overflow_moves_clipped_primary_commands_ahead_of_secondary_actions() {
    let mut input = Window::default();
    let draw = |ui: &mut View<'_>, width, height| {
        let items = [
            Item::new("New", 1).icon("\u{E710}"),
            Item::new("Edit", 2),
            Item::new("Save", 3).icon("\u{E74E}"),
            Item::new("Print", 4).enabled(false),
        ];
        let count = ui.command_bar(
            rect_f(12., 10., width, height),
            "File",
            &items,
            Item::new("More", 9),
            &[Item::new("Share", 5)],
        );
        assert_eq!(count, if width > 300. { 4 } else { 2 });
    };
    paint(&mut input, |ui| draw(ui, 190., 56.));
    assert_eq!(semantics(&input)[3].name(), "File");
    let trigger = input.node_at(2).unwrap();
    assert_eq!(click(&mut input, 184., 30.), Pointer::Activate(9));
    assert!(input.activate_control(9));
    paint(&mut input, |ui| draw(ui, 190., 56.));
    let tree = semantics(&input);
    assert_eq!(tree[2].kind(), &Kind::Expander(true));
    assert_eq!(tree[3].kind(), &Kind::Menu);
    assert_eq!(tree[3].name(), "Save");
    assert_eq!(tree[4].kind(), &Kind::DisabledButton);
    assert_eq!(tree[5].name(), "Share");
    let disabled = input.get(4).unwrap().area;
    assert_eq!(
        click(&mut input, disabled.left + 8., disabled.top + 5.),
        Pointer::Idle
    );
    assert_eq!(input.top_layer(), Some(trigger));
    assert_eq!(input.navigate(40, false), Navigation::Handled);
    paint(&mut input, |ui| draw(ui, 190., 56.));
    assert!(semantics(&input)[5].focused());
    let share = input.get(5).unwrap().area;
    assert_eq!(
        click(&mut input, share.left + 8., share.top + 8.),
        Pointer::Activate(5)
    );
    assert!(!input.activate_control(5));
    assert_eq!(input.focused_node(), Some(trigger));
    paint(&mut input, |ui| draw(ui, 320., 36.));
    assert_eq!(input.node_at(4), Some(trigger));
    assert_eq!(semantics(&input)[2].kind(), &Kind::Button);
    assert_eq!(input.navigate(37, false), Navigation::Focus(Some(3)));
}

#[test]
fn shared_trigger_actions_open_the_correct_split_or_drop_down_menu() {
    let mut input = Window::default();
    let draw = |ui: &mut View<'_>| {
        ui.drop_down_button(
            rect_f(20., 20., 120., 32.),
            Item::new("Sort", 2),
            &[Item::new("Date", 4)],
        );
        ui.split_button(
            rect_f(20., 560., 160., 32.),
            Item::new("Save", 1),
            Item::new("Formats", 2),
            &[Item::new("PNG", 5), Item::new("SVG", 6)],
        );
        ui.drop_down_button(rect_f(160., 20., 40., 32.), Item::new("Empty", 3), &[]);
    };
    paint(&mut input, draw);
    assert_eq!(semantics(&input)[3].kind(), &Kind::DisabledButton);
    assert_eq!(click(&mut input, 54., 577.), Pointer::Activate(1));
    assert!(!input.activate_control(1));
    assert_eq!(click(&mut input, 170., 577.), Pointer::Activate(2));
    assert!(input.activate_control(2));
    paint(&mut input, draw);
    let tree = semantics(&input);
    assert_eq!(tree[0].kind(), &Kind::Expander(false));
    assert_eq!(tree[2].kind(), &Kind::Expander(true));
    assert_eq!(tree[4].name(), "PNG");
    assert!(input.get(5).unwrap().area.bottom < 560.);
    assert_eq!(input.navigate(27, false), Navigation::Handled);
    assert_eq!(input.focused_node(), input.node_at(2));
    assert_eq!(click(&mut input, 52., 44.), Pointer::Activate(2));
    assert!(input.activate_control(2));
    paint(&mut input, draw);
    assert_eq!(semantics(&input)[4].name(), "Date");
    assert!(input.get(4).unwrap().area.top > 52.);
    assert_eq!(click(&mut input, 52., 577.), Pointer::Idle);
    assert_eq!(input.focused_node(), input.node_at(0));
}

#[test]
fn tray_menu_items_keep_a_dead_separator_and_independent_accessible_names() {
    use crate::popup::{MenuItem, Popup};
    let mut input = Window::default();
    let draw = |ui: &mut View<'_>| {
        crate::widget::menu(
            Popup::menu(184, 2, 1, 1, 1),
            [
                MenuItem {
                    glyph: "\u{E713}",
                    label: "Settings",
                    accessible_name: None,
                    action: 1,
                    separator_before: false,
                },
                MenuItem {
                    glyph: "\u{E711}",
                    label: "Exit",
                    accessible_name: Some("Exit application"),
                    action: 2,
                    separator_before: true,
                },
            ],
        )
        .present(ui, rect_f(0., 0., ui.width, ui.height))
    };
    let pal = crate::theme::standard(true, rgb(0x6fc5f7));
    let idle = paint_with(&mut input, &pal, draw);
    let tree = semantics(&input);
    assert_eq!(tree[0].name(), "Settings");
    assert_eq!(tree[1].name(), "Exit application");
    assert_eq!(tree[1].kind(), &Kind::Menu);
    assert_eq!(click(&mut input, 48., 43.), Pointer::Idle);
    input.pointer(Phase::Move, (20., 58.), None, |_| false);
    let hovered = paint_with(&mut input, &pal, draw);
    assert_ne!(idle.pixel(149, 61), hovered.pixel(149, 61));
    assert_eq!(click(&mut input, 50., 58.), Pointer::Activate(2));
}
