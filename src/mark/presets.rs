//! Built-in crosshairs shared by the preset page and command handler.
use crate::{
    config::{Cross, Preset, Shape, Style},
    i18n::{Locale, strings},
};

pub const COUNT: usize = 4;

pub fn builtins(locale: Locale) -> [Preset; COUNT] {
    let s = strings(locale);
    let make = |name: &str, cross: Cross, outline_enabled| Preset {
        name: name.into(),
        style: Style {
            shape: Shape::Cross,
            cross,
            outline_enabled,
            ..Default::default()
        },
    };
    [
        make(s.builtin_classic, Cross::default(), true),
        make(
            s.builtin_compact_dot,
            Cross {
                arm: 4,
                gap: 8,
                dot: true,
                ..Default::default()
            },
            true,
        ),
        make(
            s.builtin_t_shape,
            Cross {
                arm: 7,
                gap: 4,
                tee: true,
                ..Default::default()
            },
            true,
        ),
        make(
            s.builtin_short_arms,
            Cross {
                arm: 2,
                thickness: 3,
                gap: 8,
                dot: true,
                diameter: 1,
                ..Default::default()
            },
            false,
        ),
    ]
}
