//! Appearance and geometry cards for the active marker.
use super::{
    Action, ColorTarget, Element, Field, SettingsState, ViewContext, fields::field_name,
    toggle_labels,
};
use center_dot::config::{COLORS, Config, Shape as MarkerShape};
use mica_core::{
    draw::fill_rounded_rect, draw::rect_f, layout::Align, layout::Track, prelude::IntoElement,
    prelude::column,
};
use mica_fluent::{DETAIL, ROW, prelude::button, widget};

const GROUP_GAP: f32 = 12.;
pub(super) fn mark_page<'a>(env: &ViewContext, c: &Config, v: &'a SettingsState) -> Element<'a> {
    use Action::*;
    let t = |a, b| c.tr(a, b);
    let s = &c.style;
    let range = |icon, name, field| {
        Element::overlay([
            widget::setting_title(icon, name),
            super::fields::slider(c, v, field),
        ])
    };
    let switch = |icon, name, id, checked: bool| {
        Element::overlay([
            widget::setting_title(icon, name),
            widget::toggle(id, (name, checked), toggle_labels(c)).inset([0., 0., 16., 0.]),
        ])
    };
    let color = |value, target, name| {
        Element::overlay([
            widget::setting_title("", t("颜色", "Color")),
            widget::color_button(name, value, Picker(target)),
        ])
    };
    let style = Element::overlay([
        widget::setting_title("\u{E9E9}", t("样式", "Style")),
        widget::segmented(
            84.,
            [
                (t("圆点", "Dot"), Shape(MarkerShape::Dot)),
                (t("空心圆", "Ring"), Shape(MarkerShape::Ring)),
                (t("十字", "Cross"), Shape(MarkerShape::Cross)),
                (t("圆环加点", "Ring + dot"), Shape(MarkerShape::Bullseye)),
            ],
            Shape(s.shape),
        ),
    ]);
    let main = t("主色", "Color");
    let mut appearance = vec![
        Element::overlay([
            widget::setting_title("\u{E790}", main),
            Element::row(
                9.,
                [
                    (
                        Track::flex(1.),
                        widget::swatches(main, &COLORS, s.color, Color),
                    ),
                    (
                        Track::content().min(70.),
                        button(t("自定义", "Custom"))
                            .name(format!(
                                "{} #{:06X}",
                                t("自定义主色", "Custom color"),
                                s.color
                            ))
                            .accent_if(!COLORS.contains(&s.color))
                            .on_click(Picker(ColorTarget::Main))
                            .align(Align::Stretch, Align::Center),
                    ),
                ],
            )
            .inset([0., 0., 16., 0.]),
        ]),
        range("\u{E793}", field_name(Field::Opacity, c), Field::Opacity),
    ];
    let (geometry, center) = if s.shape == MarkerShape::Cross {
        let thickness = Element::canvas(|s, r| {
            for (dy, h) in [(-6., 1.), (-2., 2.), (3., 3.)] {
                fill_rounded_rect(
                    s.rt,
                    rect_f(r.left + 20., r.top + 28. + dy, 16., h),
                    h / 2.,
                    s.pal.text_primary,
                );
            }
        });
        let tee = Element::canvas(|s, r| {
            for (dx, dy, w, h) in [
                (-8., -0.75, 6., 1.5),
                (2., -0.75, 6., 1.5),
                (-0.75, 2., 1.5, 6.),
            ] {
                fill_rounded_rect(
                    s.rt,
                    rect_f(r.left + 28. + dx, r.top + 26. + dy, w, h),
                    0.65,
                    s.pal.text_primary,
                );
            }
        });
        let geometry = widget::settings_group(
            range("\u{E740}", field_name(Field::Arm, c), Field::Arm),
            ROW,
            [
                Element::overlay([
                    range("", field_name(Field::Thickness, c), Field::Thickness),
                    thickness,
                ]),
                range("\u{E8AB}", field_name(Field::Gap, c), Field::Gap),
                Element::overlay([switch("", t("T 形", "T shape"), ToggleT, s.cross.tee), tee]),
            ],
        );
        let mut rows = Vec::new();
        if s.cross.dot {
            rows.push(range("", t("直径", "Diameter"), Field::Diameter));
            rows.push(switch(
                "",
                t("跟随主色", "Match main color"),
                LinkColor,
                s.cross.dot_color.is_none(),
            ));
            if let Some(value) = s.cross.dot_color {
                rows.push(color(
                    value,
                    ColorTarget::Center,
                    t("中心点颜色", "Center dot color"),
                ));
            }
        }
        let center = widget::settings_group(
            switch(
                "\u{EA3B}",
                t("中心点", "Center dot"),
                ToggleDot,
                s.cross.dot,
            ),
            DETAIL,
            rows,
        );
        (geometry, center)
    } else {
        appearance.push(range("\u{E740}", field_name(Field::Size, c), Field::Size));
        (Element::empty(), Element::empty())
    };
    let mut rows = Vec::new();
    if s.outline_enabled {
        rows.push(range("", t("粗细", "Thickness"), Field::Outline));
        rows.push(color(
            s.outline_color,
            ColorTarget::Outline,
            t("描边颜色", "Outline color"),
        ));
    }
    let outline = widget::settings_group(
        switch(
            "\u{EA3A}",
            t("描边", "Outline"),
            ToggleOutline,
            s.outline_enabled,
        ),
        DETAIL,
        rows,
    );
    let actions = Element::row(
        8.,
        [
            (Track::flex(1.), Element::empty()),
            (
                Track::content().min(130.),
                button(t("保存为预设", "Save preset"))
                    .accent()
                    .on_click(SavePreset),
            ),
            (
                Track::content().min(110.),
                button(t("恢复默认", "Reset style")).on_click(Reset),
            ),
        ],
    );
    column()
        .gap(GROUP_GAP)
        .child(widget::settings_group(style, ROW, appearance))
        .child(geometry)
        .child(center.key(super::CENTER_GROUP))
        .child(outline.key(super::OUTLINE_GROUP))
        .child(actions)
        .into_element()
        .inset([env.left, 4., env.padding, 12.])
}
