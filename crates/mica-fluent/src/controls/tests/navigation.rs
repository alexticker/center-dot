use super::*;
use crate::PageExt;
use crate::{Element, Icon, NavItem, navigation::Tab, rgb};
use crate::{
    controls::navigation::selector::SelectorControls, controls::navigation::tabs::TabsControls,
};

#[test]
fn arrow_navigation_stays_in_its_group_even_when_commands_repeat() {
    let mut input = WindowRuntime::<usize>::default();
    let mut pal = crate::theme::standard(false, rgb(0x008080));
    pal.high_contrast = true;
    pal.text_primary = rgb(0xff00ff);
    let frame = paint_with(&mut input, &pal, |ui| {
        ui.left = 180.;
        let nav = [
            NavItem {
                action: 1,
                title: "File",
                icon: Icon::Glyph("F"),
                badge: false,
            },
            NavItem {
                action: 2,
                title: "Edit",
                icon: Icon::Custom(|s, r| crate::draw::fill_rect(s.rt, r, s.pal.accent)),
                badge: true,
            },
        ];
        Element::overlay([
            crate::widget::navigation(nav, 2),
            crate::widget::navigation_footer("Ready", ui.pal.accent, Some("Ctrl+F".into())),
        ])
        .present(ui, rect_f(0., 0., ui.width, ui.height));
        ui.selector_bar(
            rect_f(190., 16., 156., 32.),
            "Folder",
            &[("Projects", 1), ("Downloads", 2)],
            1,
        );
        ui.icon_selector(
            rect_f(360., 16., 80., 32.),
            "View",
            &[("List", "L", 1), ("Grid", "G", 2)],
            2,
        );
    });
    let tab = input.get(2).unwrap().area;
    assert_eq!(
        frame.pixel(((tab.left + tab.right) / 2.) as i32, 46),
        0xff00ff
    );
    assert_eq!(frame.pixel(404, 25), 0x008080);
    assert_eq!(input.navigate(9, false), Navigation::Focus(Some(1)));
    assert_eq!(input.navigate(38, false), Navigation::Select(2));
    assert_eq!(input.navigate(39, false), Navigation::Pass);
    assert_eq!(input.navigate(9, false), Navigation::Focus(Some(1)));
    assert_eq!(input.navigate(37, false), Navigation::Select(2));
    assert_eq!(input.navigate(40, false), Navigation::Pass);
    let nodes = semantics(&input);
    assert!(node(&nodes, "Downloads").focused());
    assert!(!node(&nodes, "Edit").focused());
    assert_eq!(node(&nodes, "Projects").kind(), &Kind::TabItem(true));
    assert_eq!(
        node(&nodes, "Folder").kind(),
        &Kind::Container(Container::Tab)
    );
    assert_eq!(
        node(&nodes, "View").kind(),
        &Kind::Container(Container::Selection)
    );
    assert_eq!(input.navigate(9, false), Navigation::Focus(Some(1)));
    assert_eq!(input.navigate(35, false), Navigation::Select(2));
    assert!(node(&semantics(&input), "Grid").focused());
}

#[test]
fn narrowing_a_chip_retires_only_the_remove_action_until_it_fits_again() {
    let mut input = Window::default();
    let chip = Tab {
        id: 1,
        title: "X",
        close: Some((2, "Remove X")),
    };
    let draw = |ui: &mut View<'_>, width| {
        ui.chip(rect_f(20., 20., width, 32.), chip, false);
    };
    paint(&mut input, |ui| draw(ui, 96.));
    let body = input.node_at(0);
    let close = input.node_at(1).unwrap();
    paint(&mut input, |ui| draw(ui, 28.));
    assert_eq!(input.node_at(0), body);
    assert!(!input.tree().contains(close));
    assert_eq!(input.get(0).unwrap().area.right, 48.);
    assert_eq!(input.navigate(9, false), Navigation::Focus(Some(1)));
    paint(&mut input, |ui| draw(ui, 96.));
    assert_eq!(input.navigate(9, false), Navigation::Focus(Some(2)));
    assert!(node(&semantics(&input), "Remove X").focused());
    assert_eq!(input.navigate(13, false), Navigation::Activate(2));
}

#[test]
fn removing_a_closable_tab_preserves_focus_on_a_neighbor_and_retires_close() {
    let mut input = WindowRuntime::<usize>::default();
    let render = |input: &mut WindowRuntime<usize>, open: bool| {
        paint(input, |ui| {
            let tabs = [
                Tab {
                    id: 1,
                    title: "One",
                    close: Some((10, "Close one")),
                },
                Tab {
                    id: 2,
                    title: "Two",
                    close: None,
                },
            ];
            ui.tab_strip(rect_f(20., 12., 320., 32.), &tabs[usize::from(!open)..], 2);
            ui.chip(
                rect_f(20., 64., 120., 32.),
                Tab {
                    id: 3,
                    title: "Filter",
                    close: Some((11, "Remove filter")),
                },
                true,
            );
        });
    };
    render(&mut input, true);
    let close = input.node_at(1).unwrap();
    assert_eq!(click(&mut input, 140., 28.), Pointer::Activate(1));
    assert_eq!(click(&mut input, 160., 28.), Pointer::Activate(10));
    assert_eq!(click(&mut input, 122., 80.), Pointer::Activate(11));
    assert_eq!(click(&mut input, 40., 80.), Pointer::Activate(3));
    input.focus_action(2);
    let focused = input.focused_node().unwrap();
    render(&mut input, false);
    assert_eq!(input.focused_node(), Some(focused));
    assert!(!input.focus_node(close));
    assert_eq!(input.navigate(13, false), Navigation::Activate(2));
    let nodes = semantics(&input);
    assert_eq!(node(&nodes, "Two").kind(), &Kind::TabItem(true));
    assert_eq!(node(&nodes, "Filter").kind(), &Kind::ToggleButton(true));
    assert_eq!(node(&nodes, "Remove filter").kind(), &Kind::Button);
    assert!(nodes.iter().all(|n| n.name() != "Close one"));
}

#[test]
fn pinned_breadcrumb_and_scrolled_body_do_not_share_a_hit_or_tab_stop() {
    let mut input = WindowRuntime::<usize>::default();
    paint(&mut input, |ui| {
        let env = ui.context(120.);
        let header = Element::overlay([crate::widget::breadcrumb(
            [("Very long ancestor", 1), ("Parent folder", 2), ("Here", 3)],
            ("Ancestors", 4),
        )
        .at(rect_f(20., 56., 100., 32.))])
        .sized(0., 100.);
        let body = Element::overlay([
            crate::widget::list_row("Contents", 5, true).at(rect_f(0., 76., 500., 64.)),
            Element::empty().at(rect_f(0., 1090., 100., 10.)),
            crate::widget::stepper("Page 2", Some([(6, "Previous"), (7, "Next")]))
                .at(rect_f(0., 152., 800., ROW)),
        ]);
        body.page((), |_| false, &env, "Browse", Element::empty(), header)
            .present(ui, env.bounds());
    });
    assert_eq!(input.scrollbar(640., 120.).limit, 560.);
    assert_eq!(click(&mut input, 34., 70.), Pointer::Activate(4));
    assert_eq!(click(&mut input, 78., 70.), Pointer::Idle);
    assert_eq!(click(&mut input, 78., 105.), Pointer::Activate(5));
    assert_eq!(click(&mut input, 764., 160.), Pointer::Activate(7));
    assert_eq!(input.navigate(9, false), Navigation::Focus(Some(4)));
    assert_eq!(input.navigate(9, false), Navigation::Focus(Some(5)));
    assert!(input.focus_ring_target().is_none());
    assert_eq!(input.navigate(9, false), Navigation::Focus(Some(6)));
    let nodes = semantics(&input);
    assert_eq!(node(&nodes, "Here").kind(), &Kind::Label);
    assert!(node(&nodes, "Previous").focused());
    assert!(nodes.iter().all(|n| n.name() != "Parent folder"));
}
