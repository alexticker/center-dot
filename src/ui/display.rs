use super::{Action, Env, Field, LEFT, Node, PREVIEW_BASE_HEIGHT, View, fields::field_name};
use crate::{
    config::Config,
    desktop::{Screen, selected},
};
use fluent_ui::{
    Key, ROW,
    draw::{fill_rect, fill_rounded_rect, rect_f, stroke_rounded_rect},
    layout::{Constraints, Grid, GridCell, Track},
    rendering::View as Component,
    rgb,
};
const TOP: f32 = 70.;
const PREVIEW_HEIGHT: f32 = 154.;
const ACTION_ROW: usize = 8;

// The preview grows with the window. The two offsets stay together, with
// larger gaps between sections. The bottom row shares space with the warning.
fn grid(height: f32) -> Grid<2, 9> {
    let preview = PREVIEW_HEIGHT + (height - PREVIEW_BASE_HEIGHT).clamp(0., 320.);
    Grid::new(
        [Track::flex(1.), Track::fixed(106.)],
        [ROW, 9., preview, 17., ROW, 3., ROW, 13., 32.].map(Track::fixed),
    )
    .gap(16., 0.)
}

pub(super) fn content_height(height: f32, width: f32) -> f32 {
    TOP + grid(height)
        .measure(Constraints::for_width(width - LEFT - 24.))
        .height
        + 12.
}

pub(super) fn display<'a>(
    env: &Env,
    c: &'a Config,
    v: &'a View,
    screens: &'a [Screen],
) -> Node<'a> {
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

    let preview = Node::canvas(move |s, base| {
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
    });
    let full = |i| GridCell::new(i, 0).span(1, 2);
    let row = |icon, name, content| {
        Node::overlay([
            Node::setting(
                fluent_ui::SettingsCard::new(icon, name).compact(),
                0.,
                Node::empty(),
            ),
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
        Node::empty()
    } else {
        Node::caption(
            t(
                "准星已移出目标显示器，可重新居中",
                "Marker outside the selected display. Recenter to bring it back.",
            ),
            12.,
            env.pal.text_secondary,
        )
    };
    let size = grid(env.height).measure(Constraints::for_width(env.card_width()));
    Node::grid(
        grid(env.height),
        [
            (
                full(0),
                row(
                    "\u{E7F4}",
                    t("目标显示器", "Target display"),
                    Node::stepper(info, actions),
                ),
            ),
            (full(2), preview),
            (full(4), offset("\u{E8AB}", Field::X)),
            (full(6), offset("\u{E8CB}", Field::Y)),
            (GridCell::new(ACTION_ROW, 0), notice),
            (
                GridCell::new(ACTION_ROW, 1),
                Node::bound(Key("display.recenter", u64::from(c.english)), move || {
                    Component::button(t("重新居中", "Recenter"), Action::Center).accent()
                }),
            ),
        ],
    )
    .at(size.at(env.left, TOP))
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_extent_tracks_the_final_row_as_the_preview_grows() {
        for (height, bottom) in [(340., 478.), (540., 478.), (612., 550.), (960., 798.)] {
            let grid = grid(height);
            let layout = grid.arrange(grid.measure(Constraints::for_width(464.)).at(LEFT, TOP));
            let status = layout.cell(ACTION_ROW, 0);
            let button = layout.cell(ACTION_ROW, 1);
            assert_eq!(button.left - status.right, 16.);
            assert_eq!(button.right, 680. - 24.);
            assert_eq!(button.bottom + 12., bottom);
            assert_eq!(content_height(height, 680.), bottom);
        }
    }
}
