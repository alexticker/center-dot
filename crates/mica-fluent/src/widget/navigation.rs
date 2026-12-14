//! Navigation and choice groups share one measured slot with all item targets.
use crate::{
    Element, NavItem,
    controls::{
        navigation::NavigationControls, navigation::breadcrumb::BreadcrumbControls,
        navigation::selector::SelectorControls, navigation::tabs::TabsControls,
        selection::SelectionControls, settings::segments::SegmentsControls,
    },
    draw::{WEIGHT_MEDIUM, WEIGHT_NORMAL, label_width},
    layout::Size,
    navigation::Tab,
    style::control_height,
};
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F as Color;
pub fn segments<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    items: impl AsRef<[(&'a str, A)]> + 'a,
    active: A,
) -> Element<'a, A, P> {
    Element::control(
        items,
        |items, _| {
            let items = items.as_ref();
            let max = items
                .iter()
                .map(|(text, _)| label_width(text, 14., WEIGHT_NORMAL))
                .fold(0., f32::max);
            Size::new(
                (max.ceil() + 24.) * items.len() as f32,
                crate::style::control_height(),
            )
        },
        move |items, ui, r| ui.segments(r, items.as_ref(), active),
    )
}
pub fn selector_bar<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    name: &'a str,
    items: impl AsRef<[(&'a str, A)]> + 'a,
    active: A,
) -> Element<'a, A, P> {
    Element::control(
        items,
        |items, _| {
            Size::new(
                crate::navigation::selector::desired_width(items.as_ref()),
                control_height(),
            )
        },
        move |items, ui, r| ui.selector_bar(r, name, items.as_ref(), active),
    )
}
pub fn icon_selector<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    name: &'a str,
    items: impl AsRef<[(&'a str, &'a str, A)]> + 'a,
    active: A,
) -> Element<'a, A, P> {
    Element::control(
        items,
        |items, _| Size::new(40. * items.as_ref().len() as f32, control_height()),
        move |items, ui, r| ui.icon_selector(r, name, items.as_ref(), active),
    )
}
pub fn rating<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    label: &'a str,
    selected: usize,
    actions: impl AsRef<[A]> + 'a,
) -> Element<'a, A, P> {
    Element::control(
        actions,
        |actions, _| Size::new(32. * actions.as_ref().len() as f32, control_height()),
        move |actions, ui, r| ui.rating(r, label, selected, actions.as_ref()),
    )
}
pub fn navigation<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    nav: impl AsRef<[NavItem<'a, A>]> + 'a,
    active: A,
) -> Element<'a, A, P> {
    Element::control(
        nav,
        |nav, _| Size::new(192., 17. + nav.as_ref().len() as f32 * 42.),
        move |nav, ui, _| {
            ui.navigation(nav.as_ref(), active);
        },
    )
}
pub fn navigation_footer<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    status: &'a str,
    color: Color,
    hint: Option<String>,
) -> Element<'a, A, P> {
    Element::control(
        hint,
        |hint, _| Size::new(192., if hint.is_some() { 68. } else { 44. }),
        move |hint, ui, _| ui.navigation_footer(status, color, hint.as_deref()),
    )
}
pub fn tab_strip<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    tabs: impl AsRef<[Tab<'a, A>]> + 'a,
    active: A,
) -> Element<'a, A, P> {
    Element::control(
        tabs,
        |tabs, _| {
            let tabs = tabs.as_ref();
            let width = tabs
                .iter()
                .map(|tab| {
                    label_width(tab.title, 12., WEIGHT_NORMAL).ceil()
                        + if tab.close.is_some() { 47. } else { 15. }
                })
                .fold(0., f32::max)
                .min(240.);
            Size::new(width * tabs.len() as f32, control_height())
        },
        move |tabs, ui, r| ui.tab_strip(r, tabs.as_ref(), active),
    )
}
pub fn chip<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    tab: Tab<'a, A>,
    active: bool,
) -> Element<'a, A, P> {
    Element::control(
        tab,
        |tab, _| {
            Size::new(
                label_width(tab.title, 12., WEIGHT_MEDIUM).ceil()
                    + if tab.close.is_some() { 52. } else { 24. },
                control_height(),
            )
        },
        move |tab, ui, r| ui.chip(r, tab, active),
    )
}
pub fn breadcrumb<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    path: impl AsRef<[(&'a str, A)]> + 'a,
    overflow: (&'a str, A),
) -> Element<'a, A, P> {
    Element::control(
        path,
        |path, _| {
            let path = path.as_ref();
            let labels: f32 = path
                .iter()
                .map(|(name, _)| label_width(name, 14., WEIGHT_MEDIUM).ceil() + 16.)
                .sum();
            Size::new(
                labels + 16. * path.len().saturating_sub(1) as f32,
                control_height(),
            )
        },
        move |path, ui, r| {
            ui.breadcrumb(r, path.as_ref(), overflow);
        },
    )
}
