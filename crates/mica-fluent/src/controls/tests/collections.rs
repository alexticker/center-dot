use super::*;
use crate::{
    ListItem, ScrollBar,
    collections::{GridViewport, TreeItem},
    rgb,
};
use crate::{
    controls::collections::grid::GridControls, controls::collections::list::ListControls,
    controls::navigation::NavigationControls,
};

#[test]
fn virtual_list_clips_overscan_and_cancels_a_press_when_the_row_retires() {
    let mut input = WindowRuntime::<usize>::default();
    let render = |input: &mut WindowRuntime<usize>, scroll| {
        let mut pal = crate::theme::standard(false, rgb(0x006699));
        pal.high_contrast = true;
        paint_with(input, &pal, |ui| {
            let bar = ScrollBar::new(80., 400_000., scroll).below(40.);
            ui.scroll_body(bar, scroll, (0., 1.), |ui| {
                ui.virtual_list(
                    rect_f(12., 0., 180., 400_000.),
                    10_000,
                    40.,
                    scroll,
                    |ui, i, r| {
                        ui.list_row(r, &format!("Item {i}"), i, i == 101);
                    },
                );
            });
            assert_eq!(ui.height, 640.);
        })
    };
    let frame = render(&mut input, 4000.);
    assert_eq!(input.cursor(), 4);
    assert_eq!(input.get(0).unwrap().action, 99);
    assert!(input.at(40., 30., |_| false).is_none());
    assert!(input.at(40., 126., |_| false).is_none());
    assert_eq!(input.at(40., 42., |_| false).unwrap().action, 100);
    assert_eq!(frame.pixel(170, 91), 0x006699);
    let nodes = semantics(&input);
    assert_eq!(node(&nodes, "Item 101").kind(), &Kind::ListItem(true));
    assert_eq!(
        nodes.last().unwrap().kind(),
        &Kind::Container(Container::List)
    );
    input.focus_action(101);
    let selected = input.focused_node().unwrap();
    render(&mut input, 4040.);
    assert_eq!(input.focused_node(), Some(selected));
    assert_eq!(input.focused().unwrap().area.top, 40.);
    input.pointer(Phase::Down, (40., 50.), None, |_| false);
    assert!(input.captured());
    render(&mut input, 399_920.);
    assert!(!input.captured());
    assert!(input.command(selected).is_none());
    assert_eq!(
        input.pointer(Phase::Up, (40., 50.), None, |_| false),
        Pointer::Idle
    );
    assert_eq!(click(&mut input, 40., 104.), Pointer::Activate(9999));
}

#[test]
fn grid_jump_to_partial_last_row_materializes_only_real_tiles() {
    let mut input = WindowRuntime::<usize>::default();
    let grid = GridViewport::new((10., 0., 320.), 1000, (100., 80.), (10., 10.));
    let (last, scroll) = grid.navigate(0, 35, 0., 170.).unwrap();
    assert_eq!(last, 999);
    let mut painted = vec![];
    let frame = paint(&mut input, |ui| {
        let bar = ScrollBar::new(170., grid.bottom(), scroll).below(32.);
        ui.scroll_body(bar, scroll, (0., 1.), |ui| {
            ui.virtual_grid(grid, scroll, |ui, i, r| {
                ui.grid_tile(r, &format!("Tile {i}"), i, i == last, |ui, slot, _| {
                    painted.push(i);
                    crate::draw::fill_rect(ui.rt, slot, rgb(0x009955));
                });
            });
        });
    });
    // Overscan participates in keyboard navigation and UIA, while only visible
    // images invoke the host's paint callback.
    let materialized: Vec<_> = (0..input.cursor())
        .map(|index| input.get(index).unwrap().action)
        .collect();
    assert_eq!(materialized, (993..1000).collect::<Vec<_>>());
    assert_eq!(painted, (996..1000).collect::<Vec<_>>());
    assert_eq!(frame.pixel(30, 140), 0x009955);
    assert_eq!(click(&mut input, 30., 140.), Pointer::Activate(last));
    assert_eq!(click(&mut input, 145., 140.), Pointer::Idle);
    assert_eq!(click(&mut input, 115., 60.), Pointer::Idle);
    assert_eq!(click(&mut input, 145., 60.), Pointer::Activate(997));
    input.advance(-1);
    assert!(node(&semantics(&input), "Tile 999").focused());
}

#[test]
fn tree_disclosure_owns_its_hit_and_keeps_its_identity_after_collapse() {
    let mut input = WindowRuntime::<usize>::default();
    let draw = |input: &mut WindowRuntime<usize>, open: bool| {
        paint(input, |ui| {
            let rows = [
                (
                    rect_f(10., 10., 300., 36.),
                    TreeItem {
                        name: "Root",
                        depth: 0,
                        id: 1,
                        selected: false,
                        expand: Some((2, open)),
                    },
                ),
                (
                    rect_f(10., 46., 300., 36.),
                    TreeItem {
                        name: "Leaf",
                        depth: 1,
                        id: 3,
                        selected: true,
                        expand: None,
                    },
                ),
            ];
            ui.tree_view(
                "tree",
                "Files",
                rows.into_iter().take(1 + usize::from(open)),
            );
        });
    };
    draw(&mut input, true);
    let arrow = input.node_at(0).unwrap();
    let leaf = input.node_at(2).unwrap();
    assert_eq!(click(&mut input, 20., 22.), Pointer::Activate(2));
    assert_eq!(click(&mut input, 60., 22.), Pointer::Activate(1));
    assert_eq!(click(&mut input, 44., 60.), Pointer::Idle);
    assert_eq!(click(&mut input, 61., 60.), Pointer::Activate(3));
    assert!(input.focus_node(leaf));
    draw(&mut input, false);
    assert!(input.focused_node().is_none());
    assert!(input.focus_node(arrow));
    let nodes = semantics(&input);
    assert_eq!(nodes[0].kind(), &Kind::Expander(false));
    assert_eq!(nodes[1].kind(), &Kind::TreeItem(false));
    assert_eq!(
        node(&nodes, "Files").kind(),
        &Kind::Container(Container::Tree)
    );
    assert_eq!(input.navigate(32, false), Navigation::Activate(2));
    draw(&mut input, true);
    assert!(!input.focus_node(leaf));
    assert_eq!(input.focused_node(), Some(arrow));
    assert_eq!(
        node(&semantics(&input), "Leaf").kind(),
        &Kind::TreeItem(true)
    );
}

#[test]
fn tree_skips_empty_rows_before_tab_navigation_and_automation() {
    let mut input = WindowRuntime::<usize>::default();
    paint(&mut input, |ui| {
        // One level of indentation and the disclosure reserve the full 48 DIPs.
        for (id, width, height) in [(1, 48., 36.), (2, 100., 0.), (3, 100., 36.)] {
            crate::widget::tree_item(TreeItem {
                name: "Row",
                depth: 1,
                id,
                selected: false,
                expand: None,
            })
            .present(ui, rect_f(20., id as f32 * 40., width, height));
        }
    });
    assert_eq!(input.navigate(9, false), Navigation::Focus(Some(3)));
    assert_eq!(semantics(&input).len(), 1);
}

#[test]
fn thumbnail_rows_keep_commands_separate_from_selection() {
    let mut input = WindowRuntime::<usize>::default();
    let frame = paint(&mut input, |ui| {
        for (y, name, selected, id) in [(0., "Built in", false, 1), (70., "Custom", true, 2)] {
            crate::widget::list_item(
                ListItem {
                    name,
                    selected,
                    actions: selected.then_some([(3, "Rename"), (4, "Delete")]),
                    select: (id, "Apply"),
                    selected_label: "Active",
                },
                crate::Element::empty(),
            )
            .key(crate::Key("row", id as u64))
            .present(ui, rect_f(0., y, ui.width, 64.));
        }
    });
    assert_eq!(frame.pixel(30, 90), 0x202733);
    assert_eq!(click(&mut input, 40., 90.), Pointer::Idle);
    for (x, action) in [(555., 3), (650., 4), (750., 2)] {
        assert_eq!(click(&mut input, x, 96.), Pointer::Activate(action));
    }
    let nodes = semantics(&input);
    assert_eq!(node(&nodes, "Apply Built in").kind(), &Kind::Choice(false));
    assert_eq!(node(&nodes, "Apply Custom").kind(), &Kind::Choice(true));
    assert_eq!(node(&nodes, "Rename Custom").kind(), &Kind::Button);
}
