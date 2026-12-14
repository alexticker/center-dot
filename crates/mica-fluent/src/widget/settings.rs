use super::{Constraints, rect_f};
use super::{Element, Rect, Ui};
use crate::{
    SettingsCard, ShortcutButtons, ToggleCard, ToggleLabels, layout::Size, number::NumberBox,
};
use crate::{
    controls::extensions::ButtonsControls, controls::extensions::ColorControls,
    controls::extensions::NavigationControls, controls::extensions::NumberControls,
    controls::extensions::RowsControls, controls::extensions::SegmentsControls,
    controls::extensions::SettingsControls,
};

/// A settings card owning generated text, e.g. a live count or version.
pub fn described_setting<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    icon: &'a str,
    title: impl Into<String>,
    description: impl Into<String>,
    width: f32,
    content: Element<'a, A, P>,
) -> Element<'a, A, P> {
    Element::with_content(
        (title.into(), description.into(), content),
        move |(title, desc, child), c| {
            let card = SettingsCard::new(icon, title).description(desc);
            measure_card(card, child, c, width, false)
        },
        move |(title, desc, child), ui, r| {
            in_card(ui, r, |ui, r| {
                let card = SettingsCard::new(icon, &title).description(&desc);
                let size = trailing(&child, ui.content_width(), width, false);
                ui.setting_content(r.top, card, size, |ui, area| child.present(ui, area));
            })
        },
    )
}

pub fn section_title<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    title: &'a str,
) -> Element<'a, A, P> {
    card_content(move |ui, r| {
        ui.label(
            title,
            rect_f(ui.left, r.top, 240., 34.),
            14.,
            ui.pal.text_secondary,
        )
    })
    .sized(240., 34.)
}
/// Locally resolve the layout of controls with full-row chrome.
pub(super) fn card_content<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    render: impl FnOnce(&mut Ui<'_, A, P>, Rect) + 'a,
) -> Element<'a, A, P> {
    Element::widget(move |ui, r| in_card(ui, r, render))
}
pub(super) fn in_card<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    ui: &mut Ui<'_, A, P>,
    r: Rect,
    render: impl FnOnce(&mut Ui<'_, A, P>, Rect),
) {
    let old = (ui.left, ui.padding);
    (ui.left, ui.padding) = (r.left, ui.width - r.right);
    render(ui, r);
    (ui.left, ui.padding) = old;
}
fn trailing_width<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    child: &Element<'a, A, P>,
    card_width: f32,
    minimum: f32,
    auto: bool,
) -> f32 {
    let available = (card_width - 2. * crate::tokens::CARD_PADDING).max(0.);
    let mut width = minimum.max(0.);
    if auto {
        let natural = child.measure(Constraints::new(Size::default(), Size::new(available, 0.)));
        width = width.max(natural.width);
    }
    width.min(available)
}
fn trailing<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    child: &Element<'a, A, P>,
    card_width: f32,
    minimum: f32,
    auto: bool,
) -> Size {
    let width = trailing_width(child, card_width, minimum, auto);
    let height = child.height_for(width).max(crate::style::control_height());
    Size::new(width, height)
}
fn measure_card<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    card: SettingsCard<'_>,
    child: &Element<'a, A, P>,
    limits: Constraints,
    minimum: f32,
    auto: bool,
) -> Size {
    // A card fills its available row. The trailing control alone cannot
    // determine the width at which the header wraps and content stacks.
    let max = limits.max_size();
    let width = if max.width.is_finite() {
        max.width
    } else {
        card.preferred_width(trailing_width(child, max.width, minimum, auto))
            .max(limits.min_size().width)
    };
    if max.height == 0. {
        return Size::new(width, 0.);
    }
    let content = trailing(child, width, minimum, auto);
    Size::new(width, card.measured_height(width, content))
}
fn make_card<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    card: SettingsCard<'a>,
    minimum: f32,
    auto: bool,
    control: Element<'a, A, P>,
) -> Element<'a, A, P> {
    Element::with_content(
        control,
        move |child, c| measure_card(card, child, c, minimum, auto),
        move |child, ui, r| {
            in_card(ui, r, |ui, r| {
                let size = trailing(&child, ui.content_width(), minimum, auto);
                ui.setting_content(r.top, card, size, |ui, area| child.present(ui, area));
            })
        },
    )
}
/// Size the trailing control from its desired width. A narrow row
/// moves the control below the header, leaving the action reachable.
pub fn adaptive_setting<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    card: SettingsCard<'a>,
    minimum: f32,
    control: Element<'a, A, P>,
) -> Element<'a, A, P> {
    make_card(card, minimum, true, control)
}
pub fn setting<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    card: SettingsCard<'a>,
    width: f32,
    control: Element<'a, A, P>,
) -> Element<'a, A, P> {
    make_card(card, width, false, control)
}
pub fn toggle_row<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    row: ToggleCard<'a, A>,
    labels: ToggleLabels<'a>,
) -> Element<'a, A, P> {
    Element::with_content(
        row,
        |row, c| Size::new(0., row.height_for(c.max_size().width)),
        move |row, ui, r| in_card(ui, r, |ui, r| ui.toggle_row(r.top, row, labels)),
    )
}
pub fn setting_link<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    card: SettingsCard<'a>,
    id: A,
) -> Element<'a, A, P> {
    card_content(move |ui, r| {
        ui.setting_link(r.top, card, id);
    })
    .measured(move |c| Size::new(0., card.link_height(c.max_size().width)))
}
pub fn settings_expander<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    card: SettingsCard<'a>,
    id: A,
    expanded: bool,
    body: Element<'a, A, P>,
) -> Element<'a, A, P> {
    Element::with_content(
        body,
        move |body, c| {
            let width = c.max_size().width;
            let mut h = card.link_height(width);
            if expanded {
                h += 1. + body.height_for(width - (width - 148.).clamp(0., 42.));
            }
            Size::new(0., h)
        },
        move |body, ui, r| {
            in_card(ui, r, |ui, r| {
                ui.settings_expander(r.top, card, id, expanded, |ui, y| {
                    let h = body.height_for(ui.content_width());
                    body.present(ui, rect_f(ui.left, y, ui.content_width(), h));
                    y + h
                });
            })
        },
    )
}
pub fn shortcut<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    buttons: ShortcutButtons<'_, A>,
) -> Element<'a, A, P> {
    let recording = buttons.recording;
    let items = [buttons.record, buttons.clear, buttons.reset]
        .map(|(a, b, c)| (a, b.to_owned(), c.to_owned()));
    Element::widget(move |ui, r| {
        let [record, clear, reset] = items
            .each_ref()
            .map(|(a, b, c)| (*a, b.as_str(), c.as_str()));
        ui.shortcut_buttons_in(
            r,
            ShortcutButtons {
                recording,
                record,
                clear,
                reset,
            },
        )
    })
    .sized(320., 32.)
}
pub fn stepper<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    info: impl Into<String>,
    actions: Option<[(A, &'a str); 2]>,
) -> Element<'a, A, P> {
    let info = info.into();
    card_content(move |ui, r| ui.stepper(r.top, &info, actions)).sized(0., 56.)
}
pub fn slider_number<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    id: A,
    bounds: (i32, i32),
    field: NumberBox<'a, A>,
) -> Element<'a, A, P> {
    card_content(move |ui, r| ui.slider_number(r.top, id, bounds, field)).sized(0., 56.)
}
pub fn setting_title<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    icon: &'a str,
    name: &'a str,
) -> Element<'a, A, P> {
    card_content(move |ui, r| ui.row_label(r.top, icon, name)).sized(0., 56.)
}
/// Compact settings with one full-height header and evenly spaced detail
/// rows. The children determine both the separators and the height.
pub fn settings_group<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    header: Element<'a, A, P>,
    pitch: f32,
    details: impl IntoIterator<Item = Element<'a, A, P>>,
) -> Element<'a, A, P> {
    let details: Vec<_> = details.into_iter().collect();
    let group = crate::SettingsGroup {
        top: 0.,
        children: details.len(),
        pitch: pitch.max(0.),
    };
    card_content(move |ui, area| {
        let group = crate::SettingsGroup {
            top: area.top,
            ..group
        };
        ui.group(group);
        for (i, row) in std::iter::once(header).chain(details).enumerate() {
            row.present(
                ui,
                rect_f(area.left, group.row(i), area.right - area.left, crate::ROW),
            );
        }
    })
    .sized(0., group.bottom())
}
pub fn segmented<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    width: f32,
    items: impl AsRef<[(&'a str, A)]> + 'a,
    active: A,
) -> Element<'a, A, P> {
    card_content(move |ui, r| ui.segmented(r.top, width, items.as_ref(), active))
        .sized(0., crate::ROW)
}
pub fn color_button<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    name: &'a str,
    color: u32,
    id: A,
) -> Element<'a, A, P> {
    card_content(move |ui, r| ui.color_button(r.top, name, color, id)).sized(0., 56.)
}
pub fn swatches<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    label: &'a str,
    colors: &'a [u32],
    selected: u32,
    action: fn(u32) -> A,
) -> Element<'a, A, P> {
    Element::widget(move |ui, r| ui.swatches((r.right, r.top), label, colors, selected, action))
        .sized(37. * colors.len() as f32, crate::ROW)
}
