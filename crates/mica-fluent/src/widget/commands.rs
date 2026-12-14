//! Compound command surfaces and menu owners.
use crate::{
    CommandItem, Element,
    controls::{commands::CommandsControls, menu::MenuControls},
    layout::Size,
    style::control_height,
};
pub fn menu<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    popup: crate::popup::Popup,
    items: impl AsRef<[crate::popup::MenuItem<'a, A>]> + 'a,
) -> Element<'a, A, P> {
    Element::control(
        items,
        move |_, _| Size::new(popup.width as f32, popup.height as f32),
        move |items, ui, _| ui.menu(popup, items.as_ref()),
    )
}
pub fn command_toggle<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    item: CommandItem<'a, A>,
    checked: bool,
) -> Element<'a, A, P> {
    Element::control(
        item,
        |item, _| Size::new(item.width(), control_height()),
        move |item, ui, r| ui.command_toggle(r, item, checked),
    )
}
pub fn drop_down_button<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    item: CommandItem<'a, A>,
    items: impl AsRef<[CommandItem<'a, A>]> + 'a,
) -> Element<'a, A, P> {
    Element::control(
        item,
        |item, _| Size::new(item.width() + 23., control_height()),
        move |item, ui, r| ui.drop_down_button(r, item, items.as_ref()),
    )
}
pub fn split_button<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    primary: CommandItem<'a, A>,
    more: CommandItem<'a, A>,
    items: impl AsRef<[CommandItem<'a, A>]> + 'a,
) -> Element<'a, A, P> {
    Element::control(
        primary,
        |item, _| Size::new(item.width() + 23., control_height()),
        move |primary, ui, r| ui.split_button(r, primary, more, items.as_ref()),
    )
}
pub fn command_bar<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    name: &'a str,
    primary: impl AsRef<[CommandItem<'a, A>]> + 'a,
    more: CommandItem<'a, A>,
    extra: impl AsRef<[CommandItem<'a, A>]> + 'a,
) -> Element<'a, A, P> {
    Element::control(
        (primary, extra),
        |(primary, extra), _| {
            let width =
                crate::commands::bar_width(primary.as_ref().len(), !extra.as_ref().is_empty());
            Size::new(width, control_height() + 24.)
        },
        move |(primary, extra), ui, r| {
            ui.command_bar(r, name, primary.as_ref(), more, extra.as_ref());
        },
    )
}
