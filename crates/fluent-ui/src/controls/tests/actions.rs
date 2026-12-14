use super::*;

#[test]
fn buttons_skip_disabled_targets_and_keep_custom_names_for_icon_commands() {
    let mut input = Window::default();
    let draw = |ui: &mut View<'_>| {
        let cell = |i: f32| rect_f(16. + 112. * i, 16., 104., 32.);
        ui.button(cell(0.), "Save", 1, true);
        ui.disabled_action(cell(1.), "Delete", 2);
        ui.hyperlink(cell(2.), "Learn more", 3);
        ui.overlay_button(
            cell(3.),
            4,
            "Zoom in",
            Kind::Button,
            ButtonContent::Icon("\u{E8A3}"),
            ui.pal.text_primary,
        );
        ui.overlay_button(
            cell(4.),
            5,
            "Reset zoom",
            Kind::Button,
            ButtonContent::Text("100%"),
            ui.pal.text_primary,
        );
    };
    let idle = paint(&mut input, draw);
    let tree = semantics(&input);
    assert_eq!(tree[1].kind(), &Kind::DisabledButton);
    assert_eq!(tree[2].kind(), &Kind::Link);
    assert_eq!(tree[3].name(), "Zoom in");
    assert_eq!(tree[4].name(), "Reset zoom");
    assert_ne!(idle.pixel(25, 32), idle.pixel(137, 32));
    assert_eq!(click(&mut input, 150., 32.), Pointer::Idle);
    assert_eq!(input.navigate(9, false), Navigation::Focus(Some(1)));
    assert_eq!(input.navigate(9, false), Navigation::Focus(Some(3)));
    assert_eq!(input.navigate(13, false), Navigation::Activate(3));
    input.pointer(Phase::Down, (250., 32.), None, |_| false);
    let held = paint(&mut input, draw);
    assert_ne!(idle.pixel(246, 32), held.pixel(246, 32));
    assert_eq!(
        input.pointer(Phase::Up, (360., 32.), None, |_| false),
        Pointer::Idle
    );
    assert_eq!(click(&mut input, 470., 32.), Pointer::Activate(5));
}

#[test]
fn shortcut_controls_use_localized_labels_but_announce_commands() {
    let mut input = Window::default();
    let draw = |ui: &mut View<'_>, recording| {
        ui.shortcut_buttons(
            12.,
            ShortcutButtons {
                recording,
                record: (1, "F8", "Change shortcut"),
                clear: (2, "Clear", "Remove shortcut"),
                reset: (3, "Default", "Restore default"),
            },
        );
    };
    let idle = paint(&mut input, |ui| draw(ui, false));
    let record = input.get(0).unwrap().area;
    let clear = input.get(1).unwrap().area;
    let reset = input.get(2).unwrap().area;
    assert_eq!(clear.left - record.right, 8.);
    assert_eq!(reset.left - clear.right, 8.);
    assert_eq!(reset.right, 784.);
    assert_eq!(semantics(&input)[2].name(), "Restore default");
    assert_eq!(
        click(&mut input, clear.left + 2., 36.),
        Pointer::Activate(2)
    );
    let recording = paint(&mut input, |ui| draw(ui, true));
    assert_ne!(
        idle.pixel(record.left as i32 + 8, 35),
        recording.pixel(record.left as i32 + 8, 35)
    );
}

#[test]
fn command_toggle_shows_persistent_selection_and_disabling_revokes_capture() {
    let mut input = Window::default();
    let draw = |ui: &mut View<'_>, checked, enabled| {
        ui.command_toggle(
            rect_f(12., 12., 144., 32.),
            Item::new("Pin", 1).icon("\u{E718}").enabled(enabled),
            checked,
        );
    };
    let off = paint(&mut input, |ui| draw(ui, false, true));
    assert_eq!(semantics(&input)[0].kind(), &Kind::ToggleButton(false));
    let id = input.node_at(0).unwrap();
    assert!(input.focus_node(id));
    let on = paint(&mut input, |ui| draw(ui, true, true));
    assert_eq!(input.focused_node(), Some(id));
    assert_eq!(semantics(&input)[0].kind(), &Kind::ToggleButton(true));
    assert_ne!(off.pixel(20, 24), on.pixel(20, 24));
    input.pointer(Phase::Down, (20., 24.), None, |_| false);
    assert!(input.captured());
    let disabled = paint(&mut input, |ui| draw(ui, true, false));
    assert!(!input.captured());
    assert_ne!(disabled.pixel(20, 24), on.pixel(20, 24));
    assert_eq!(semantics(&input)[0].kind(), &Kind::DisabledButton);
    assert_eq!(input.navigate(9, false), Navigation::Focus(None));
    assert_eq!(
        input.pointer(Phase::Up, (20., 24.), None, |_| false),
        Pointer::Idle
    );
}

#[test]
fn mixed_checkbox_radio_group_and_rating_offer_different_selection_contracts() {
    let mut input = Window::default();
    let draw = |ui: &mut View<'_>| {
        let row = |y| rect_f(12., y, 160., 32.);
        ui.checkbox_state(row(8.), "All", 1, None);
        ui.checkbox(row(44.), "Music", 2, false);
        ui.selection_group(true, |ui| {
            ui.radio(row(80.), "Quiet", 3, false);
            ui.radio(row(116.), "Normal", 4, true);
        });
        ui.rating(row(152.), "Quality", 2, &[5, 6, 7, 8, 9]);
    };
    let idle = paint(&mut input, draw);
    let tree = semantics(&input);
    assert_eq!(tree[0].kind(), &Kind::Mixed);
    assert_eq!(tree[1].kind(), &Kind::Toggle(false));
    assert_eq!(tree[3].kind(), &Kind::Choice(true));
    assert_eq!(tree[5].name(), "Quality 2 / 5");
    assert_eq!(tree[5].kind(), &Kind::Choice(true));
    assert_eq!(tree[9].kind(), &Kind::Container(Container::Selection));
    assert_eq!(tree[10].name(), "Quality");
    assert_ne!(idle.pixel(17, 20), idle.pixel(17, 56));
    input.focus_action(4);
    assert_eq!(input.navigate(40, false), Navigation::Select(3));
    assert_eq!(input.navigate(37, false), Navigation::Pass);
    input.focus_action(9);
    assert_eq!(input.navigate(39, false), Navigation::Select(5));
    input.pointer(Phase::Move, (154., 168.), None, |_| false);
    let preview = paint(&mut input, draw);
    // Hover previews the intervening stars without committing selection.
    assert!((156..180).any(|y| (82..102).any(|x| idle.pixel(x, y) != preview.pixel(x, y))));
    assert_eq!(semantics(&input)[5].kind(), &Kind::Choice(true));
    assert_eq!(click(&mut input, 154., 168.), Pointer::Activate(9));
}

const LABELS: ToggleLabels<'static> = ToggleLabels {
    on: "On",
    off: "Off",
};

#[test]
fn declarative_switch_keeps_its_track_when_the_name_and_value_no_longer_fit() {
    use crate::rendering::View as Control;
    let mut input = Window::default();
    let draw = |ui: &mut View<'_>, width| {
        ui.mount("audio", rect_f(100., 16., width, 32.), || {
            Control::toggle("Audio notifications", 1, true)
        });
    };
    let full = paint(&mut input, |ui| draw(ui, 280.));
    let original = input.node_at(0);
    let small = paint(&mut input, |ui| draw(ui, 44.));
    assert_eq!(input.node_at(0), original);
    assert_eq!(semantics(&input)[0].name(), "Audio notifications");
    assert_eq!(full.pixel(346, 32), small.pixel(110, 32));
    assert_eq!(small.pixel(110, 32), 0x005fb8);
    // Omitting the state label must not paint into the preceding control.
    assert!((60..100).all(|x| (23..42).all(|y| small.pixel(x, y) == small.pixel(30, 30))));
    assert_eq!(click(&mut input, 142., 32.), Pointer::Activate(1));
    assert_eq!(click(&mut input, 99., 32.), Pointer::Idle);
}

#[test]
fn expander_collapse_retires_the_nested_toggle_and_restores_outer_geometry() {
    let mut input = Window::default();
    let draw = |ui: &mut View<'_>, open| {
        ui.left = 20.;
        let end = ui.settings_expander(
            16.,
            SettingsCard::new("\u{E713}", "Advanced").compact(),
            1,
            open,
            |ui, y| {
                assert_eq!(ui.left, 62.);
                ui.toggle_row(
                    y,
                    SettingsCard::new("", "Alerts").compact().toggle(2, true),
                    LABELS,
                );
                y + ROW
            },
        );
        assert_eq!(ui.left, 20.);
        assert_eq!(end, 16. + ROW + if open { ROW + 1. } else { 0. });
        ui.setting_link(
            end + 4.,
            SettingsCard::new("", "More").description("Open details"),
            3,
        );
    };
    paint(&mut input, |ui| draw(ui, true));
    let tree = semantics(&input);
    assert_eq!(tree[0].kind(), &Kind::Expander(true));
    assert_eq!(tree[1].name(), "Alerts");
    assert_eq!(tree[1].kind(), &Kind::Toggle(true));
    let child = input.node_at(1).unwrap();
    let link = input.node_at(2).unwrap();
    assert!(input.focus_node(child));
    paint(&mut input, |ui| draw(ui, false));
    assert_eq!(semantics(&input)[0].kind(), &Kind::Expander(false));
    assert_eq!(input.node_at(1), Some(link));
    assert!(!input.tree().contains(child));
    assert_eq!(input.focused_node(), None);
    assert_eq!(click(&mut input, 760., 100.), Pointer::Activate(3));
    paint(&mut input, |ui| draw(ui, true));
    assert_ne!(input.node_at(1), Some(child));
    assert_eq!(click(&mut input, 760., 100.), Pointer::Activate(2));
}

#[test]
fn adaptive_card_stacks_trailing_actions_and_compact_groups_keep_separators() {
    let mut input = Window::default();
    let card = SettingsCard::new("\u{E713}", "Profile").description("Local account");
    let group = SettingsGroup {
        top: 150.,
        children: 2,
        pitch: DETAIL,
    };
    let frame = paint(&mut input, |ui| {
        ui.width = 244.;
        let bottom = ui.setting(10., card, 140., |ui, area| {
            ui.button(area, "Edit profile", 1, false)
        });
        assert_eq!(bottom, 10. + card.height_for(244., 140.));
        ui.group(group);
        ui.row_label(group.row(0), "\u{E713}", "Settings");
        ui.row_label(group.row(1), "", "Audio");
        ui.row_label(group.row(2), "", "Video");
        ui.row(group.bottom() + 8., "", "Other");
    });
    let edit = input.get(0).unwrap().area;
    assert!(edit.top > 10. + card.height() * 0.5);
    assert_eq!(edit.bottom, 10. + card.height_for(244., 140.) - 16.);
    assert_eq!(
        click(&mut input, edit.left + 8., edit.top + 10.),
        Pointer::Activate(1)
    );
    assert_eq!(group.bottom(), 150. + ROW + 2. * DETAIL);
    let y = (150. + ROW) as i32;
    assert_ne!(frame.pixel(28, y), frame.pixel(28, y + 3));
    assert_eq!(
        frame.pixel(28, y + DETAIL as i32),
        frame.pixel(28, y + DETAIL as i32 + 3)
    );
}

#[test]
fn compact_controls_keep_localized_switch_names_and_segment_boundaries() {
    let mut input = Window::default();
    let mut pal = ThemePalette::standard(true, rgb(0xfabe13));
    pal.high_contrast = true;
    let frame = paint_with(&mut input, &pal, |ui| {
        ui.toggle((112., 32.), 1, ("播放", false), LABELS);
        ui.toggle_button((256., 32.), 2, ("暂停", true), LABELS);
        ui.segmented(56., 88., &[("Left", 3), ("Center", 4), ("Right", 5)], 4);
        ui.segments(rect_f(0., 0., 0., 32.), &[("Collapsed", 6)], 6);
        ui.segmented(0., 20., &[], 7);
    });
    let tree = semantics(&input);
    assert_eq!(tree.len(), 6);
    assert_eq!(tree[0].kind(), &Kind::Toggle(false));
    assert_eq!(tree[1].kind(), &Kind::ToggleButton(true));
    assert_eq!(tree[1].name(), "暂停");
    assert_eq!(tree[3].kind(), &Kind::Choice(true));
    let middle = input.get(3).unwrap().area;
    assert_eq!(middle.left, input.get(2).unwrap().area.right);
    assert_eq!(frame.pixel(middle.left as i32 + 6, 80), 0xfabe13);
    assert_eq!(click(&mut input, middle.left, 80.), Pointer::Activate(4));
    input.focus_action(3);
    assert_eq!(input.navigate(37, false), Navigation::Select(5));
    assert_eq!(click(&mut input, 34., 32.), Pointer::Activate(1));
    assert_eq!(click(&mut input, 255., 32.), Pointer::Activate(2));
}
