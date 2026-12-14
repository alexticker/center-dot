use super::{
    Action, Element, Field, PREVIEW_BASE_HEIGHT, SettingsState, ViewContext, fields::field_name,
};
use crate::platform::{Screen, selected};
use center_dot::config::Config;
use mica_core::{
    Key, draw::fill_rect, draw::fill_rounded_rect, draw::rect_f, draw::stroke_rounded_rect,
    layout::Align, layout::Track, prelude::IntoElement, prelude::column, rgb,
};
use mica_fluent::{prelude::button, prelude::settings_card, widget};
const TOP: f32 = 70.;
const PREVIEW_HEIGHT: f32 = 154.;

pub(super) fn display<'a>(
    env: &ViewContext,
    c: &'a Config,
    v: &'a SettingsState,
    screens: &'a [Screen],
) -> Element<'a> {
    let t = move |a, b| c.tr(a, b);
    let current = selected(screens, c);
    let i = screens
        .iter()
        .position(|m| m.name == current.name)
        .unwrap_or(0)
        + 1;
    let info = format!(
        "{} {i}  ·  {} × {}",
        if current.primary {
            t("主屏", "Primary")
        } else {
            t("屏幕", "Display")
        },
        current.width(),
        current.height()
    );
    let actions = (screens.len() > 1).then_some([
        (Action::Monitor(-1), t("上一台显示器", "Previous display")),
        (Action::Monitor(1), t("下一台显示器", "Next display")),
    ]);
    let on_screen = (-current.width() / 2..(current.width() + 1) / 2).contains(&c.x)
        && (-current.height() / 2..(current.height() + 1) / 2).contains(&c.y);

    let preview_height = PREVIEW_HEIGHT + (env.height - PREVIEW_BASE_HEIGHT).clamp(0., 320.);
    let preview = Element::canvas(move |s, base| {
        let extra = base.bottom - base.top - PREVIEW_HEIGHT;
        fill_rounded_rect(s.rt, base, 6., rgb(0x1b2029));
        let cx = (base.left + base.right) / 2.;
        let cy = (base.top + base.bottom) / 2.;
        let w = ((112. + extra) * current.width() as f32 / current.height().max(1) as f32)
            .min((360. + 2. * extra).min(base.right - base.left - 48.));
        let h = w * current.height() as f32 / current.width().max(1) as f32;
        let bounds = rect_f(cx - w / 2., cy - h / 2., w, h);
        stroke_rounded_rect(s.rt, bounds, 4., 1.5, rgb(0x8e99a9));
        fill_rect(s.rt, rect_f(cx - w / 2., cy - 0.5, w, 1.), rgb(0x475164));
        fill_rect(s.rt, rect_f(cx - 0.5, cy - h / 2., 1., h), rgb(0x475164));
        let scale = w / current.width().max(1) as f32;
        let dot = rect_f(
            cx + scale * c.x as f32 - 4.,
            cy + scale * c.y as f32 - 4.,
            8.,
            8.,
        );
        if on_screen {
            fill_rounded_rect(s.rt, dot, 4., rgb(c.style.color));
            stroke_rounded_rect(s.rt, dot, 4., 1., rgb(0xeef0f3));
        }
    })
    .sized(0., preview_height)
    .invalidate_on(super::PREVIEW);
    let row = |icon, name, content| {
        Element::overlay([
            settings_card(name)
                .icon(icon)
                .compact()
                .width(0.)
                .content(Element::empty()),
            content,
        ])
    };
    let offset = |icon, field| {
        row(
            icon,
            field_name(field, c),
            super::fields::slider(c, v, field),
        )
    };
    let notice = if on_screen {
        Element::empty()
    } else {
        widget::caption(
            t(
                "准星已移出目标显示器，可重新居中",
                "Marker outside the selected display. Recenter to bring it back.",
            ),
            12.,
            env.pal.text_secondary,
        )
    };
    let footer = Element::row(
        16.,
        [
            (
                Track::flex(1.),
                notice
                    .align(Align::Stretch, Align::Center)
                    .invalidate_on(super::PREVIEW),
            ),
            (
                Track::content().min(106.),
                button(t("重新居中", "Recenter"))
                    .accent()
                    .on_click(Action::Center)
                    .key(Key("display.recenter", u64::from(c.english))),
            ),
        ],
    );
    column()
        .child(row(
            "\u{E7F4}",
            t("目标显示器", "Target display"),
            widget::stepper(info, actions),
        ))
        .child(preview.inset([0., 9., 0., 17.]))
        .child(
            column()
                .gap(3.)
                .child(offset("\u{E8AB}", Field::X))
                .child(offset("\u{E8CB}", Field::Y)),
        )
        .child(footer.inset([0., 13., 0., 0.]))
        .into_element()
        .inset([env.left, TOP, env.padding, 12.])
}
