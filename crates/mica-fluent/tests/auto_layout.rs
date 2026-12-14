//! Integration checks for compound controls, local coordinates, and scaled text.
use mica_core::{layout::Constraints, layout::Size, prelude::*, testing::TestApp, uia::Kind};
use mica_fluent::{collections::TreeItem, feedback::InfoBar, feedback::Severity, prelude::*};

#[test]
fn spectrum_keeps_intrinsic_width_in_a_natural_row() {
    use mica_fluent::{picker::PickerColor, picker::Spectrum};
    let mut cache = Spectrum::default();
    let spectrum =
        widget::color_spectrum(1u8, "Hue", PickerColor::from_argb(0xff33ff44), &mut cache);
    let panel = row::<u8, ()>()
        .align(Align::Start)
        .gap(8.)
        .child(spectrum.key("plane"))
        .child(button("Apply").on_click(2))
        .into_element();
    let bounds = Size::new(360., 240.).at(12., 24.);
    assert_eq!(
        panel.section("plane".into(), bounds),
        Some(Size::new(200., 200.).at(12., 24.))
    );
    let narrow = panel
        .section("plane".into(), Size::new(160., 240.).at(0., 0.))
        .unwrap();
    assert!(narrow.right > 0. && narrow.right < 160.);
    assert_eq!(narrow.bottom, narrow.right);
}

#[test]
fn nested_tree_uses_local_rows_for_layout_pointer_and_accessibility() {
    let mut app = TestApp::<u8>::new(320., 200., |_| {
        column()
            .child(button("Root").on_click(1))
            .child(widget::tree(
                "items",
                "Workspace",
                [
                    TreeItem {
                        name: "Parent",
                        depth: 0,
                        id: 3,
                        selected: false,
                        expand: Some((2, true)),
                    },
                    TreeItem {
                        name: "Child",
                        depth: 1,
                        id: 4,
                        selected: true,
                        expand: None,
                    },
                ],
            ))
            .child(button("Next").on_click(5))
            .into_element()
            .inset([12., 8., 12., 8.])
    });
    let nodes = app.semantics(|a| a.to_string());
    let parent = nodes
        .iter()
        .position(|n| n.kind() == &Kind::TreeItem(false))
        .unwrap();
    let child = nodes
        .iter()
        .find(|n| n.kind() == &Kind::TreeItem(true))
        .unwrap();
    assert_eq!(child.parent_index(), Some(parent));
    let bounds = child.bounds();
    let ancestor = nodes[parent].bounds();
    let next = nodes.iter().find(|n| n.name() == "Next").unwrap().bounds();
    assert_eq!(bounds.left, ancestor.left + 16.);
    assert_eq!(bounds.top, ancestor.bottom);
    assert_eq!(next.top, bounds.bottom);
    assert_eq!(app.click(16., ancestor.top + 8.), Some(2));
    assert_eq!(app.click(bounds.left + 4., bounds.top + 8.), Some(4));
    assert_eq!(app.click(16., next.top + 8.), Some(5));
}

#[test]
fn virtual_grid_reflows_with_the_assigned_width_and_moves_following_siblings() {
    let mut app = TestApp::<usize>::new(356., 400., |_| {
        column()
            .child(button("Header").on_click(10))
            .child(widget::virtual_grid(5, (100., 48.), (8., 6.), 0., |i| {
                button(format!("Item {i}")).on_click(i)
            }))
            .child(button("Footer").on_click(11))
            .into_element()
            .inset([20., 8., 20., 8.])
    });
    for (width, rows) in [(356., 2.), (248., 3.), (164., 5.)] {
        app.resize(width, 400.);
        let nodes = app.semantics(|a| a.to_string());
        let find = |label: &str| nodes.iter().find(|n| n.name() == label).unwrap().bounds();
        let first = find("Item 0");
        let footer = find("Footer");
        assert_eq!(first.left, 20.);
        assert_eq!(first.top, find("Header").bottom);
        assert_eq!(footer.top, first.top + rows * 54. - 6.);
        assert_eq!(app.click(first.left + 4., first.top + 4.), Some(0));
        assert_eq!(app.click(24., footer.top + 4.), Some(11));
    }
}

#[test]
fn compound_widths_follow_content_and_notices_reflow_without_losing_dismiss() {
    use mica_fluent::CommandItem;
    const LABEL: &str = "Upload all the selected files";
    let limits = Constraints::new(Size::default(), Size::new(1800., 200.));
    let width = |node: Element<u8>| node.measure(limits).width;
    let command = |label| widget::command_toggle(CommandItem::new(label, 1), false);
    assert!(width(command(LABEL)) > width(command("Go")));
    let combo = |label| widget::combo_box("File", 1, [("Go", 2), (label, 3)], 2);
    assert!(width(combo(LABEL)) > width(combo("Next")));
    let notice = || {
        widget::info_bar(InfoBar {
            id: 1u8,
            severity: Severity::Info,
            title: "Saved",
            message: "All files were saved. You can close this window and continue with another task.",
            dismiss: Some((2, "Dismiss")),
        })
    };
    let mut app = TestApp::<u8>::new(720., 340., move |_| {
        column()
            .child(notice())
            .child(button("Next").on_click(3))
            .into_element()
    });
    let positions = |app: &mut TestApp<u8>| {
        let nodes = app.semantics(|a| a.to_string());
        let next = nodes[2].bounds();
        assert_eq!(next.top, nodes[0].bounds().bottom);
        let dismiss = nodes[1].bounds();
        assert_eq!(app.click(dismiss.left + 4., dismiss.top + 4.), Some(2));
        next.top
    };
    let tall = positions(&mut app);
    app.resize(248., 340.);
    assert!(positions(&mut app) > tall);
}
