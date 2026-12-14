use mica_core::{Element, Key, draw::rect_f, testing::TestApp};
use mica_fluent::{SettingsCard, prelude::button, widget};
use std::{cell::Cell, rc::Rc};

fn settings() -> Element<'static, u8> {
    let card = SettingsCard::new("i", "Language and region");
    let edit = |id: u8| button("Change").on_click(id).key(Key("control", id.into()));
    Element::stack(
        4.,
        [
            widget::setting(card, 96., edit(1)),
            widget::adaptive_setting(card, 72., edit(2)),
            widget::described_setting("i", "Version", "Build 12", 92., edit(3)),
            widget::settings_expander(
                card,
                4,
                true,
                widget::settings_group(edit(5), 46., [edit(6)]),
            ),
        ],
    )
}

#[test]
fn reveal_matches_hit_targets_in_inline_stacked_and_indented_settings() {
    for width in [520., 170.] {
        let declaration = settings();
        let area = rect_f(17., 31., width, declaration.height_for(width));
        let app = TestApp::new(580., 900., move |_| settings().at(area));
        for id in [1, 2, 3, 5, 6] {
            let actual = app.runtime().get(id - 1).unwrap();
            assert_eq!(actual.action, id as u8);
            assert_eq!(
                declaration.section(Key("control", id as u64), area),
                Some(actual.area),
                "control {id} at width {width}"
            );
        }
    }
}

#[test]
fn card_components_mount_once_while_expanded_and_retire_on_collapse() {
    let mounts = Rc::new(Cell::new(0));
    let disposals = Rc::new(Cell::new(0));
    let mut app = TestApp::<u8, _>::with_model(
        360.,
        260.,
        (false, mounts.clone(), disposals.clone()),
        |(open, mounts, disposals), _| {
            let mounts = mounts.clone();
            let disposals = disposals.clone();
            let child = Element::component(
                "nested",
                move |scope| {
                    mounts.set(mounts.get() + 1);
                    scope.on_cleanup(move || disposals.set(disposals.get() + 1));
                    String::from("Save")
                },
                |label| button(label.as_str()).on_click(2),
            );
            widget::settings_expander(
                SettingsCard::new("", "Advanced"),
                1,
                *open,
                widget::described_setting("", "Changes", "Pending", 100., child),
            )
        },
        |_, _| false,
    );
    assert_eq!(mounts.get(), 0);
    assert!(app.node_at(1).is_none());
    app.model.0 = true;
    app.redraw();
    let save = app.node_at(1).unwrap();
    assert!(app.focus_node(save));
    app.redraw();
    assert_eq!(app.focused_node(), Some(save));
    assert_eq!((mounts.get(), disposals.get()), (1, 0));
    app.model.0 = false;
    app.redraw();
    assert!(app.focused_node().is_none());
    assert!(!app.runtime().tree().contains(save));
    assert_eq!((mounts.get(), disposals.get()), (1, 1));
    app.model.0 = true;
    app.redraw();
    assert_ne!(app.node_at(1).unwrap(), save);
    assert_eq!((mounts.get(), disposals.get()), (2, 1));
}
