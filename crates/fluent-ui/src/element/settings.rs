use super::{Constraints, rect_f};
use super::{Element, Rect, Ui};
use crate::{
    SettingsCard, ShortcutButtons, ToggleCard, ToggleLabels, layout::Size, number::NumberBox,
};

impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a> Element<'a, A, P> {
    /// A settings card owning generated text, e.g. a live count or version.
    pub fn described_setting(
        icon: &'a str,
        title: impl Into<String>,
        description: impl Into<String>,
        width: f32,
        content: Self,
    ) -> Self {
        Self::with_content(
            (title.into(), description.into(), content),
            move |(title, desc, child), c| {
                let card = SettingsCard::new(icon, title).description(desc);
                let size = child.trailing(c.max_size().width, width, false);
                Size::new(size.width, card.measured_height(c.max_size().width, size))
            },
            move |(title, desc, child), ui, r| {
                Self::in_card(ui, r, |ui, r| {
                    let card = SettingsCard::new(icon, &title).description(&desc);
                    let size = child.trailing(ui.card_width(), width, false);
                    ui.setting_content(r.top, card, size, |ui, area| child.present(ui, area));
                })
            },
        )
    }

    pub fn section_title(title: &'a str) -> Self {
        Self::card_content(move |ui, r| ui.section_title(r.top, title)).sized(240., 34.)
    }
    /// Locally resolve the layout of controls with full-row chrome.
    pub(super) fn card_content(render: impl FnOnce(&mut Ui<'_, A, P>, Rect) + 'a) -> Self {
        Self::widget(move |ui, r| Self::in_card(ui, r, render))
    }
    pub(super) fn in_card(
        ui: &mut Ui<'_, A, P>,
        r: Rect,
        render: impl FnOnce(&mut Ui<'_, A, P>, Rect),
    ) {
        let old = (ui.left, ui.padding);
        (ui.left, ui.padding) = (r.left, ui.width - r.right);
        render(ui, r);
        (ui.left, ui.padding) = old;
    }
    fn trailing(&self, card_width: f32, minimum: f32, auto: bool) -> Size {
        let available = (card_width - 2. * crate::tokens::CARD_PADDING).max(0.);
        let mut width = minimum;
        if auto {
            let natural = self.measure(Constraints::new(Size::default(), Size::new(available, 0.)));
            width = width.max(natural.width);
        }
        let width = width.min(available);
        let height = self.height_for(width).max(crate::style::control_height());
        Size::new(width, height)
    }
    fn card(card: SettingsCard<'a>, minimum: f32, auto: bool, control: Self) -> Self {
        Self::with_content(
            control,
            move |child, c| {
                let size = child.trailing(c.max_size().width, minimum, auto);
                Size::new(size.width, card.measured_height(c.max_size().width, size))
            },
            move |child, ui, r| {
                Self::in_card(ui, r, |ui, r| {
                    let size = child.trailing(ui.card_width(), minimum, auto);
                    ui.setting_content(r.top, card, size, |ui, area| child.present(ui, area));
                })
            },
        )
    }
    /// Size the trailing control from its desired width. A narrow row
    /// moves the control below the header, leaving the action reachable.
    pub fn adaptive_setting(card: SettingsCard<'a>, minimum: f32, control: Self) -> Self {
        Self::card(card, minimum, true, control)
    }
    pub fn setting(card: SettingsCard<'a>, width: f32, control: Self) -> Self {
        Self::card(card, width, false, control)
    }
    pub fn toggle_row(row: ToggleCard<'a, A>, labels: ToggleLabels<'a>) -> Self {
        Self::with_content(
            row,
            |row, c| Size::new(0., row.height_for(c.max_size().width)),
            move |row, ui, r| Self::in_card(ui, r, |ui, r| ui.toggle_row(r.top, row, labels)),
        )
    }
    pub fn setting_link(card: SettingsCard<'a>, id: A) -> Self {
        Self::card_content(move |ui, r| {
            ui.setting_link(r.top, card, id);
        })
        .measured(move |c| Size::new(0., card.link_height(c.max_size().width)))
    }
    pub fn settings_expander(card: SettingsCard<'a>, id: A, expanded: bool, body: Self) -> Self {
        Self::with_content(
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
                Self::in_card(ui, r, |ui, r| {
                    ui.settings_expander(r.top, card, id, expanded, |ui, y| {
                        let h = body.height_for(ui.card_width());
                        body.present(ui, rect_f(ui.left, y, ui.card_width(), h));
                        y + h
                    });
                })
            },
        )
    }
    pub fn shortcut(buttons: ShortcutButtons<'_, A>) -> Self {
        let recording = buttons.recording;
        let items = [buttons.record, buttons.clear, buttons.reset]
            .map(|(a, b, c)| (a, b.to_owned(), c.to_owned()));
        Self::widget(move |ui, r| {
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
    pub fn stepper(info: impl Into<String>, actions: Option<[(A, &'a str); 2]>) -> Self {
        let info = info.into();
        Self::card_content(move |ui, r| ui.stepper(r.top, &info, actions)).sized(0., 56.)
    }
    pub fn slider_number(id: A, bounds: (i32, i32), field: NumberBox<'a, A>) -> Self {
        Self::card_content(move |ui, r| ui.slider_number(r.top, id, bounds, field)).sized(0., 56.)
    }
    pub fn setting_title(icon: &'a str, name: &'a str) -> Self {
        Self::card_content(move |ui, r| ui.row_label(r.top, icon, name)).sized(0., 56.)
    }
    /// Compact settings with one full-height header and evenly spaced detail
    /// rows. The children determine both the separators and the height.
    pub fn settings_group(
        header: Self,
        pitch: f32,
        details: impl IntoIterator<Item = Self>,
    ) -> Self {
        let details: Vec<_> = details.into_iter().collect();
        let group = crate::SettingsGroup {
            top: 0.,
            children: details.len(),
            pitch: pitch.max(0.),
        };
        Self::card_content(move |ui, area| {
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
    pub fn segmented(width: f32, items: impl AsRef<[(&'a str, A)]> + 'a, active: A) -> Self {
        Self::card_content(move |ui, r| ui.segmented(r.top, width, items.as_ref(), active))
            .sized(0., crate::ROW)
    }
    pub fn color_button(name: &'a str, color: u32, id: A) -> Self {
        Self::card_content(move |ui, r| ui.color_button(r.top, name, color, id)).sized(0., 56.)
    }
    pub fn swatches(
        label: &'a str,
        colors: &'a [u32],
        selected: u32,
        action: fn(u32) -> A,
    ) -> Self {
        Self::widget(move |ui, r| ui.swatches((r.right, r.top), label, colors, selected, action))
            .sized(37. * colors.len() as f32, crate::ROW)
    }
}
