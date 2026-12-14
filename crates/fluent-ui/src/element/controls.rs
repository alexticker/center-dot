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
    picker::{ColorPicker, PickerColor, Spectrum},
    primitives::text::TextEdit,
    search::SearchBox,
    uia::Kind,
};
use std::borrow::Cow;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F as Color;

type Label<'a> = Cow<'a, str>;
impl<'a, A: Copy + PartialEq + 'a, P: Copy + PartialEq + 'a> Element<'a, A, P> {
    /// Multiline paragraph whose preferred height follows the available width.
    pub fn label(text: impl Into<Label<'a>>, size: f32, color: Color) -> Self {
        Self::with_content(
            text.into(),
            move |text, c| text_size(text, size, c.max_size().width),
            move |text, ui, r| {
                if ui.input.needs_paint(r) {
                    draw_wrapped_text(ui.rt, ui.dw, &text, r, size, WEIGHT_NORMAL, color)
                }
            },
        )
    }
    pub fn caption(text: impl Into<Label<'a>>, size: f32, color: Color) -> Self {
        Self::with_content(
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
    pub fn centered(text: impl Into<Label<'a>>, size: f32, color: Color) -> Self {
        Self::with_content(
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
    pub fn button(label: impl Into<Label<'a>>, action: A, accent: bool) -> Self {
        Self::with_content(
            label.into(),
            |label, _| {
                Size::new(
                    (label_width(label, 14., WEIGHT_NORMAL).ceil() + 24.).max(64.),
                    crate::style::control_height(),
                )
            },
            move |label, ui, r| ui.button(r, &label, action, accent),
        )
    }
    pub fn named_button(
        label: impl Into<Label<'a>>,
        action: A,
        accent: bool,
        name: impl Into<String>,
    ) -> Self {
        let label = label.into();
        let name = name.into();
        Self::widget(move |ui, r| {
            ui.named_button(r, &label, action, accent, || (name, Kind::Button))
        })
        .sized(96., 32.)
    }
    pub fn disabled_action(label: &'a str, action: A) -> Self {
        Self::widget(move |ui, r| ui.disabled_action(r, label, action)).sized(96., 32.)
    }
    pub fn overlay_text(action: A, name: &'a str, kind: Kind, text: String, fg: Color) -> Self {
        Self::widget(move |ui, r| {
            ui.overlay_button(r, action, name, kind, ButtonContent::Text(&text), fg)
        })
    }
    pub fn overlay_button(
        action: A,
        name: &'a str,
        kind: Kind,
        content: ButtonContent<'a>,
        fg: Color,
    ) -> Self {
        Self::widget(move |ui, r| ui.overlay_button(r, action, name, kind, content, fg))
    }
    pub fn hyperlink(label: &'a str, action: A) -> Self {
        Self::widget(move |ui, r| ui.hyperlink(r, label, action)).sized(96., 32.)
    }
    pub fn checkbox(label: &'a str, id: A, state: impl Into<Option<bool>>) -> Self {
        let checked = state.into();
        Self::widget(move |ui, r| ui.checkbox_state(r, label, id, checked))
            .measured(move |_| Size::new(label_width(label, 14., WEIGHT_NORMAL) + 32., 32.))
    }
    pub fn radio(label: &'a str, id: A, selected: bool) -> Self {
        Self::widget(move |ui, r| ui.radio(r, label, id, selected))
            .measured(move |_| Size::new(label_width(label, 14., WEIGHT_NORMAL) + 32., 32.))
    }
    pub fn toggle(id: A, state: (&'a str, bool), labels: ToggleLabels<'a>) -> Self {
        Self::widget(move |ui, r| ui.toggle((r.right, (r.top + r.bottom) * 0.5), id, state, labels))
            .measured(|_| Size::new(crate::style::toggle_width(), crate::style::control_height()))
    }
    pub fn toggle_button(id: A, state: (&'a str, bool), labels: ToggleLabels<'a>) -> Self {
        Self::widget(move |ui, r| {
            ui.toggle_button((r.right, (r.top + r.bottom) * 0.5), id, state, labels)
        })
        .measured(|_| Size::new(crate::style::toggle_width(), crate::style::control_height()))
    }
    pub fn slider(slider: Slider<'a, A>) -> Self {
        Self::widget(move |ui, r| ui.slider(r, slider)).sized(120., 20.)
    }
    pub fn number_box(field: NumberBox<'a, A>) -> Self {
        Self::widget(move |ui, r| ui.number_box(r, field)).sized(72., 32.)
    }
    pub fn text_box(id: A, placeholder: &'a str, state: &'a TextEdit) -> Self {
        Self::widget(move |ui, r| ui.text_box(r, id, placeholder, state)).measured(move |c| {
            let lines = if state.is_multiline() { 5. } else { 1. };
            c.constrain(crate::layout::Size::new(
                160.,
                12. + (crate::style::control_height() - 12.) * lines,
            ))
        })
    }
    pub fn search_box(id: A, clear: A, hint: &'a str, state: &'a SearchBox) -> Self {
        Self::widget(move |ui, r| ui.search_box(r, id, clear, hint, state))
            .measured(|_| Size::new(200., crate::style::control_height()))
    }
    pub fn combo_box(
        label: &'a str,
        id: A,
        items: impl AsRef<[(&'a str, A)]> + 'a,
        selected: A,
    ) -> Self {
        Self::widget(move |ui, r| ui.combo_box(r, label, id, items.as_ref(), selected))
            .sized(160., 32.)
    }
    pub fn segments(items: impl AsRef<[(&'a str, A)]> + 'a, active: A) -> Self {
        Self::with_content(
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
    pub fn selector_bar(name: &'a str, items: impl AsRef<[(&'a str, A)]> + 'a, active: A) -> Self {
        Self::widget(move |ui, r| ui.selector_bar(r, name, items.as_ref(), active)).sized(180., 32.)
    }
    pub fn icon_selector(
        name: &'a str,
        items: impl AsRef<[(&'a str, &'a str, A)]> + 'a,
        active: A,
    ) -> Self {
        Self::widget(move |ui, r| ui.icon_selector(r, name, items.as_ref(), active)).sized(80., 32.)
    }
    pub fn rating(label: &'a str, selected: usize, actions: impl AsRef<[A]> + 'a) -> Self {
        Self::widget(move |ui, r| ui.rating(r, label, selected, actions.as_ref())).sized(160., 32.)
    }
    pub fn menu(
        popup: crate::popup::Popup,
        items: impl AsRef<[crate::popup::MenuItem<'a, A>]> + 'a,
    ) -> Self {
        Self::widget(move |ui, _| ui.menu(popup, items.as_ref()))
    }
    pub fn command_toggle(item: CommandItem<'a, A>, checked: bool) -> Self {
        Self::widget(move |ui, r| ui.command_toggle(r, item, checked)).sized(90., 32.)
    }
    pub fn drop_down_button(
        item: CommandItem<'a, A>,
        items: impl AsRef<[CommandItem<'a, A>]> + 'a,
    ) -> Self {
        Self::widget(move |ui, r| ui.drop_down_button(r, item, items.as_ref())).sized(130., 32.)
    }
    pub fn split_button(
        primary: CommandItem<'a, A>,
        more: CommandItem<'a, A>,
        items: impl AsRef<[CommandItem<'a, A>]> + 'a,
    ) -> Self {
        Self::widget(move |ui, r| ui.split_button(r, primary, more, items.as_ref()))
            .sized(130., 32.)
    }
    pub fn command_bar(
        name: &'a str,
        primary: impl AsRef<[CommandItem<'a, A>]> + 'a,
        more: CommandItem<'a, A>,
        extra: impl AsRef<[CommandItem<'a, A>]> + 'a,
    ) -> Self {
        Self::widget(move |ui, r| {
            ui.command_bar(r, name, primary.as_ref(), more, extra.as_ref());
        })
        .sized(300., 56.)
    }
    pub fn progress_bar(label: &'a str, id: A, progress: Progress) -> Self {
        Self::widget(move |ui, r| ui.progress_bar(r, label, id, progress)).sized(120., 14.)
    }
    pub fn progress_ring(label: &'a str, id: A, progress: Progress) -> Self {
        Self::widget(move |ui, r| ui.progress_ring(r, label, id, progress)).sized(32., 32.)
    }
    pub fn info_badge(label: &'a str, id: A, badge: Badge<'a>) -> Self {
        Self::widget(move |ui, r| {
            ui.info_badge(
                ((r.left + r.right) * 0.5, (r.top + r.bottom) * 0.5),
                label,
                id,
                badge,
            )
        })
        .sized(20., 20.)
    }
    pub fn info_bar(bar: InfoBar<'a, A>) -> Self {
        Self::widget(move |ui, r| ui.info_bar(r, bar)).sized(240., 68.)
    }
    pub fn navigation(nav: impl AsRef<[NavItem<'a, A>]> + 'a, active: A) -> Self {
        Self::widget(move |ui, _| {
            ui.navigation(nav.as_ref(), active);
        })
    }
    pub fn navigation_footer(status: &'a str, color: Color, hint: Option<String>) -> Self {
        Self::widget(move |ui, _| ui.navigation_footer(status, color, hint.as_deref()))
    }
    pub fn tab_strip(tabs: impl AsRef<[Tab<'a, A>]> + 'a, active: A) -> Self {
        Self::widget(move |ui, r| ui.tab_strip(r, tabs.as_ref(), active)).sized(200., 32.)
    }
    pub fn chip(tab: Tab<'a, A>, active: bool) -> Self {
        Self::widget(move |ui, r| ui.chip(r, tab, active)).sized(100., 30.)
    }
    pub fn breadcrumb(path: impl AsRef<[(&'a str, A)]> + 'a, overflow: (&'a str, A)) -> Self {
        Self::widget(move |ui, r| {
            ui.breadcrumb(r, path.as_ref(), overflow);
        })
        .sized(180., 32.)
    }
    pub fn color_spectrum(
        id: A,
        label: &'a str,
        color: PickerColor,
        cache: &'a mut Spectrum,
    ) -> Self {
        Self::widget(move |ui, r| ui.color_spectrum(r, id, label, color, cache)).sized(200., 200.)
    }
    pub fn color_preview(color: PickerColor) -> Self {
        Self::widget(move |ui, r| ui.color_preview(r, color)).sized(48., 48.)
    }
    pub fn color_picker(picker: ColorPicker<'a, A>) -> Self {
        Self::with_content(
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
                Self::in_card(ui, r, |ui, r| {
                    ui.color_picker(r.top, picker);
                })
            },
        )
    }
    pub fn list_row(name: impl Into<Label<'a>>, id: A, selected: bool) -> Self {
        let name = name.into();
        Self::widget(move |ui, r| ui.list_row(r, &name, id, selected)).sized(150., 36.)
    }
    pub fn grid_tile(
        name: impl Into<Label<'a>>,
        id: A,
        selected: bool,
        image: impl FnOnce(Surface<'_>, Rect, Color) + 'a,
    ) -> Self {
        let name = name.into();
        Self::widget(move |ui, r| {
            ui.grid_tile(r, &name, id, selected, |ui, slot, ink| {
                image(ui.surface(), slot, ink)
            })
        })
    }
    pub fn virtual_list(
        count: usize,
        pitch: f32,
        scroll: f32,
        mut item: impl FnMut(usize) -> Self + 'a,
    ) -> Self {
        Self::widget(move |ui, r| {
            ui.virtual_list(r, count, pitch, scroll, |ui, i, slot| {
                item(i).present(ui, slot)
            })
        })
        .sized(0., count as f32 * pitch)
    }
    pub fn virtual_grid(
        view: GridViewport,
        scroll: f32,
        mut item: impl FnMut(usize) -> Self + 'a,
    ) -> Self {
        Self::widget(move |ui, _| {
            ui.virtual_grid(view, scroll, |ui, i, slot| item(i).present(ui, slot))
        })
        .sized(0., view.bottom())
    }
    pub fn tree_view(
        key: impl Into<Key>,
        name: &'a str,
        rows: impl IntoIterator<Item = (Rect, TreeItem<'a, A>)> + 'a,
    ) -> Self {
        let key = key.into();
        Self::widget(move |ui, _| ui.tree_view(key, name, rows))
    }
    pub fn tree_item(item: TreeItem<'a, A>) -> Self {
        Self::widget(move |ui, r| ui.tree_item(r, item)).sized(150., 36.)
    }
    pub fn list_item(item: ListItem<'_, A>, thumbnail: Self) -> Self {
        let name = item.name.to_owned();
        let actions = item
            .actions
            .map(|items| items.map(|(id, title)| (id, title.to_owned())));
        let (id, select) = (item.select.0, item.select.1.to_owned());
        let selected_label = item.selected_label.to_owned();
        let selected = item.selected;
        Self::card_content(move |ui, r| {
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
    pub fn passive(self, id: A, name: impl Into<String>, kind: Kind) -> Self {
        let text = name.into();
        self.decorate(move |child, ui, r| {
            child.present(ui, r);
            ui.input.passive(r, id, || (text, kind));
        })
    }
    pub fn interactive(
        id: A,
        name: impl Into<String>,
        kind: Kind,
        paint: impl FnOnce(Surface<'_>, Rect, f32, bool) + 'a,
    ) -> Self {
        let text = name.into();
        Self::widget(move |ui, r| {
            let (over, down) = ui.input.register(r, id, || (text, kind));
            if ui.input.needs_paint(r) {
                paint(ui.surface(), r, over, down)
            }
        })
    }
}
