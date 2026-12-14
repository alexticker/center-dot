//! Appearance and geometry cards for the active marker.
use super::{Action, ColorTarget, Env, Field, Node, View, fields::field_name, toggle_labels};
use crate::config::{COLORS, Config, Shape as MarkerShape};
use fluent_ui::{
    DETAIL, ROW,
    draw::{fill_rounded_rect, rect_f},
    layout::Track,
};

const GROUP_GAP: f32 = 12.;
pub(super) fn mark_page<'a>(env: &Env, c: &Config, v: &'a View) -> Node<'a> {
    use Action::*;
    let t = |a, b| c.tr(a, b);
    let s = &c.style;
    let range = |icon, name, field| {
        Node::overlay([
            Node::setting_title(icon, name),
            super::fields::slider(c, v, field),
        ])
    };
    let switch = |icon, name, id, checked| {
        Node::overlay([
            Node::setting_title(icon, name),
            Node::toggle(id, (name, checked), toggle_labels(c)).inset([0., 0., 16., 0.]),
        ])
    };
    let color = |value, target, name| {
        Node::overlay([
            Node::setting_title("", t("颜色", "Color")),
            Node::color_button(name, value, Picker(target)),
        ])
    };
    let style = Node::overlay([
        Node::setting_title("\u{E9E9}", t("样式", "Style")),
        Node::segmented(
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
        Node::overlay([
            Node::setting_title("\u{E790}", main),
            Node::row(
                9.,
                [
                    (
                        Track::flex(1.),
                        Node::swatches(main, &COLORS, s.color, Color),
                    ),
                    (
                        Track::fixed(70.),
                        Node::named_button(
                            t("自定义", "Custom"),
                            Picker(ColorTarget::Main),
                            !COLORS.contains(&s.color),
                            format!("{} #{:06X}", t("自定义主色", "Custom color"), s.color),
                        )
                        .inset([0., 12., 0., 12.]),
                    ),
                ],
            )
            .inset([0., 0., 16., 0.]),
        ]),
        range("\u{E793}", field_name(Field::Opacity, c), Field::Opacity),
    ];
    let (geometry, center) = if s.shape == MarkerShape::Cross {
        let thickness = Node::canvas(|s, r| {
            for (dy, h) in [(-6., 1.), (-2., 2.), (3., 3.)] {
                fill_rounded_rect(
                    s.rt,
                    rect_f(r.left + 20., r.top + 28. + dy, 16., h),
                    h / 2.,
                    s.pal.text_primary,
                );
            }
        });
        let tee = Node::canvas(|s, r| {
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
        let geometry = Node::settings_group(
            range("\u{E740}", field_name(Field::Arm, c), Field::Arm),
            ROW,
            [
                Node::overlay([
                    range("", field_name(Field::Thickness, c), Field::Thickness),
                    thickness,
                ]),
                range("\u{E8AB}", field_name(Field::Gap, c), Field::Gap),
                Node::overlay([switch("", t("T 形", "T shape"), ToggleT, s.cross.tee), tee]),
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
        let center = Node::settings_group(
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
        (Node::empty(), Node::empty())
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
    let outline = Node::settings_group(
        switch(
            "\u{EA3A}",
            t("描边", "Outline"),
            ToggleOutline,
            s.outline_enabled,
        ),
        DETAIL,
        rows,
    );
    let actions = Node::row(
        8.,
        [
            (Track::flex(1.), Node::empty()),
            (
                Track::fixed(130.),
                Node::button(t("保存为预设", "Save preset"), SavePreset, true),
            ),
            (
                Track::fixed(110.),
                Node::button(t("恢复默认", "Reset style"), Reset, false),
            ),
        ],
    );
    Node::stack(
        GROUP_GAP,
        [
            Node::settings_group(style, ROW, appearance),
            geometry,
            center.key(super::CENTER_GROUP),
            outline.key(super::OUTLINE_GROUP),
            actions,
        ],
    )
    .inset([env.left, v.clip_top(env.height) + 4., env.padding, 12.])
}
