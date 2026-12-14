//! Control declarations. Native drawing, pointer state and semantics remain
//! in the control implementations. Application code only passes properties.
use super::*;
use crate::{
    ButtonContent, CommandItem, NavItem, ToggleLabels,
    collections::{GridViewport, ListItem, TreeItem},
    draw::*,
    feedback::{Badge, InfoBar, Progress},
    navigation::Tab,
    number::{NumberBox, Slider},
    paint::FluentPaint,
    picker::{ColorPicker, PickerColor, Spectrum},
    primitives::text::TextEdit,
    search::SearchBox,
    uia::Kind,
};
use crate::{
    controls::extensions::BreadcrumbControls, controls::extensions::ButtonsControls,
    controls::extensions::ColorPickerControls, controls::extensions::ComboControls,
    controls::extensions::CommandsControls, controls::extensions::FeedbackControls,
    controls::extensions::GridControls, controls::extensions::ListControls,
    controls::extensions::MenuControls, controls::extensions::NavigationControls,
    controls::extensions::NumberControls, controls::extensions::PickerControls,
    controls::extensions::ProgressControls, controls::extensions::SearchControls,
    controls::extensions::SegmentsControls, controls::extensions::SelectionControls,
    controls::extensions::SelectorControls, controls::extensions::TabsControls,
    controls::extensions::TextControls, controls::extensions::ThumbnailControls,
    controls::extensions::ToggleControls,
};
use std::borrow::Cow;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F as Color;

type Label<'a> = Cow<'a, str>;
use super::settings::{card_content, in_card};

/// Multiline paragraph whose preferred height follows the available width.
pub fn label<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    text: impl Into<Label<'a>>,
    size: f32,
    color: Color,
) -> Element<'a, A, P> {
    Element::with_content(
        text.into(),
        move |text, c| text_size(text, size, c.max_size().width),
        move |text, ui, r| {
            if ui.input.needs_paint(r) {
                draw_wrapped_text(ui.rt, ui.dw, &text, r, size, WEIGHT_NORMAL, color)
            }
        },
    )
}
pub fn caption<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    text: impl Into<Label<'a>>,
    size: f32,
    color: Color,
) -> Element<'a, A, P> {
    Element::with_content(
        text.into(),
        move |text, _| {
            Size::new(
                label_width(text, size, WEIGHT_NORMAL),
                crate::style::text_size(size) + 8.,
            )
        },
        move |text, ui, r| {
            if ui.input.needs_paint(r) {
                ui.label(&text, r, size, color)
            }
        },
    )
}
pub fn centered<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    text: impl Into<Label<'a>>,
    size: f32,
    color: Color,
) -> Element<'a, A, P> {
    Element::with_content(
        text.into(),
        move |text, _| {
            Size::new(
                label_width(text, size, WEIGHT_MEDIUM),
                crate::style::text_size(size) + 8.,
            )
        },
        move |text, ui, r| {
            if ui.input.needs_paint(r) {
                ui.centered(&text, r, size, color)
            }
        },
    )
}
// Accessible names, disabled state and bindings must not change layout.
pub(crate) fn button_size(label: &str, limits: Constraints) -> Size {
    let width = if limits.min_size().width == limits.max_size().width {
        limits.min_size().width
    } else {
        (label_width(label, crate::tokens::BODY, WEIGHT_NORMAL).ceil() + 24.).max(64.)
    };
    Size::new(width, crate::style::control_height())
}
pub(crate) fn checkbox_size(label: &str) -> Size {
    Size::new(
        label_width(label, crate::tokens::BODY, WEIGHT_NORMAL) + 32.,
        crate::style::control_height(),
    )
}
pub(crate) fn slider_size() -> Size {
    Size::new(120., crate::style::control_height())
}

pub fn button<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    label: impl Into<Label<'a>>,
    action: A,
    accent: bool,
) -> Element<'a, A, P> {
    Element::with_content(
        label.into(),
        |label, limits| button_size(label, limits),
        move |label, ui, r| ui.button(r, &label, action, accent),
    )
}
pub fn named_button<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    label: impl Into<Label<'a>>,
    action: A,
    accent: bool,
    name: impl Into<String>,
) -> Element<'a, A, P> {
    let name = name.into();
    Element::with_content(
        label.into(),
        |label, limits| button_size(label, limits),
        move |label, ui, r| ui.named_button(r, &label, action, accent, || (name, Kind::Button)),
    )
}
pub fn disabled_action<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    label: &'a str,
    action: A,
) -> Element<'a, A, P> {
    Element::widget(move |ui, r| ui.disabled_action(r, label, action))
        .measured(move |limits| button_size(label, limits))
}
pub fn overlay_text<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    action: A,
    name: &'a str,
    kind: Kind,
    text: String,
    fg: Color,
) -> Element<'a, A, P> {
    Element::widget(move |ui, r| {
        ui.overlay_button(r, action, name, kind, ButtonContent::Text(&text), fg)
    })
}
pub fn overlay_button<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    action: A,
    name: &'a str,
    kind: Kind,
    content: ButtonContent<'a>,
    fg: Color,
) -> Element<'a, A, P> {
    Element::widget(move |ui, r| ui.overlay_button(r, action, name, kind, content, fg))
}
pub fn hyperlink<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    label: &'a str,
    action: A,
) -> Element<'a, A, P> {
    Element::widget(move |ui, r| ui.hyperlink(r, label, action)).sized(96., 32.)
}
pub fn checkbox<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    label: &'a str,
    id: A,
    state: impl Into<Option<bool>>,
) -> Element<'a, A, P> {
    let checked = state.into();
    Element::widget(move |ui, r| ui.checkbox_state(r, label, id, checked))
        .measured(move |_| checkbox_size(label))
}
pub fn radio<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    label: &'a str,
    id: A,
    selected: bool,
) -> Element<'a, A, P> {
    Element::widget(move |ui, r| ui.radio(r, label, id, selected))
        .measured(move |_| Size::new(label_width(label, 14., WEIGHT_NORMAL) + 32., 32.))
}
/// Anchor a compact switch to the trailing edge of an overlay. Its
/// interaction target only covers the switch and its state label.
pub fn toggle<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    id: A,
    state: (&'a str, bool),
    labels: ToggleLabels<'a>,
) -> Element<'a, A, P> {
    Element::widget(move |ui, r| ui.toggle((r.right, (r.top + r.bottom) * 0.5), id, state, labels))
        .measured(|_| Size::new(crate::style::toggle_width(), crate::style::control_height()))
}
pub fn toggle_button<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    id: A,
    state: (&'a str, bool),
    labels: ToggleLabels<'a>,
) -> Element<'a, A, P> {
    Element::widget(move |ui, r| {
        ui.toggle_button((r.right, (r.top + r.bottom) * 0.5), id, state, labels)
    })
    .measured(|_| Size::new(crate::style::toggle_width(), crate::style::control_height()))
}
pub fn slider<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    slider: Slider<'a, A>,
) -> Element<'a, A, P> {
    Element::custom(
        slider,
        |_, _| slider_size(),
        |slider, control| {
            let state = control.slider(
                slider.action,
                slider.name,
                slider.value,
                slider.bounds,
                crate::tokens::SLIDER_GEOMETRY,
            );
            control.paint(|s, r| s.paint_slider_area(r, state));
        },
    )
}
pub fn number_box<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    field: NumberBox<'a, A>,
) -> Element<'a, A, P> {
    Element::widget(move |ui, r| ui.number_box(r, field)).sized(72., 32.)
}
pub fn text_box<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    id: A,
    placeholder: &'a str,
    state: &'a TextEdit,
) -> Element<'a, A, P> {
    Element::widget(move |ui, r| ui.text_box(r, id, placeholder, state)).measured(move |c| {
        let lines = if state.is_multiline() { 5. } else { 1. };
        c.constrain(crate::layout::Size::new(
            160.,
            12. + (crate::style::control_height() - 12.) * lines,
        ))
    })
}
pub fn search_box<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    id: A,
    clear: A,
    hint: &'a str,
    state: &'a SearchBox,
) -> Element<'a, A, P> {
    Element::widget(move |ui, r| ui.search_box(r, id, clear, hint, state))
        .measured(|_| Size::new(200., crate::style::control_height()))
}
pub fn combo_box<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    label: &'a str,
    id: A,
    items: impl AsRef<[(&'a str, A)]> + 'a,
    selected: A,
) -> Element<'a, A, P> {
    Element::widget(move |ui, r| ui.combo_box(r, label, id, items.as_ref(), selected))
        .sized(160., 32.)
}
pub fn segments<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    items: impl AsRef<[(&'a str, A)]> + 'a,
    active: A,
) -> Element<'a, A, P> {
    Element::with_content(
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
    Element::widget(move |ui, r| ui.selector_bar(r, name, items.as_ref(), active)).sized(180., 32.)
}
pub fn icon_selector<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    name: &'a str,
    items: impl AsRef<[(&'a str, &'a str, A)]> + 'a,
    active: A,
) -> Element<'a, A, P> {
    Element::widget(move |ui, r| ui.icon_selector(r, name, items.as_ref(), active)).sized(80., 32.)
}
pub fn rating<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    label: &'a str,
    selected: usize,
    actions: impl AsRef<[A]> + 'a,
) -> Element<'a, A, P> {
    Element::widget(move |ui, r| ui.rating(r, label, selected, actions.as_ref())).sized(160., 32.)
}
pub fn menu<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    popup: crate::popup::Popup,
    items: impl AsRef<[crate::popup::MenuItem<'a, A>]> + 'a,
) -> Element<'a, A, P> {
    Element::widget(move |ui, _| ui.menu(popup, items.as_ref()))
}
pub fn command_toggle<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    item: CommandItem<'a, A>,
    checked: bool,
) -> Element<'a, A, P> {
    Element::widget(move |ui, r| ui.command_toggle(r, item, checked)).sized(90., 32.)
}
pub fn drop_down_button<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    item: CommandItem<'a, A>,
    items: impl AsRef<[CommandItem<'a, A>]> + 'a,
) -> Element<'a, A, P> {
    Element::widget(move |ui, r| ui.drop_down_button(r, item, items.as_ref())).sized(130., 32.)
}
pub fn split_button<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    primary: CommandItem<'a, A>,
    more: CommandItem<'a, A>,
    items: impl AsRef<[CommandItem<'a, A>]> + 'a,
) -> Element<'a, A, P> {
    Element::widget(move |ui, r| ui.split_button(r, primary, more, items.as_ref())).sized(130., 32.)
}
pub fn command_bar<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    name: &'a str,
    primary: impl AsRef<[CommandItem<'a, A>]> + 'a,
    more: CommandItem<'a, A>,
    extra: impl AsRef<[CommandItem<'a, A>]> + 'a,
) -> Element<'a, A, P> {
    Element::widget(move |ui, r| {
        ui.command_bar(r, name, primary.as_ref(), more, extra.as_ref());
    })
    .sized(300., 56.)
}
pub fn progress_bar<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    label: &'a str,
    id: A,
    progress: Progress,
) -> Element<'a, A, P> {
    Element::widget(move |ui, r| ui.progress_bar(r, label, id, progress)).sized(120., 14.)
}
pub fn progress_ring<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    label: &'a str,
    id: A,
    progress: Progress,
) -> Element<'a, A, P> {
    Element::widget(move |ui, r| ui.progress_ring(r, label, id, progress)).sized(32., 32.)
}
pub fn info_badge<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    label: &'a str,
    id: A,
    badge: Badge<'a>,
) -> Element<'a, A, P> {
    Element::widget(move |ui, r| {
        ui.info_badge(
            ((r.left + r.right) * 0.5, (r.top + r.bottom) * 0.5),
            label,
            id,
            badge,
        )
    })
    .sized(20., 20.)
}
pub fn info_bar<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    bar: InfoBar<'a, A>,
) -> Element<'a, A, P> {
    Element::widget(move |ui, r| ui.info_bar(r, bar)).sized(240., 68.)
}
pub fn navigation<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    nav: impl AsRef<[NavItem<'a, A>]> + 'a,
    active: A,
) -> Element<'a, A, P> {
    Element::widget(move |ui, _| {
        ui.navigation(nav.as_ref(), active);
    })
}
pub fn navigation_footer<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    status: &'a str,
    color: Color,
    hint: Option<String>,
) -> Element<'a, A, P> {
    Element::widget(move |ui, _| ui.navigation_footer(status, color, hint.as_deref()))
}
pub fn tab_strip<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    tabs: impl AsRef<[Tab<'a, A>]> + 'a,
    active: A,
) -> Element<'a, A, P> {
    Element::widget(move |ui, r| ui.tab_strip(r, tabs.as_ref(), active)).sized(200., 32.)
}
pub fn chip<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    tab: Tab<'a, A>,
    active: bool,
) -> Element<'a, A, P> {
    Element::widget(move |ui, r| ui.chip(r, tab, active)).sized(100., 30.)
}
pub fn breadcrumb<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    path: impl AsRef<[(&'a str, A)]> + 'a,
    overflow: (&'a str, A),
) -> Element<'a, A, P> {
    Element::widget(move |ui, r| {
        ui.breadcrumb(r, path.as_ref(), overflow);
    })
    .sized(180., 32.)
}
pub fn color_spectrum<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    id: A,
    label: &'a str,
    color: PickerColor,
    cache: &'a mut Spectrum,
) -> Element<'a, A, P> {
    Element::widget(move |ui, r| ui.color_spectrum(r, id, label, color, cache)).sized(200., 200.)
}
pub fn color_preview<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    color: PickerColor,
) -> Element<'a, A, P> {
    Element::widget(move |ui, r| ui.color_preview(r, color)).sized(48., 48.)
}
pub fn color_picker<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    picker: ColorPicker<'a, A>,
) -> Element<'a, A, P> {
    Element::with_content(
        picker,
        |picker, c| {
            let w = c.max_size().width.min(600.);
            Size::new(
                w,
                picker.height_for(if c.max_size().width.is_finite() {
                    c.max_size().width
                } else {
                    w
                }),
            )
        },
        |picker, ui, r| {
            in_card(ui, r, |ui, r| {
                ui.color_picker(r.top, picker);
            })
        },
    )
}
pub fn list_row<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    name: impl Into<Label<'a>>,
    id: A,
    selected: bool,
) -> Element<'a, A, P> {
    let name = name.into();
    Element::widget(move |ui, r| ui.list_row(r, &name, id, selected)).sized(150., 36.)
}
pub fn grid_tile<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    name: impl Into<Label<'a>>,
    id: A,
    selected: bool,
    image: impl FnOnce(Surface<'_>, Rect, Color) + 'a,
) -> Element<'a, A, P> {
    let name = name.into();
    Element::widget(move |ui, r| {
        ui.grid_tile(r, &name, id, selected, |ui, slot, ink| {
            image(ui.surface(), slot, ink)
        })
    })
}
pub fn virtual_list<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    count: usize,
    pitch: f32,
    scroll: f32,
    mut item: impl FnMut(usize) -> Element<'a, A, P> + 'a,
) -> Element<'a, A, P> {
    Element::widget(move |ui, r| {
        ui.virtual_list(r, count, pitch, scroll, |ui, i, slot| {
            item(i).present(ui, slot)
        })
    })
    .sized(0., count as f32 * pitch)
}
pub fn virtual_grid<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    view: GridViewport,
    scroll: f32,
    mut item: impl FnMut(usize) -> Element<'a, A, P> + 'a,
) -> Element<'a, A, P> {
    Element::widget(move |ui, _| {
        ui.virtual_grid(view, scroll, |ui, i, slot| item(i).present(ui, slot))
    })
    .sized(0., view.bottom())
}
pub fn tree_view<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    key: impl Into<Key>,
    name: &'a str,
    rows: impl IntoIterator<Item = (Rect, TreeItem<'a, A>)> + 'a,
) -> Element<'a, A, P> {
    let key = key.into();
    Element::widget(move |ui, _| ui.tree_view(key, name, rows))
}
pub fn tree_item<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    item: TreeItem<'a, A>,
) -> Element<'a, A, P> {
    Element::widget(move |ui, r| ui.tree_item(r, item)).sized(150., 36.)
}
pub fn list_item<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    item: ListItem<'_, A>,
    thumbnail: Element<'a, A, P>,
) -> Element<'a, A, P> {
    let name = item.name.to_owned();
    let actions = item
        .actions
        .map(|items| items.map(|(id, title)| (id, title.to_owned())));
    let (id, select) = (item.select.0, item.select.1.to_owned());
    let selected_label = item.selected_label.to_owned();
    let selected = item.selected;
    card_content(move |ui, r| {
        let tile = ui.list_item(
            r.top,
            ListItem {
                name: &name,
                actions: actions
                    .as_ref()
                    .map(|a| a.each_ref().map(|(id, s)| (*id, s.as_str()))),
                select: (id, &select),
                selected_label: &selected_label,
                selected,
            },
        );
        thumbnail.present(ui, tile)
    })
    .sized(0., 64.)
}
