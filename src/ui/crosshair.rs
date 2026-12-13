//! Appearance and geometry cards for the active marker.
use super::{
    Action, ColorTarget, Field, LEFT, Painter, View, fields::field_name, preview::mark_growth,
    toggle_labels,
};
use crate::config::{COLORS, Config, Shape, Style};
use fluent_ui::{
    DETAIL, ROW, SettingsGroup,
    draw::{fill_rounded_rect, rect_f},
    uia::Kind,
};
const GROUP_GAP: f32 = 12.;
struct MarkLayout {
    appearance: SettingsGroup,
    geometry: Option<SettingsGroup>,
    center: Option<SettingsGroup>,
    outline: SettingsGroup,
    actions: f32,
}

impl MarkLayout {
    fn new(s: &Style, height: f32) -> Self {
        let mut top = 196. + mark_growth(height);
        let mut group = |children, pitch| {
            let g = SettingsGroup {
                top,
                children,
                pitch,
            };
            top = g.bottom() + GROUP_GAP;
            g
        };
        let cross = s.shape == Shape::Cross;
        let appearance = group(if cross { 2 } else { 3 }, ROW);
        let geometry = cross.then(|| group(3, ROW));
        let center = cross.then(|| {
            let rows = if s.cross.dot {
                2 + usize::from(s.cross.dot_color.is_some())
            } else {
                0
            };
            group(rows, DETAIL)
        });
        let outline = group(if s.outline_enabled { 2 } else { 0 }, DETAIL);
        Self {
            appearance,
            geometry,
            center,
            outline,
            actions: top,
        }
    }
}

pub(super) fn content_height(style: &Style, height: f32) -> f32 {
    MarkLayout::new(style, height).actions + 32. + 12.
}

impl View {
    pub fn reveal_group(&mut self, action: Action, style: &Style, height: f32) {
        let layout = MarkLayout::new(style, height);
        let (top, bottom) = match action {
            Action::ToggleOutline if style.outline_enabled => {
                (layout.outline.top, layout.outline.bottom())
            }
            Action::ToggleDot | Action::LinkColor if style.cross.dot => {
                let Some(center) = layout.center else { return };
                if action == Action::LinkColor && style.cross.dot_color.is_some() {
                    (center.row(2), center.bottom())
                } else if action == Action::ToggleDot {
                    (center.top, center.bottom())
                } else {
                    return;
                }
            }
            _ => return,
        };
        let desired = (bottom + 4. - height).min(top - self.clip_top(height) - 4.);
        self.scroll = self.scroll.max(desired);
    }
}
impl Painter<'_, '_> {
    pub(super) fn mark_page(&mut self, c: &Config, v: &View) {
        use Action::*;
        let t = |a, b| c.tr(a, b);
        let s = &c.style;
        let layout = MarkLayout::new(s, self.ui.height);
        let appearance = layout.appearance;
        self.ui.group(appearance);
        self.ui
            .row_label(appearance.top, "\u{E9E9}", t("样式", "Style"));
        self.ui.segmented(
            appearance.top,
            84.,
            &[
                (t("圆点", "Dot"), Shape(crate::config::Shape::Dot)),
                (t("空心圆", "Ring"), Shape(crate::config::Shape::Ring)),
                (t("十字", "Cross"), Shape(crate::config::Shape::Cross)),
                (
                    t("圆环加点", "Ring + dot"),
                    Shape(crate::config::Shape::Bullseye),
                ),
            ],
            Shape(c.style.shape),
        );
        let y = appearance.row(1);
        self.ui.row_label(y, "\u{E790}", t("主色", "Color"));
        self.ui.swatches(
            (self.ui.right() - 95., y),
            t("主色", "Color"),
            &COLORS,
            s.color,
            Color,
        );
        self.ui.named_button(
            rect_f(self.ui.right() - 86., y + 12., 70., 32.),
            t("自定义", "Custom"),
            Picker(ColorTarget::Main),
            !COLORS.contains(&s.color),
            || {
                (
                    format!("{} #{:06X}", t("自定义主色", "Custom color"), s.color),
                    Kind::Button,
                )
            },
        );
        let y = appearance.row(2);
        self.ui
            .row_label(y, "\u{E793}", field_name(Field::Opacity, c));
        self.slider(c, v, Field::Opacity, y);
        if let Some(geometry) = layout.geometry {
            self.ui.group(geometry);
            let mut y = geometry.top;
            for (field, icon) in [
                (Field::Arm, "\u{E740}"),
                (Field::Thickness, ""),
                (Field::Gap, "\u{E8AB}"),
            ] {
                self.ui.row_label(y, icon, field_name(field, c));
                if field == Field::Thickness {
                    for (dy, h) in [(-6., 1.), (-2., 2.), (3., 3.)] {
                        fill_rounded_rect(
                            self.ui.rt,
                            rect_f(LEFT + 20., y + 28. + dy, 16., h),
                            h / 2.,
                            self.ui.pal.text_primary,
                        );
                    }
                }
                self.slider(c, v, field, y);
                y += ROW;
            }
            self.switch_row(c, y, "", t("T 形", "T shape"), ToggleT, s.cross.tee);
            for (dx, dy, w, h) in [
                (-8., -0.75, 6., 1.5),
                (2., -0.75, 6., 1.5),
                (-0.75, 2., 1.5, 6.),
            ] {
                fill_rounded_rect(
                    self.ui.rt,
                    rect_f(LEFT + 28. + dx, y + 26. + dy, w, h),
                    0.65,
                    self.ui.pal.text_primary,
                );
            }
        } else {
            let y = appearance.row(3);
            self.ui.row_label(y, "\u{E740}", field_name(Field::Size, c));
            self.slider(c, v, Field::Size, y);
        }

        if let Some(center) = layout.center {
            self.ui.group(center);
            self.switch_row(
                c,
                center.top,
                "\u{EA3B}",
                t("中心点", "Center dot"),
                ToggleDot,
                s.cross.dot,
            );
            if s.cross.dot {
                let y = center.row(1);
                self.ui.row_label(y, "", t("直径", "Diameter"));
                self.slider(c, v, Field::Diameter, y);
                let y = center.row(2);
                self.switch_row(
                    c,
                    y,
                    "",
                    t("跟随主色", "Match main color"),
                    LinkColor,
                    s.cross.dot_color.is_none(),
                );
                if let Some(color) = s.cross.dot_color {
                    self.color_row(c, center.row(3), color, ColorTarget::Center);
                }
            }
        }
        let outline = layout.outline;
        self.ui.group(outline);
        self.switch_row(
            c,
            outline.top,
            "\u{EA3A}",
            t("描边", "Outline"),
            ToggleOutline,
            s.outline_enabled,
        );
        if s.outline_enabled {
            let y = outline.row(1);
            self.ui.row_label(y, "", t("粗细", "Thickness"));
            self.slider(c, v, Field::Outline, y);
            self.color_row(c, outline.row(2), s.outline_color, ColorTarget::Outline);
        }
        let y = layout.actions;
        self.ui.button(
            rect_f(self.ui.right() - 248., y, 130., 32.),
            t("保存为预设", "Save preset"),
            SavePreset,
            true,
        );
        self.ui.button(
            rect_f(self.ui.right() - 110., y, 110., 32.),
            t("恢复默认", "Reset style"),
            Reset,
            false,
        );
    }

    fn switch_row(&mut self, c: &Config, y: f32, icon: &str, name: &str, a: Action, checked: bool) {
        self.ui.row_label(y, icon, name);
        self.ui.toggle(
            (self.ui.right() - 16., y + 28.),
            a,
            (name, checked),
            toggle_labels(c),
        );
    }
    fn color_row(&mut self, c: &Config, y: f32, color: u32, target: ColorTarget) {
        self.ui.row_label(y, "", c.tr("颜色", "Color"));
        let name = match target {
            ColorTarget::Center => c.tr("中心点颜色", "Center dot color"),
            ColorTarget::Outline => c.tr("描边颜色", "Outline color"),
            ColorTarget::Main => c.tr("自定义主色", "Custom color"),
        };
        self.ui.color_button(y, name, color, Action::Picker(target));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::HEIGHT;
    #[test]
    fn mark_sections_follow_visibility_and_keep_the_footer_reachable() {
        for height in [340., 540., HEIGHT as f32, 770., 1300.] {
            for shape in [Shape::Dot, Shape::Ring, Shape::Cross, Shape::Bullseye] {
                for enabled in [false, true] {
                    let mut s = Style {
                        shape,
                        outline_enabled: enabled,
                        ..Default::default()
                    };
                    s.cross.dot = enabled;
                    let layout = MarkLayout::new(&s, height);
                    assert_eq!(layout.geometry.is_some(), shape == Shape::Cross);
                    assert_eq!(layout.center.is_some(), shape == Shape::Cross);
                    assert_eq!(layout.outline.children, if enabled { 2 } else { 0 });
                    assert_eq!(layout.actions, layout.outline.bottom() + GROUP_GAP);
                    if let Some(center) = layout.center {
                        assert_eq!(center.children, if enabled { 2 } else { 0 });
                        assert_eq!(center.bottom() + GROUP_GAP, layout.outline.top);
                        s.cross.dot_color = Some(0x112233);
                        let independent = MarkLayout::new(&s, height);
                        assert_eq!(
                            independent.actions - layout.actions,
                            if enabled { DETAIL } else { 0. }
                        );
                    }
                }
            }
        }
    }
}
