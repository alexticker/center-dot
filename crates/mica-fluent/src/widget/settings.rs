use crate::{Element, WidgetContext, draw::rect_f, element::Rect, layout::Constraints};
use crate::{
    SettingsCard, ShortcutButtons, ToggleCard, ToggleLabels, layout::Size, number::NumberBox,
};
use crate::{
    controls::buttons::ButtonsControls, controls::color::ColorControls,
    controls::navigation::NavigationControls, controls::number::NumberControls,
    controls::settings::SettingsControls, controls::settings::rows::RowsControls,
    controls::settings::segments::SegmentsControls,
};
use std::rc::Rc;

// Share generated strings across measure, reveal and presentation. Ordinary
// cards only copy their borrowed metadata.
#[derive(Clone)]
enum Header<'a> {
    Borrowed(SettingsCard<'a>),
    Generated(&'a str, Rc<(String, String)>),
}

impl Header<'_> {
    fn card(&self) -> SettingsCard<'_> {
        match self {
            Self::Borrowed(card) => *card,
            Self::Generated(icon, text) => SettingsCard::new(icon, &text.0).description(&text.1),
        }
    }
}

/// A settings card owning generated text, e.g. a live count or version.
pub fn described_setting<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    icon: &'a str,
    title: impl Into<String>,
    description: impl Into<String>,
    minimum_width: f32,
    content: Element<'a, A, P>,
) -> Element<'a, A, P> {
    let header = Header::Generated(icon, Rc::new((title.into(), description.into())));
    make_card(header, minimum_width, true, content)
}

pub fn section_title<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    title: &'a str,
) -> Element<'a, A, P> {
    Element::control(
        title,
        |title, _| {
            Size::new(
                crate::draw::label_width(title, 14., crate::draw::WEIGHT_NORMAL),
                crate::style::control_height() + 2.,
            )
        },
        |title, ui, r| ui.label(title, r, 14., ui.pal.text_secondary),
    )
}
/// Locally resolve the layout of controls with full-row chrome.
fn card_content<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    render: impl FnOnce(&mut WidgetContext<'_, A, P>, Rect) + 'a,
) -> Element<'a, A, P> {
    Element::control(
        render,
        |_, _| Size::new(0., crate::ROW),
        |render, ui, r| in_card(ui, r, render),
    )
}
pub(super) fn in_card<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    ui: &mut WidgetContext<'_, A, P>,
    r: Rect,
    render: impl FnOnce(&mut WidgetContext<'_, A, P>, Rect),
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
    header: Header<'a>,
    minimum: f32,
    auto: bool,
    control: Element<'a, A, P>,
) -> Element<'a, A, P> {
    let measure = header.clone();
    let locate = header.clone();
    control.wrap_child(
        move |child, c| measure_card(measure.card(), child, c, minimum, auto),
        move |child, key, area| {
            let width = (area.right - area.left).max(0.);
            let size = trailing(child, width, minimum, auto);
            let slot = locate
                .card()
                .content_bounds((area.left, area.top, width), size);
            child.section(key, slot)
        },
        move |child, ui, r| {
            in_card(ui, r, |ui, r| {
                let size = trailing(&child, ui.content_width(), minimum, auto);
                ui.setting_content(r.top, header.card(), size, |ui, area| {
                    child.present(ui, area)
                });
            })
        },
        true,
    )
}
/// Size the trailing control from its desired width. A narrow row
/// moves the control below the header, leaving the action reachable.
pub fn adaptive_setting<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    card: SettingsCard<'a>,
    minimum: f32,
    control: Element<'a, A, P>,
) -> Element<'a, A, P> {
    make_card(Header::Borrowed(card), minimum, true, control)
}
pub fn setting<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    card: SettingsCard<'a>,
    width: f32,
    control: Element<'a, A, P>,
) -> Element<'a, A, P> {
    make_card(Header::Borrowed(card), width, false, control)
}
pub fn toggle_row<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    row: ToggleCard<'a, A>,
    labels: ToggleLabels<'a>,
) -> Element<'a, A, P> {
    Element::control(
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
    // A collapsed expander has no child in the mounted tree. Do not even
    // prepare its local state or subscriptions until the header is opened.
    if !expanded {
        return card_content(move |ui, r| {
            ui.setting_header(r.top, card, id, Some(false));
        })
        .measured(move |c| Size::new(0., card.link_height(c.max_size().width)));
    }
    let slot = move |body: &Element<'a, A, P>, left, top, width| {
        let bottom = top + card.link_height(width);
        let (left, y, width) = SettingsCard::expanded_body((left, bottom, width));
        rect_f(left, y, width, body.height_for(width))
    };
    body.wrap_child(
        move |body, c| Size::new(0., slot(body, 0., 0., c.max_size().width).bottom),
        move |body, key, area| {
            body.section(key, slot(body, area.left, area.top, area.right - area.left))
        },
        move |body, ui, r| {
            in_card(ui, r, |ui, r| {
                ui.settings_expander(r.top, card, id, true, |ui, y| {
                    let h = body.height_for(ui.content_width());
                    body.present(ui, rect_f(ui.left, y, ui.content_width(), h));
                    y + h
                });
            })
        },
        true,
    )
}
pub fn shortcut<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    buttons: ShortcutButtons<'_, A>,
) -> Element<'a, A, P> {
    let recording = buttons.recording;
    let items = [buttons.record, buttons.clear, buttons.reset]
        .map(|(a, b, c)| (a, b.to_owned(), c.to_owned()));
    Element::control(
        items,
        |items, _| {
            let width = items
                .iter()
                .zip([80., 58., 80.])
                .map(|((_, text, _), min)| {
                    (crate::draw::label_width(text, 14., crate::draw::WEIGHT_NORMAL).ceil() + 24.)
                        .max(min)
                })
                .sum::<f32>();
            Size::new(width + 16., crate::style::control_height())
        },
        move |items, ui, r| {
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
        },
    )
}
pub fn stepper<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    info: impl Into<String>,
    actions: Option<[(A, &'a str); 2]>,
) -> Element<'a, A, P> {
    let info = info.into();
    card_content(move |ui, r| ui.stepper(r.top, &info, actions))
}
pub fn slider_number<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    id: A,
    bounds: (i32, i32),
    field: NumberBox<'a, A>,
) -> Element<'a, A, P> {
    card_content(move |ui, r| ui.slider_number(r.top, id, bounds, field))
}
pub fn setting_title<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    icon: &'a str,
    name: &'a str,
) -> Element<'a, A, P> {
    card_content(move |ui, r| ui.row_label(r.top, icon, name))
}
/// Compact settings with one full-height header and evenly spaced detail
/// rows. The children determine both the separators and the height.
pub fn settings_group<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    header: Element<'a, A, P>,
    pitch: f32,
    details: impl IntoIterator<Item = Element<'a, A, P>>,
) -> Element<'a, A, P> {
    let rows: Vec<_> = std::iter::once(header).chain(details).collect();
    let group = crate::SettingsGroup {
        top: 0.,
        children: rows.len() - 1,
        pitch: pitch.max(0.),
    };
    Element::custom_panel(rows, move |limits, rows| {
        let size = limits.constrain(Size::new(0., group.bottom()));
        let slots = (0..rows.len())
            .map(|i| rect_f(0., group.row(i), size.width, crate::ROW))
            .collect();
        (size, slots)
    })
    .decorate(move |rows, ui, area| {
        in_card(ui, area, |ui, area| {
            ui.group(crate::SettingsGroup {
                top: area.top,
                ..group
            });
            rows.present(ui, area);
        })
    })
    .sized(0., group.bottom())
}
pub fn segmented<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    width: f32,
    items: impl AsRef<[(&'a str, A)]> + 'a,
    active: A,
) -> Element<'a, A, P> {
    card_content(move |ui, r| ui.segmented(r.top, width, items.as_ref(), active))
}
pub fn color_button<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    name: &'a str,
    color: u32,
    id: A,
) -> Element<'a, A, P> {
    card_content(move |ui, r| ui.color_button(r.top, name, color, id))
}
pub fn swatches<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a>(
    label: &'a str,
    colors: &'a [u32],
    selected: u32,
    action: fn(u32) -> A,
) -> Element<'a, A, P> {
    Element::control(
        colors,
        |colors, _| Size::new(37. * colors.len() as f32, crate::ROW),
        move |colors, ui, r| ui.swatches((r.right, r.top), label, colors, selected, action),
    )
}
