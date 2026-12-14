use super::*;
use crate::{
    controls::buttons::ButtonsControls, controls::commands::CommandsControls,
    controls::selection::SelectionControls, controls::settings::SettingsControls,
    controls::settings::rows::RowsControls, controls::settings::segments::SegmentsControls,
};

#[test]
fn a_wrapping_scene_moves_the_next_button_and_keeps_its_focus_and_hit_target() {
    use crate::{Element, layout::Track};
    let mut input = Window::default();
    let rt = input.reactive().clone();
    let message = rt.signal("Ready".to_string());
    let project = |input: &mut Window| {
        let read = message.clone();
        paint(input, |ui| {
            Element::column(
                6.,
                [
                    (
                        Track::content(),
                        crate::widget::text_value("status", 1, move || read.get()),
                    ),
                    (Track::content(), crate::widget::button("Continue", 2, true)),
                ],
            )
            .present(ui, rect_f(20., 20., 160., 320.));
        })
    };
    project(&mut input);
    let old = input.get(1).unwrap().area;
    assert_eq!(input.navigate(9, false), Navigation::Focus(Some(2)));
    let focus = input.focused_node();
    message.set("The selected display has changed. Check the settings before continuing.".into());
    let image = project(&mut input);
    let new = input.get(1).unwrap().area;
    assert!(new.top > old.bottom);
    assert_eq!(input.focused_node(), focus);
    assert!(semantics(&input)[0].name().contains("selected display"));
    // A continuation line now occupies pixels below the original label.
    let background = image.pixel(0, 0);
    assert!(
        (old.top as i32..new.top as i32 - 6)
            .any(|y| (20..180).any(|x| image.pixel(x, y) != background))
    );
    assert_eq!(click(&mut input, 50., old.top + 16.), Pointer::Idle);
    assert_eq!(click(&mut input, 50., new.top + 16.), Pointer::Activate(2));
}

#[test]
fn buttons_skip_disabled_targets_and_keep_custom_names_for_icon_commands() {
    let mut input = Window::default();
    let draw = |ui: &mut View<'_>| {
        let cell = |i: f32| rect_f(16. + 112. * i, 16., 104., 32.);
        ui.button(cell(0.), "Save", 1, true);
        ui.disabled_action(cell(1.), "Delete", 2);
        ui.hyperlink(cell(2.), "Learn more", 3);
        crate::widget::overlay_button(
            4,
            "Zoom in",
            Kind::Button,
            ButtonContent::Icon("\u{E8A3}"),
            ui.pal.text_primary,
        )
        .present(ui, cell(3.));
        crate::widget::overlay_text(
            5,
            "Reset zoom",
            Kind::Button,
            "100%".into(),
            ui.pal.text_primary,
        )
        .present(ui, cell(4.));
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
        crate::widget::shortcut(ShortcutButtons {
            recording,
            record: (1, "F8", "Change shortcut"),
            clear: (2, "Clear", "Remove shortcut"),
            reset: (3, "Default", "Restore default"),
        })
        .present(ui, rect_f(448., 24., 336., 32.));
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
        crate::widget::checkbox("All", 1, None).present(ui, row(8.));
        crate::widget::checkbox("Music", 2, Some(false)).present(ui, row(44.));
        ui.selection_group(true, |ui| {
            crate::widget::radio("Quiet", 3, false).present(ui, row(80.));
            crate::widget::radio("Normal", 4, true).present(ui, row(116.));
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
fn a_mounted_form_updates_progress_and_enables_submit_without_rebuilding() {
    use crate::{Element as Control, layout::Track};
    let mut input = Window::default();
    let value = input.reactive().signal(20);
    let draw = |ui: &mut View<'_>| {
        ui.keyed("transfer", |ui| {
            let [slider, bar, ring, submit] = std::array::from_fn(|_| value.clone());
            let row = Track::fixed(32.);
            Control::column(
                0.,
                [
                    (
                        row,
                        crate::widget::slider_value("amount", 1, "Amount", (0, 100), move || {
                            slider.get()
                        }),
                    ),
                    (
                        row,
                        crate::widget::progress_value(
                            "progress",
                            2,
                            "Progress",
                            false,
                            move || bar.get(),
                        ),
                    ),
                    (
                        row,
                        crate::widget::progress_value("total", 3, "Total", true, move || {
                            ring.get()
                        }),
                    ),
                    (
                        row,
                        crate::widget::button_enabled("submit", 4, "Submit", move || {
                            submit.get() >= 100
                        }),
                    ),
                    (row, crate::widget::hyperlink("Help", 5)),
                ],
            )
            .present(ui, rect_f(20., 20., 200., 160.));
        });
    };
    let initial = paint(&mut input, draw);
    assert_eq!(click(&mut input, 72., 132.), Pointer::Idle);
    assert_eq!(input.navigate(9, false), Navigation::Focus(Some(1)));
    assert_eq!(input.navigate(9, false), Navigation::Focus(Some(5)));
    let help = input.focused_node();
    value.set(110);
    let done = paint(&mut input, draw);
    assert_eq!(input.focused_node(), help);
    assert_eq!(input.navigate(9, true), Navigation::Focus(Some(4)));
    assert_eq!(click(&mut input, 72., 132.), Pointer::Activate(4));
    assert_ne!(initial.pixel(170, 68), done.pixel(170, 68));
    let tree = semantics(&input);
    assert_eq!(tree[0].kind(), &Kind::Slider(0, 100, 100));
    for item in &tree[1..=2] {
        assert_eq!(item.kind(), &Kind::Progress(0, 100, 100));
    }
}

#[test]
fn declarative_switch_keeps_its_track_when_the_name_and_value_no_longer_fit() {
    let mut input = Window::default();
    let draw = |ui: &mut View<'_>, width| {
        crate::widget::toggle_value("audio", 1, "Audio notifications", LABELS, || true)
            .present(ui, rect_f(100., 16., width, 32.));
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
        let section = crate::widget::settings_group(
            crate::widget::setting_title("\u{E713}", "Settings"),
            DETAIL,
            [
                crate::widget::setting_title("", "Audio"),
                crate::widget::setting_title("", "Video"),
            ],
        );
        let height = section.height_for(ui.content_width());
        assert_eq!(height, group.bottom() - group.top);
        section.present(ui, rect_f(ui.left, group.top, ui.content_width(), height));
        crate::SettingsCard::new("", "Other")
            .compact()
            .draw(ui.surface(), ui.card_bounds(group.bottom() + 8.));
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
    let mut pal = crate::theme::standard(true, rgb(0xfabe13));
    pal.high_contrast = true;
    let frame = paint_with(&mut input, &pal, |ui| {
        crate::widget::toggle(1, ("播放", false), LABELS).present(ui, rect_f(30., 16., 82., 32.));
        crate::widget::toggle_button(2, ("暂停", true), LABELS)
            .present(ui, rect_f(174., 16., 82., 32.));
        crate::widget::segmented(88., [("Left", 3), ("Center", 4), ("Right", 5)], 4)
            .present(ui, rect_f(0., 56., ui.width, ROW));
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

#[test]
fn a_declarative_subtree_tracks_its_latest_slot_and_drops_its_subscription() {
    use crate::{Element, damage::Damage};
    use std::{cell::RefCell, rc::Rc};
    let mut input = Window::default();
    let graph = input.reactive().clone();
    let number = graph.signal(10);
    let changes = Rc::new(RefCell::new(Vec::new()));
    let sink = changes.clone();
    input.set_offscreen_waker(move |r| sink.borrow_mut().push(r));
    let show = |ui: &mut View<'_>, r| {
        let source = number.clone();
        Element::observe(
            "amount",
            move || source.get(),
            |n| crate::widget::button(format!("Count {n}"), 7, n > 10),
        )
        .present(ui, r)
    };
    let first = rect_f(8., 16., 130., 32.);
    let moved = rect_f(50., 92., 130., 32.);
    paint(&mut input, |ui| show(ui, first));
    let id = input.node_at(0).unwrap();
    assert!(input.focus_node(id));
    paint(&mut input, |ui| show(ui, moved));
    changes.borrow_mut().clear();
    graph.window_event(
        || {
            number.set(12);
            number.set(15);
            true
        },
        true,
    );
    let Damage::Area(expected) = Damage::area(moved, 1.) else {
        unreachable!()
    };
    assert_eq!(*changes.borrow(), [Some(expected)]);
    paint(&mut input, |ui| show(ui, moved));
    assert_eq!(input.focused_node(), Some(id));
    assert_eq!(semantics(&input)[0].name(), "Count 15");
    assert_eq!(click(&mut input, 60., 106.), Pointer::Activate(7));
    paint(&mut input, |_| {});
    changes.borrow_mut().clear();
    number.set(16);
    assert!(changes.borrow().is_empty());
}

#[test]
fn an_event_merges_changed_regions_and_can_refresh_unbound_content() {
    use crate::damage::Damage;
    use std::{cell::RefCell, rc::Rc};
    let input = Window::default();
    let graph = input.reactive();
    let updates = Rc::new(RefCell::new(Vec::new()));
    let sink = updates.clone();
    input.set_offscreen_waker(move |r| sink.borrow_mut().push(r));
    graph.window_event(|| false, false);
    assert!(updates.borrow().is_empty());
    graph.window_event(|| true, false);
    assert_eq!(updates.take(), [None]);
    graph.window_event(
        || {
            input.invalidate(rect_f(20., 30., 88., 44.));
            graph.wake(Damage::Full);
            true
        },
        true,
    );
    assert_eq!(updates.take(), [None]);
}

#[test]
fn localized_settings_wrap_without_moving_focus_to_another_field() {
    use crate::{Element, text::TextEdit};
    let mut input = Window::default();
    let editor = TextEdit::new("测试");
    let form = |ui: &mut View<'_>, width| {
        let name = crate::widget::adaptive_setting(
            SettingsCard::new("\u{E77B}", "Display name"),
            100.,
            crate::widget::text_box(1, "Name", &editor),
        )
        .key("profile");
        let mode = crate::widget::adaptive_setting(
            SettingsCard::new("", "Language"),
            0.,
            crate::widget::segments([("简体中文", 2), ("English", 3)], 2),
        );
        let body = Element::stack(
            8.,
            [
                crate::widget::label(
                    "Changes to this profile also apply to your other devices.",
                    14.,
                    ui.pal.text_primary,
                ),
                name,
                mode,
            ],
        );
        let h = body.height_for(width);
        body.present(ui, rect_f(10., 10., width, h));
    };
    paint(&mut input, |ui| form(ui, 580.));
    let wide = input.get(0).unwrap().area;
    let focused = input.node_at(0).unwrap();
    input.focus_node(focused);
    paint(&mut input, |ui| form(ui, 234.));
    let narrow = input.get(0).unwrap().area;
    assert!(narrow.top > wide.bottom);
    assert!(narrow.right <= 244. && input.get(1).unwrap().area.top > narrow.bottom);
    assert_eq!(input.focused_node(), Some(focused));
    assert!(node(&semantics(&input), "Name").focused());
    assert_eq!(
        input
            .at(narrow.left + 8., narrow.top + 8., |_| false)
            .unwrap()
            .action,
        1
    );
    paint(&mut input, |ui| form(ui, 580.));
    assert_eq!(input.get(0).unwrap().area, wide);
    assert_eq!(input.focused_node(), Some(focused));
}
