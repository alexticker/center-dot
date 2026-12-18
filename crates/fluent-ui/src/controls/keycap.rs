//! Windows 11 keyboard shortcut keycap pills (`Ctrl`, `Alt`, `F8`).

use crate::theme::{
    FluentColors,
    geometry::{CONTROL_CORNER_RADIUS, TYPE_CAPTION},
};
use nsh_core::{element::FontWeight, geometry::px, prelude::*};

pub fn keycap(label: impl IntoReactive<SharedString>) -> impl IntoElement {
    view()
        .h(px(22.0))
        .px(px(7.0))
        .rounded(px(CONTROL_CORNER_RADIUS))
        .bg(FluentColors::keycap_bg())
        .border(px(1.0))
        .border_color(FluentColors::control_stroke_default())
        .border_b_color(FluentColors::control_stroke_secondary())
        .items_center()
        .justify_center()
        .child(
            text(label)
                .text_size(px(TYPE_CAPTION))
                .font_weight(FontWeight::MEDIUM)
                .text_color(FluentColors::text_primary()),
        )
}

pub fn shortcut_keys(label: impl AsRef<str>) -> impl IntoElement {
    let mut row = view().flex_row().items_center().gap(px(4.0));
    let parts: Vec<&str> = label
        .as_ref()
        .split('+')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    for (i, part) in parts.iter().enumerate() {
        if i > 0 {
            row = row.child(
                text("+")
                    .text_size(px(11.0))
                    .text_color(FluentColors::text_tertiary()),
            );
        }
        row = row.child(keycap(SharedString::from((*part).to_owned())));
    }
    row
}
