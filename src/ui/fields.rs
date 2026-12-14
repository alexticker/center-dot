//! Binding between editable pixels or percentages and persisted settings.
use super::{Action, Element, SettingsState};
use center_dot::config::{Config, MAX_OFFSET};
use mica_fluent::{number::NumberBox, widget};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Arm,
    Thickness,
    Gap,
    Diameter,
    Size,
    Opacity,
    Outline,
    X,
    Y,
}
impl Field {
    pub(crate) fn key(self) -> mica_fluent::Key {
        mica_fluent::Key("settings.field", self as u64)
    }
    pub fn bounds(self) -> (i32, i32) {
        match self {
            Self::Size => (1, 20),
            Self::Opacity => (10, 100),
            Self::Outline => (1, 3),
            Self::Arm => (1, 24),
            Self::Thickness => (1, 8),
            Self::Gap => (0, 32),
            Self::Diameter => (1, 12),
            Self::X | Self::Y => (-MAX_OFFSET, MAX_OFFSET),
        }
    }
    pub fn slider_bounds(self) -> (i32, i32) {
        match self {
            Self::X | Self::Y => (-256, 256),
            _ => self.bounds(),
        }
    }
    pub fn get(self, c: &Config) -> i32 {
        match self {
            Self::Arm => c.style.cross.arm,
            Self::Thickness => c.style.cross.thickness,
            Self::Gap => c.style.cross.gap,
            Self::Diameter => c.style.cross.diameter,
            Self::Size => c.style.size,
            Self::Opacity => c.style.opacity,
            Self::Outline => c.style.outline,
            Self::X => c.x,
            Self::Y => c.y,
        }
    }
    pub fn set(self, c: &mut Config, value: i32) {
        let (min, max) = self.bounds();
        let field = match self {
            Self::Arm => &mut c.style.cross.arm,
            Self::Thickness => &mut c.style.cross.thickness,
            Self::Gap => &mut c.style.cross.gap,
            Self::Diameter => &mut c.style.cross.diameter,
            Self::Size => &mut c.style.size,
            Self::Opacity => &mut c.style.opacity,
            Self::Outline => &mut c.style.outline,
            Self::X => &mut c.x,
            Self::Y => &mut c.y,
        };
        *field = value.clamp(min, max);
    }
}
pub(super) fn field_name(f: Field, c: &Config) -> &'static str {
    let (zh, en) = match f {
        Field::Arm => ("单臂长度", "Arm length"),
        Field::Thickness => ("线宽", "Thickness"),
        Field::Gap => ("中心间隙", "Center gap"),
        Field::Diameter => ("中心点直径", "Center dot diameter"),
        Field::Size => ("尺寸", "Size"),
        Field::Opacity => ("不透明度", "Opacity"),
        Field::Outline => ("描边粗细", "Outline thickness"),
        Field::X => ("水平偏移", "Horizontal offset"),
        Field::Y => ("垂直偏移", "Vertical offset"),
    };
    c.tr(zh, en)
}

pub(super) fn slider<'a>(c: &Config, v: &'a SettingsState, field: Field) -> Element<'a> {
    widget::slider_number(
        Action::Slide(field),
        field.slider_bounds(),
        NumberBox {
            name: field_name(field, c),
            action: Action::Number(field),
            value: field.get(c),
            bounds: field.bounds(),
            edit: v
                .number
                .as_ref()
                .filter(|(f, _)| *f == field)
                .map(|(_, e)| e),
            unit: if field == Field::Opacity { "%" } else { "px" },
        },
    )
    .invalidate_on(field.key())
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::Hit;
    use mica_fluent::draw::rect_f;
    #[test]
    fn sliders_accept_both_ends_and_clamp_dragging() {
        for field in [
            Field::Arm,
            Field::Gap,
            Field::Thickness,
            Field::Diameter,
            Field::Size,
            Field::Opacity,
            Field::Outline,
            Field::X,
            Field::Y,
        ] {
            let hit = Hit {
                area: rect_f(10., 10., 220., 38.),
                action: Action::Slide(field),
            };
            let (lo, hi) = field.slider_bounds();
            for (x, want) in [(-100., lo), (19., lo), (221., hi), (500., hi)] {
                assert_eq!(
                    mica_fluent::tokens::SLIDER_GEOMETRY.value(hit.area, x, (lo, hi)),
                    want
                );
            }
            let (lo, hi) = field.bounds();
            assert_eq!(mica_fluent::number::fraction(lo, field.slider_bounds()), 0.);
            assert_eq!(mica_fluent::number::fraction(hi, field.slider_bounds()), 1.);
            let mut c = Config::default();
            field.set(&mut c, hi + 1);
            assert_eq!(field.get(&c), hi);
            field.set(&mut c, lo - 1);
            assert_eq!(field.get(&c), lo);
        }
    }

    #[test]
    fn offset_slider_pins_to_the_ends_without_truncating_input() {
        for field in [Field::X, Field::Y] {
            let mut cfg = Config::default();
            assert_eq!(field.slider_bounds(), (-256, 256));
            for (value, t) in [
                (-9999, 0.),
                (-512, 0.),
                (-128, 0.25),
                (0, 0.5),
                (128, 0.75),
                (9999, 1.),
            ] {
                field.set(&mut cfg, value);
                assert_eq!(
                    mica_fluent::number::fraction(field.get(&cfg), field.slider_bounds()),
                    t
                );
                assert_eq!(field.get(&cfg), value);
            }
        }
    }
}
